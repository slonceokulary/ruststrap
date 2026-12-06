use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ChannelChangeMode {
    #[default]
    Automatic,
    Prompt,
    Ignore,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CleanerOptions {
    Never,
    OneDay,
    OneWeek,
    #[default]
    TwoWeeks,
    OneMonth,
    TwoMonths,
}

impl CleanerOptions {
    pub const ALL: [CleanerOptions; 6] = [
        Self::Never,
        Self::OneDay,
        Self::OneWeek,
        Self::TwoWeeks,
        Self::OneMonth,
        Self::TwoMonths,
    ];

    pub fn max_age_days(self) -> Option<i64> {
        match self {
            Self::Never => None,
            Self::OneDay => Some(1),
            Self::OneWeek => Some(7),
            Self::TwoWeeks => Some(14),
            Self::OneMonth => Some(30),
            Self::TwoMonths => Some(60),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Never => "Never",
            Self::OneDay => "After 1 day",
            Self::OneWeek => "After 1 week",
            Self::TwoWeeks => "After 2 weeks",
            Self::OneMonth => "After 1 month",
            Self::TwoMonths => "After 2 months",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DistributorType {
    #[default]
    Global,
    VngGames,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RobloxTheme {
    #[default]
    Default,
    Dark,
    Light,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum UiTheme {
    #[default]
    Dark,
    Light,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ProcessPriority {
    Idle,
    BelowNormal,
    #[default]
    Normal,
    AboveNormal,
    High,
}

impl ProcessPriority {
    pub const ALL: [ProcessPriority; 5] = [
        Self::Idle,
        Self::BelowNormal,
        Self::Normal,
        Self::AboveNormal,
        Self::High,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Low",
            Self::BelowNormal => "Below normal",
            Self::Normal => "Normal (don't change)",
            Self::AboveNormal => "Above normal (recommended)",
            Self::High => "High",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GpuPreference {
    #[default]
    SystemDefault,
    PowerSaving,
    HighPerformance,
}

impl GpuPreference {
    pub const ALL: [GpuPreference; 3] = [
        Self::SystemDefault,
        Self::PowerSaving,
        Self::HighPerformance,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SystemDefault => "Let Windows decide",
            Self::PowerSaving => "Power saving (integrated GPU)",
            Self::HighPerformance => "High performance (dedicated GPU)",
        }
    }

    pub fn registry_value(self) -> &'static str {
        match self {
            Self::SystemDefault => "GpuPreference=0;",
            Self::PowerSaving => "GpuPreference=1;",
            Self::HighPerformance => "GpuPreference=2;",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum IconPreset {
    #[default]
    Default,
    Icon2008,
    Icon2011,
    IconEarly2015,
    IconLate2015,
    Icon2017,
    Icon2019,
    Icon2022,
    BloxstrapClassic,
    Custom,
}

impl IconPreset {
    pub const ALL: [IconPreset; 10] = [
        Self::Default,
        Self::Icon2008,
        Self::Icon2011,
        Self::IconEarly2015,
        Self::IconLate2015,
        Self::Icon2017,
        Self::Icon2019,
        Self::Icon2022,
        Self::BloxstrapClassic,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Icon2008 => "2008",
            Self::Icon2011 => "2011",
            Self::IconEarly2015 => "Early 2015",
            Self::IconLate2015 => "Late 2015",
            Self::Icon2017 => "2017",
            Self::Icon2019 => "2019",
            Self::Icon2022 => "2022",
            Self::BloxstrapClassic => "Bloxstrap (Classic)",
            Self::Custom => "Custom",
        }
    }

    pub fn bytes(self) -> Option<&'static [u8]> {
        Some(match self {
            Self::Icon2008 => include_bytes!("../../assets/icons/Icon2008.ico"),
            Self::Icon2011 => include_bytes!("../../assets/icons/Icon2011.ico"),
            Self::IconEarly2015 => include_bytes!("../../assets/icons/IconEarly2015.ico"),
            Self::IconLate2015 => include_bytes!("../../assets/icons/IconLate2015.ico"),
            Self::Icon2017 => include_bytes!("../../assets/icons/Icon2017.ico"),
            Self::Icon2019 => include_bytes!("../../assets/icons/Icon2019.ico"),
            Self::Icon2022 => include_bytes!("../../assets/icons/Icon2022.ico"),
            Self::BloxstrapClassic => include_bytes!("../../assets/icons/IconBloxstrapClassic.ico"),
            Self::Default | Self::Custom => return None,
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StatusDisplay {
    #[default]
    Name,
    State,
    Details,
}

impl StatusDisplay {
    pub const ALL: [StatusDisplay; 3] = [Self::Name, Self::State, Self::Details];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Playing Ruststrap",
            Self::State => "Playing by <creator>",
            Self::Details => "Playing <game name>",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EmojiType {
    #[default]
    Default,
    Catmoji,
    Windows11,
    Windows10,
    Windows8,
}

impl EmojiType {
    pub const ALL: [EmojiType; 5] = [
        Self::Default,
        Self::Catmoji,
        Self::Windows11,
        Self::Windows10,
        Self::Windows8,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default (Twemoji)",
            Self::Catmoji => "Catmoji",
            Self::Windows11 => "Windows 11",
            Self::Windows10 => "Windows 10",
            Self::Windows8 => "Windows 8",
        }
    }

    pub fn file(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Default => return None,
            Self::Catmoji => ("Catmoji.ttf", "98138f398a8cde897074dd2b8d53eca0"),
            Self::Windows11 => (
                "Win1122H2SegoeUIEmoji.ttf",
                "d50758427673578ddf6c9edcdbf367f5",
            ),
            Self::Windows10 => (
                "Win10April2018SegoeUIEmoji.ttf",
                "d8a7eecbebf9dfdf622db8ccda63aff5",
            ),
            Self::Windows8 => ("Win8.1SegoeUIEmoji.ttf", "2b01c6caabbe95afc92aa63b9bf100f3"),
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct CustomIntegration {
    pub name: String,
    pub location: String,
    pub launch_args: String,
    pub delay: u64,
    pub pre_launch: bool,
    pub auto_close: bool,
}

impl Default for CustomIntegration {
    fn default() -> Self {
        Self {
            name: "New integration".into(),
            location: String::new(),
            launch_args: String::new(),
            delay: 0,
            pre_launch: false,
            auto_close: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct Optimizations {
    pub process_priority: ProcessPriority,
    pub gpu_preference: GpuPreference,
    pub disable_fullscreen_optimizations: bool,
    pub power_plan_boost: bool,
    pub trim_memory_in_background: bool,
    pub close_crash_handler: bool,
    pub download_threads: u8,
    pub reuse_unchanged_packages: bool,
    pub disable_power_throttling: bool,
    pub windowed_game_optimizations: bool,
    pub disable_game_dvr: bool,
    pub prefer_performance_cores: bool,
    pub potato_mode: bool,
    pub nvidia_tweaks: bool,
    pub nvidia_remove_textures: bool,
}

impl Default for Optimizations {
    fn default() -> Self {
        Self {
            process_priority: ProcessPriority::Normal,
            gpu_preference: GpuPreference::SystemDefault,
            disable_fullscreen_optimizations: false,
            power_plan_boost: false,
            trim_memory_in_background: false,
            close_crash_handler: false,
            download_threads: 8,
            reuse_unchanged_packages: true,
            disable_power_throttling: false,
            windowed_game_optimizations: false,
            disable_game_dvr: false,
            prefer_performance_cores: false,
            potato_mode: false,
            nvidia_tweaks: false,
            nvidia_remove_textures: false,
        }
    }
}

impl Optimizations {
    pub fn needs_watcher(&self) -> bool {
        self.process_priority != ProcessPriority::Normal
            || self.power_plan_boost
            || self.trim_memory_in_background
            || self.close_crash_handler
            || self.disable_power_throttling
            || self.prefer_performance_cores
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub bootstrapper_title: String,
    pub language: String,
    pub theme: UiTheme,
    pub check_for_updates: bool,
    pub confirm_launches: bool,
    pub force_local_data: bool,
    pub static_directory: bool,
    pub background_updates_enabled: bool,
    pub debug_disable_version_package_cleanup: bool,

    pub roblox_title: String,
    pub roblox_icon: IconPreset,
    pub roblox_icon_custom_location: String,
    pub bootstrapper_icon: IconPreset,
    pub bootstrapper_icon_custom_location: String,
    pub emoji_font: EmojiType,
    pub allow_cookie_access: bool,
    pub allow_discord_invites: bool,
    pub enable_roblox_background_app: bool,
    pub roblox_theme: RobloxTheme,
    pub force_roblox_language: bool,
    pub use_fast_flag_manager: bool,
    pub channel: String,
    pub roblox_domain: String,
    pub channel_change_mode: ChannelChangeMode,
    pub distributor_type: DistributorType,
    pub enable_better_matchmaking: bool,
    pub enable_better_matchmaking_randomization: bool,

    pub cleaner_options: CleanerOptions,
    pub cleaner_directories: Vec<String>,
    pub enable_window_manipulation: bool,
    pub fake_borderless_fullscreen: bool,
    pub enable_activity_tracking: bool,
    pub use_discord_rich_presence: bool,
    pub rich_presence_status_display: StatusDisplay,
    pub hide_rpc_buttons: bool,
    pub show_account_on_rich_presence: bool,
    pub show_server_details: bool,
    pub custom_integrations: Vec<CustomIntegration>,
    pub use_disable_app_patch: bool,

    pub optimizations: Optimizations,
    pub racing_wheel: crate::integrations::wheel::WheelSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            bootstrapper_title: crate::common::app::PROJECT_NAME.into(),
            language: "system".into(),
            theme: UiTheme::Dark,
            check_for_updates: true,
            confirm_launches: true,
            force_local_data: false,
            static_directory: false,
            background_updates_enabled: false,
            debug_disable_version_package_cleanup: false,

            roblox_title: "Roblox".into(),
            roblox_icon: IconPreset::Default,
            roblox_icon_custom_location: String::new(),
            bootstrapper_icon: IconPreset::Default,
            bootstrapper_icon_custom_location: String::new(),
            emoji_font: EmojiType::Default,
            allow_cookie_access: false,
            allow_discord_invites: false,
            enable_roblox_background_app: false,
            roblox_theme: RobloxTheme::Default,
            force_roblox_language: false,
            use_fast_flag_manager: true,
            channel: crate::roblox::deployment::DEFAULT_CHANNEL.into(),
            roblox_domain: crate::roblox::deployment::DEFAULT_ROBLOX_DOMAIN.into(),
            channel_change_mode: ChannelChangeMode::Automatic,
            distributor_type: DistributorType::Global,
            enable_better_matchmaking: false,
            enable_better_matchmaking_randomization: false,

            cleaner_options: CleanerOptions::TwoWeeks,
            cleaner_directories: vec![
                "RobloxCache".into(),
                "RobloxStudioCache".into(),
                "RobloxLogs".into(),
            ],
            enable_window_manipulation: false,
            fake_borderless_fullscreen: false,
            enable_activity_tracking: true,
            use_discord_rich_presence: true,
            rich_presence_status_display: StatusDisplay::Name,
            hide_rpc_buttons: true,
            show_account_on_rich_presence: false,
            show_server_details: false,
            custom_integrations: Vec::new(),
            use_disable_app_patch: false,

            optimizations: Optimizations::default(),
            racing_wheel: Default::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct WindowState {
    pub width: f32,
    pub height: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct State {
    pub test_mode_warning_shown: bool,
    pub ignore_outdated_channel: bool,
    pub watcher_running: bool,
    pub prompt_webview2_install: bool,
    pub last_page: Option<String>,
    pub force_reinstall: bool,
    pub settings_window: WindowState,
    pub saved_power_scheme: Option<String>,
    pub nvidia_applied: String,
    pub nvidia_backup: Option<Vec<(u32, Option<u32>)>>,
    pub mod_presets: BTreeMap<String, String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            test_mode_warning_shown: false,
            ignore_outdated_channel: false,
            watcher_running: false,
            prompt_webview2_install: true,
            last_page: None,
            force_reinstall: false,
            settings_window: WindowState::default(),
            saved_power_scheme: None,
            nvidia_applied: "off".into(),
            nvidia_backup: None,
            mod_presets: BTreeMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct AppState {
    pub version_guid: String,
    pub package_hashes: BTreeMap<String, String>,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct RobloxState {
    pub player: AppState,
    pub studio: AppState,
    pub mod_manifest: Vec<String>,
}

#[cfg(test)]
mod icon_preset_tests {
    use super::IconPreset;

    #[test]
    fn every_preset_icon_decodes() {
        for preset in IconPreset::ALL {
            if let Some(bytes) = preset.bytes() {
                let img = image::load_from_memory(bytes).expect("preset decodes");
                assert!(img.width() >= 64, "{preset:?}");
            }
        }
    }
}
