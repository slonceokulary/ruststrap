use std::time::Duration;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::bootstrap::bootstrapper::Bootstrapper;
use crate::common::app::{self, SETTINGS};
use crate::common::launch_settings::{LaunchMode, LaunchSettings};
use crate::platform::win::{self, MessageLevel, NamedMutex};
use crate::{common::http, common::paths, common::utilities};

#[derive(Deserialize, Debug)]
pub struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Deserialize, Debug)]
pub struct GithubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub assets: Vec<GithubAsset>,
}

pub fn latest_release() -> Option<GithubRelease> {
    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        app::PROJECT_REPOSITORY
    );
    match http::get_json::<GithubRelease>(&url) {
        Ok(r) => Some(r),
        Err(e) => {
            log::info!("[App::GetLatestRelease] {e}");
            None
        }
    }
}

static PREFETCH: std::sync::Mutex<Option<std::thread::JoinHandle<Option<GithubRelease>>>> =
    std::sync::Mutex::new(None);

pub fn prefetch_latest_release() {
    if cfg!(debug_assertions) {
        return;
    }
    *PREFETCH.lock().unwrap() = Some(std::thread::spawn(latest_release));
}

fn prefetched_release() -> Option<GithubRelease> {
    let handle = PREFETCH.lock().unwrap().take();
    match handle {
        Some(h) => h.join().ok().flatten(),
        None => latest_release(),
    }
}

pub fn check_and_start_update(bs: &Bootstrapper) -> Result<bool> {
    const IDENT: &str = "Bootstrapper::CheckForUpdates";

    if cfg!(debug_assertions) {
        return Ok(false);
    }
    if win::processes_by_name(&format!("{}.exe", app::PROJECT_NAME)).len() > 1 {
        log::info!("[{IDENT}] More than one instance running, aborting update check");
        return Ok(false);
    }

    let Some(release) = prefetched_release() else {
        return Ok(false);
    };
    if utilities::compare_versions(app::VERSION, &release.tag_name).is_ge() {
        log::info!("[{IDENT}] No updates found");
        return Ok(false);
    }
    let Some(asset) = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
    else {
        return Ok(false);
    };

    bs.disable_cancel();
    bs.status(&format!("Upgrading {}...", app::PROJECT_NAME));

    let result = (|| -> Result<()> {
        std::fs::create_dir_all(paths::temp_updates())?;
        let dest = paths::temp_updates().join(&asset.name);
        if !dest.exists() {
            let response = http::DOWNLOAD_AGENT
                .get(&asset.browser_download_url)
                .call()?;
            let mut reader = response
                .into_body()
                .into_with_config()
                .limit(256 * 1024 * 1024)
                .reader();
            let mut file = std::fs::File::create(&dest)?;
            std::io::copy(&mut reader, &mut file)?;
        }

        let launch = bs.launch_settings();
        let mut args = vec!["-upgrade".to_string()];
        args.extend(launch.args.iter().cloned());
        match bs.launch_mode() {
            LaunchMode::Player if !args.iter().any(|a| a == "-player") => {
                args.push("-player".into())
            }
            LaunchMode::Studio if !args.iter().any(|a| a == "-studio") => {
                args.push("-studio".into())
            }
            _ => {}
        }
        SETTINGS.save();
        std::process::Command::new(&dest)
            .args(&args)
            .spawn()
            .context("starting new version")?;
        Ok(())
    })();

    match result {
        Ok(()) => Ok(true),
        Err(e) => {
            log::error!("[{IDENT}] Auto-update failed: {e:#}");
            win::info(&format!(
                "Ruststrap couldn't update itself to {}. You can download it manually from the releases page.",
                release.tag_name
            ));
            utilities::open_url(app::PROJECT_DOWNLOAD_LINK);
            Ok(false)
        }
    }
}

pub fn handle_upgrade(launch: &LaunchSettings) {
    const IDENT: &str = "Installer::HandleUpgrade";
    let installed = paths::application();
    let me = paths::process();
    if !installed.exists() || same_file(&installed, &me) {
        return;
    }
    if utilities::md5_file(&me).ok() == utilities::md5_file(&installed).ok() {
        return;
    }

    let temp = std::env::temp_dir().to_string_lossy().to_ascii_lowercase();
    let is_auto =
        launch.upgrade.active || me.to_string_lossy().to_ascii_lowercase().starts_with(&temp);

    let existing = crate::platform::version_info::file_product_version(&installed);
    let current = crate::platform::version_info::file_product_version(&me);
    if let (Some(cur), Some(old)) = (&current, &existing)
        && utilities::compare_versions(cur, old).is_lt()
        && !win::ask_yes_no(
            "You're launching an older version of Ruststrap than the one installed. Install it anyway?",
            MessageLevel::Info,
        )
    {
        return;
    }
    if !is_auto
        && !win::ask_yes_no(
            "This version of Ruststrap is different from the one installed. Install it?",
            MessageLevel::Info,
        )
    {
        return;
    }

    log::info!("[{IDENT}] Doing upgrade");
    let Some(_lock) = NamedMutex::acquire(
        &format!("{}-AutoUpdater", app::PROJECT_NAME),
        Duration::from_secs(5),
    ) else {
        log::warn!("[{IDENT}] Failed to update! (could not obtain singleton mutex)");
        return;
    };
    utilities::assert_not_read_only(&installed);
    for attempt in 1..=10 {
        match std::fs::copy(&me, &installed) {
            Ok(_) => {
                log::info!("[{IDENT}] Upgraded installed executable");
                crate::platform::registry::write_uninstall_key();
                return;
            }
            Err(e) => {
                log::info!("[{IDENT}] Copy attempt {attempt}/10 failed: {e}");
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
    win::error(
        "Ruststrap couldn't replace its installed executable. Please close all Ruststrap windows and try again.",
    );
}

fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}
