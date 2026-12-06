use std::sync::{Arc, Mutex};

use egui::{self, Align, Color32, FontId, Layout, RichText, Stroke};

use crate::bootstrap::installer::{self, Installer};
use crate::ui::i18n::tr;
use crate::ui::theme::{self, icon};
use crate::{common::app, platform::win};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NextAction {
    Close,
    OpenSettings,
    LaunchRoblox,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Options,
    Done,
}

struct InstallerApp {
    step: Step,
    installer: Installer,
    location_text: String,
    import: bool,
    importable: Vec<(&'static str, std::path::PathBuf)>,
    error: Option<String>,
    next: Arc<Mutex<NextAction>>,
    logo: Option<egui::TextureHandle>,
    polished: bool,
}

pub fn run() -> NextAction {
    let installer = Installer::default();
    let next = Arc::new(Mutex::new(NextAction::Close));
    let app = InstallerApp {
        step: match std::env::var("RUSTSTRAP_PREVIEW_STEP")
            .ok()
            .filter(|_| cfg!(debug_assertions))
            .as_deref()
        {
            Some("options") => Step::Options,
            Some("done") => Step::Done,
            _ => Step::Welcome,
        },
        location_text: installer.install_location.to_string_lossy().into_owned(),
        import: installer.import_from.is_some(),
        importable: installer::importable_installs(),
        installer,
        error: None,
        next: next.clone(),
        logo: None,
        polished: false,
    };
    let title = format!("{} {}", app::PROJECT_NAME, tr("Installer"));
    crate::ui::show(&title, [640.0, 520.0], false, app);
    *next.lock().unwrap()
}

fn step_dots(ui: &mut egui::Ui, current: usize) {
    let p = theme::palette(ui.ctx());
    for i in 0..3 {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(if i == current { 22.0 } else { 8.0 }, 8.0),
            egui::Sense::hover(),
        );
        let color = if i == current {
            theme::RUST
        } else if i < current {
            theme::RUST_DARK
        } else {
            p.control_stroke
        };
        ui.painter().rect_filled(rect, 4.0, color);
        ui.add_space(2.0);
    }
}

impl InstallerApp {
    fn install(&mut self) {
        self.error = None;
        self.installer.install_location = self.location_text.trim().into();
        self.installer.import_from = if self.import {
            self.importable.first().map(|(_, p)| p.clone())
        } else {
            None
        };
        match self.installer.check_install_location() {
            Err(e) => self.error = Some(e),
            Ok(()) => match self.installer.do_install() {
                Ok(()) => self.step = Step::Done,
                Err(e) => self.error = Some(format!("{e:#}")),
            },
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui, logo: &egui::TextureHandle) {
        let p = theme::palette(ui.ctx());
        ui.vertical_centered(|ui| {
            ui.add_space(34.0);
            ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(132.0, 132.0)));
            ui.add_space(10.0);
            ui.label(theme::semibold(
                format!("{} {}", tr("Welcome to"), app::PROJECT_NAME),
                30.0,
            ));
            ui.add_space(2.0);
            ui.label(
                RichText::new(tr(
                    "A fast, lightweight Roblox bootstrapper written in Rust.",
                ))
                .size(15.0)
                .color(p.text_secondary),
            );
            ui.add_space(22.0);
            let items = [
                (icon::ROCKET, "Faster installs"),
                (icon::SPEEDOMETER, "FPS unlocker"),
                (icon::LAYERS, "Mods & Fast Flags"),
            ];
            const GAP: f32 = 28.0;
            const ICON: f32 = 24.0;
            let total: f32 = items
                .iter()
                .map(|(_, l)| {
                    ICON + ui
                        .painter()
                        .layout_no_wrap(l.to_string(), FontId::proportional(13.5), p.text)
                        .size()
                        .x
                })
                .sum::<f32>()
                + GAP * (items.len() - 1) as f32;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                for (i, (glyph, label)) in items.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(GAP);
                    }
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(ICON, 20.0), egui::Sense::hover());
                    icon::paint(ui, *glyph, r.center(), 17.0, theme::EMBER);
                    ui.label(RichText::new(tr(label)).size(13.5).color(p.text_secondary));
                }
            });
        });
    }

    fn options(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            theme::page_title(
                ui,
                "Install",
                "Choose where Ruststrap goes and how it's set up. You can change everything later.",
            );
        });
        ui.add_space(8.0);

        theme::content_card(ui, |ui| {
            ui.label(RichText::new(tr("Install location")).size(14.0));
            ui.label(
                RichText::new(tr("Roblox, your mods and settings are stored here."))
                    .size(12.5)
                    .color(theme::palette(ui.ctx()).text_secondary),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    theme::text_field(&mut self.location_text)
                        .align(egui::Align2::CENTER_CENTER)
                        .desired_width(ui.available_width() - 190.0),
                );
                if theme::button(ui, "Browse").clicked()
                    && let Some(dir) = rfd::FileDialog::new()
                        .set_directory(crate::common::paths::local_app_data())
                        .pick_folder()
                {
                    self.location_text = dir.to_string_lossy().into_owned();
                }
                if theme::button(ui, "Reset").clicked() {
                    self.location_text = crate::common::paths::default_install_location()
                        .to_string_lossy()
                        .into_owned();
                }
            });
        });

        theme::option_card(ui, "Desktop shortcut", "", |ui| {
            theme::toggle_switch(ui, &mut self.installer.create_desktop_shortcut);
        });
        theme::option_card(ui, "Start menu shortcut", "", |ui| {
            theme::toggle_switch(ui, &mut self.installer.create_start_menu_shortcut);
        });
        if let Some((name, _)) = self.importable.first() {
            theme::option_card(
                ui,
                &format!("{} {name}", tr("Import from")),
                "Brings over your mods and Fast Flags.",
                |ui| {
                    theme::toggle_switch(ui, &mut self.import);
                },
            );
        }

        if let Some(err) = &self.error {
            ui.add_space(4.0);
            ui.label(RichText::new(err).color(Color32::from_rgb(0xFF, 0x99, 0xA4)));
        }
    }

    fn done(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        ui.vertical_centered(|ui| {
            ui.add_space(52.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(84.0, 84.0), egui::Sense::hover());
            ui.painter().circle(rect.center(), 42.0, theme::RUST, Stroke::new(2.0, theme::RUST_LIGHT));
            icon::paint(ui, icon::CHECK, rect.center(), 40.0, Color32::WHITE);
            ui.add_space(16.0);
            ui.label(theme::semibold(tr("You're all set!"), 28.0));
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr("Roblox will now open through Ruststrap whenever you play.\nTake a look at the settings to unlock FPS and tune performance."))
                    .size(14.0)
                    .color(p.text_secondary),
            );
        });
    }
}

impl crate::ui::App for InstallerApp {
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

        theme::title_bar(
            root,
            &format!("{} {}", app::PROJECT_NAME, tr("Installer")),
            &logo,
            false,
        );

        egui::Panel::bottom("wizard_actions")
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.background)
                    .inner_margin(egui::Margin {
                        left: 18,
                        right: 14,
                        top: 10,
                        bottom: 10,
                    })
                    .stroke(Stroke::new(1.0, p.divider)),
            )
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    let index = match self.step {
                        Step::Welcome => 0,
                        Step::Options => 1,
                        Step::Done => 2,
                    };
                    step_dots(ui, index);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| match self.step {
                        Step::Welcome => {
                            if theme::button(ui, "Cancel").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if theme::primary_button(ui, "Get started").clicked() {
                                self.step = Step::Options;
                            }
                        }
                        Step::Options => {
                            if theme::primary_button(ui, "Install").clicked() {
                                self.install();
                            }
                            if theme::button(ui, "Back").clicked() {
                                self.step = Step::Welcome;
                            }
                        }
                        Step::Done => {
                            if theme::button(ui, "Close").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if theme::button(ui, "Launch Roblox").clicked() {
                                *self.next.lock().unwrap() = NextAction::LaunchRoblox;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if theme::primary_button(ui, "Open settings").clicked() {
                                *self.next.lock().unwrap() = NextAction::OpenSettings;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.background)
                    .inner_margin(egui::Margin {
                        left: 22,
                        right: 22,
                        top: 10,
                        bottom: 10,
                    }),
            )
            .show(root, |ui| match self.step {
                Step::Welcome => self.welcome(ui, &logo),
                Step::Options => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_max_width(ui.available_width() - 8.0);
                            self.options(ui)
                        });
                }
                Step::Done => self.done(ui),
            });
    }
}

pub fn run_uninstaller(quiet: bool) {
    let (confirmed, keep_data) = if quiet {
        (true, true)
    } else {
        let confirmed = win::ask_yes_no(
            "Are you sure you want to uninstall Ruststrap?\n\nRoblox will go back to opening with its own launcher.",
            win::MessageLevel::Warning,
        );
        let keep = confirmed
            && win::ask_yes_no(
                "Keep your settings and mods so they come back if you reinstall?",
                win::MessageLevel::Info,
            );
        (confirmed, keep)
    };
    if !confirmed {
        return;
    }
    installer::do_uninstall(keep_data);
    if !quiet {
        win::info("Ruststrap has been uninstalled.");
    }
}
