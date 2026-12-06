use serde_json::{Map, Value};

use crate::common::app::SETTINGS;
use crate::common::settings::RobloxTheme;
use crate::{common::paths, platform::registry};

pub fn file_location() -> std::path::PathBuf {
    paths::roblox().join("LocalStorage").join("appStorage.json")
}

pub fn mutate(storage: &mut Map<String, Value>, background: bool, theme: RobloxTheme) {
    let state = if background { "true" } else { "false" };
    storage.insert("LaunchAtStartup".into(), state.into());
    storage.insert("MinimizeToTray".into(), state.into());
    storage.insert("SystemTrayModalShown".into(), "true".into());

    if theme == RobloxTheme::Default {
        return;
    }
    let value = if theme == RobloxTheme::Dark {
        "dark"
    } else {
        "light"
    };
    storage.insert("AuthenticatedTheme".into(), value.into());

    let Some(user_id) = storage
        .get("UserId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
    else {
        return;
    };
    let mut map = storage
        .get("DeviceLevelTheme")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str::<Map<String, Value>>(s).ok())
        .unwrap_or_default();
    map.insert(user_id, value.into());
    storage.insert(
        "DeviceLevelTheme".into(),
        Value::String(Value::Object(map).to_string()),
    );
}

pub fn apply() {
    const IDENT: &str = "AppStorageManager::Apply";
    let (background, theme) = {
        let s = SETTINGS.get();
        (s.enable_roblox_background_app, s.roblox_theme)
    };

    let path = file_location();
    let mut storage = match std::fs::read_to_string(&path) {
        Ok(text) if text.trim().is_empty() => {
            log::info!("[{IDENT}] File is empty, leaving it alone");
            return;
        }
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(m)) => m,
            _ => {
                log::info!("[{IDENT}] File is not a JSON object, leaving it alone");
                return;
            }
        },
        Err(_) => Map::new(),
    };

    let original = storage.clone();
    mutate(&mut storage, background, theme);

    if storage != original || !path.exists() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        crate::common::utilities::assert_not_read_only(&path);
        let tmp = path.with_extension("ruststrap-tmp");
        let result = std::fs::write(&tmp, Value::Object(storage).to_string())
            .and_then(|_| std::fs::rename(&tmp, &path));
        match result {
            Ok(()) => log::info!("[{IDENT}] Saved successfully"),
            Err(e) => log::warn!("[{IDENT}] Failed to patch {}: {e}", path.display()),
        }
    }

    if !background {
        registry::remove_roblox_startup_entry();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_background_flags_and_theme_map() {
        let mut m = Map::new();
        m.insert("UserId".into(), "123".into());
        m.insert("DeviceLevelTheme".into(), r#"{"5":"light"}"#.into());
        mutate(&mut m, false, RobloxTheme::Dark);
        assert_eq!(m["LaunchAtStartup"], "false");
        assert_eq!(m["AuthenticatedTheme"], "dark");
        let inner: Map<String, Value> =
            serde_json::from_str(m["DeviceLevelTheme"].as_str().unwrap()).unwrap();
        assert_eq!(inner["123"], "dark");
        assert_eq!(inner["5"], "light");
    }

    #[test]
    fn default_theme_untouched() {
        let mut m = Map::new();
        mutate(&mut m, true, RobloxTheme::Default);
        assert_eq!(m["MinimizeToTray"], "true");
        assert!(!m.contains_key("AuthenticatedTheme"));
    }
}
