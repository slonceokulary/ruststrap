use std::path::PathBuf;

use crate::common::app::STATE;
use crate::{common::paths, common::utilities};

pub type PresetFiles = &'static [(&'static str, &'static [u8])];

pub struct Preset {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub variants: &'static [(&'static str, PresetFiles)],
}

macro_rules! asset {
    ($p:literal) => {
        include_bytes!(concat!("../../assets/mods/", $p)) as &[u8]
    };
}

const EMPTY_MP3: &[u8] = asset!("Sounds/Empty.mp3");

pub const PRESETS: &[Preset] = &[
    Preset {
        key: "OldCharacterSounds",
        label: "Use old character sounds",
        description: "Brings back the classic walk, jump and get-up sounds and silences the newer ones.",
        variants: &[(
            "Enabled",
            &[
                (
                    r"content\sounds\action_footsteps_plastic.mp3",
                    asset!("Sounds/OldWalk.mp3"),
                ),
                (
                    r"content\sounds\action_jump.mp3",
                    asset!("Sounds/OldJump.mp3"),
                ),
                (
                    r"content\sounds\action_get_up.mp3",
                    asset!("Sounds/OldGetUp.mp3"),
                ),
                (r"content\sounds\action_falling.mp3", EMPTY_MP3),
                (r"content\sounds\action_jump_land.mp3", EMPTY_MP3),
                (r"content\sounds\action_swim.mp3", EMPTY_MP3),
                (r"content\sounds\impact_water.mp3", EMPTY_MP3),
            ],
        )],
    },
    Preset {
        key: "OldAvatarBackground",
        label: "Use old avatar editor background",
        description: "Restores the old avatar editor background.",
        variants: &[(
            "Enabled",
            &[(
                r"ExtraContent\places\Mobile.rbxl",
                asset!("OldAvatarBackground.rbxl"),
            )],
        )],
    },
    Preset {
        key: "CursorType",
        label: "Mouse cursor",
        description: "Choose between the modern cursor and two classic ones.",
        variants: &[
            (
                "From2006",
                &[
                    (
                        r"content\textures\Cursors\KeyboardMouse\ArrowCursor.png",
                        asset!("Cursor/From2006/ArrowCursor.png"),
                    ),
                    (
                        r"content\textures\Cursors\KeyboardMouse\ArrowFarCursor.png",
                        asset!("Cursor/From2006/ArrowFarCursor.png"),
                    ),
                ],
            ),
            (
                "From2013",
                &[
                    (
                        r"content\textures\Cursors\KeyboardMouse\ArrowCursor.png",
                        asset!("Cursor/From2013/ArrowCursor.png"),
                    ),
                    (
                        r"content\textures\Cursors\KeyboardMouse\ArrowFarCursor.png",
                        asset!("Cursor/From2013/ArrowFarCursor.png"),
                    ),
                ],
            ),
        ],
    },
];

fn target(rel: &str) -> PathBuf {
    paths::modifications().join(rel)
}

pub fn apply_presets() {
    let enabled = STATE.get().mod_presets.clone();
    for preset in PRESETS {
        let selected = enabled.get(preset.key);
        for (variant, files) in preset.variants {
            let active = selected.map(String::as_str) == Some(*variant);
            for (rel, bytes) in *files {
                let path = target(rel);
                if active {
                    let current = std::fs::read(&path).ok();
                    if current.as_deref() != Some(*bytes) {
                        if let Some(parent) = path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        if let Err(e) = std::fs::write(&path, bytes) {
                            log::warn!("[ModPresets] Failed to write {rel}: {e}");
                        }
                    }
                } else if std::fs::read(&path).ok().as_deref() == Some(*bytes) {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
    }
}

const FONT_HEADERS: [[u8; 4]; 3] = [
    [0x00, 0x01, 0x00, 0x00],
    [0x4F, 0x54, 0x54, 0x4F],
    [0x74, 0x74, 0x63, 0x66],
];

pub fn set_custom_font(source: &std::path::Path) -> Result<(), String> {
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    if bytes.len() < 4 || !FONT_HEADERS.iter().any(|h| bytes[..4] == *h) {
        return Err("That file isn't a valid TTF, OTF or TTC font.".into());
    }
    let dest = paths::custom_font();
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    utilities::assert_not_read_only(&dest);
    std::fs::write(&dest, bytes).map_err(|e| e.to_string())
}

pub fn remove_custom_font() {
    let _ = std::fs::remove_file(paths::custom_font());
    let _ = std::fs::remove_dir_all(paths::modifications().join(r"content\fonts\families"));
}

fn emoji_path() -> PathBuf {
    paths::modifications().join(r"content\fonts\TwemojiMozilla.ttf")
}

pub fn apply_emoji(kind: crate::common::settings::EmojiType) -> Result<(), String> {
    use crate::common::settings::EmojiType;
    let path = emoji_path();
    let current = utilities::md5_file(&path).ok();
    let known = EmojiType::ALL
        .iter()
        .filter_map(|e| e.file())
        .any(|(_, hash)| current.as_deref() == Some(hash));

    let Some((file, hash)) = kind.file() else {
        if known {
            utilities::assert_not_read_only(&path);
            let _ = std::fs::remove_file(&path);
        }
        return Ok(());
    };
    if current.as_deref() == Some(hash) {
        return Ok(());
    }
    let url = format!(
        "https://github.com/bloxstraplabs/rbxcustom-fontemojis/releases/download/my-phone-is-78-percent/{file}"
    );
    let response = crate::common::http::DOWNLOAD_AGENT
        .get(&url)
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut response
            .into_body()
            .into_with_config()
            .limit(64 << 20)
            .reader(),
        &mut bytes,
    )
    .map_err(|e| e.to_string())?;
    if utilities::hex(&<md5::Md5 as md5::Digest>::digest(&bytes)) != hash {
        return Err("The downloaded emoji font didn't match its checksum.".into());
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    utilities::assert_not_read_only(&path);
    std::fs::write(&path, bytes).map_err(|e| e.to_string())
}
