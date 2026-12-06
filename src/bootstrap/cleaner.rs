use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Result, bail};

use crate::common::app::{self, SETTINGS};
use crate::{common::paths, common::utilities};

const MAX_FILES: usize = 200;

pub fn directories() -> Vec<(&'static str, PathBuf)> {
    vec![
        ("RuststrapCache", paths::downloads()),
        ("RobloxLogs", paths::roblox_logs()),
        ("RobloxCache", paths::roblox_cache()),
        ("RobloxStudioCache", paths::roblox_studio_cache()),
    ]
}

pub const DIRECTORY_LABELS: &[(&str, &str)] = &[
    ("RuststrapCache", "Ruststrap package cache"),
    ("RobloxLogs", "Roblox logs"),
    ("RobloxCache", "Roblox cache (rbx-storage)"),
    ("RobloxStudioCache", "Roblox Studio cache"),
];

fn verify(file: &Path, threshold: SystemTime) -> Result<bool> {
    let Ok(meta) = std::fs::metadata(file) else {
        return Ok(false);
    };
    let created = meta
        .created()
        .or_else(|_| meta.modified())
        .unwrap_or(SystemTime::now());
    if created > threshold {
        return Ok(false);
    }
    let s = file.to_string_lossy();
    let base = paths::base().to_string_lossy().into_owned();
    if !s.contains("Roblox") && !s.contains(app::PROJECT_NAME) && !s.starts_with(&base) {
        bail!("{s} was in a disallowed directory");
    }
    if s.contains(r"\Windows\") {
        bail!("{s} was in the Windows directory");
    }
    Ok(true)
}

pub fn do_cleaning() {
    const IDENT: &str = "Cleaner::DoCleaning";
    let settings = SETTINGS.snapshot();
    let Some(days) = settings.cleaner_options.max_age_days() else {
        return;
    };
    let threshold = SystemTime::now() - Duration::from_secs(days as u64 * 86_400);
    log::info!("[{IDENT}] Cleaner has started");

    for (kind, folder) in directories() {
        if !settings.cleaner_directories.iter().any(|d| d == kind) {
            continue;
        }
        if !folder.is_dir() {
            continue;
        }
        let mut deleted = 0;
        for file in utilities::walk_files(&folder) {
            match verify(&file, threshold) {
                Ok(true) => {}
                Ok(false) => continue,
                Err(e) => {
                    log::warn!("[{IDENT}] {e}, skipping {kind}");
                    break;
                }
            }
            if deleted >= MAX_FILES {
                log::info!("[{IDENT}] Reached file threshold in {kind}");
                break;
            }
            if std::fs::remove_file(&file).is_ok() {
                deleted += 1;
            }
        }
        log::info!("[{IDENT}] Deleted {deleted} files from {kind}");
    }
}

pub fn total_size(kind: &str) -> u64 {
    directories()
        .into_iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, dir)| {
            utilities::walk_files(&dir)
                .iter()
                .filter_map(|f| f.metadata().ok())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}
