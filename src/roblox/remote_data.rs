use std::collections::BTreeMap;
use std::sync::RwLock;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::common::app::{self, SETTINGS};
use crate::{common::http, common::paths};

fn map(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PackageMaps {
    #[serde(default = "PackageMaps::default_common")]
    pub common: BTreeMap<String, String>,
    #[serde(default = "PackageMaps::default_player")]
    pub player: BTreeMap<String, String>,
    #[serde(default = "PackageMaps::default_studio")]
    pub studio: BTreeMap<String, String>,
}

impl PackageMaps {
    fn default_common() -> BTreeMap<String, String> {
        map(&[
            ("Libraries.zip", r""),
            ("redist.zip", r""),
            ("shaders.zip", r"shaders\"),
            ("ssl.zip", r"ssl\"),
            ("WebView2.zip", r""),
            ("WebView2RuntimeInstaller.zip", r"WebView2RuntimeInstaller\"),
            ("content-avatar.zip", r"content\avatar\"),
            ("content-configs.zip", r"content\configs\"),
            ("content-fonts.zip", r"content\fonts\"),
            ("content-sky.zip", r"content\sky\"),
            ("content-sounds.zip", r"content\sounds\"),
            ("content-textures2.zip", r"content\textures\"),
            ("content-models.zip", r"content\models\"),
            ("content-textures3.zip", r"PlatformContent\pc\textures\"),
            ("content-terrain.zip", r"PlatformContent\pc\terrain\"),
            ("content-platform-fonts.zip", r"PlatformContent\pc\fonts\"),
            (
                "content-platform-dictionaries.zip",
                r"PlatformContent\pc\shared_compression_dictionaries\",
            ),
            ("extracontent-luapackages.zip", r"ExtraContent\LuaPackages\"),
            (
                "extracontent-translations.zip",
                r"ExtraContent\translations\",
            ),
            ("extracontent-models.zip", r"ExtraContent\models\"),
            ("extracontent-textures.zip", r"ExtraContent\textures\"),
            ("extracontent-places.zip", r"ExtraContent\places\"),
        ])
    }

    fn default_player() -> BTreeMap<String, String> {
        map(&[("RobloxApp.zip", r"")])
    }

    fn default_studio() -> BTreeMap<String, String> {
        map(&[
            ("RobloxStudio.zip", r""),
            ("LibrariesQt5.zip", r""),
            (
                "content-studio_svg_textures.zip",
                r"content\studio_svg_textures\",
            ),
            ("content-qt_translations.zip", r"content\qt_translations\"),
            ("content-api-docs.zip", r"content\api_docs\"),
            ("extracontent-scripts.zip", r"ExtraContent\scripts\"),
            ("studiocontent-models.zip", r"StudioContent\models\"),
            ("studiocontent-textures.zip", r"StudioContent\textures\"),
            ("BuiltInPlugins.zip", r"BuiltInPlugins\"),
            ("BuiltInStandalonePlugins.zip", r"BuiltInStandalonePlugins\"),
            ("ApplicationConfig.zip", r"ApplicationConfig\"),
            ("Plugins.zip", r"Plugins\"),
            ("Qml.zip", r"Qml\"),
            ("StudioFonts.zip", r"StudioFonts\"),
            ("RibbonConfig.zip", r"RibbonConfig\"),
        ])
    }

    pub fn for_binary(&self, studio: bool) -> BTreeMap<String, String> {
        let mut out = self.common.clone();
        let specific = if studio { &self.studio } else { &self.player };
        out.extend(specific.iter().map(|(k, v)| (k.clone(), v.clone())));
        out
    }
}

impl Default for PackageMaps {
    fn default() -> Self {
        Self {
            common: Self::default_common(),
            player: Self::default_player(),
            studio: Self::default_studio(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoteData {
    pub alert_enabled: bool,
    pub alert_content: String,
    pub kill_flags: bool,
    pub package_maps: PackageMaps,
    pub ignored_packages: Vec<String>,
}

impl Default for RemoteData {
    fn default() -> Self {
        Self {
            alert_enabled: false,
            alert_content: String::new(),
            kill_flags: false,
            package_maps: PackageMaps::default(),
            ignored_packages: vec!["RobloxPlayerInstaller.exe".into()],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadState {
    Unknown,
    Successful,
    Failed,
}

pub struct RemoteDataManager {
    data: RwLock<RemoteData>,
    state: RwLock<LoadState>,
}

impl RemoteDataManager {
    pub fn new() -> Self {
        Self {
            data: RwLock::new(RemoteData::default()),
            state: RwLock::new(LoadState::Unknown),
        }
    }

    pub fn get(&self) -> RemoteData {
        self.data.read().unwrap().clone()
    }

    pub fn state(&self) -> LoadState {
        *self.state.read().unwrap()
    }

    fn local_path() -> std::path::PathBuf {
        paths::base().join("Data.json")
    }

    fn load_local(&self) {
        if let Ok(text) = std::fs::read_to_string(Self::local_path())
            && let Ok(data) = serde_json::from_str::<RemoteData>(&text)
        {
            *self.data.write().unwrap() = data;
        }
    }

    pub fn load(&self) {
        const IDENT: &str = "RemoteDataManager::LoadData";

        if SETTINGS.get().force_local_data {
            log::info!("[{IDENT}] Force loading local data");
            self.load_local();
            *self.state.write().unwrap() = LoadState::Successful;
            return;
        }

        match http::get_json::<RemoteData>(app::PROJECT_REMOTE_DATA_LINK) {
            Ok(data) => {
                if let Ok(json) = serde_json::to_string_pretty(&data) {
                    let _ = std::fs::write(Self::local_path(), json);
                }
                *self.data.write().unwrap() = data;
                *self.state.write().unwrap() = LoadState::Successful;
                log::info!("[{IDENT}] Remote data loaded");
            }
            Err(e) => {
                log::warn!("[{IDENT}] Could not load remote data ({e}), loading local data");
                self.load_local();
                *self.state.write().unwrap() = LoadState::Failed;
            }
        }
    }

    pub fn wait_until_fetched(&self) {
        let start = Instant::now();
        while self.state() == LoadState::Unknown && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
