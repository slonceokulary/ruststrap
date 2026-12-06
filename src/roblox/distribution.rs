use std::path::PathBuf;

use crate::common::app::{self, ROBLOX_STATE, SETTINGS};
use crate::common::paths;
use crate::common::settings::{AppState, DistributorType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryKind {
    Player,
    Studio,
}

#[derive(Clone, Copy, Debug)]
pub struct AppData {
    pub kind: BinaryKind,
    distributor: DistributorType,
}

impl AppData {
    pub fn product_name(&self) -> &'static str {
        match (self.kind, self.distributor) {
            (BinaryKind::Player, DistributorType::VngGames) => "Roblox VNG",
            (BinaryKind::Player, _) => "Roblox",
            (BinaryKind::Studio, _) => "Roblox Studio",
        }
    }

    pub fn binary_type(&self) -> &'static str {
        match self.kind {
            BinaryKind::Player => "WindowsPlayer",
            BinaryKind::Studio => "WindowsStudio64",
        }
    }

    pub fn registry_name(&self) -> &'static str {
        match self.kind {
            BinaryKind::Player => "RobloxPlayer",
            BinaryKind::Studio => "RobloxStudio",
        }
    }

    pub fn executable_name(&self) -> &'static str {
        match self.kind {
            BinaryKind::Player => app::ROBLOX_PLAYER_APP_NAME,
            BinaryKind::Studio => app::ROBLOX_STUDIO_APP_NAME,
        }
    }

    pub fn app_data_directory(&self) -> PathBuf {
        match (self.kind, self.distributor) {
            (BinaryKind::Player, DistributorType::VngGames) => {
                paths::local_app_data().join("RobloxPCVNG")
            }
            _ => paths::local_app_data().join("Roblox"),
        }
    }

    pub fn cdn_extension(&self) -> &'static str {
        match (self.kind, self.distributor) {
            (BinaryKind::Player, DistributorType::VngGames) => "/vng",
            _ => "",
        }
    }

    pub fn supports_custom_deployments(&self) -> bool {
        !(self.kind == BinaryKind::Player && self.distributor == DistributorType::VngGames)
    }

    pub fn state(&self) -> AppState {
        let state = ROBLOX_STATE.get();
        match self.kind {
            BinaryKind::Player => state.player.clone(),
            BinaryKind::Studio => state.studio.clone(),
        }
    }

    pub fn update_state(&self, f: impl FnOnce(&mut AppState)) {
        let mut state = ROBLOX_STATE.write();
        match self.kind {
            BinaryKind::Player => f(&mut state.player),
            BinaryKind::Studio => f(&mut state.studio),
        }
    }

    pub fn static_directory(&self) -> PathBuf {
        paths::versions().join(self.binary_type())
    }

    pub fn dynamic_directory(&self) -> PathBuf {
        paths::versions().join(self.state().version_guid)
    }

    pub fn directory(&self) -> PathBuf {
        if SETTINGS.get().static_directory {
            self.static_directory()
        } else {
            self.dynamic_directory()
        }
    }

    pub fn executable_path(&self) -> PathBuf {
        self.directory().join(self.executable_name())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Distribution {
    pub kind: DistributorType,
}

impl Distribution {
    pub fn roblox_domain(&self) -> &'static str {
        match self.kind {
            DistributorType::Global => "roblox.com",
            DistributorType::VngGames => "robloxapp.vnggames.com",
        }
    }

    pub fn cdn_urls(&self) -> &'static [(&'static str, u64)] {
        &[
            ("https://setup.rbxcdn.com", 0),
            ("https://setup-aws.rbxcdn.com", 2),
            ("https://setup-ak.rbxcdn.com", 2),
            ("https://s3.amazonaws.com/setup.roblox.com", 4),
        ]
    }

    pub fn player(&self) -> AppData {
        AppData {
            kind: BinaryKind::Player,
            distributor: self.kind,
        }
    }

    pub fn app_data(&self, kind: BinaryKind) -> AppData {
        AppData {
            kind,
            distributor: self.kind,
        }
    }

    pub fn label(kind: DistributorType) -> &'static str {
        match kind {
            DistributorType::Global => "Global (Default)",
            DistributorType::VngGames => "VNG (Việt Nam)",
        }
    }
}

pub fn current() -> Distribution {
    Distribution {
        kind: SETTINGS.get().distributor_type,
    }
}

pub fn set(kind: DistributorType) {
    let mut s = SETTINGS.write();
    s.distributor_type = kind;
    s.roblox_domain = Distribution { kind }.roblox_domain().to_string();
}
