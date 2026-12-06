use std::sync::{Arc, Mutex};
use std::time::Instant;

use egui::{Align, Layout, RichText};

use crate::common::app;
use crate::ui::i18n::tr;
use crate::ui::theme::{self, icon};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    Close,
    LaunchRoblox,
    LaunchStudio,
    Settings,
    About,
}

struct LaunchMenu {
    choice: Arc<Mutex<MenuAction>>,
    logo: Option<egui::TextureHandle>,
    opened: Instant,
    polished: bool,
}

pub fn run() -> MenuAction {
    let choice = Arc::new(Mutex::new(MenuAction::Close));
    let menu = LaunchMenu {
        choice: choice.clone(),
        logo: None,
        opened: Instant::now(),
        polished: false,
    };
    crate::ui::show(app::PROJECT_NAME, [620.0, 330.0], false, menu);
    *choice.lock().unwrap()
}

impl LaunchMenu {
    fn pick(&self, ctx: &egui::Context, action: MenuAction) {
        *self.choice.lock().unwrap() = action;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl crate::ui::App for LaunchMenu {
    fn ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        if !self.polished {
            self.polished = theme::polish_native_window(ctx.global_style().visuals.dark_mode);
        }
        let logo = self
            .logo
            .get_or_insert_with(|| theme::logo_texture(&ctx))
            .clone();
        let p = theme::palette(&ctx);
        theme::title_bar(root, app::PROJECT_NAME, &logo, false);

        egui::Panel::left("menu_brand")
            .exact_size(230.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.background)
                    .inner_margin(egui::Margin {
                        left: 18,
                        right: 18,
                        top: 18,
                        bottom: 18,
                    }),
            )
            .show(root, |ui| {
                theme::fade_in(ui, self.opened);
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(80.0, 80.0)));
                    ui.add_space(12.0);
                    ui.label(theme::semibold(app::PROJECT_NAME, 26.0));
                    ui.label(
                        RichText::new(format!("{} {}", tr("Version"), app::VERSION))
                            .size(12.5)
                            .color(p.text_tertiary),
                    );
                });
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    let link = |ui: &mut egui::Ui, glyph: theme::Icon, text: &str| {
                        let galley = ui.painter().layout_no_wrap(
                            tr(text).to_string(),
                            egui::FontId::proportional(13.0),
                            p.text_secondary,
                        );
                        let size = egui::vec2(15.0 + 7.0 + galley.size().x, 22.0);
                        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
                        let color = if resp.hovered() {
                            p.text
                        } else {
                            p.text_secondary
                        };
                        icon::paint(
                            ui,
                            glyph,
                            egui::pos2(rect.left() + 7.5, rect.center().y),
                            15.0,
                            color,
                        );
                        ui.painter().galley(
                            egui::pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0),
                            galley,
                            color,
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        resp.clicked()
                    };
                    if link(ui, icon::GIT_BRANCH, "GitHub repository") {
                        crate::common::utilities::open_url(&format!(
                            "https://github.com/{}",
                            app::PROJECT_REPOSITORY
                        ));
                    }
                    if link(ui, icon::INFO, "About Ruststrap") {
                        self.pick(&ctx, MenuAction::About);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.background)
                    .inner_margin(egui::Margin {
                        left: 6,
                        right: 22,
                        top: 18,
                        bottom: 18,
                    }),
            )
            .show(root, |ui| {
                theme::fade_in(ui, self.opened);
                ui.spacing_mut().item_spacing.y = 10.0;
                ui.add_space(((ui.available_height() - 3.0 * 62.0 - 2.0 * 10.0) / 2.0).max(0.0));
                if theme::action_card(
                    ui,
                    icon::PLAY,
                    "Launch Roblox",
                    "Start playing with your optimizations applied",
                    true,
                )
                .clicked()
                {
                    self.pick(&ctx, MenuAction::LaunchRoblox);
                }
                if theme::action_card(
                    ui,
                    icon::CODE,
                    "Launch Roblox Studio",
                    "Create and edit experiences",
                    false,
                )
                .clicked()
                {
                    self.pick(&ctx, MenuAction::LaunchStudio);
                }
                if theme::action_card(
                    ui,
                    icon::SETTINGS,
                    "Configure settings",
                    "Performance, mods, integrations and more",
                    false,
                )
                .clicked()
                {
                    self.pick(&ctx, MenuAction::Settings);
                }
            });
    }
}
