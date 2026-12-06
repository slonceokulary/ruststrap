use std::path::PathBuf;
use std::sync::RwLock;

use regex::Regex;

use crate::common::paths;

const TEMPLATE: &str = include_str!("../../assets/GlobalBasicSettings_Template.xml");

pub const PRESETS: &[(&str, &str, &str)] = &[
    ("Rendering.FramerateCap", "int", "FramerateCap"),
    ("Rendering.SavedQualityLevel", "token", "SavedQualityLevel"),
    ("User.MouseSensitivity", "float", "MouseSensitivity"),
    ("User.VREnabled", "bool", "VREnabled"),
    ("UI.Transparency", "float", "PreferredTransparency"),
    ("UI.ReducedMotion", "bool", "ReducedMotion"),
    ("UI.FontSize", "token", "PreferredTextSize"),
];

pub struct GlobalSettings {
    doc: RwLock<Option<String>>,
}

pub static GLOBAL_SETTINGS: GlobalSettings = GlobalSettings {
    doc: RwLock::new(None),
};

fn element_regex(kind: &str, name: &str) -> Regex {
    Regex::new(&format!(
        r#"(<{kind}\s+name="{}"\s*>)([^<]*)(</{kind}>)"#,
        regex::escape(name)
    ))
    .unwrap()
}

fn lookup(preset: &str) -> Option<(&'static str, &'static str)> {
    PRESETS
        .iter()
        .find(|(p, _, _)| *p == preset)
        .map(|(_, k, n)| (*k, *n))
}

pub fn get_in(doc: &str, preset: &str) -> Option<String> {
    let (kind, name) = lookup(preset)?;
    element_regex(kind, name)
        .captures(doc)
        .map(|c| c[2].to_string())
}

pub fn set_in(doc: &str, preset: &str, value: &str) -> String {
    let Some((kind, name)) = lookup(preset) else {
        return doc.to_string();
    };
    element_regex(kind, name)
        .replace(doc, |c: &regex::Captures| {
            format!("{}{}{}", &c[1], value, &c[3])
        })
        .into_owned()
}

impl GlobalSettings {
    pub fn file_location() -> PathBuf {
        paths::roblox().join("GlobalBasicSettings_13.xml")
    }

    pub fn load(&self) {
        let path = Self::file_location();
        if !path.exists() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, TEMPLATE);
        }
        *self.doc.write().unwrap() = std::fs::read_to_string(&path).ok();
    }

    pub fn loaded(&self) -> bool {
        self.doc.read().unwrap().is_some()
    }

    pub fn get(&self, preset: &str) -> Option<String> {
        self.doc
            .read()
            .unwrap()
            .as_deref()
            .and_then(|d| get_in(d, preset))
    }

    pub fn set(&self, preset: &str, value: impl ToString) {
        let mut doc = self.doc.write().unwrap();
        if let Some(d) = doc.as_mut() {
            *d = set_in(d, preset, &value.to_string());
        }
    }

    pub fn read_only(&self) -> bool {
        std::fs::metadata(Self::file_location()).is_ok_and(|m| m.permissions().readonly())
    }

    pub fn set_read_only(&self, read_only: bool) {
        let path = Self::file_location();
        if let Ok(meta) = std::fs::metadata(&path) {
            let mut perms = meta.permissions();
            perms.set_readonly(read_only);
            if let Err(e) = std::fs::set_permissions(&path, perms) {
                log::warn!("[GBSEditor::SetReadOnly] {e}");
            }
        }
    }

    pub fn save(&self) {
        let Some(doc) = self.doc.read().unwrap().clone() else {
            return;
        };
        let path = Self::file_location();
        let was_read_only = self.read_only();
        if was_read_only {
            self.set_read_only(false);
        }
        if let Err(e) = std::fs::write(&path, doc) {
            log::error!("[GBSEditor::Save] Failed to write {}: {e}", path.display());
        }
        if was_read_only {
            self.set_read_only(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_roundtrip() {
        let doc = set_in(TEMPLATE, "Rendering.FramerateCap", "240");
        assert_eq!(
            get_in(&doc, "Rendering.FramerateCap").as_deref(),
            Some("240")
        );
        let doc = set_in(&doc, "Rendering.SavedQualityLevel", "1");
        assert_eq!(
            get_in(&doc, "Rendering.SavedQualityLevel").as_deref(),
            Some("1")
        );
        assert_eq!(
            get_in(&doc, "User.MouseSensitivity"),
            get_in(TEMPLATE, "User.MouseSensitivity")
        );
        assert!(doc.contains(r#"<int name="FramerateCap">240</int>"#));
        assert_eq!(doc.lines().count(), TEMPLATE.lines().count());
    }

    #[test]
    fn unknown_preset_is_noop() {
        assert_eq!(set_in("<x/>", "Nope", "1"), "<x/>");
        assert_eq!(get_in("<x/>", "Nope"), None);
    }
}
