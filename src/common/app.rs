use std::sync::LazyLock;

use crate::common::json_store::JsonStore;
use crate::common::paths;
use crate::common::settings::{RobloxState, Settings, State};
use crate::roblox::fastflags::FastFlagManager;
use crate::roblox::remote_data::RemoteDataManager;

pub const PROJECT_NAME: &str = "Ruststrap";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PROJECT_OWNER: &str = "Ruststrap contributors";
pub const PROJECT_REPOSITORY: &str = "slonceokulary/ruststrap";
pub const PROJECT_DOWNLOAD_LINK: &str = "https://github.com/slonceokulary/ruststrap/releases";
pub const PROJECT_HELP_LINK: &str = "https://github.com/slonceokulary/ruststrap#readme";
pub const PROJECT_SUPPORT_LINK: &str = "https://github.com/slonceokulary/ruststrap/issues/new";
pub const PROJECT_REMOTE_DATA_LINK: &str =
    "https://raw.githubusercontent.com/slonceokulary/ruststrap/main/remote/Data.json";

pub const ROBLOX_PLAYER_APP_NAME: &str = "RobloxPlayerBeta.exe";
pub const ROBLOX_STUDIO_APP_NAME: &str = "RobloxStudioBeta.exe";

pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Ruststrap";
pub const APIS_KEY: &str = r"Software\Ruststrap";

pub static SETTINGS: LazyLock<JsonStore<Settings>> =
    LazyLock::new(|| JsonStore::new("Settings", || paths::base().join("Settings.json")));
pub static STATE: LazyLock<JsonStore<State>> =
    LazyLock::new(|| JsonStore::new("State", || paths::base().join("State.json")));
pub static ROBLOX_STATE: LazyLock<JsonStore<RobloxState>> =
    LazyLock::new(|| JsonStore::new("RobloxState", || paths::base().join("RobloxState.json")));
pub static FAST_FLAGS: LazyLock<FastFlagManager> = LazyLock::new(FastFlagManager::new);
pub static REMOTE_DATA: LazyLock<RemoteDataManager> = LazyLock::new(RemoteDataManager::new);

pub fn user_agent() -> String {
    format!("{PROJECT_NAME}/{VERSION} (+https://github.com/{PROJECT_REPOSITORY})")
}

pub fn is_studio_installed() -> bool {
    !ROBLOX_STATE.get().studio.version_guid.is_empty()
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub enum ErrorCode {
    Success = 0,
    InvalidFunction = 1,
    FileNotFound = 2,
    Cancelled = 1223,
    InstallUserExit = 1602,
    InstallFailure = 1603,
}

pub fn terminate(code: ErrorCode) -> ! {
    log::info!(
        "[App::Terminate] Terminating with exit code {} ({code:?})",
        code as i32
    );
    std::process::exit(code as i32)
}
