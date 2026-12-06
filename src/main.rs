#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!(
    "Ruststrap only supports Windows (Roblox's desktop client is Windows/macOS only, and this port targets Windows)."
);

mod bootstrap;
mod common;
mod integrations;
mod performance;
mod platform;
mod roblox;
mod ui;

use bootstrap::{bootstrapper, installer, updater};
use common::{app, launch_settings, paths, utilities};
use integrations::{discord_invites, watcher};
use performance::optimizer;
use platform::{registry, win};

use std::time::Duration;

use app::{ErrorCode, FAST_FLAGS, REMOTE_DATA, ROBLOX_STATE, SETTINGS, STATE};
use launch_settings::{LaunchMode, LaunchSettings};
use ui::installer_window::NextAction;
use win::{MessageLevel, NamedMutex};

fn main() {
    std::panic::set_hook(Box::new(|info| {
        win::error(&format!(
            "Ruststrap ran into an unexpected problem and has to close.\n\n{info}"
        ));
    }));

    let launch = LaunchSettings::parse(std::env::args().skip(1).collect());

    if launch.benchmark.active {
        let dir = launch
            .benchmark
            .data
            .clone()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("ruststrap-benchmark"));
        match bootstrapper::benchmark::run(dir) {
            Ok(report) => log::info!("[Benchmark] Report written to {}", report.display()),
            Err(e) => {
                log::error!("[Benchmark] {e:#}");
                app::terminate(ErrorCode::InstallFailure);
            }
        }
        app::terminate(ErrorCode::Success);
    }

    #[cfg(debug_assertions)]
    if let Ok(which) = std::env::var("RUSTSTRAP_PREVIEW") {
        paths::initialize(std::env::temp_dir().join("ruststrap-preview"));
        SETTINGS.load();
        STATE.load();
        FAST_FLAGS.load();
        match which.as_str() {
            "installer" => {
                ui::installer_window::run();
            }
            "bootstrapper" => {
                let progress = std::sync::Arc::new(std::sync::Mutex::new(bootstrapper::Progress {
                    message: "Downloading packages... (61.2 MB / 98.4 MB)".into(),
                    value: Some(0.62),
                    cancel_enabled: true,
                    ..Default::default()
                }));
                ui::bootstrapper_dialog::preview(progress);
            }
            "sequence" => {
                let progress =
                    std::sync::Arc::new(std::sync::Mutex::new(bootstrapper::Progress::default()));
                let p2 = progress.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    p2.lock().unwrap().finished = true;
                });
                ui::bootstrapper_dialog::preview(progress);
                ui::settings_window::run();
            }
            "menu" => {
                ui::launch_menu::run();
            }
            _ => {
                ui::settings_window::run();
            }
        }
        return;
    }
    log::info!(
        "[App::OnStartup] Starting {} v{}",
        app::PROJECT_NAME,
        app::VERSION
    );
    log::info!(
        "[App::OnStartup] Loaded from {}",
        paths::process().display()
    );

    match find_install_location() {
        None => {
            if launch.uninstall.active {
                win::error("Ruststrap isn't installed, so it can't be uninstalled.");
                app::terminate(ErrorCode::InvalidFunction);
            }
            run_installer(&launch);
        }
        Some(location) => {
            paths::initialize(location);
            remove_old_logs();
            if paths::process() != paths::application() && !paths::application().exists() {
                let _ = std::fs::copy(paths::process(), paths::application());
            }

            SETTINGS.load();
            ui::i18n::set_language(&SETTINGS.get().language);
            STATE.load();
            ROBLOX_STATE.load();
            FAST_FLAGS.load();

            if !launch.bypass_update_check() {
                updater::handle_upgrade(&launch);
            }

            std::thread::spawn(|| REMOTE_DATA.load());
            registry::register_apis();
            optimizer::restore_power_plan_if_stale();

            process_launch_args(launch);
        }
    }

    app::terminate(ErrorCode::Success);
}

fn find_install_location() -> Option<std::path::PathBuf> {
    if let Some(value) = registry::install_location_from_registry() {
        let path = std::path::PathBuf::from(&value);
        if path.is_dir() {
            return Some(path);
        }
        let re = regex::Regex::new(r"(?i)^[a-z]:\\Users\\[^\\]+").unwrap();
        if let Some(m) = re.find(&value) {
            let fixed = std::path::PathBuf::from(value.replacen(
                m.as_str(),
                &paths::user_profile().to_string_lossy(),
                1,
            ));
            if fixed.is_dir() {
                return Some(fixed);
            }
        }
    }

    let dir = paths::process().parent()?.to_path_buf();
    (dir.join("Settings.json").is_file() && dir.join("State.json").is_file()).then_some(dir)
}

fn run_installer(launch: &LaunchSettings) {
    let Some(_lock) =
        NamedMutex::acquire(&format!("{}-Installer", app::PROJECT_NAME), Duration::ZERO)
    else {
        win::error("The Ruststrap installer is already running.");
        app::terminate(ErrorCode::Success);
    };

    if launch.quiet.active {
        let mut installer = installer::Installer::default();
        if let Err(e) = installer.check_install_location() {
            log::error!("[LaunchHandler::LaunchInstaller] {e}");
            app::terminate(ErrorCode::InstallFailure);
        }
        if let Err(e) = installer.do_install() {
            log::error!("[LaunchHandler::LaunchInstaller] {e:#}");
            app::terminate(ErrorCode::InstallFailure);
        }
        drop(_lock);
        process_launch_args(launch.clone());
        return;
    }

    match ui::installer_window::run() {
        NextAction::Close => {
            if !paths::initialized() {
                app::terminate(ErrorCode::InstallUserExit);
            }
        }
        NextAction::OpenSettings => open_settings(launch.clone()),
        NextAction::LaunchRoblox => launch_roblox(launch.clone(), LaunchMode::Player),
    }
}

fn process_launch_args(launch: LaunchSettings) {
    const IDENT: &str = "LaunchHandler::ProcessLaunchArgs";

    if launch.uninstall.active {
        log::info!("[{IDENT}] Opening uninstaller");
        let Some(_lock) = NamedMutex::acquire(
            &format!("{}-Uninstaller", app::PROJECT_NAME),
            Duration::ZERO,
        ) else {
            win::error("The Ruststrap uninstaller is already running.");
            return;
        };
        ui::installer_window::run_uninstaller(launch.quiet.active);
    } else if launch.menu.active {
        open_settings(launch);
    } else if launch.watcher.active {
        log::info!("[{IDENT}] Opening watcher");
        if let Err(e) = watcher::run(launch.watcher.data.as_deref(), launch.test_mode.active) {
            log::error!("[{IDENT}] Watcher failed: {e:#}");
        }
    } else if launch.discord_join.active {
        log::info!("[{IDENT}] Joining from Discord");
        if !discord_invites::run_join() {
            log::info!("[{IDENT}] No invite to join, opening Roblox");
            let _ = std::process::Command::new(paths::process())
                .arg("-player")
                .spawn();
        }
    } else if launch.background_updater.active {
        log::info!("[{IDENT}] Opening background updater");
        let mut l = launch.clone();
        l.quiet.active = true;
        l.no_launch.active = true;
        let progress =
            std::sync::Arc::new(std::sync::Mutex::new(bootstrapper::Progress::default()));
        let mut bs = bootstrapper::Bootstrapper::new(l, LaunchMode::Player, progress);
        bs.mutex_name = format!("{}-BackgroundUpdater", app::PROJECT_NAME);
        bs.quit_if_mutex_exists = true;
        let handle = bs.cancel_handle();
        if let Err(e) = bs.run(&handle) {
            log::error!("[{IDENT}] Background update failed: {e:#}");
        }
    } else if launch.roblox_launch_mode != LaunchMode::None {
        let mode = launch.roblox_launch_mode;
        launch_roblox(launch, mode);
    } else if !launch.quiet.active {
        match ui::launch_menu::run() {
            ui::launch_menu::MenuAction::LaunchRoblox => launch_roblox(launch, LaunchMode::Player),
            ui::launch_menu::MenuAction::LaunchStudio => launch_roblox(launch, LaunchMode::Studio),
            ui::launch_menu::MenuAction::Settings => open_settings_at(launch, None),
            ui::launch_menu::MenuAction::About => open_settings_at(launch, Some("About")),
            ui::launch_menu::MenuAction::Close => {}
        }
    }
}

fn open_settings(launch: LaunchSettings) {
    open_settings_at(launch, None);
}

fn open_settings_at(launch: LaunchSettings, page: Option<&str>) {
    let Some(lock) =
        NamedMutex::acquire(&format!("{}-Settings", app::PROJECT_NAME), Duration::ZERO)
    else {
        for pid in win::processes_by_name(&format!("{}.exe", app::PROJECT_NAME)) {
            if pid != std::process::id()
                && let Some(h) = win::window::main_window(pid)
            {
                win::window::bring_to_front(h);
            }
        }
        return;
    };
    let action = ui::settings_window::run_at(page);
    drop(lock);
    if let ui::settings_window::CloseAction::LaunchRoblox { test_mode } = action {
        let mut l = launch;
        l.menu.active = false;
        l.test_mode.active = test_mode;
        launch_roblox(l, LaunchMode::Player);
    }
}

fn launch_roblox(launch: LaunchSettings, mode: LaunchMode) {
    const IDENT: &str = "LaunchHandler::LaunchRoblox";

    if !paths::system().join("mfplat.dll").exists() {
        win::error(
            "Roblox needs the Windows Media Feature Pack, which isn't installed. Install it from Windows' optional features and try again.",
        );
        if !launch.quiet.active {
            utilities::open_url(
                "https://support.microsoft.com/en-us/topic/media-feature-pack-list-for-windows-n-editions-c1c6fffa-d052-8338-7a79-a4bb980a700a",
            );
        }
        app::terminate(ErrorCode::FileNotFound);
    }

    if SETTINGS.get().confirm_launches
        && mode != LaunchMode::Studio
        && win::is_roblox_running()
        && !win::ask_yes_no(
            "Roblox is already running. Launching again may close the existing window. Continue?",
            MessageLevel::Warning,
        )
    {
        return;
    }

    log::info!("[{IDENT}] Initializing bootstrapper ({mode:?})");
    if let Err(e) = ui::bootstrapper_dialog::run(launch.clone(), mode) {
        log::error!("[{IDENT}] {e}");
        if launch.quiet.active {
            app::terminate(ErrorCode::InstallFailure);
        }
        win::error(&format!(
            "Ruststrap couldn't launch Roblox:

{e}"
        ));
        app::terminate(ErrorCode::InstallFailure);
    }
}

fn remove_old_logs() {
    let _ = std::fs::remove_dir_all(paths::base().join("Logs"));
    let _ = std::fs::remove_dir_all(paths::temp().join("Logs"));
}
