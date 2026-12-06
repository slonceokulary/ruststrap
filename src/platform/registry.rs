#![cfg_attr(not(windows), allow(unused))]

use crate::common::app;
use crate::common::paths;

#[cfg(windows)]
use winreg::{RegKey, enums::*};

#[cfg(windows)]
fn hkcu() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

#[cfg(windows)]
fn set_str(key: &RegKey, name: &str, value: &str) {
    if let Err(e) = key.set_value(name, &value) {
        log::warn!("[WindowsRegistry] Failed to set '{name}': {e}");
    }
}

#[cfg(windows)]
pub fn register_protocol(key: &str, name: &str, handler: &str, handler_param: &str) {
    let handler_args = format!("\"{handler}\" {handler_param}");
    let Ok((uri_key, _)) = hkcu().create_subkey(format!(r"Software\Classes\{key}")) else {
        return;
    };
    let Ok((icon_key, _)) = uri_key.create_subkey("DefaultIcon") else {
        return;
    };
    let Ok((command_key, _)) = uri_key.create_subkey(r"shell\open\command") else {
        return;
    };

    if uri_key.get_value::<String, _>("").is_err() {
        set_str(&uri_key, "", &format!("URL: {name} Protocol"));
        set_str(&uri_key, "URL Protocol", "");
    }
    if command_key.get_value::<String, _>("").ok().as_deref() != Some(handler_args.as_str()) {
        set_str(&icon_key, "", handler);
        set_str(&command_key, "", &handler_args);
    }
}

const MUI_CACHE_KEY: &str =
    r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";

#[cfg(windows)]
fn app_key(exe: &std::path::Path) -> Option<String> {
    let name = exe.file_name()?.to_string_lossy().into_owned();
    Some(format!(r"Software\Classes\Applications\{name}"))
}

#[cfg(windows)]
pub fn refresh_display_name() {
    let exe = paths::application();
    let path = exe.to_string_lossy().into_owned();
    if let Ok((mui, _)) = hkcu().create_subkey(MUI_CACHE_KEY) {
        set_str(&mui, &format!("{path}.FriendlyAppName"), app::PROJECT_NAME);
    }
    if let Some(key) = app_key(&exe)
        && let Ok((app_key, _)) = hkcu().create_subkey(key)
    {
        set_str(&app_key, "FriendlyAppName", app::PROJECT_NAME);
    }
}

#[cfg(windows)]
pub fn register_player() {
    let handler = paths::application().to_string_lossy().into_owned();
    register_player_with(&handler, "-player \"%1\"");
    refresh_display_name();
}

#[cfg(windows)]
pub fn register_player_with(handler: &str, param: &str) {
    register_protocol("roblox", "Roblox", handler, param);
    register_protocol("roblox-player", "Roblox", handler, param);
}

#[cfg(windows)]
pub fn register_studio() {
    let handler = paths::application().to_string_lossy().into_owned();
    register_studio_protocol(&handler, "-studio \"%1\"");
    register_studio_file_class(&handler, "-studio \"%1\"");
    for ext in [".rbxl", ".rbxlx"] {
        if let Ok((k, _)) = hkcu().create_subkey(format!(r"Software\Classes\{ext}")) {
            let _ = k.create_subkey(r"Roblox.Place\ShellNew");
            if k.get_value::<String, _>("").ok().as_deref() != Some("Roblox.Place") {
                set_str(&k, "", "Roblox.Place");
            }
        }
    }
}

#[cfg(windows)]
pub fn register_studio_protocol(handler: &str, param: &str) {
    register_protocol("roblox-studio", "Roblox", handler, param);
    register_protocol("roblox-studio-auth", "Roblox", handler, param);
}

#[cfg(windows)]
pub fn register_studio_file_class(handler: &str, param: &str) {
    let Ok((key, _)) = hkcu().create_subkey(r"Software\Classes\Roblox.Place") else {
        return;
    };
    set_str(&key, "", "Roblox Place");
    if let Ok((icon, _)) = key.create_subkey("DefaultIcon") {
        set_str(&icon, "", &format!("{handler},0"));
    }
    if let Ok((open, _)) = key.create_subkey(r"shell\Open") {
        set_str(&open, "", "Open");
        if let Ok((cmd, _)) = open.create_subkey("command") {
            set_str(&cmd, "", &format!("\"{handler}\" {param}"));
        }
    }
}

#[cfg(windows)]
pub fn register_apis() {
    if let Ok((key, _)) = hkcu().create_subkey(app::APIS_KEY) {
        set_str(
            &key,
            "ApplicationPath",
            &paths::application().to_string_lossy(),
        );
        set_str(&key, "InstallationPath", &paths::base().to_string_lossy());
    }
}

#[cfg(windows)]
pub fn register_client_location(studio: bool, client_path: Option<&std::path::Path>) {
    if let Ok((key, _)) = hkcu().create_subkey(app::APIS_KEY) {
        let value = client_path
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        set_str(
            &key,
            if studio { "StudioPath" } else { "PlayerPath" },
            &value,
        );
    }
}

#[cfg(windows)]
pub fn set_channel_key(registry_name: &str, domain: &str, channel: &str) {
    let path = format!(r"SOFTWARE\ROBLOX Corporation\Environments\{registry_name}\Channel");
    if let Ok((key, _)) = hkcu().create_subkey(path) {
        set_str(&key, &format!("www.{domain}"), channel);
    }
}

#[cfg(windows)]
pub fn remove_roblox_startup_entry() {
    const VALUE: &str = "RobloxPlayerBeta";
    let Ok(run) = hkcu().open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_READ | KEY_WRITE,
    ) else {
        return;
    };
    let Ok(entry) = run.get_value::<String, _>(VALUE) else {
        return;
    };
    if !entry
        .to_ascii_lowercase()
        .contains(&app::ROBLOX_PLAYER_APP_NAME.to_ascii_lowercase())
    {
        log::info!(
            "[WindowsRegistry::RemoveRobloxStartupEntry] Leaving '{VALUE}' alone, it doesn't point at Roblox"
        );
        return;
    }
    log::info!("[WindowsRegistry::RemoveRobloxStartupEntry] Removing startup entry '{entry}'");
    let _ = run.delete_value(VALUE);
}

#[cfg(windows)]
pub fn unregister(key: &str) {
    if let Err(e) = hkcu().delete_subkey_all(format!(r"Software\Classes\{key}")) {
        log::info!("[Protocol::Unregister] Failed to unregister {key}: {e}");
    }
}

#[cfg(windows)]
pub fn install_location_from_registry() -> Option<String> {
    hkcu()
        .open_subkey(app::UNINSTALL_KEY)
        .ok()?
        .get_value::<String, _>("InstallLocation")
        .ok()
}

#[cfg(windows)]
pub fn write_uninstall_key() {
    let Ok((key, _)) = hkcu().create_subkey(app::UNINSTALL_KEY) else {
        return;
    };
    let exe = paths::application().to_string_lossy().into_owned();
    set_str(&key, "DisplayIcon", &format!("{exe},0"));
    set_str(&key, "DisplayName", app::PROJECT_NAME);
    set_str(&key, "DisplayVersion", app::VERSION);
    if key.get_value::<String, _>("InstallDate").is_err() {
        set_str(
            &key,
            "InstallDate",
            &chrono::Local::now().format("%Y%m%d").to_string(),
        );
    }
    set_str(&key, "InstallLocation", &paths::base().to_string_lossy());
    let _ = key.set_value("NoRepair", &1u32);
    set_str(&key, "Publisher", app::PROJECT_OWNER);
    set_str(&key, "ModifyPath", &format!("\"{exe}\" -settings"));
    set_str(
        &key,
        "QuietUninstallString",
        &format!("\"{exe}\" -uninstall -quiet"),
    );
    set_str(&key, "UninstallString", &format!("\"{exe}\" -uninstall"));
    set_str(&key, "HelpLink", app::PROJECT_HELP_LINK);
    set_str(&key, "URLInfoAbout", app::PROJECT_SUPPORT_LINK);
    set_str(&key, "URLUpdateInfo", app::PROJECT_DOWNLOAD_LINK);
}

#[cfg(windows)]
pub fn set_estimated_size(kb: u64) {
    if let Ok((key, _)) = hkcu().create_subkey(app::UNINSTALL_KEY) {
        let _ = key.set_value("EstimatedSize", &(kb.min(u32::MAX as u64) as u32));
    }
}

#[cfg(windows)]
pub fn delete_uninstall_and_apis_keys() {
    let _ = hkcu().delete_subkey_all(app::UNINSTALL_KEY);
    let _ = hkcu().delete_subkey_all(app::APIS_KEY);
    if let Some(key) = app_key(&paths::application()) {
        let _ = hkcu().delete_subkey_all(key);
    }
}

const LAYERS_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";

#[cfg(windows)]
pub fn compat_flags(exe: &str) -> Option<String> {
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Ok(key) = RegKey::predef(root).open_subkey(LAYERS_KEY)
            && let Ok(v) = key.get_value::<String, _>(exe)
        {
            return Some(v);
        }
    }
    None
}

#[cfg(windows)]
pub fn should_run_as_admin(exe: &str) -> bool {
    compat_flags(exe).is_some_and(|f| f.to_ascii_uppercase().contains("RUNASADMIN"))
}

#[cfg(windows)]
pub fn migrate_compat_flags(old_exe: &str, new_exe: &str) {
    if old_exe.eq_ignore_ascii_case(new_exe) {
        return;
    }
    let Ok((key, _)) = hkcu().create_subkey(LAYERS_KEY) else {
        return;
    };
    if let Ok(flags) = key.get_value::<String, _>(old_exe) {
        log::info!(
            "[Bootstrapper::MigrateCompatibilityFlags] Migrating from {old_exe} to {new_exe}"
        );
        set_str(&key, new_exe, &flags);
        let _ = key.delete_value(old_exe);
    }
}

#[cfg(windows)]
pub fn set_compat_layer(exe: &str, layer: &str, enabled: bool) {
    let Ok((key, _)) = hkcu().create_subkey(LAYERS_KEY) else {
        return;
    };
    let current = key.get_value::<String, _>(exe).unwrap_or_default();
    let new = edit_layers(&current, layer, enabled);
    if new == current {
        return;
    }
    if new.is_empty() {
        let _ = key.delete_value(exe);
    } else {
        set_str(&key, exe, &new);
    }
}

pub fn edit_layers(current: &str, layer: &str, enabled: bool) -> String {
    let mut tokens: Vec<&str> = current
        .split_whitespace()
        .filter(|t| *t != "~" && !t.eq_ignore_ascii_case(layer))
        .collect();
    if enabled {
        tokens.push(layer);
    }
    if tokens.is_empty() {
        String::new()
    } else {
        format!("~ {}", tokens.join(" "))
    }
}

const GPU_PREF_KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

#[cfg(windows)]
pub fn set_gpu_preference(exe: &str, value: Option<&str>) {
    let Ok((key, _)) = hkcu().create_subkey(GPU_PREF_KEY) else {
        return;
    };
    let versions = paths::versions().to_string_lossy().to_ascii_lowercase();
    let stale: Vec<String> = key
        .enum_values()
        .flatten()
        .map(|(name, _)| name)
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            lower.starts_with(&versions) && !lower.eq_ignore_ascii_case(exe)
        })
        .collect();
    for name in stale {
        let _ = key.delete_value(name);
    }
    match value {
        Some(v) => set_str(&key, exe, v),
        None => {
            let _ = key.delete_value(exe);
        }
    }
}

#[cfg(windows)]
pub fn disable_game_dvr() {
    let set_dword = |path: &str, name: &str, value: u32| {
        if let Ok((key, _)) = hkcu().create_subkey(path)
            && key.get_value::<u32, _>(name).ok() != Some(value)
        {
            let _ = key.set_value(name, &value);
        }
    };
    set_dword(r"System\GameConfigStore", "GameDVR_Enabled", 0);
    set_dword(
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "AppCaptureEnabled",
        0,
    );
    set_dword(r"Software\Microsoft\GameBar", "AutoGameModeEnabled", 1);
}

#[cfg(windows)]
pub fn webview2_installed() -> bool {
    const ID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(format!(
            r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{ID}"
        ))
        .is_ok()
        || hkcu()
            .open_subkey(format!(r"Software\Microsoft\EdgeUpdate\Clients\{ID}"))
            .is_ok()
}

#[cfg(test)]
mod tests {
    use super::edit_layers;

    #[test]
    fn layers_add_remove_preserve() {
        assert_eq!(
            edit_layers("", "DISABLEDXMAXIMIZEDWINDOWEDMODE", true),
            "~ DISABLEDXMAXIMIZEDWINDOWEDMODE"
        );
        assert_eq!(
            edit_layers("~ RUNASADMIN", "DISABLEDXMAXIMIZEDWINDOWEDMODE", true),
            "~ RUNASADMIN DISABLEDXMAXIMIZEDWINDOWEDMODE"
        );
        assert_eq!(
            edit_layers(
                "~ RUNASADMIN DISABLEDXMAXIMIZEDWINDOWEDMODE",
                "DISABLEDXMAXIMIZEDWINDOWEDMODE",
                false
            ),
            "~ RUNASADMIN"
        );
        assert_eq!(
            edit_layers(
                "~ DISABLEDXMAXIMIZEDWINDOWEDMODE",
                "DISABLEDXMAXIMIZEDWINDOWEDMODE",
                false
            ),
            ""
        );
        assert_eq!(
            edit_layers(
                "~ DISABLEDXMAXIMIZEDWINDOWEDMODE",
                "DISABLEDXMAXIMIZEDWINDOWEDMODE",
                true
            ),
            "~ DISABLEDXMAXIMIZEDWINDOWEDMODE"
        );
    }
}
