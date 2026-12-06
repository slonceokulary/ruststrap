use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::common::app::{self, FAST_FLAGS, ROBLOX_STATE, SETTINGS, STATE};
use crate::platform::win::{self, MessageLevel};
use crate::{common::paths, platform::registry};

#[derive(Clone, Debug)]
pub struct Installer {
    pub install_location: PathBuf,
    pub create_desktop_shortcut: bool,
    pub create_start_menu_shortcut: bool,
    pub import_from: Option<PathBuf>,
    pub is_implicit: bool,
}

pub fn importable_installs() -> Vec<(&'static str, PathBuf)> {
    ["Fishstrap", "Bloxstrap"]
        .into_iter()
        .map(|n| (n, paths::local_app_data().join(n)))
        .filter(|(_, p)| p.join("Modifications").is_dir() || p.join("Settings.json").is_file())
        .collect()
}

impl Default for Installer {
    fn default() -> Self {
        Self {
            install_location: paths::default_install_location(),
            create_desktop_shortcut: true,
            create_start_menu_shortcut: true,
            import_from: importable_installs().into_iter().next().map(|(_, p)| p),
            is_implicit: false,
        }
    }
}

pub fn desktop_shortcut() -> PathBuf {
    paths::desktop().join(format!("{}.lnk", app::PROJECT_NAME))
}

pub fn start_menu_shortcut() -> PathBuf {
    paths::start_menu_programs().join(format!("{}.lnk", app::PROJECT_NAME))
}

pub fn create_shortcut(target: &Path, link: &Path) {
    match mslnk::ShellLink::new(target) {
        Ok(sl) => {
            if let Err(e) = sl.create_lnk(link) {
                log::warn!("[Shortcut::Create] {}: {e}", link.display());
            }
        }
        Err(e) => log::warn!("[Shortcut::Create] {}: {e}", target.display()),
    }
}

pub fn validate_location(loc: &str) -> Result<(), &'static str> {
    let lower = loc.to_ascii_lowercase();
    let temp = std::env::temp_dir().to_string_lossy().to_ascii_lowercase();
    let profile = paths::user_profile().to_string_lossy().to_ascii_lowercase();
    let parent = Path::new(loc)
        .parent()
        .map(|p| p.to_string_lossy().to_ascii_lowercase());

    if loc.trim().is_empty() {
        Err("Please choose an install location.")
    } else if loc.len() <= 3 || loc.starts_with(r"\\") {
        Err("Ruststrap can't be installed to the root of a drive or a network path.")
    } else if (!temp.is_empty() && lower.starts_with(&temp)) || lower.contains(r"\temp\") {
        Err("Ruststrap can't be installed to a temporary folder.")
    } else if lower.contains("onedrive") {
        Err("Ruststrap can't be installed to a OneDrive folder.")
    } else if parent.as_deref() == Some(profile.as_str()) {
        Err(
            "Ruststrap can't be installed directly inside a user profile folder like Documents or Downloads.",
        )
    } else if lower.contains("program files") || lower.contains("windowsapps") {
        Err("Ruststrap can't be installed to Program Files.")
    } else if lower.contains(r"local\bloxstrap") || lower.contains(r"local\fishstrap") {
        Err("That folder belongs to another bootstrapper. Please pick a different one.")
    } else {
        Ok(())
    }
}

impl Installer {
    pub fn check_install_location(&mut self) -> Result<(), String> {
        validate_location(&self.install_location.to_string_lossy()).map_err(str::to_string)?;

        if !self.is_implicit
            && !self.install_location.ends_with(app::PROJECT_NAME)
            && std::fs::read_dir(&self.install_location).is_ok_and(|mut d| d.next().is_some())
        {
            self.install_location = self.install_location.join(app::PROJECT_NAME);
        }

        let probe = self
            .install_location
            .join(format!("{}WriteTest.txt", app::PROJECT_NAME));
        std::fs::create_dir_all(&self.install_location)
            .and_then(|_| std::fs::write(&probe, ""))
            .and_then(|_| std::fs::remove_file(&probe))
            .map_err(|e| format!("Ruststrap doesn't have permission to write there: {e}"))
    }

    pub fn do_install(&self) -> Result<()> {
        const IDENT: &str = "Installer::DoInstall";
        log::info!(
            "[{IDENT}] Beginning installation to {}",
            self.install_location.display()
        );

        std::fs::create_dir_all(&self.install_location)?;
        paths::initialize(self.install_location.clone());

        if !self.is_implicit {
            let me = paths::process();
            let target = paths::application();
            if me != target {
                crate::common::utilities::assert_not_read_only(&target);
                std::fs::copy(&me, &target)
                    .context("Ruststrap couldn't copy itself to the install folder")?;
            }
        }

        registry::write_uninstall_key();
        registry::register_apis();
        registry::register_player();

        if self.create_desktop_shortcut {
            create_shortcut(&paths::application(), &desktop_shortcut());
        }
        if self.create_start_menu_shortcut {
            create_shortcut(&paths::application(), &start_menu_shortcut());
        }

        if let Some(source) = &self.import_from
            && let Err(e) = import_from(source)
        {
            win::error(&format!("Ruststrap couldn't import your settings: {e:#}"));
        }

        SETTINGS.load();
        STATE.load();
        ROBLOX_STATE.load();
        FAST_FLAGS.load();
        if app::is_studio_installed() {
            registry::register_studio();
        }
        SETTINGS.save();
        STATE.save();
        FAST_FLAGS.save();

        log::info!("[{IDENT}] Installation finished");
        Ok(())
    }
}

pub fn import_from(source: &Path) -> Result<()> {
    const IDENT: &str = "Installer::Import";
    log::info!("[{IDENT}] Importing from {}", source.display());

    let mods = source.join("Modifications");
    if mods.is_dir() {
        for file in crate::common::utilities::walk_files(&mods) {
            let rel = file.strip_prefix(&mods)?;
            let dest = paths::modifications().join(rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&file, &dest)?;
        }
    }

    if let Ok(text) = std::fs::read_to_string(source.join("Settings.json"))
        && let Ok(theirs) =
            serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))
    {
        let mut ours = serde_json::to_value(SETTINGS.snapshot())?;
        let ours_obj = ours.as_object_mut().unwrap();
        for key in [
            "RobloxTitle",
            "EnableRobloxBackgroundApp",
            "ForceRobloxLanguage",
            "UseFastFlagManager",
            "Channel",
            "EnableWindowManipulation",
            "FakeBorderlessFullscreen",
            "EnableActivityTracking",
            "UseDiscordRichPresence",
            "HideRPCButtons",
            "ShowAccountOnRichPresence",
            "ShowServerDetails",
            "UseDisableAppPatch",
            "ConfirmLaunches",
            "EnableBetterMatchmaking",
            "EnableBetterMatchmakingRandomization",
        ] {
            let our_key = match key {
                "HideRPCButtons" => "HideRpcButtons",
                k => k,
            };
            if let (Some(v), Some(slot)) = (theirs.get(key), ours_obj.get_mut(our_key))
                && std::mem::discriminant(v) == std::mem::discriminant(slot)
            {
                *slot = v.clone();
            }
        }
        if let Ok(merged) = serde_json::from_value(ours) {
            SETTINGS.set(merged);
            SETTINGS.save();
        }
    }
    Ok(())
}

pub fn do_uninstall(keep_data: bool) {
    const IDENT: &str = "Installer::DoUninstall";

    let mut running = win::processes_by_name(app::ROBLOX_PLAYER_APP_NAME);
    if app::is_studio_installed() {
        running.extend(win::processes_by_name(app::ROBLOX_STUDIO_APP_NAME));
    }
    if !running.is_empty() {
        if !win::ask_yes_no(
            "Roblox is running and needs to be closed to uninstall. Close it now?",
            MessageLevel::Info,
        ) {
            app::terminate(app::ErrorCode::Cancelled);
        }
        for pid in running {
            win::kill_process(pid);
        }
    }

    if crate::performance::optimizer::nvidia_available() {
        let _ = crate::performance::optimizer::sync_nvidia(crate::performance::nvidia::Tweaks::Off);
    }

    let stock = paths::local_app_data().join(r"Roblox\Versions");
    let stock_launcher = std::fs::read_dir(&stock).ok().and_then(|d| {
        d.flatten()
            .map(|e| e.path().join("RobloxPlayerLauncher.exe"))
            .find(|p| p.exists())
    });
    match stock_launcher {
        Some(launcher) => registry::register_player_with(&launcher.to_string_lossy(), "%1"),
        None => {
            registry::unregister("roblox");
            registry::unregister("roblox-player");
        }
    }
    for key in [
        "roblox-studio",
        "roblox-studio-auth",
        "Roblox.Place",
        ".rbxl",
        ".rbxlx",
    ] {
        registry::unregister(key);
    }

    registry::delete_uninstall_and_apis_keys();
    let _ = std::fs::remove_file(desktop_shortcut());
    let _ = std::fs::remove_file(start_menu_shortcut());

    let base = paths::base();
    let targets: Vec<PathBuf> = if keep_data {
        ["Versions", "Downloads", "PackageIndex"]
            .iter()
            .map(|d| base.join(d))
            .collect()
    } else {
        vec![base.clone()]
    };
    for t in targets {
        if let Err(e) = std::fs::remove_dir_all(&t)
            && t.exists()
        {
            log::warn!("[{IDENT}] Couldn't delete {}: {e}", t.display());
        }
    }

    if !keep_data {
        let exe = paths::application();
        let _ = std::process::Command::new("cmd")
            .args([
                "/C", "timeout", "/T", "3", "/NOBREAK", ">NUL", "&", "del", "/F", "/Q",
            ])
            .arg(&exe)
            .arg("&")
            .arg("rmdir")
            .arg("/Q")
            .arg(&base)
            .spawn();
    }
    log::info!("[{IDENT}] Uninstalled");
}

#[cfg(test)]
mod tests {
    use super::validate_location;

    #[test]
    fn location_rules() {
        assert!(validate_location(r"C:\").is_err());
        assert!(validate_location(r"\\server\share\x").is_err());
        assert!(validate_location(r"C:\Users\me\OneDrive\Ruststrap").is_err());
        assert!(validate_location(r"C:\Program Files\Ruststrap").is_err());
        assert!(validate_location(r"C:\Users\me\AppData\Local\Fishstrap").is_err());
        assert!(validate_location(r"D:\Games\Ruststrap").is_ok());
    }
}
