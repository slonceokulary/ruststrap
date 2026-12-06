use std::sync::RwLock;

use serde_json::{Map, Value};

use crate::common::paths;

pub const PRESET_FLAGS: &[(&str, &str)] = &[
    (
        "Rendering.ManualFullscreen",
        "FFlagHandleAltEnterFullscreenManually",
    ),
    ("Rendering.DisableScaling", "DFFlagDisableDPIScale"),
    ("Rendering.MSAA", "FIntDebugForceMSAASamples"),
    (
        "Rendering.FRMQualityOverride",
        "DFIntDebugFRMQualityLevelOverride",
    ),
    ("Rendering.Mode.D3D11", "FFlagDebugGraphicsPreferD3D11"),
    ("Rendering.Mode.Vulkan", "FFlagDebugGraphicsPreferVulkan"),
    ("Rendering.Mode.OpenGL", "FFlagDebugGraphicsPreferOpenGL"),
    ("Rendering.GraySky", "FFlagDebugSkyGray"),
    ("Rendering.PauseVoxelizer", "DFFlagDebugPauseVoxelizer"),
    ("UI.GrassMotion", "FIntGrassMovementReducedMotionFactor"),
    (
        "Rendering.TextureQuality.Enabled",
        "DFFlagTextureQualityOverrideEnabled",
    ),
    (
        "Rendering.TextureQuality.Level",
        "DFIntTextureQualityOverride",
    ),
    ("Rendering.Grass.Min", "FIntFRMMinGrassDistance"),
    ("Rendering.Grass.Max", "FIntFRMMaxGrassDistance"),
    (
        "Geometry.MeshLOD.Static",
        "DFIntCSGLevelOfDetailSwitchingDistanceStatic",
    ),
    (
        "Geometry.MeshLOD.L0",
        "DFIntCSGLevelOfDetailSwitchingDistance",
    ),
    (
        "Geometry.MeshLOD.L12",
        "DFIntCSGLevelOfDetailSwitchingDistanceL12",
    ),
    (
        "Geometry.MeshLOD.L23",
        "DFIntCSGLevelOfDetailSwitchingDistanceL23",
    ),
    (
        "Geometry.MeshLOD.L34",
        "DFIntCSGLevelOfDetailSwitchingDistanceL34",
    ),
];

pub const LOD_LEVELS: [&str; 4] = ["L0", "L12", "L23", "L34"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderingMode {
    Default,
    D3D11,
    Vulkan,
    OpenGL,
}

impl RenderingMode {
    pub const ALL: [RenderingMode; 4] = [Self::Default, Self::D3D11, Self::Vulkan, Self::OpenGL];
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Automatic",
            Self::D3D11 => "Direct3D 11",
            Self::Vulkan => "Vulkan",
            Self::OpenGL => "OpenGL",
        }
    }
    fn key(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::D3D11 => Some("D3D11"),
            Self::Vulkan => Some("Vulkan"),
            Self::OpenGL => Some("OpenGL"),
        }
    }
}

pub struct FastFlagManager {
    flags: RwLock<Map<String, Value>>,
    original: RwLock<Map<String, Value>>,
}

fn preset_flag(name: &str) -> Option<&'static str> {
    PRESET_FLAGS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
}

impl FastFlagManager {
    pub fn new() -> Self {
        Self {
            flags: RwLock::new(Map::new()),
            original: RwLock::new(Map::new()),
        }
    }

    pub fn file_location() -> std::path::PathBuf {
        paths::modifications().join(r"ClientSettings\ClientAppSettings.json")
    }

    pub fn all(&self) -> Map<String, Value> {
        self.flags.read().unwrap().clone()
    }

    pub fn replace_all(&self, map: Map<String, Value>) {
        *self.flags.write().unwrap() = map;
    }

    pub fn set_value(&self, key: &str, value: Option<String>) {
        let mut flags = self.flags.write().unwrap();
        match value {
            None => {
                flags.remove(key);
            }
            Some(v) => {
                flags.insert(key.to_string(), Value::String(v));
            }
        }
    }

    pub fn get_value(&self, key: &str) -> Option<String> {
        self.flags.read().unwrap().get(key).map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
    }

    pub fn set_preset(&self, prefix: &str, value: Option<String>) {
        for (name, flag) in PRESET_FLAGS {
            if name.starts_with(prefix) {
                self.set_value(flag, value.clone());
            }
        }
    }

    pub fn get_preset(&self, name: &str) -> Option<String> {
        preset_flag(name).and_then(|f| self.get_value(f))
    }

    pub fn rendering_mode(&self) -> RenderingMode {
        for mode in [
            RenderingMode::D3D11,
            RenderingMode::Vulkan,
            RenderingMode::OpenGL,
        ] {
            if self
                .get_preset(&format!("Rendering.Mode.{}", mode.key().unwrap()))
                .as_deref()
                == Some("True")
            {
                return mode;
            }
        }
        RenderingMode::Default
    }

    pub fn set_rendering_mode(&self, mode: RenderingMode) {
        for m in [
            RenderingMode::D3D11,
            RenderingMode::Vulkan,
            RenderingMode::OpenGL,
        ] {
            let value = (m == mode).then(|| "True".to_string());
            self.set_preset(&format!("Rendering.Mode.{}", m.key().unwrap()), value);
        }
    }

    pub fn mesh_quality(&self) -> Option<i32> {
        self.get_preset("Geometry.MeshLOD.Static")
            .and_then(|v| v.parse().ok())
    }

    pub fn set_mesh_quality(&self, quality: Option<i32>) {
        match quality {
            None => self.set_preset("Geometry.MeshLOD", None),
            Some(q) => {
                let clamped = q.clamp(0, LOD_LEVELS.len() as i32 - 1);
                for (i, level) in LOD_LEVELS.iter().enumerate() {
                    let lod = ((clamped - i as i32).clamp(0, 3) + 1) * 250;
                    self.set_preset(&format!("Geometry.MeshLOD.{level}"), Some(lod.to_string()));
                }
                self.set_preset("Geometry.MeshLOD.Static", Some(clamped.to_string()));
            }
        }
    }

    pub fn load(&self) {
        let map = std::fs::read_to_string(Self::file_location())
            .ok()
            .and_then(|t| {
                serde_json::from_str::<Map<String, Value>>(t.trim_start_matches('\u{feff}')).ok()
            })
            .unwrap_or_default();
        *self.flags.write().unwrap() = map.clone();
        *self.original.write().unwrap() = map;

        if self.get_preset("Rendering.ManualFullscreen").as_deref() != Some("False") {
            self.set_preset("Rendering.ManualFullscreen", Some("False".into()));
        }
    }

    pub fn save(&self) {
        let path = Self::file_location();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut map = self.flags.write().unwrap();
        for v in map.values_mut() {
            let normalised = match &*v {
                Value::String(_) => continue,
                Value::Bool(true) => "True".to_string(),
                Value::Bool(false) => "False".to_string(),
                other => other.to_string(),
            };
            *v = Value::String(normalised);
        }
        match serde_json::to_string_pretty(&*map) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&path, json) {
                    log::error!("[FastFlagManager::Save] {e}");
                }
            }
            Err(e) => log::error!("[FastFlagManager::Save] {e}"),
        }
        *self.original.write().unwrap() = map.clone();
    }
}

pub mod profiles {
    use serde_json::{Map, Value};

    use crate::common::paths;

    fn dir() -> std::path::PathBuf {
        paths::base().join("Profiles")
    }

    fn sanitize(name: &str) -> String {
        name.chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .collect::<String>()
            .trim()
            .to_string()
    }

    pub fn list() -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir())
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        e.path()
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                    })
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    pub fn save(name: &str, flags: &Map<String, Value>) -> Result<String, String> {
        let name = sanitize(name);
        if name.is_empty() {
            return Err("Give the profile a name first.".into());
        }
        std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(flags).map_err(|e| e.to_string())?;
        std::fs::write(dir().join(format!("{name}.json")), json).map_err(|e| e.to_string())?;
        Ok(name)
    }

    pub fn load(name: &str) -> Option<Map<String, Value>> {
        let text = std::fs::read_to_string(dir().join(format!("{}.json", sanitize(name)))).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn delete(name: &str) {
        let _ = std::fs::remove_file(dir().join(format!("{}.json", sanitize(name))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_quality_levels_match_original_formula() {
        let m = FastFlagManager::new();
        m.set_mesh_quality(Some(3));
        assert_eq!(
            m.get_value("DFIntCSGLevelOfDetailSwitchingDistance")
                .as_deref(),
            Some("1000")
        );
        assert_eq!(
            m.get_value("DFIntCSGLevelOfDetailSwitchingDistanceL12")
                .as_deref(),
            Some("750")
        );
        assert_eq!(
            m.get_value("DFIntCSGLevelOfDetailSwitchingDistanceL23")
                .as_deref(),
            Some("500")
        );
        assert_eq!(
            m.get_value("DFIntCSGLevelOfDetailSwitchingDistanceL34")
                .as_deref(),
            Some("250")
        );
        assert_eq!(m.mesh_quality(), Some(3));
        m.set_mesh_quality(None);
        assert_eq!(m.mesh_quality(), None);
        assert!(m.all().is_empty());
    }

    #[test]
    fn rendering_mode_is_exclusive() {
        let m = FastFlagManager::new();
        m.set_rendering_mode(RenderingMode::Vulkan);
        assert_eq!(m.rendering_mode(), RenderingMode::Vulkan);
        m.set_rendering_mode(RenderingMode::D3D11);
        assert_eq!(m.rendering_mode(), RenderingMode::D3D11);
        assert_eq!(m.get_value("FFlagDebugGraphicsPreferVulkan"), None);
    }
}
