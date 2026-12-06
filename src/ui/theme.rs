use std::sync::Arc;

use egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Layout,
    Margin, RichText, Sense, Stroke, StrokeKind, Vec2, Visuals,
};

use crate::common::settings::UiTheme;

pub const RUST: Color32 = Color32::from_rgb(0xB7, 0x41, 0x0E);
pub const RUST_LIGHT: Color32 = Color32::from_rgb(0xD3, 0x5A, 0x22);
pub const RUST_DARK: Color32 = Color32::from_rgb(0x96, 0x34, 0x0A);
pub const EMBER: Color32 = Color32::from_rgb(0xE8, 0x83, 0x4F);

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color32,
    pub card: Color32,
    pub card_stroke: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub control_pressed: Color32,
    pub control_stroke: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub nav_selected: Color32,
    pub nav_hover: Color32,
    pub divider: Color32,
    pub accent_text: Color32,
}

pub const DARK: Palette = Palette {
    background: Color32::from_rgb(0x20, 0x20, 0x20),
    card: Color32::from_rgb(0x2B, 0x2B, 0x2B),
    card_stroke: Color32::from_rgb(0x1D, 0x1D, 0x1D),
    control: Color32::from_rgb(0x2D, 0x2D, 0x2D),
    control_hover: Color32::from_rgb(0x32, 0x32, 0x32),
    control_pressed: Color32::from_rgb(0x27, 0x27, 0x27),
    control_stroke: Color32::from_rgb(0x3A, 0x3A, 0x3A),
    text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    text_secondary: Color32::from_rgb(0xC5, 0xC5, 0xC5),
    text_tertiary: Color32::from_rgb(0x8B, 0x8B, 0x8B),
    nav_selected: Color32::from_rgb(0x2D, 0x2D, 0x2D),
    nav_hover: Color32::from_rgb(0x29, 0x29, 0x29),
    divider: Color32::from_rgb(0x2E, 0x2E, 0x2E),
    accent_text: EMBER,
};

pub const LIGHT: Palette = Palette {
    background: Color32::from_rgb(0xF3, 0xF3, 0xF3),
    card: Color32::from_rgb(0xFB, 0xFB, 0xFB),
    card_stroke: Color32::from_rgb(0xE5, 0xE5, 0xE5),
    control: Color32::from_rgb(0xFE, 0xFE, 0xFE),
    control_hover: Color32::from_rgb(0xF6, 0xF6, 0xF6),
    control_pressed: Color32::from_rgb(0xF0, 0xF0, 0xF0),
    control_stroke: Color32::from_rgb(0xD9, 0xD9, 0xD9),
    text: Color32::from_rgb(0x1B, 0x1B, 0x1B),
    text_secondary: Color32::from_rgb(0x5D, 0x5D, 0x5D),
    text_tertiary: Color32::from_rgb(0x8A, 0x8A, 0x8A),
    nav_selected: Color32::from_rgb(0xEA, 0xEA, 0xEA),
    nav_hover: Color32::from_rgb(0xEE, 0xEE, 0xEE),
    divider: Color32::from_rgb(0xE5, 0xE5, 0xE5),
    accent_text: RUST_DARK,
};

pub fn palette(ctx: &egui::Context) -> Palette {
    if ctx.global_style().visuals.dark_mode {
        DARK
    } else {
        LIGHT
    }
}

pub use crate::ui::icons::{self as icon, Icon};

fn semibold_family() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn segoe_tweak() -> egui::FontTweak {
    egui::FontTweak {
        y_offset_factor: -0.13,
        ..Default::default()
    }
}

pub fn semibold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, semibold_family()))
}

fn load_fonts(ctx: &egui::Context) {
    let fonts_dir = std::path::PathBuf::from(
        std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
    )
    .join("Fonts");
    let read = |names: &[&str]| {
        names
            .iter()
            .find_map(|n| std::fs::read(fonts_dir.join(n)).ok())
    };

    let mut defs = FontDefinitions::default();
    let mut regular = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(bytes) = read(&["segoeui.ttf"]) {
        defs.font_data.insert(
            "segoe".into(),
            Arc::new(FontData::from_owned(bytes).tweak(segoe_tweak())),
        );
        regular.insert(0, "segoe".into());
    }
    let mut semi = regular.clone();
    if let Some(bytes) = read(&["seguisb.ttf", "segoeuib.ttf"]) {
        defs.font_data.insert(
            "segoe-semibold".into(),
            Arc::new(FontData::from_owned(bytes).tweak(segoe_tweak())),
        );
        semi.insert(0, "segoe-semibold".into());
    }
    defs.families.insert(FontFamily::Proportional, regular);
    defs.families.insert(semibold_family(), semi);
    ctx.set_fonts(defs);
}

pub fn apply(ctx: &egui::Context, theme: UiTheme) {
    let dark = theme == UiTheme::Dark;
    let p = if dark { DARK } else { LIGHT };
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    v.window_fill = p.background;
    v.panel_fill = p.background;
    v.faint_bg_color = p.card;
    v.extreme_bg_color = if dark {
        Color32::from_rgb(0x1C, 0x1C, 0x1C)
    } else {
        Color32::WHITE
    };
    v.override_text_color = Some(p.text);
    v.hyperlink_color = p.accent_text;
    v.selection.bg_fill = RUST;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.window_corner_radius = CornerRadius::same(8);
    v.window_stroke = Stroke::new(1.0, p.control_stroke);
    v.menu_corner_radius = CornerRadius::same(8);
    v.slider_trailing_fill = true;

    let r = CornerRadius::same(4);
    for (w, fill, stroke) in [
        (&mut v.widgets.noninteractive, p.card, p.card_stroke),
        (&mut v.widgets.inactive, p.control, p.control_stroke),
        (&mut v.widgets.hovered, p.control_hover, p.control_stroke),
        (&mut v.widgets.active, p.control_pressed, p.control_stroke),
        (&mut v.widgets.open, p.control_hover, p.control_stroke),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, stroke);
        w.corner_radius = r;
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_secondary);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);

    let t = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(t);
    ctx.set_visuals_of(t, v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 4.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.combo_width = 200.0;
        s.spacing.slider_width = 180.0;
        s.spacing.text_edit_width = 220.0;
        s.text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.0));
        s.text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.0));
        s.text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(
            egui::TextStyle::Heading,
            FontId::new(28.0, semibold_family()),
        );
    });
}

pub fn install(ctx: &egui::Context, theme: UiTheme) {
    load_fonts(ctx);
    apply(ctx, theme);
}

pub fn polish_native_window(dark: bool) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
        let Some(hwnd) = crate::platform::win::window::main_window(std::process::id()) else {
            return false;
        };
        let round: u32 = 2;
        let dark_mode: u32 = dark as u32;
        unsafe {
            DwmSetWindowAttribute(hwnd as _, 33, (&round as *const u32).cast(), 4);
            DwmSetWindowAttribute(hwnd as _, 20, (&dark_mode as *const u32).cast(), 4);
        }
        true
    }
    #[cfg(not(windows))]
    {
        let _ = dark;
        true
    }
}

const LOGO_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/logo-256.png"));

pub fn logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let img = image::load_from_memory(LOGO_PNG)
        .expect("bundled logo is valid")
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    ctx.load_texture("ruststrap-logo", color, egui::TextureOptions::LINEAR)
}

pub fn bootstrapper_icon_texture(ctx: &egui::Context) -> egui::TextureHandle {
    use crate::common::settings::IconPreset;
    let (preset, custom) = {
        let s = crate::common::app::SETTINGS.get();
        (
            s.bootstrapper_icon,
            s.bootstrapper_icon_custom_location.clone(),
        )
    };
    let bytes = match preset {
        IconPreset::Default => None,
        IconPreset::Custom => std::fs::read(&custom).ok(),
        p => p.bytes().map(<[u8]>::to_vec),
    };
    let decoded = bytes.and_then(|b| image::load_from_memory(&b).ok());
    let Some(img) = decoded else {
        return logo_texture(ctx);
    };
    let img = img
        .resize(256, 256, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    ctx.load_texture("ruststrap-boot-icon", color, egui::TextureOptions::LINEAR)
}

pub fn title_bar(root: &mut egui::Ui, title: &str, logo: &egui::TextureHandle, maximizable: bool) {
    let p = palette(root.ctx());
    egui::Panel::top("title_bar")
        .exact_size(34.0)
        .resizable(false)
        .frame(egui::Frame::NONE.fill(p.background))
        .show(root, |ui| {
            let ctx = ui.ctx().clone();
            let rect = ui.max_rect();
            let drag = ui.interact(rect, ui.scope_id().with("drag"), Sense::click_and_drag());
            if drag.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if maximizable && drag.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }

            ui.horizontal_centered(|ui| {
                ui.add_space(12.0);
                ui.add(egui::Image::new(logo).fit_to_exact_size(Vec2::splat(18.0)));
                ui.add_space(4.0);
                ui.label(RichText::new(title).size(12.0).color(p.text));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if caption_button(ui, icon::CROSS, true).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if maximizable
                        && caption_button(
                            ui,
                            if maximized {
                                icon::COLLAPSE
                            } else {
                                icon::BORDER
                            },
                            false,
                        )
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                    }
                    if caption_button(ui, icon::MINUS, false).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                });
            });
        });
}

fn caption_button(ui: &mut egui::Ui, glyph: Icon, is_close: bool) -> egui::Response {
    let p = palette(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(46.0, 34.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        let fill = if is_close {
            Color32::from_rgb(0xC4, 0x2B, 0x1C)
        } else {
            p.nav_hover
        };
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    let color = if hovered && is_close {
        Color32::WHITE
    } else {
        p.text
    };
    icon::paint(ui, glyph, rect.center(), 14.0, color);
    resp
}

pub fn resize_handles(ctx: &egui::Context) {
    use egui::{CursorIcon, Rect, ResizeDirection as D, ViewportCommand, pos2};
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let s = ctx.content_rect();
    let m = 5.0;
    let zones = [
        (
            Rect::from_min_max(s.left_top(), pos2(s.left() + m, s.top() + m)),
            D::NorthWest,
            CursorIcon::ResizeNorthWest,
        ),
        (
            Rect::from_min_max(pos2(s.right() - m, s.top()), pos2(s.right(), s.top() + m)),
            D::NorthEast,
            CursorIcon::ResizeNorthEast,
        ),
        (
            Rect::from_min_max(
                pos2(s.left(), s.bottom() - m),
                pos2(s.left() + m, s.bottom()),
            ),
            D::SouthWest,
            CursorIcon::ResizeSouthWest,
        ),
        (
            Rect::from_min_max(pos2(s.right() - m, s.bottom() - m), s.right_bottom()),
            D::SouthEast,
            CursorIcon::ResizeSouthEast,
        ),
        (
            Rect::from_min_max(
                pos2(s.left() + m, s.top()),
                pos2(s.right() - m - 140.0, s.top() + 3.0),
            ),
            D::North,
            CursorIcon::ResizeNorth,
        ),
        (
            Rect::from_min_max(
                pos2(s.left() + m, s.bottom() - m),
                pos2(s.right() - m, s.bottom()),
            ),
            D::South,
            CursorIcon::ResizeSouth,
        ),
        (
            Rect::from_min_max(
                pos2(s.left(), s.top() + m),
                pos2(s.left() + m, s.bottom() - m),
            ),
            D::West,
            CursorIcon::ResizeWest,
        ),
        (
            Rect::from_min_max(
                pos2(s.right() - m, s.top() + 34.0),
                pos2(s.right(), s.bottom() - m),
            ),
            D::East,
            CursorIcon::ResizeEast,
        ),
    ];
    egui::Area::new(egui::Id::unique("resize_handles"))
        .order(egui::Order::Foreground)
        .fixed_pos(s.min)
        .show(ctx, |ui| {
            for (i, (rect, dir, cursor)) in zones.into_iter().enumerate() {
                let r = ui.interact(rect, egui::Id::unique(("resize", i)), Sense::drag());
                if r.hovered() || r.dragged() {
                    ctx.set_cursor_icon(cursor);
                }
                if r.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            }
        });
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn hover_t(ui: &egui::Ui, resp: &egui::Response) -> f32 {
    let hovered = resp.hovered() && ui.is_enabled();
    ease_out(
        ui.ctx()
            .animate_bool_with_time(resp.id.with("hover"), hovered, 0.14),
    )
}

fn fluent_button(ui: &mut egui::Ui, text: &str, primary: bool) -> egui::Response {
    let text = crate::ui::i18n::tr(text);
    let p = palette(ui.ctx());
    let enabled = ui.is_enabled();
    let font = FontId::proportional(14.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), p.text);
    let size = egui::vec2((galley.size().x + 28.0).max(84.0), 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = hover_t(ui, &resp);
    let pressed = resp.is_pointer_button_down_on();
    let (base, hover, fg, stroke) = if primary && enabled {
        (RUST, RUST_LIGHT, Color32::WHITE, RUST_LIGHT)
    } else {
        (
            p.control,
            p.control_hover,
            if enabled { p.text } else { p.text_tertiary },
            p.control_stroke,
        )
    };
    let mut fill = lerp_color(base, hover, t);
    if pressed {
        fill = lerp_color(
            fill,
            if primary {
                RUST_DARK
            } else {
                p.control_pressed
            },
            0.6,
        );
    }
    let painter = ui.painter();
    painter.rect(
        rect,
        6.0,
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, text, font, fg);
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    fluent_button(ui, text, true)
}

pub fn button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    fluent_button(ui, text, false)
}

pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let p = palette(ui.ctx());
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(40.0, 20.0), Sense::click());
    let enabled = ui.is_enabled();
    if resp.clicked() && enabled {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ease_out(ui.ctx().animate_bool_with_time(resp.id, *on, 0.18));
    let h = hover_t(ui, &resp);
    let painter = ui.painter();
    let radius = rect.height() / 2.0;
    let off_fill = lerp_color(Color32::TRANSPARENT, p.control_hover, h);
    let on_fill = if enabled {
        lerp_color(RUST, RUST_LIGHT, h)
    } else {
        p.text_tertiary
    };
    let fill = lerp_color(off_fill, on_fill, t);
    let border = lerp_color(
        if enabled {
            p.text_secondary
        } else {
            p.text_tertiary
        },
        on_fill,
        t,
    );
    painter.rect(
        rect,
        radius,
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let knob_r = 6.0 + h;
    let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    let knob = lerp_color(
        if enabled {
            p.text_secondary
        } else {
            p.text_tertiary
        },
        Color32::WHITE,
        t,
    );
    painter.circle_filled(egui::pos2(x, rect.center().y), knob_r, knob);
    resp
}

pub fn page_title(ui: &mut egui::Ui, title: &str, description: &str) {
    let title = crate::ui::i18n::tr(title);
    let description = crate::ui::i18n::tr(description);
    let p = palette(ui.ctx());
    ui.label(semibold(title, 28.0).color(p.text));
    if !description.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new(description)
                .size(14.0)
                .color(p.text_secondary),
        );
    }
    ui.add_space(2.0);
}

pub fn section(ui: &mut egui::Ui, title: &str) {
    let title = crate::ui::i18n::tr(title);
    ui.add_space(18.0);
    ui.label(semibold(title, 17.0).color(palette(ui.ctx()).text));
    ui.add_space(8.0);
}

pub fn hint(ui: &mut egui::Ui, text: &str) {
    let text = crate::ui::i18n::tr(text);
    ui.label(
        RichText::new(text)
            .size(13.0)
            .color(palette(ui.ctx()).text_secondary),
    );
}

fn card_frame(ui: &egui::Ui, id: egui::Id) -> (Color32, Color32) {
    let p = palette(ui.ctx());
    let hovered = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let t = ease_out(
        ui.ctx()
            .animate_bool_with_time(id.with("card"), hovered, 0.16),
    );
    let hover_fill = lerp_color(p.card, p.control_hover, 0.55);
    (
        lerp_color(p.card, hover_fill, t),
        lerp_color(p.card_stroke, p.control_stroke, t),
    )
}

pub fn option_card(
    ui: &mut egui::Ui,
    header: &str,
    description: &str,
    add: impl FnOnce(&mut egui::Ui),
) {
    let header = crate::ui::i18n::tr(header);
    let description = crate::ui::i18n::tr(description);
    let p = palette(ui.ctx());
    let enabled = ui.is_enabled();
    let id = ui.next_auto_id().with(header);
    let (fill, stroke) = card_frame(ui, id);
    let resp = egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin {
            left: 18,
            right: 16,
            top: 13,
            bottom: 13,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let width_id = id.with("controls");
                let controls = ui
                    .ctx()
                    .data(|d| d.get_temp::<f32>(width_id))
                    .unwrap_or(150.0);
                let text_width = (ui.available_width() - controls - 24.0)
                    .clamp(200.0, (ui.available_width() - 60.0).max(200.0));
                let color = if enabled { p.text } else { p.text_tertiary };
                if description.is_empty() {
                    ui.allocate_ui_with_layout(
                        egui::vec2(text_width, 32.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(RichText::new(header).size(14.0).color(color));
                        },
                    );
                } else {
                    ui.vertical(|ui| {
                        ui.set_width(text_width);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new(header).size(14.0).color(color));
                        let c = if enabled {
                            p.text_secondary
                        } else {
                            p.text_tertiary
                        };
                        ui.label(RichText::new(description).size(12.5).color(c));
                    });
                }
                let used = ui
                    .with_layout(Layout::right_to_left(Align::Center), |ui| {
                        add(ui);
                        ui.min_rect().width()
                    })
                    .inner;
                if (used - controls).abs() > 0.5 {
                    ui.ctx().data_mut(|d| d.insert_temp(width_id, used));
                    ui.ctx().request_discard("option card controls resized");
                }
            });
        })
        .response;
    let hovered = resp.contains_pointer();
    ui.ctx().data_mut(|d| d.insert_temp(id, hovered));
    ui.add_space(6.0);
}

pub fn content_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = palette(ui.ctx());
    let r = egui::Frame::NONE
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.card_stroke))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner;
    ui.add_space(6.0);
    r
}

pub fn nav_item(ui: &mut egui::Ui, glyph: Icon, label: &str, selected: bool) -> egui::Response {
    let label = crate::ui::i18n::tr(label);
    let p = palette(ui.ctx());
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), Sense::click());
    let h = hover_t(ui, &resp);
    let s = ease_out(
        ui.ctx()
            .animate_bool_with_time(resp.id.with("sel"), selected, 0.2),
    );
    let fill = lerp_color(
        lerp_color(Color32::TRANSPARENT, p.nav_hover, h),
        p.nav_selected,
        s,
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, fill);
    let text = lerp_color(p.text_secondary, p.text, (s + h).min(1.0));
    icon::paint(
        ui,
        glyph,
        egui::pos2(rect.left() + 24.0, rect.center().y),
        18.0,
        text,
    );
    painter.text(
        egui::pos2(rect.left() + 46.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        text,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn action_card(
    ui: &mut egui::Ui,
    glyph: Icon,
    title: &str,
    subtitle: &str,
    primary: bool,
) -> egui::Response {
    let title = crate::ui::i18n::tr(title);
    let subtitle = crate::ui::i18n::tr(subtitle);
    let p = palette(ui.ctx());
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 62.0), Sense::click());
    let h = hover_t(ui, &resp);
    let base = if primary {
        lerp_color(p.card, RUST, 0.18)
    } else {
        p.card
    };
    let fill = lerp_color(base, lerp_color(base, p.control_hover, 0.8), h);
    let stroke = lerp_color(
        p.card_stroke,
        if primary {
            RUST_LIGHT
        } else {
            p.control_stroke
        },
        h.max(if primary { 0.5 } else { 0.0 }),
    );
    let painter = ui.painter();
    painter.rect(
        rect,
        8.0,
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    let accent = if primary { EMBER } else { p.text };
    let icon_center = egui::pos2(rect.left() + 32.0, rect.center().y);
    painter.circle_filled(
        icon_center,
        17.0,
        lerp_color(
            p.control,
            if primary { RUST } else { p.control_hover },
            0.6 + 0.4 * h,
        ),
    );
    icon::paint(
        ui,
        glyph,
        icon_center,
        18.0,
        if primary { Color32::WHITE } else { accent },
    );
    let text_width = rect.width() - 62.0 - 40.0;
    for (text, font, color, dy) in [
        (title, FontId::new(15.0, semibold_family()), p.text, -9.0),
        (subtitle, FontId::proportional(12.5), p.text_secondary, 11.0),
    ] {
        let galley = elided(painter, text, font, color, text_width);
        let pos = egui::pos2(
            rect.left() + 62.0,
            rect.center().y + dy - galley.size().y / 2.0,
        );
        painter.galley(pos, galley, color);
    }
    let arrow_x = rect.right() - 22.0 + 4.0 * h;
    icon::paint(
        ui,
        icon::CHEVRON_RIGHT,
        egui::pos2(arrow_x, rect.center().y),
        16.0,
        lerp_color(p.text_tertiary, p.text, h),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn search_box(ui: &mut egui::Ui, text: &mut String, width: f32) -> egui::Response {
    let p = palette(ui.ctx());
    egui::Frame::NONE
        .fill(p.control)
        .stroke(Stroke::new(1.0, p.control_stroke))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin {
            left: 10,
            right: 10,
            top: 5,
            bottom: 5,
        })
        .show(ui, |ui| {
            ui.set_width(width - 20.0);
            ui.spacing_mut().interact_size.y = 20.0;
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(text)
                        .hint_text(crate::ui::i18n::tr("Search"))
                        .frame(egui::Frame::NONE)
                        .desired_width(width - 52.0),
                );
                icon::show(ui, icon::SEARCH, 16.0, p.text_secondary);
                resp
            })
            .inner
        })
        .inner
}

pub fn info_bar(ui: &mut egui::Ui, text: &str) {
    let text = crate::ui::i18n::tr(text);
    egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(0xB7, 0x41, 0x0E, 40))
        .stroke(Stroke::new(1.0, RUST))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icon::show(ui, icon::INFO, 18.0, EMBER);
                ui.label(text);
            });
        });
    ui.add_space(6.0);
}

pub fn fade_in(ui: &mut egui::Ui, started: std::time::Instant) {
    let t = ease_out(started.elapsed().as_secs_f32() / 0.22);
    ui.multiply_opacity(t);
    if t < 1.0 {
        ui.add_space(10.0 * (1.0 - t));
        ui.ctx().request_repaint();
    }
}

pub fn feature_toggle(
    ui: &mut egui::Ui,
    glyph: Icon,
    title: &str,
    subtitle: &str,
    on: &mut bool,
) -> egui::Response {
    let title = crate::ui::i18n::tr(title);
    let subtitle = crate::ui::i18n::tr(subtitle);
    let p = palette(ui.ctx());
    let (rect, mut resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 68.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let h = hover_t(ui, &resp);
    let t = ease_out(
        ui.ctx()
            .animate_bool_with_time(resp.id.with("on"), *on, 0.22),
    );
    let base = lerp_color(p.card, lerp_color(p.card, p.control_hover, 0.6), h);
    let fill = lerp_color(base, lerp_color(p.card, RUST, 0.12), t);
    let stroke = lerp_color(p.card_stroke, RUST, t);
    let painter = ui.painter();
    painter.rect(
        rect,
        8.0,
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );

    let badge = egui::pos2(rect.left() + 34.0, rect.center().y);
    painter.circle_filled(badge, 18.0, lerp_color(p.control_hover, RUST, t));
    icon::paint(
        ui,
        glyph,
        badge,
        20.0,
        lerp_color(p.text, Color32::WHITE, t),
    );
    painter.text(
        egui::pos2(rect.left() + 66.0, rect.center().y - 10.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(15.0, semibold_family()),
        p.text,
    );
    painter.text(
        egui::pos2(rect.left() + 66.0, rect.center().y + 11.0),
        egui::Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(12.5),
        p.text_secondary,
    );

    let track = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 38.0, rect.center().y),
        egui::vec2(40.0, 20.0),
    );
    let radius = track.height() / 2.0;
    let track_fill = lerp_color(Color32::TRANSPARENT, RUST, t);
    let track_stroke = lerp_color(p.text_secondary, RUST, t);
    painter.rect(
        track,
        radius,
        track_fill,
        Stroke::new(1.0, track_stroke),
        StrokeKind::Inside,
    );
    let x = egui::lerp((track.left() + radius)..=(track.right() - radius), t);
    painter.circle_filled(
        egui::pos2(x, track.center().y),
        6.0 + h,
        lerp_color(p.text_secondary, Color32::WHITE, t),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn elided(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

pub fn combo_icon(
    ui: &egui::Ui,
    rect: egui::Rect,
    visuals: &egui::style::WidgetVisuals,
    _open: bool,
) {
    icon::paint(
        ui,
        icon::CHEVRON_DOWN,
        rect.center(),
        16.0,
        visuals.fg_stroke.color,
    );
}

pub fn text_field<'t>(text: &'t mut dyn egui::TextBuffer) -> egui::TextEdit<'t> {
    egui::TextEdit::singleline(text)
        .align(egui::Align2::LEFT_CENTER)
        .min_size(egui::vec2(0.0, 32.0))
        .margin(Margin::symmetric(10, 0))
}
