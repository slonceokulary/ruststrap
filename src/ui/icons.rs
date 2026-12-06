use egui::{Color32, Pos2, Rect, Sense, TextureHandle, TextureOptions, Vec2, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Icon(&'static str);

macro_rules! codex {
    ($($konst:ident => $file:literal),* $(,)?) => {
        $(pub const $konst: Icon = Icon($file);)*

        fn svg(icon: Icon) -> &'static str {
            match icon.0 {
                $($file => include_str!(concat!("../../assets/icons/codex/", $file, ".svg")),)*
                _ => unreachable!(),
            }
        }

        #[cfg(test)]
        const ALL: &[Icon] = &[$($konst),*];
    };
}

codex! {
    BOLT => "bolt",
    BORDER => "border",
    CHECK => "check",
    CHEVRON_DOWN => "chevron-down",
    CHEVRON_RIGHT => "chevron-right",
    CLOUD => "cloud",
    CODE => "code",
    COLLAPSE => "collapse",
    COLOR => "color",
    CROSS => "cross",
    DESKTOP => "desktop",
    FLAG => "flag",
    GIT_BRANCH => "git-branch",
    INFO => "info",
    LAYERS => "layers",
    MINUS => "minus",
    PLAY => "play",
    PLUG => "plug",
    ROCKET => "rocket",
    SEARCH => "search",
    SETTINGS => "settings",
    SLIDERS => "sliders",
    SPEEDOMETER => "speedometer",
    TRASH => "trash",
}

fn rasterize(icon: Icon, px: u32) -> egui::ColorImage {
    use resvg::{tiny_skia, usvg};
    let data = svg(icon).replace("currentColor", "#ffffff");
    let tree =
        usvg::Tree::from_str(&data, &usvg::Options::default()).expect("bundled icon is valid");
    let mut pixmap = tiny_skia::Pixmap::new(px, px).expect("icon size is non-zero");
    let scale = px as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data())
}

fn texture(ctx: &egui::Context, icon: Icon, px: u32) -> TextureHandle {
    let id = egui::Id::unique("codex-icon").with((icon.0, px));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let handle = ctx.load_texture(
        format!("codex-{}-{px}", icon.0),
        rasterize(icon, px),
        TextureOptions::NEAREST,
    );
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    handle
}

pub fn paint(ui: &egui::Ui, icon: Icon, center: Pos2, size: f32, color: Color32) {
    let ppp = ui.ctx().pixels_per_point();
    let px = (size * ppp).round().max(1.0) as u32;
    let side = px as f32 / ppp;
    let min = pos2(
        ((center.x - side / 2.0) * ppp).round() / ppp,
        ((center.y - side / 2.0) * ppp).round() / ppp,
    );
    let tex = texture(ui.ctx(), icon, px);
    ui.painter().image(
        tex.id(),
        Rect::from_min_size(min, Vec2::splat(side)),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        color,
    );
}

pub fn show(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui, icon, rect.center(), size, color);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_renders() {
        for icon in ALL {
            let img = rasterize(*icon, 20);
            assert!(
                img.pixels().iter().any(|p| p.a() > 0),
                "{icon:?} rendered empty"
            );
        }
    }
}
