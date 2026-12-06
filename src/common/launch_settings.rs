#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LaunchMode {
    #[default]
    None,
    Unknown,
    Player,
    Studio,
    StudioAuth,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaunchFlag {
    pub active: bool,
    pub data: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct LaunchSettings {
    pub menu: LaunchFlag,
    pub watcher: LaunchFlag,
    pub background_updater: LaunchFlag,
    pub quiet: LaunchFlag,
    pub uninstall: LaunchFlag,
    pub no_launch: LaunchFlag,
    pub test_mode: LaunchFlag,
    pub upgrade: LaunchFlag,
    pub player: LaunchFlag,
    pub studio: LaunchFlag,
    pub version: LaunchFlag,
    pub channel: LaunchFlag,
    pub force: LaunchFlag,
    pub benchmark: LaunchFlag,
    pub discord_join: LaunchFlag,

    pub roblox_launch_mode: LaunchMode,
    pub roblox_launch_args: String,
    pub args: Vec<String>,
}

impl LaunchSettings {
    fn flag_mut(&mut self, identifier: &str) -> Option<&mut LaunchFlag> {
        Some(match identifier {
            "preferences" | "menu" | "settings" => &mut self.menu,
            "watcher" => &mut self.watcher,
            "backgroundupdater" => &mut self.background_updater,
            "quiet" => &mut self.quiet,
            "uninstall" => &mut self.uninstall,
            "nolaunch" => &mut self.no_launch,
            "testmode" => &mut self.test_mode,
            "upgrade" => &mut self.upgrade,
            "player" => &mut self.player,
            "studio" => &mut self.studio,
            "version" => &mut self.version,
            "channel" => &mut self.channel,
            "force" => &mut self.force,
            "benchmark" => &mut self.benchmark,
            "discordjoin" => &mut self.discord_join,
            _ => return None,
        })
    }

    pub fn bypass_update_check(&self) -> bool {
        self.uninstall.active || self.watcher.active || self.discord_join.active
    }

    pub fn parse(args: Vec<String>) -> Self {
        const IDENT: &str = "LaunchSettings::LaunchSettings";

        let mut s = LaunchSettings {
            args: args.clone(),
            ..Default::default()
        };
        let mut start = 0;

        if let Some(first) = args.first() {
            let lower = first.to_ascii_lowercase();
            if lower.starts_with("roblox:") || lower.starts_with("roblox-player:") {
                log::info!("[{IDENT}] Got Roblox player argument");
                s.roblox_launch_mode = LaunchMode::Player;
                s.roblox_launch_args = first.clone();
                start = 1;
            } else if first.starts_with("version-") {
                log::info!("[{IDENT}] Got version argument");
                s.version = LaunchFlag {
                    active: true,
                    data: Some(first.clone()),
                };
                start = 1;
            }
        }

        let mut i = start;
        while i < args.len() {
            let arg = &args[i];
            let Some(identifier) = arg.strip_prefix('-') else {
                log::info!("[{IDENT}] Invalid argument: {arg}");
                i += 1;
                continue;
            };
            let next = args.get(i + 1).filter(|n| !n.starts_with('-')).cloned();

            let Some(flag) = s.flag_mut(identifier) else {
                log::info!("[{IDENT}] Unknown argument: {identifier}");
                i += 1;
                continue;
            };
            if flag.active {
                log::info!("[{IDENT}] Tried to set {identifier} flag twice");
                i += 1;
                continue;
            }
            flag.active = true;
            if let Some(data) = next {
                flag.data = Some(data);
                i += 1;
            }
            i += 1;
        }

        if s.version.active {
            s.roblox_launch_mode = LaunchMode::Unknown;
        }

        if s.player.active {
            s.roblox_launch_mode = LaunchMode::Player;
            if let Some(data) = s.player.data.clone().filter(|d| !d.is_empty()) {
                s.roblox_launch_args = data;
            }
        } else if s.studio.active {
            s.roblox_launch_mode = LaunchMode::Studio;
            if let Some(data) = s.studio.data.clone().filter(|d| !d.is_empty()) {
                if data.starts_with("roblox-studio:") {
                    s.roblox_launch_args = data;
                } else if data.starts_with("roblox-studio-auth:") {
                    s.roblox_launch_mode = LaunchMode::StudioAuth;
                    s.roblox_launch_args = data;
                } else {
                    s.roblox_launch_args = format!("-task EditFile -localPlaceFile \"{data}\"");
                }
            }
        }

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> LaunchSettings {
        LaunchSettings::parse(args.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn roblox_uri_first_arg() {
        let s = parse(&["roblox-player:1+launchmode:play"]);
        assert_eq!(s.roblox_launch_mode, LaunchMode::Player);
        assert_eq!(s.roblox_launch_args, "roblox-player:1+launchmode:play");
    }

    #[test]
    fn player_flag_with_data() {
        let s = parse(&["-player", "roblox-player:abc", "-quiet"]);
        assert_eq!(s.roblox_launch_mode, LaunchMode::Player);
        assert_eq!(s.roblox_launch_args, "roblox-player:abc");
        assert!(s.quiet.active);
    }

    #[test]
    fn aliases_and_duplicates() {
        let s = parse(&["-settings", "-menu"]);
        assert!(s.menu.active);
        assert_eq!(s.menu.data, None);
    }

    #[test]
    fn studio_variants() {
        assert_eq!(
            parse(&["-studio", "roblox-studio-auth:x"]).roblox_launch_mode,
            LaunchMode::StudioAuth
        );
        let local = parse(&["-studio", r"C:\place.rbxl"]);
        assert_eq!(local.roblox_launch_mode, LaunchMode::Studio);
        assert_eq!(
            local.roblox_launch_args,
            r#"-task EditFile -localPlaceFile "C:\place.rbxl""#
        );
    }

    #[test]
    fn version_argument() {
        let s = parse(&["version-abcdef"]);
        assert_eq!(s.roblox_launch_mode, LaunchMode::Unknown);
        assert_eq!(s.version.data.as_deref(), Some("version-abcdef"));
    }

    #[test]
    fn unknown_and_invalid_ignored() {
        let s = parse(&["garbage", "-nope", "-quiet"]);
        assert!(s.quiet.active);
        assert_eq!(s.roblox_launch_mode, LaunchMode::None);
    }
}
