pub mod bootstrapper_dialog;
pub mod i18n;
pub mod icons;
pub mod installer_window;
pub mod launch_menu;
mod raster;
mod runner;
mod sdf;
pub mod settings_window;
pub mod theme;

pub use runner::App;

use crate::common::app::SETTINGS;

pub fn viewport(title: &str, size: [f32; 2], resizable: bool) -> egui::ViewportBuilder {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_app_id("Ruststrap")
        .with_inner_size(size)
        .with_decorations(false)
        .with_resizable(resizable);
    if resizable {
        viewport = viewport.with_min_inner_size([size[0] * 0.8, size[1] * 0.75]);
    }
    viewport
}

pub fn show(title: &str, size: [f32; 2], resizable: bool, app: impl App) {
    i18n::set_language(&SETTINGS.get().language);
    let result = runner::run(
        viewport(title, size, resizable),
        |ctx| theme::install(ctx, SETTINGS.get().theme),
        app,
    );
    if let Err(e) = result {
        log::error!("[UI] {title}: {e:#}");
    }
}
