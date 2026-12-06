use std::path::PathBuf;
use std::sync::RwLock;

use crate::common::app;

static BASE: RwLock<Option<PathBuf>> = RwLock::new(None);

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_default()
}

pub fn local_app_data() -> PathBuf {
    env_dir("LOCALAPPDATA")
}

pub fn user_profile() -> PathBuf {
    env_dir("USERPROFILE")
}

pub fn desktop() -> PathBuf {
    user_profile().join("Desktop")
}

pub fn start_menu_programs() -> PathBuf {
    env_dir("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs")
}

pub fn system() -> PathBuf {
    env_dir("SystemRoot").join("System32")
}

pub fn temp() -> PathBuf {
    std::env::temp_dir().join(app::PROJECT_NAME)
}

pub fn temp_updates() -> PathBuf {
    temp().join("Updates")
}

pub fn process() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

pub fn default_install_location() -> PathBuf {
    local_app_data().join(app::PROJECT_NAME)
}

pub fn initialize(base: PathBuf) {
    *BASE.write().unwrap() = Some(base);
}

pub fn initialized() -> bool {
    BASE.read().unwrap().is_some()
}

pub fn base() -> PathBuf {
    BASE.read()
        .unwrap()
        .clone()
        .unwrap_or_else(default_install_location)
}

pub fn downloads() -> PathBuf {
    base().join("Downloads")
}

pub fn versions() -> PathBuf {
    base().join("Versions")
}

pub fn modifications() -> PathBuf {
    base().join("Modifications")
}

pub fn application() -> PathBuf {
    base().join(format!("{}.exe", app::PROJECT_NAME))
}

pub fn custom_font() -> PathBuf {
    modifications().join(r"content\fonts\CustomFont.ttf")
}

pub fn roblox() -> PathBuf {
    crate::roblox::distribution::current()
        .player()
        .app_data_directory()
}

pub fn roblox_logs() -> PathBuf {
    roblox().join("logs")
}

pub fn roblox_cache() -> PathBuf {
    roblox().join("rbx-storage")
}

pub fn roblox_studio_cache() -> PathBuf {
    std::env::temp_dir().join("Roblox")
}
