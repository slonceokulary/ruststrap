use std::sync::Arc;

use egui::epaint::{CircleShape, ClippedShape, PaintCallback, RectShape};
use egui::{Color32, Pos2, Rect, Shape, StrokeKind};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SdfShape {
    RoundedRect {
        rect: Rect,
        radius: [f32; 4],
        fill: Color32,
        stroke_width: f32,
        stroke_color: Color32,
        kind: StrokeKind,
    },
    Circle {
        center: Pos2,
        radius: f32,
        fill: Color32,
        stroke_width: f32,
        stroke_color: Color32,
    },
}

impl SdfShape {
    fn from_rect(r: &RectShape) -> Option<Self> {
        let cr = r.corner_radius;
        let rounded = cr.nw | cr.ne | cr.sw | cr.se != 0;
        if !rounded
            || r.blur_width > 0.0
            || r.brush.is_some()
            || r.angle != 0.0
            || !r.rect.is_positive()
        {
            return None;
        }
        Some(SdfShape::RoundedRect {
            rect: r.rect,
            radius: [cr.nw as f32, cr.ne as f32, cr.sw as f32, cr.se as f32],
            fill: r.fill,
            stroke_width: r.stroke.width,
            stroke_color: r.stroke.color,
            kind: r.stroke_kind,
        })
    }

    fn from_circle(c: &CircleShape) -> Option<Self> {
        (c.radius > 0.0).then_some(SdfShape::Circle {
            center: c.center,
            radius: c.radius,
            fill: c.fill,
            stroke_width: c.stroke.width,
            stroke_color: c.stroke.color,
        })
    }

    fn bounds(&self) -> Rect {
        match *self {
            SdfShape::RoundedRect {
                rect, stroke_width, ..
            } => rect.expand(stroke_width + 1.0),
            SdfShape::Circle {
                center,
                radius,
                stroke_width,
                ..
            } => Rect::from_center_size(
                center,
                egui::Vec2::splat(2.0 * (radius + stroke_width + 1.0)),
            ),
        }
    }

    fn into_shape(self) -> Shape {
        Shape::Callback(PaintCallback {
            rect: self.bounds(),
            callback: Arc::new(self),
        })
    }
}

fn convert_shape(shape: Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Rect(r) => match SdfShape::from_rect(&r) {
            Some(s) => out.push(s.into_shape()),
            None => out.push(Shape::Rect(r)),
        },
        Shape::Circle(c) => match SdfShape::from_circle(&c) {
            Some(s) => out.push(s.into_shape()),
            None => out.push(Shape::Circle(c)),
        },
        Shape::Vec(shapes) => {
            for s in shapes {
                convert_shape(s, out);
            }
        }
        other => out.push(other),
    }
}

pub fn convert(shapes: Vec<ClippedShape>) -> Vec<ClippedShape> {
    let mut result = Vec::with_capacity(shapes.len());
    let mut scratch = Vec::new();
    for clipped in shapes {
        if clipped.transform_after_tessellation != egui::emath::TSTransform::IDENTITY {
            result.push(clipped);
            continue;
        }
        let clip_rect = clipped.clip_rect;
        convert_shape(clipped.shape, &mut scratch);
        result.extend(
            scratch
                .drain(..)
                .map(|shape| ClippedShape::new(clip_rect, shape)),
        );
    }
    result
}

#[inline]
fn coverage(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

#[inline]
fn rounded_box(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, radius: [f32; 4]) -> f32 {
    let (dx, dy) = (px - cx, py - cy);
    let r = match (dx < 0.0, dy < 0.0) {
        (true, true) => radius[0],
        (false, true) => radius[1],
        (true, false) => radius[2],
        (false, false) => radius[3],
    };
    let qx = dx.abs() - hw + r;
    let qy = dy.abs() - hh + r;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

#[inline]
fn premul(c: Color32, cov: f32) -> [f32; 4] {
    [
        c.r() as f32 * cov,
        c.g() as f32 * cov,
        c.b() as f32 * cov,
        c.a() as f32 * cov,
    ]
}

pub struct Target<'a> {
    pub buffer: &'a mut [u32],
    pub width: usize,
    pub y0: usize,
    pub clip: (usize, usize, usize, usize),
}

pub fn draw(target: &mut Target, ppp: f32, shape: &SdfShape, blend: fn(u32, [f32; 4]) -> u32) {
    let (cx0, cx1, cy0, cy1) = target.clip;
    match *shape {
        SdfShape::RoundedRect {
            rect,
            radius,
            fill,
            stroke_width,
            stroke_color,
            kind,
        } => {
            let x0 = (rect.min.x * ppp).round();
            let y0 = (rect.min.y * ppp).round();
            let x1 = (rect.max.x * ppp).round();
            let y1 = (rect.max.y * ppp).round();
            let (hw, hh) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
            if hw <= 0.0 || hh <= 0.0 {
                return;
            }
            let (cx, cy) = (x0 + hw, y0 + hh);
            let max_r = hw.min(hh);
            let r = radius.map(|v| (v * ppp).min(max_r));
            let w = if stroke_color.a() == 0 {
                0.0
            } else {
                stroke_width * ppp
            };
            let (band_lo, band_hi) = match kind {
                StrokeKind::Inside => (-w, 0.0),
                StrokeKind::Middle => (-w / 2.0, w / 2.0),
                StrokeKind::Outside => (0.0, w),
            };
            let reach = band_hi.max(0.0) + 1.0;
            let ry0 = ((y0 - reach).floor().max(cy0 as f32) as usize).max(cy0);
            let ry1 = ((y1 + reach).ceil().max(0.0) as usize).min(cy1);
            let rx0 = ((x0 - reach).floor().max(cx0 as f32) as usize).max(cx0);
            let rx1 = ((x1 + reach).ceil().max(0.0) as usize).min(cx1);
            let r_max = r.iter().fold(0.0f32, |a, b| a.max(*b));
            let inner = (-band_lo).max(0.0) + 1.0;
            let fill_px = premul(fill, 1.0);
            let fill_opaque = fill.a() == 255;
            for y in ry0..ry1 {
                let py = y as f32 + 0.5;
                let row = (y - target.y0) * target.width;
                let straight = (py - cy).abs() <= hh - r_max - inner;
                let (sx0, sx1) = if straight {
                    let lo = (x0 + inner).ceil().max(rx0 as f32) as usize;
                    let hi = (x1 - inner).floor().max(0.0) as usize;
                    (lo.min(rx1), hi.clamp(lo.min(rx1), rx1))
                } else {
                    (rx1, rx1)
                };
                for x in (rx0..sx0).chain(sx1..rx1) {
                    let d = rounded_box(x as f32 + 0.5, py, cx, cy, hw, hh, r);
                    let fcov = coverage(d);
                    let scov = if w > 0.0 {
                        (coverage(d - band_hi) - coverage(d - band_lo)).max(0.0)
                    } else {
                        0.0
                    };
                    if fcov <= 0.0 && scov <= 0.0 {
                        continue;
                    }
                    let px = &mut target.buffer[row + x];
                    if fcov > 0.0 && fill.a() > 0 {
                        *px = blend(*px, premul(fill, fcov));
                    }
                    if scov > 0.0 {
                        *px = blend(*px, premul(stroke_color, scov));
                    }
                }
                if sx0 < sx1 && fill.a() > 0 {
                    let span = &mut target.buffer[row + sx0..row + sx1];
                    if fill_opaque {
                        let solid = blend(0, fill_px);
                        span.fill(solid);
                    } else {
                        for px in span {
                            *px = blend(*px, fill_px);
                        }
                    }
                }
            }
        }
        SdfShape::Circle {
            center,
            radius,
            fill,
            stroke_width,
            stroke_color,
        } => {
            let (cx, cy) = (center.x * ppp, center.y * ppp);
            let r = radius * ppp;
            let w = if stroke_color.a() == 0 {
                0.0
            } else {
                stroke_width * ppp
            };
            let reach = r + w / 2.0 + 1.0;
            let ry0 = ((cy - reach).floor().max(0.0) as usize).max(cy0);
            let ry1 = ((cy + reach).ceil().max(0.0) as usize).min(cy1);
            let rx0 = ((cx - reach).floor().max(0.0) as usize).max(cx0);
            let rx1 = ((cx + reach).ceil().max(0.0) as usize).min(cx1);
            for y in ry0..ry1 {
                let py = y as f32 + 0.5;
                let row = (y - target.y0) * target.width;
                for x in rx0..rx1 {
                    let px_x = x as f32 + 0.5;
                    let d = ((px_x - cx).powi(2) + (py - cy).powi(2)).sqrt() - r;
                    let fcov = coverage(d);
                    let scov = if w > 0.0 {
                        (coverage(d - w / 2.0) - coverage(d + w / 2.0)).max(0.0)
                    } else {
                        0.0
                    };
                    if fcov <= 0.0 && scov <= 0.0 {
                        continue;
                    }
                    let px = &mut target.buffer[row + x];
                    if fcov > 0.0 && fill.a() > 0 {
                        *px = blend(*px, premul(fill, fcov));
                    }
                    if scov > 0.0 {
                        *px = blend(*px, premul(stroke_color, scov));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simple_blend(dst: u32, src: [f32; 4]) -> u32 {
        let a = src[3] / 255.0;
        let mix = |s: f32, d: u32| ((s + d as f32 * (1.0 - a)).round() as u32).min(255);
        (mix(src[0], (dst >> 16) & 0xFF) << 16)
            | (mix(src[1], (dst >> 8) & 0xFF) << 8)
            | mix(src[2], dst & 0xFF)
    }

    #[test]
    fn corners_are_antialiased_and_interior_is_solid() {
        let mut buffer = vec![0u32; 40 * 40];
        let shape = SdfShape::RoundedRect {
            rect: Rect::from_min_max(egui::pos2(5.0, 5.0), egui::pos2(35.0, 35.0)),
            radius: [10.0; 4],
            fill: Color32::WHITE,
            stroke_width: 0.0,
            stroke_color: Color32::TRANSPARENT,
            kind: StrokeKind::Inside,
        };
        let mut target = Target {
            buffer: &mut buffer,
            width: 40,
            y0: 0,
            clip: (0, 40, 0, 40),
        };
        draw(&mut target, 1.0, &shape, simple_blend);
        assert_eq!(buffer[20 * 40 + 20], 0xFFFFFF);
        assert_eq!(buffer[5 * 40 + 5], 0);
        let corner_row: Vec<u32> = (5..15).map(|x| buffer[7 * 40 + x] & 0xFF).collect();
        assert!(
            corner_row.iter().any(|v| *v > 0 && *v < 255),
            "{corner_row:?}"
        );
        assert_eq!(buffer[20 * 40 + 4], 0);
        assert_eq!(buffer[20 * 40 + 5], 0xFFFFFF);
    }

    #[test]
    fn converts_only_rounded_rects_and_circles() {
        let square = Shape::Rect(RectShape::filled(
            Rect::from_min_size(Pos2::ZERO, egui::vec2(10.0, 10.0)),
            0,
            Color32::RED,
        ));
        let rounded = Shape::Rect(RectShape::filled(
            Rect::from_min_size(Pos2::ZERO, egui::vec2(10.0, 10.0)),
            4,
            Color32::RED,
        ));
        let circle = Shape::circle_filled(Pos2::ZERO, 5.0, Color32::RED);
        let out = convert(vec![
            ClippedShape::new(Rect::EVERYTHING, square),
            ClippedShape::new(Rect::EVERYTHING, Shape::Vec(vec![rounded, circle])),
        ]);
        assert_eq!(out.len(), 3);
        assert!(matches!(out[0].shape, Shape::Rect(_)));
        assert!(matches!(out[1].shape, Shape::Callback(_)));
        assert!(matches!(out[2].shape, Shape::Callback(_)));
    }
}
