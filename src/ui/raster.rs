use std::collections::HashMap;

use egui::epaint::textures::TexturesDelta;
use egui::epaint::{ClippedPrimitive, ImageDelta, Primitive, TextureId, Vertex};

struct Level {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

struct Texture {
    levels: Vec<Level>,
    linear: bool,
}

#[derive(Default)]
pub struct Rasterizer {
    textures: HashMap<TextureId, Texture>,
}

fn downsample(src: &Level) -> Level {
    let width = (src.width / 2).max(1);
    let height = (src.height / 2).max(1);
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let mut acc = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let sx = (x * 2 + dx).min(src.width - 1);
                let sy = (y * 2 + dy).min(src.height - 1);
                let p = src.pixels[sy * src.width + sx];
                for i in 0..4 {
                    acc[i] += p[i] as u32;
                }
            }
            pixels.push([
                ((acc[0] + 2) / 4) as u8,
                ((acc[1] + 2) / 4) as u8,
                ((acc[2] + 2) / 4) as u8,
                ((acc[3] + 2) / 4) as u8,
            ]);
        }
    }
    Level {
        width,
        height,
        pixels,
    }
}

fn build_mips(base: Level) -> Vec<Level> {
    let mut levels = vec![base];
    while let Some(last) = levels.last() {
        if last.width <= 4 && last.height <= 4 {
            break;
        }
        let next = downsample(last);
        levels.push(next);
    }
    levels
}

impl Rasterizer {
    pub fn update_textures(&mut self, delta: &TexturesDelta) {
        for (id, deltas) in &delta.set {
            for image_delta in deltas {
                self.set_texture(*id, image_delta);
            }
        }
    }

    pub fn free_textures(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    fn set_texture(&mut self, id: TextureId, delta: &ImageDelta) {
        let egui::ImageData::Color(image) = &delta.image;
        let (w, h) = (image.width(), image.height());
        let src: Vec<[u8; 4]> = image.pixels().iter().map(|c| c.to_array()).collect();
        let linear = delta.options.magnification == egui::TextureFilter::Linear
            || delta.options.minification == egui::TextureFilter::Linear;
        match delta.pos {
            None => {
                let base = Level {
                    width: w,
                    height: h,
                    pixels: src,
                };
                let is_font = id == TextureId::default();
                let levels = if linear && !is_font {
                    build_mips(base)
                } else {
                    vec![base]
                };
                self.textures.insert(id, Texture { levels, linear });
            }
            Some([x0, y0]) => {
                let Some(tex) = self.textures.get_mut(&id) else {
                    return;
                };
                tex.levels.truncate(1);
                let base = &mut tex.levels[0];
                for row in 0..h {
                    let dst_y = y0 + row;
                    if dst_y >= base.height {
                        break;
                    }
                    let n = w.min(base.width.saturating_sub(x0));
                    let dst = dst_y * base.width + x0;
                    base.pixels[dst..dst + n].copy_from_slice(&src[row * w..row * w + n]);
                }
            }
        }
    }

    pub fn paint(
        &self,
        buffer: &mut [u32],
        width: usize,
        height: usize,
        pixels_per_point: f32,
        clear: egui::Color32,
        primitives: &[ClippedPrimitive],
    ) {
        let clear_px = (clear.r() as u32) << 16 | (clear.g() as u32) << 8 | clear.b() as u32;
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .clamp(1, 8);
        let bands = if width * height < 120_000 { 1 } else { threads };
        let band_rows = height.div_ceil(bands).max(1);

        let job = |slice: &mut [u32], y0: usize| {
            slice.fill(clear_px);
            let y1 = (y0 + slice.len() / width).min(height);
            let band = Band {
                buffer: slice,
                width,
                y0,
                y1,
            };
            self.paint_band(band, height, pixels_per_point, primitives);
        };

        if bands == 1 {
            job(buffer, 0);
            return;
        }
        std::thread::scope(|scope| {
            for (i, slice) in buffer.chunks_mut(band_rows * width).enumerate() {
                let job = &job;
                scope.spawn(move || job(slice, i * band_rows));
            }
        });
    }

    fn paint_band(&self, mut band: Band, height: usize, ppp: f32, primitives: &[ClippedPrimitive]) {
        for prim in primitives {
            let clip = prim.clip_rect;
            let cx0 = ((clip.min.x * ppp).round().max(0.0) as usize).min(band.width);
            let cx1 = ((clip.max.x * ppp).round().max(0.0) as usize).min(band.width);
            let cy0 = ((clip.min.y * ppp).round().max(0.0) as usize)
                .min(height)
                .max(band.y0);
            let cy1 = ((clip.max.y * ppp).round().max(0.0) as usize)
                .min(height)
                .min(band.y1);
            if cx0 >= cx1 || cy0 >= cy1 {
                continue;
            }
            let clip_px = Clip {
                x0: cx0,
                x1: cx1,
                y0: cy0,
                y1: cy1,
            };
            match &prim.primitive {
                Primitive::Mesh(mesh) => {
                    let tex = self.textures.get(&mesh.texture_id);
                    for tri in mesh.indices.as_chunks::<3>().0 {
                        let v = [
                            &mesh.vertices[tri[0] as usize],
                            &mesh.vertices[tri[1] as usize],
                            &mesh.vertices[tri[2] as usize],
                        ];
                        draw_triangle(&mut band, &clip_px, ppp, v, tex);
                    }
                }
                Primitive::Clear(_) => {
                    for y in cy0..cy1 {
                        let row = (y - band.y0) * band.width;
                        band.buffer[row + cx0..row + cx1].fill(0);
                    }
                }
                Primitive::Callback(callback) => {
                    if let Some(shape) =
                        callback.callback.downcast_ref::<crate::ui::sdf::SdfShape>()
                    {
                        let mut target = crate::ui::sdf::Target {
                            buffer: &mut *band.buffer,
                            width: band.width,
                            y0: band.y0,
                            clip: (cx0, cx1, cy0, cy1),
                        };
                        crate::ui::sdf::draw(&mut target, ppp, shape, blend);
                    }
                }
            }
        }
    }
}

struct Band<'a> {
    buffer: &'a mut [u32],
    width: usize,
    y0: usize,
    y1: usize,
}

struct Clip {
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
}

#[inline]
fn sample(level: &Level, linear: bool, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (level.width, level.height);
    let px = |x: usize, y: usize| {
        let p = level.pixels[y.min(h - 1) * w + x.min(w - 1)];
        [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
    };
    if !linear {
        return px(
            (u * w as f32).max(0.0) as usize,
            (v * h as f32).max(0.0) as usize,
        );
    }
    let fx = (u * w as f32 - 0.5).max(0.0);
    let fy = (v * h as f32 - 0.5).max(0.0);
    let (x0, y0) = (fx as usize, fy as usize);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let (a, b, c, d) = (
        px(x0, y0),
        px(x0 + 1, y0),
        px(x0, y0 + 1),
        px(x0 + 1, y0 + 1),
    );
    let mut out = [0.0; 4];
    for i in 0..4 {
        let top = a[i] + (b[i] - a[i]) * tx;
        let bottom = c[i] + (d[i] - c[i]) * tx;
        out[i] = top + (bottom - top) * ty;
    }
    out
}

#[inline]
fn shade(vertex: [f32; 4], texel: Option<[f32; 4]>) -> [f32; 4] {
    match texel {
        Some(t) => [
            vertex[0] * t[0] * (1.0 / 255.0),
            vertex[1] * t[1] * (1.0 / 255.0),
            vertex[2] * t[2] * (1.0 / 255.0),
            vertex[3] * t[3] * (1.0 / 255.0),
        ],
        None => vertex,
    }
}

#[inline]
fn blend(dst: u32, src: [f32; 4]) -> u32 {
    let a = src[3].clamp(0.0, 255.0) as u32;
    if a >= 255 && src[0] <= 255.0 && src[1] <= 255.0 && src[2] <= 255.0 {
        return (src[0].max(0.0) as u32) << 16
            | (src[1].max(0.0) as u32) << 8
            | src[2].max(0.0) as u32;
    }
    let inv = 255 - a;
    let mix = |s: f32, d: u32| -> u32 { ((s.max(0.0) as u32) + (d * inv + 127) / 255).min(255) };
    let r = mix(src[0], (dst >> 16) & 0xFF);
    let g = mix(src[1], (dst >> 8) & 0xFF);
    let b = mix(src[2], dst & 0xFF);
    (r << 16) | (g << 8) | b
}

fn pick_level(tex: &Texture, uv_area: f32, screen_area: f32) -> &Level {
    if tex.levels.len() == 1 || screen_area <= 0.0 {
        return &tex.levels[0];
    }
    let base = &tex.levels[0];
    let texel_area = uv_area * (base.width * base.height) as f32;
    let ratio = (texel_area / screen_area).sqrt();
    if ratio <= 1.25 {
        return base;
    }
    let level = (ratio.log2().floor() as usize).min(tex.levels.len() - 1);
    &tex.levels[level]
}

fn draw_triangle(band: &mut Band, clip: &Clip, ppp: f32, v: [&Vertex; 3], tex: Option<&Texture>) {
    let p = [v[0].pos * ppp, v[1].pos * ppp, v[2].pos * ppp];
    let area = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[1].y - p[0].y) * (p[2].x - p[0].x);
    if area.abs() < 1e-6 {
        return;
    }
    let inv = 1.0 / area;

    let min_y = (p[0].y.min(p[1].y).min(p[2].y).floor().max(clip.y0 as f32)) as usize;
    let max_y = (p[0].y.max(p[1].y).max(p[2].y).ceil().min(clip.y1 as f32)) as usize;
    let min_x = p[0].x.min(p[1].x).min(p[2].x).floor().max(clip.x0 as f32);
    let max_x = p[0].x.max(p[1].x).max(p[2].x).ceil().min(clip.x1 as f32);
    if min_y >= max_y || min_x >= max_x {
        return;
    }

    let a0 = (p[1].y - p[2].y) * inv;
    let b0 = (p[2].x - p[1].x) * inv;
    let c0 = (p[1].x * p[2].y - p[1].y * p[2].x) * inv;
    let a1 = (p[2].y - p[0].y) * inv;
    let b1 = (p[0].x - p[2].x) * inv;
    let c1 = (p[2].x * p[0].y - p[2].y * p[0].x) * inv;

    let col = |c: egui::Color32| [c.r() as f32, c.g() as f32, c.b() as f32, c.a() as f32];
    let c = [col(v[0].color), col(v[1].color), col(v[2].color)];
    let uv = [v[0].uv, v[1].uv, v[2].uv];

    let level = tex.map(|t| {
        let uv_area = ((uv[1].x - uv[0].x) * (uv[2].y - uv[0].y)
            - (uv[1].y - uv[0].y) * (uv[2].x - uv[0].x))
            .abs();
        (pick_level(t, uv_area, area.abs()), t.linear)
    });

    let uniform = c[0] == c[1] && c[1] == c[2] && uv[0] == uv[1] && uv[1] == uv[2];
    let constant =
        uniform.then(|| shade(c[0], level.map(|(l, lin)| sample(l, lin, uv[0].x, uv[0].y))));
    if let Some(src) = constant
        && src[3] <= 0.0
        && src[0] <= 0.0
        && src[1] <= 0.0
        && src[2] <= 0.0
    {
        return;
    }

    let attr = |w0: f32, w1: f32| -> [f32; 4] {
        let w2 = 1.0 - w0 - w1;
        let mut vc = [0.0; 4];
        for i in 0..4 {
            vc[i] = c[0][i] * w0 + c[1][i] * w1 + c[2][i] * w2;
        }
        let texel = level.map(|(l, lin)| {
            sample(
                l,
                lin,
                uv[0].x * w0 + uv[1].x * w1 + uv[2].x * w2,
                uv[0].y * w0 + uv[1].y * w1 + uv[2].y * w2,
            )
        });
        shade(vc, texel)
    };

    let a2 = -a0 - a1;
    for y in min_y..max_y {
        let py = y as f32 + 0.5;
        let k0 = b0 * py + c0;
        let k1 = b1 * py + c1;
        let k2 = 1.0 - k0 - k1;
        let mut lo = min_x;
        let mut hi = max_x;
        let mut empty = false;
        for (a, k) in [(a0, k0), (a1, k1), (a2, k2)] {
            if a.abs() < 1e-12 {
                if k < -1e-6 {
                    empty = true;
                }
                continue;
            }
            let edge = -k / a;
            if a > 0.0 {
                lo = lo.max(edge);
            } else {
                hi = hi.min(edge);
            }
        }
        if empty {
            continue;
        }
        let x_start = ((lo - 0.5).ceil().max(min_x)) as usize;
        let x_end = (((hi - 0.5).floor() + 1.0).min(max_x)) as usize;
        if x_start >= x_end {
            continue;
        }
        let row = (y - band.y0) * band.width;
        let pixels = &mut band.buffer[row + x_start..row + x_end];
        match constant {
            Some(src) => {
                for px in pixels.iter_mut() {
                    *px = blend(*px, src);
                }
            }
            None => {
                for (i, px) in pixels.iter_mut().enumerate() {
                    let fx = (x_start + i) as f32 + 0.5;
                    let src = attr(a0 * fx + k0, a1 * fx + k1);
                    if src[3] <= 0.0 && src[0] <= 0.0 && src[1] <= 0.0 && src[2] <= 0.0 {
                        continue;
                    }
                    *px = blend(*px, src);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::{Mesh, Pos2, Rect};

    fn white_tex() -> Rasterizer {
        let mut r = Rasterizer::default();
        let img = egui::ColorImage::new([1, 1], vec![egui::Color32::WHITE]);
        r.set_texture(
            TextureId::default(),
            &ImageDelta::full(img, egui::TextureOptions::NEAREST),
        );
        r
    }

    fn rect_prim(rect: Rect, color: egui::Color32, clip: Rect) -> ClippedPrimitive {
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(rect, color);
        ClippedPrimitive {
            clip_rect: clip,
            primitive: Primitive::Mesh(mesh),
        }
    }

    #[test]
    fn fills_a_rect_with_clip() {
        let r = white_tex();
        let prim = rect_prim(
            Rect::from_min_max(Pos2::new(1.0, 1.0), Pos2::new(5.0, 5.0)),
            egui::Color32::from_rgb(200, 10, 20),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(3.0, 8.0)),
        );
        let mut buf = vec![0u32; 8 * 8];
        r.paint(&mut buf, 8, 8, 1.0, egui::Color32::BLACK, &[prim]);
        assert_eq!(buf[2 * 8 + 2], 0xC80A14);
        assert_eq!(buf[2 * 8 + 4], 0);
        assert_eq!(buf[0], 0);
        assert_eq!(buf[4 * 8 + 1], 0xC80A14);
        assert_eq!(buf[5 * 8 + 1], 0);
    }

    #[test]
    fn blends_premultiplied_alpha() {
        let r = white_tex();
        let prim = rect_prim(
            Rect::from_min_max(Pos2::ZERO, Pos2::new(2.0, 2.0)),
            egui::Color32::from_white_alpha(128),
            Rect::EVERYTHING,
        );
        let mut buf = vec![0u32; 4];
        r.paint(&mut buf, 2, 2, 1.0, egui::Color32::BLACK, &[prim]);
        let g = (buf[0] >> 8) & 0xFF;
        assert!((127..=129).contains(&g), "{g}");
    }

    #[test]
    fn banded_paint_matches_single_band() {
        let r = white_tex();
        let prims: Vec<ClippedPrimitive> = (0..40)
            .map(|i| {
                let f = i as f32 * 13.0;
                rect_prim(
                    Rect::from_min_max(
                        Pos2::new(f % 500.0, f % 380.0),
                        Pos2::new(f % 500.0 + 90.0, f % 380.0 + 70.0),
                    ),
                    egui::Color32::from_rgba_premultiplied(100, (i * 5) as u8, 40, 200),
                    Rect::EVERYTHING,
                )
            })
            .collect();
        let (w, h) = (600usize, 400usize);
        let mut many = vec![0u32; w * h];
        r.paint(&mut many, w, h, 1.0, egui::Color32::BLACK, &prims);
        let mut one = vec![0u32; w * h];
        r.paint_band(
            Band {
                buffer: &mut one,
                width: w,
                y0: 0,
                y1: h,
            },
            h,
            1.0,
            &prims,
        );
        assert_eq!(many, one);
    }

    #[test]
    fn mip_chain_shrinks_to_small() {
        let base = Level {
            width: 256,
            height: 256,
            pixels: vec![[255, 255, 255, 255]; 256 * 256],
        };
        let levels = build_mips(base);
        assert!(levels.len() >= 6);
        assert!(levels.last().unwrap().width <= 4);
        assert_eq!(levels[3].pixels[0], [255, 255, 255, 255]);
    }
}
