use std::sync::{Arc, Mutex};
use std::time::Instant;

use egui::{self, Color32, RichText};

use crate::bootstrap::bootstrapper::{Bootstrapper, CancelHandle, Progress, SharedProgress};
use crate::common::app::SETTINGS;
use crate::common::launch_settings::{LaunchMode, LaunchSettings};
use crate::ui::i18n::tr;
use crate::ui::theme;

pub fn run(launch: LaunchSettings, mode: LaunchMode) -> Result<(), String> {
    let progress: SharedProgress = Arc::new(Mutex::new(Progress::default()));
    let mut bs = Bootstrapper::new(launch.clone(), mode, progress.clone());
    let cancel = bs.cancel_handle();
    let quiet = launch.quiet.active;

    let worker_progress = progress.clone();
    let worker_cancel = cancel.clone();
    let worker = std::thread::spawn(move || {
        let result = bs.run(&worker_cancel);
        let mut p = worker_progress.lock().unwrap();
        if let Err(e) = &result {
            p.error = Some(format!("{e:#}"));
        }
        p.finished = true;
    });

    if quiet {
        let _ = worker.join();
    } else {
        show(progress.clone(), cancel);
        let _ = worker.join();
    }

    let error = progress.lock().unwrap().error.clone();
    match error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn show(progress: SharedProgress, cancel: CancelHandle) {
    let title = SETTINGS.get().bootstrapper_title.clone();
    let app = Dialog {
        title: title.clone(),
        progress,
        cancel,
        logo: None,
        started: Instant::now(),
        polished: false,
    };
    crate::ui::show(&title, [460.0, 270.0], false, app);
}

#[cfg(debug_assertions)]
pub fn preview(progress: SharedProgress) {
    let bs = Bootstrapper::new(
        LaunchSettings::default(),
        LaunchMode::Player,
        progress.clone(),
    );
    show(progress, bs.cancel_handle());
}

struct Dialog {
    title: String,
    progress: SharedProgress,
    cancel: CancelHandle,
    logo: Option<egui::TextureHandle>,
    started: Instant,
    polished: bool,
}

impl crate::ui::App for Dialog {
    fn ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        if !self.polished {
            self.polished = theme::polish_native_window(ctx.global_style().visuals.dark_mode);
        }
        let p = self.progress.lock().unwrap().clone();

        if p.finished && p.error.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && !p.finished {
            self.cancel.cancel();
        }

        let logo = self
            .logo
            .get_or_insert_with(|| theme::bootstrapper_icon_texture(&ctx))
            .clone();
        let pal = theme::palette(&ctx);
        theme::title_bar(root, &self.title, &logo, false);

        let mut cancel = false;
        let mut close = false;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(pal.background)
                    .inner_margin(egui::Margin {
                        left: 24,
                        right: 24,
                        top: 18,
                        bottom: 18,
                    }),
            )
            .show(root, |ui| {
                theme::fade_in(ui, self.started);
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(60.0, 60.0)));
                    ui.add_space(12.0);
                    match &p.error {
                        Some(err) => {
                            ui.label(
                                theme::semibold(tr("Something went wrong"), 17.0)
                                    .color(Color32::from_rgb(0xFF, 0x99, 0xA4)),
                            );
                            ui.add_space(2.0);
                            ui.label(RichText::new(err).size(12.5).color(pal.text_secondary));
                        }
                        None => {
                            ui.label(theme::semibold(tr(&p.message), 16.0));
                        }
                    }
                    ui.add_space(16.0);
                    let shown = match p.value {
                        Some(v) => {
                            ctx.animate_value_with_time(egui::Id::unique("boot_progress"), v, 0.25)
                        }
                        None => (self.started.elapsed().as_secs_f32() * 0.6).fract(),
                    };
                    ui.add(
                        egui::ProgressBar::new(shown)
                            .fill(theme::RUST)
                            .desired_width(340.0)
                            .desired_height(4.0)
                            .corner_radius(2.0),
                    );
                    ui.add_space(18.0);
                    if p.error.is_some() {
                        close = theme::primary_button(ui, tr("Close")).clicked();
                    } else {
                        cancel = ui
                            .add_enabled_ui(p.cancel_enabled, |ui| theme::button(ui, tr("Cancel")))
                            .inner
                            .clicked();
                    }
                });
            });

        if cancel {
            self.cancel.cancel();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}
