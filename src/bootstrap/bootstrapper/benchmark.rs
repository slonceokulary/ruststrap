use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;

use super::{Bootstrapper, Progress, ReuseSource, package_index_dir};
use crate::common::launch_settings::{LaunchMode, LaunchSettings};
use crate::roblox::deployment::{self, DEPLOYMENT};
use crate::roblox::manifest::{Package, parse_package_manifest};
use crate::{common::paths, common::utilities};

const USUALLY_CHANGED: [&str; 3] = [
    "RobloxApp.zip",
    "shaders.zip",
    "extracontent-luapackages.zip",
];
const RUNS: usize = 3;

fn dir_size(dir: &Path) -> u64 {
    utilities::walk_files(dir)
        .iter()
        .filter_map(|f| f.metadata().ok())
        .map(|m| m.len())
        .sum()
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

pub fn run(dir: PathBuf) -> Result<PathBuf> {
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    paths::initialize(dir.clone());
    std::fs::create_dir_all(paths::downloads())?;
    std::fs::create_dir_all(paths::versions())?;
    std::fs::create_dir_all(package_index_dir())?;

    DEPLOYMENT.initialize_connectivity()?;
    let info = DEPLOYMENT.get_info(Some(deployment::DEFAULT_CHANNEL), false)?;
    let manifest =
        parse_package_manifest(&DEPLOYMENT.get_package_manifest("", &info.version_guid)?)?;
    let map = crate::roblox::remote_data::PackageMaps::default().for_binary(false);
    let ignored = crate::roblox::remote_data::RemoteData::default().ignored_packages;
    let mut packages: Vec<Package> = manifest
        .iter()
        .filter(|p| {
            map.contains_key(&p.name)
                && !ignored.contains(&p.name)
                && p.name != "WebView2RuntimeInstaller.zip"
        })
        .cloned()
        .collect();
    packages.sort_by_key(|p| std::cmp::Reverse(p.packed_size));
    let packed: u64 = packages.iter().map(|p| p.packed_size).sum();
    let unpacked: u64 = packages.iter().map(|p| p.size).sum();

    let make = |folder: &str| {
        let progress = Arc::new(Mutex::new(Progress::default()));
        let mut bs = Bootstrapper::new(LaunchSettings::default(), LaunchMode::Player, progress);
        bs.latest_version_guid = info.version_guid.clone();
        bs.latest_version_directory = paths::versions().join(folder);
        bs.package_map = map.clone();
        bs.manifest = manifest.clone();
        bs
    };
    let timed = |folder: &str, threads: usize, reuse: Option<&ReuseSource>| -> Result<(f64, u64)> {
        let bs = make(folder);
        let _ = std::fs::remove_dir_all(&bs.latest_version_directory);
        std::fs::create_dir_all(&bs.latest_version_directory)?;
        let start = Instant::now();
        let reused = bs.process_packages(packages.clone(), threads, reuse)?;
        Ok((start.elapsed().as_secs_f64(), reused))
    };

    let (cold, _) = timed("version-base", 8, None)?;
    let base_dir = paths::versions().join("version-base");
    let installed_bytes = dir_size(&base_dir);

    let source = ReuseSource {
        dir: base_dir.clone(),
        hashes: packages
            .iter()
            .map(|p| {
                let sig = if USUALLY_CHANGED.contains(&p.name.as_str()) {
                    "changed".into()
                } else {
                    p.signature.clone()
                };
                (p.name.clone(), sig)
            })
            .collect(),
        modded: Default::default(),
    };
    let changed_bytes: u64 = packages
        .iter()
        .filter(|p| USUALLY_CHANGED.contains(&p.name.as_str()))
        .map(|p| p.size)
        .sum();

    let mut fish = Vec::new();
    let mut rust_plain = Vec::new();
    let mut rust_reuse = Vec::new();
    let mut reused_count = 0;
    for _ in 0..RUNS {
        fish.push(timed("version-fishstrap-method", 5, None)?.0);
        rust_plain.push(timed("version-ruststrap-noreuse", 8, None)?.0);
        let (t, n) = timed("version-ruststrap-reuse", 8, Some(&source))?;
        rust_reuse.push(t);
        reused_count = n;
    }
    let (fish, rust_plain, rust_reuse) = (median(fish), median(rust_plain), median(rust_reuse));

    let mb = |b: u64| b as f64 / 1_048_576.0;
    let mut out = String::new();
    writeln!(out, "# Ruststrap install benchmark\n")?;
    writeln!(
        out,
        "- Roblox version: `{}` ({})",
        info.version, info.version_guid
    )?;
    writeln!(
        out,
        "- Packages: {} ({:.0} MB download, {:.0} MB installed)",
        packages.len(),
        mb(packed),
        mb(unpacked)
    )?;
    writeln!(
        out,
        "- CPU threads: {}",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0)
    )?;
    writeln!(
        out,
        "- Update scenarios: median of {RUNS} runs; changed packages: {}\n",
        USUALLY_CHANGED.join(", ")
    )?;
    writeln!(out, "| Scenario | Time | Data written to disk |")?;
    writeln!(out, "| --- | ---: | ---: |")?;
    writeln!(
        out,
        "| Cold install (download + verify + extract) | {cold:.2} s | {:.0} MB |",
        mb(installed_bytes)
    )?;
    writeln!(
        out,
        "| Update, Fishstrap method (re-extract all, 5 workers) | {fish:.2} s | {:.0} MB |",
        mb(installed_bytes)
    )?;
    writeln!(
        out,
        "| Update, Ruststrap without reuse (8 workers) | {rust_plain:.2} s | {:.0} MB |",
        mb(installed_bytes)
    )?;
    writeln!(
        out,
        "| Update, Ruststrap with reuse ({reused_count} packages linked) | {rust_reuse:.2} s | {:.0} MB |",
        mb(changed_bytes)
    )?;
    writeln!(
        out,
        "\nUpdate speed-up vs Fishstrap method: **{:.1}x**",
        fish / rust_reuse.max(0.001)
    )?;

    let report = dir.join("benchmark.md");
    std::fs::write(&report, &out)?;
    let _ = std::fs::remove_dir_all(paths::versions());
    let _ = std::fs::remove_dir_all(paths::downloads());
    let _ = std::fs::remove_dir_all(package_index_dir());
    Ok(report)
}
