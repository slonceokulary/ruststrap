use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use base64::Engine;
use md5::{Digest, Md5};
use regex::Regex;

use crate::common::app::{self, ErrorCode, REMOTE_DATA, ROBLOX_STATE, SETTINGS, STATE};
use crate::common::launch_settings::{LaunchMode, LaunchSettings};
use crate::common::settings::ChannelChangeMode;
use crate::integrations::watcher::WatcherData;
use crate::platform::win::{self, MessageLevel, NamedMutex};
use crate::roblox::deployment::{self, DEPLOYMENT, InvalidChannelError};
use crate::roblox::distribution::{self, AppData, BinaryKind};
use crate::roblox::game_join::{self, GameJoinData, GameJoinType};
use crate::roblox::manifest::{Package, parse_package_manifest};
use crate::{
    bootstrap::mods, bootstrap::updater, common::paths, common::utilities,
    integrations::matchmaking, performance::optimizer, platform::registry, roblox::roblox_storage,
};

pub mod benchmark;

const APP_SETTINGS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Settings>\r\n\t<ContentFolder>content</ContentFolder>\r\n\t<BaseUrl>http://www.roblox.com</BaseUrl>\r\n</Settings>\r\n";

#[derive(Clone, Debug)]
pub struct Progress {
    pub message: String,
    pub value: Option<f32>,
    pub cancel_enabled: bool,
    pub finished: bool,
    pub error: Option<String>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            message: "Starting...".into(),
            value: None,
            cancel_enabled: false,
            finished: false,
            error: None,
        }
    }
}

pub type SharedProgress = Arc<Mutex<Progress>>;

pub struct Bootstrapper {
    launch: LaunchSettings,
    launch_mode: LaunchMode,
    launch_command_line: String,
    app_data: AppData,
    package_map: BTreeMap<String, String>,

    latest_version_guid: String,
    latest_version: Option<String>,
    latest_version_directory: PathBuf,
    manifest: Vec<Package>,
    join_data: GameJoinData,

    progress: SharedProgress,
    pub cancel: Arc<AtomicBool>,
    is_installing: AtomicBool,
    app_pid: AtomicU64,

    total_downloaded: AtomicU64,
    total_packed: AtomicU64,
    extraction_ok: AtomicBool,
    no_connection: bool,

    pub mutex_name: String,
    pub quit_if_mutex_exists: bool,
}

#[derive(Clone)]
pub struct CancelHandle {
    cancel: Arc<AtomicBool>,
    installing: Arc<AtomicBool>,
    pid: Arc<AtomicU64>,
    directory: Arc<Mutex<Option<(PathBuf, bool)>>>,
}

impl Bootstrapper {
    pub fn new(launch: LaunchSettings, launch_mode: LaunchMode, progress: SharedProgress) -> Self {
        let kind = if matches!(launch_mode, LaunchMode::Studio | LaunchMode::StudioAuth) {
            BinaryKind::Studio
        } else {
            BinaryKind::Player
        };
        let app_data = distribution::current().app_data(kind);
        *DEPLOYMENT.binary_type.write().unwrap() = app_data.binary_type().to_string();

        Self {
            launch_command_line: launch.roblox_launch_args.clone(),
            launch,
            launch_mode,
            app_data,
            package_map: BTreeMap::new(),
            latest_version_guid: String::new(),
            latest_version: None,
            latest_version_directory: PathBuf::new(),
            manifest: Vec::new(),
            join_data: GameJoinData::default(),
            progress,
            cancel: Arc::new(AtomicBool::new(false)),
            is_installing: AtomicBool::new(false),
            app_pid: AtomicU64::new(0),
            total_downloaded: AtomicU64::new(0),
            total_packed: AtomicU64::new(0),
            extraction_ok: AtomicBool::new(true),
            no_connection: false,
            mutex_name: format!("{}-Bootstrapper", app::PROJECT_NAME),
            quit_if_mutex_exists: false,
        }
    }

    fn is_studio_launch(&self) -> bool {
        self.launch_mode != LaunchMode::Player
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn must_upgrade(&self) -> bool {
        self.launch.force.active
            || STATE.get().force_reinstall
            || self.app_data.state().version_guid.is_empty()
            || !self.app_data.executable_path().exists()
    }

    fn set_status(&self, message: &str) {
        let message =
            crate::ui::i18n::tr(message).replace("{product}", self.app_data.product_name());
        log::info!("[Bootstrapper::SetStatus] {message}");
        self.progress.lock().unwrap().message = message;
    }

    fn set_progress(&self, value: Option<f32>) {
        self.progress.lock().unwrap().value = value;
    }

    fn set_cancel_enabled(&self, enabled: bool) {
        self.progress.lock().unwrap().cancel_enabled = enabled;
    }

    fn update_download_progress(&self) {
        let done = self.total_downloaded.load(Ordering::Relaxed);
        let total = self.total_packed.load(Ordering::Relaxed).max(1);
        let mut p = self.progress.lock().unwrap();
        p.message = format!(
            "{} ({} / {})",
            crate::ui::i18n::tr("Downloading packages..."),
            utilities::byte_size(done.min(total)),
            utilities::byte_size(total)
        );
        p.value = Some((done as f32 / total as f32).clamp(0.0, 1.0));
    }

    fn handle_connection_error(&mut self, err: &anyhow::Error) {
        log::error!("[Bootstrapper::HandleConnectionError] Connectivity check failed: {err:#}");
        self.no_connection = true;

        let mut message = format!(
            "Ruststrap couldn't connect to Roblox.\n\n{err:#}\n\nCheck status.roblox.com if this keeps happening."
        );
        if self.must_upgrade() {
            message.push_str("\n\nRoblox needs to be installed or upgraded, so it can't be launched right now. Please try again later.");
            win::error(&message);
            app::terminate(ErrorCode::Cancelled);
        } else {
            message.push_str("\n\nThe currently installed version will be launched instead.");
            win::warn(&message);
        }
    }

    pub fn run(&mut self, cancel_handle: &CancelHandle) -> Result<()> {
        const IDENT: &str = "Bootstrapper::Run";
        log::info!("[{IDENT}] Running bootstrapper");

        self.set_cancel_enabled(true);
        self.set_status("Connecting to Roblox...");

        let will_check_updates = SETTINGS.get().check_for_updates
            && !self.launch.upgrade.active
            && !self.launch.background_updater.active;
        if will_check_updates {
            updater::prefetch_latest_release();
        }
        let version_forced = self.launch.version.active
            && self
                .launch
                .version
                .data
                .as_deref()
                .is_some_and(|v| !v.is_empty());
        let version_prefetch = (!version_forced
            && !SETTINGS.get().allow_cookie_access
            && !self.launch.channel.active
            && deployment::channel().eq_ignore_ascii_case(deployment::DEFAULT_CHANNEL))
        .then(|| {
            std::thread::spawn(|| {
                let _ = DEPLOYMENT.get_info(Some(deployment::DEFAULT_CHANNEL), false);
            })
        });

        if let Err(e) = DEPLOYMENT.initialize_connectivity() {
            self.handle_connection_error(&e);
        }

        if !self.no_connection && will_check_updates && updater::check_and_start_update(self)? {
            return Ok(());
        }

        let mutex_existed = NamedMutex::exists(&self.mutex_name);
        if mutex_existed {
            if self.quit_if_mutex_exists {
                log::info!("[{IDENT}] {} mutex exists, exiting!", self.mutex_name);
                return Ok(());
            }
            log::info!("[{IDENT}] {} mutex exists, waiting...", self.mutex_name);
            self.set_status("Waiting for other instances...");
        }
        let _mutex = loop {
            if let Some(m) = NamedMutex::acquire(&self.mutex_name, Duration::from_millis(500)) {
                break m;
            }
            if self.cancelled() {
                return Ok(());
            }
        };
        if mutex_existed {
            SETTINGS.load();
            STATE.load();
            ROBLOX_STATE.load();
        }

        if let Some(prefetch) = version_prefetch {
            let _ = prefetch.join();
        }
        if !self.no_connection
            && let Err(e) = self.get_latest_version_info()
        {
            self.handle_connection_error(&e);
        }

        cleanup_versions_folder(self.launch.background_updater.active);

        let mut all_mods_applied = true;

        if !self.no_connection {
            if REMOTE_DATA.state() == crate::roblox::remote_data::LoadState::Unknown {
                self.set_status("Waiting for data...");
            }
            REMOTE_DATA.wait_until_fetched();
            self.package_map = REMOTE_DATA
                .get()
                .package_maps
                .for_binary(self.is_studio_launch());

            if self.app_data.state().version_guid != self.latest_version_guid || self.must_upgrade()
            {
                let bg_name = format!("{}-BackgroundUpdater", app::PROJECT_NAME);
                let mut bg_running =
                    !self.launch.background_updater.active && NamedMutex::exists(&bg_name);
                log::info!("[{IDENT}] Background updater running: {bg_running}");

                if bg_running && self.must_upgrade() {
                    kill_background_updater();
                    bg_running = false;
                }

                if !bg_running {
                    if self.is_eligible_for_background_update() {
                        start_background_updater();
                    } else {
                        *cancel_handle.directory.lock().unwrap() = Some((
                            self.latest_version_directory.clone(),
                            self.is_studio_launch(),
                        ));
                        cancel_handle.installing.store(true, Ordering::Relaxed);
                        let result = self.upgrade_roblox();
                        cancel_handle.installing.store(false, Ordering::Relaxed);
                        result?;
                    }
                }
            }

            if self.cancelled() {
                return Ok(());
            }

            all_mods_applied = self.apply_modifications()?;
        }

        if self.is_studio_launch() {
            registry::register_studio();
        } else {
            registry::register_player();
        }
        if !self.latest_version_directory.as_os_str().is_empty() {
            registry::register_client_location(
                self.is_studio_launch(),
                Some(&self.latest_version_directory),
            );
        }

        if !self.launch.no_launch.active && !self.cancelled() {
            if !self.extraction_ok.load(Ordering::Relaxed) {
                log::warn!("[{IDENT}] Some package files failed to extract");
            } else if !all_mods_applied {
                log::warn!("[{IDENT}] Some modifications failed to apply");
            }
            self.start_roblox(cancel_handle)?;
        }

        Ok(())
    }

    fn get_latest_version_info(&mut self) -> Result<()> {
        const IDENT: &str = "Bootstrapper::GetLatestVersionInfo";

        let channel_re = Regex::new(r"(?i)channel:([a-zA-Z0-9-_]+)").unwrap();
        let uri_channel = channel_re
            .captures(&self.launch.roblox_launch_args)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_ascii_lowercase());

        let channel_flag = self
            .launch
            .channel
            .data
            .clone()
            .filter(|d| self.launch.channel.active && !d.is_empty());
        let mode = SETTINGS.get().channel_change_mode;
        let behind_production_check = mode == ChannelChangeMode::Prompt;

        let mut uri_channel = uri_channel;
        if SETTINGS.get().allow_cookie_access {
            crate::roblox::cookies::load();
            if let Some(uc) = crate::roblox::cookies::user_channel(self.app_data.binary_type())
                && let Some(token) = uc.token.clone()
                && uc.assignment_type != Some(1)
            {
                log::info!(
                    "[{IDENT}] Account is assigned to private channel {}",
                    uc.channel
                );
                if let Some(old) = &uri_channel {
                    let re = Regex::new(&format!("(?i)channel:{}", regex::escape(old))).unwrap();
                    self.launch_command_line = re
                        .replace_all(&self.launch_command_line, format!("channel:{}", uc.channel))
                        .into_owned();
                }
                *DEPLOYMENT.channel_token.write().unwrap() = token;
                uri_channel = Some(uc.channel.to_ascii_lowercase());
            }
        }

        if let Some(forced) = channel_flag {
            log::info!("[{IDENT}] Forcing channel {forced}");
            deployment::set_channel(&forced);
        } else {
            let enrolled = uri_channel
                .clone()
                .unwrap_or_else(|| deployment::DEFAULT_CHANNEL.to_string());
            match mode {
                ChannelChangeMode::Automatic => {
                    log::info!("[{IDENT}] Enrolling into channel {enrolled}");
                    deployment::set_channel(&enrolled);
                }
                ChannelChangeMode::Prompt => {
                    if let Some(c) = uri_channel.filter(|c| *c != deployment::channel()) {
                        let ask = format!(
                            "Roblox is trying to put you into the '{c}' channel, but you're currently on '{}'.\n\nSwitch channels?",
                            deployment::channel()
                        );
                        if win::ask_yes_no(&ask, MessageLevel::Info) {
                            deployment::set_channel(&c);
                        }
                    }
                }
                ChannelChangeMode::Ignore => log::info!("[{IDENT}] Ignoring channel enrollment"),
            }
        }

        if let Some(version) = self
            .launch
            .version
            .data
            .clone()
            .filter(|v| self.launch.version.active && !v.is_empty())
        {
            log::info!("[{IDENT}] Version set to {version} from arguments");
            self.latest_version_guid = version;
        } else {
            let channel = if self.app_data.supports_custom_deployments() {
                deployment::channel()
            } else {
                deployment::DEFAULT_CHANNEL.to_string()
            };

            let mut info = match DEPLOYMENT.get_info(Some(&channel), behind_production_check) {
                Ok(i) => i,
                Err(e) => match e.downcast_ref::<InvalidChannelError>() {
                    Some(InvalidChannelError(code))
                        if *code == 404 || *code == 401 || *code == 403 =>
                    {
                        log::info!(
                            "[{IDENT}] Reverting channel to production (HTTP {code} for {channel})"
                        );
                        if *code != 404 && mode != ChannelChangeMode::Automatic {
                            win::info(&format!(
                                "The '{channel}' channel is restricted, so you've been moved back to '{}'.",
                                deployment::DEFAULT_CHANNEL
                            ));
                        }
                        deployment::set_channel(deployment::DEFAULT_CHANNEL);
                        DEPLOYMENT.get_info(Some(deployment::DEFAULT_CHANNEL), false)?
                    }
                    _ => return Err(e),
                },
            };

            if info.is_behind_default_channel && mode == ChannelChangeMode::Prompt {
                let ask = format!(
                    "The '{}' channel is behind '{}'. Switch back to '{}'?",
                    deployment::channel(),
                    deployment::DEFAULT_CHANNEL,
                    deployment::DEFAULT_CHANNEL
                );
                if win::ask_yes_no(&ask, MessageLevel::Warning) {
                    deployment::set_channel(deployment::DEFAULT_CHANNEL);
                    info = DEPLOYMENT.get_info(Some(deployment::DEFAULT_CHANNEL), false)?;
                }
            }

            let channel_value = if deployment::is_default_channel() {
                String::new()
            } else {
                deployment::channel()
            };
            registry::set_channel_key(
                self.app_data.registry_name(),
                &deployment::roblox_domain(),
                &channel_value,
            );

            self.latest_version_guid = info.version_guid;
            self.latest_version = Some(info.version);
        }

        self.latest_version_directory = if SETTINGS.get().static_directory {
            self.app_data.static_directory()
        } else {
            paths::versions().join(&self.latest_version_guid)
        };

        let manifest = DEPLOYMENT
            .get_package_manifest(self.app_data.cdn_extension(), &self.latest_version_guid)?;
        self.manifest = parse_package_manifest(&manifest)?;

        if self.launch_mode == LaunchMode::Unknown {
            let is_player = self.manifest.iter().any(|p| p.name == "RobloxApp.zip");
            log::info!("[{IDENT}] Identified launch mode from manifest (isPlayer: {is_player})");
            self.launch_mode = if is_player {
                LaunchMode::Player
            } else {
                LaunchMode::Studio
            };
            self.app_data = distribution::current().app_data(if is_player {
                BinaryKind::Player
            } else {
                BinaryKind::Studio
            });
            *DEPLOYMENT.binary_type.write().unwrap() = self.app_data.binary_type().to_string();
        }

        Ok(())
    }

    fn is_eligible_for_background_update(&self) -> bool {
        const IDENT: &str = "Bootstrapper::IsEligibleForBackgroundUpdate";
        let reason = if self.launch.background_updater.active {
            Some("is the background updater process")
        } else if !SETTINGS.get().background_updates_enabled {
            Some("background updates disabled")
        } else if SETTINGS.get().static_directory {
            Some("static directory can't be updated while in use")
        } else if self.is_studio_launch() {
            Some("studio launch")
        } else if self.must_upgrade() {
            Some("must upgrade")
        } else if !DEPLOYMENT.channel_token.read().unwrap().is_empty() {
            Some("private channel")
        } else if win::free_disk_space(&paths::base()).is_some_and(|f| f < 3_000_000_000) {
            Some("less than 3 GB free")
        } else {
            None
        };
        if let Some(r) = reason {
            log::info!("[{IDENT}] Not eligible: {r}");
            return false;
        }

        let current =
            crate::platform::version_info::file_product_version(&self.app_data.executable_path());
        let (Some(latest), Some(current)) = (
            self.latest_version
                .as_deref()
                .and_then(utilities::version_minor),
            current.as_deref().and_then(utilities::version_minor),
        ) else {
            log::info!("[{IDENT}] Not eligible: version unknown");
            return false;
        };
        let eligible = latest >= current && latest - current <= 1;
        log::info!(
            "[{IDENT}] {} (minor {current} -> {latest})",
            if eligible { "Eligible" } else { "Not eligible" }
        );
        eligible
    }

    fn upgrade_roblox(&self) -> Result<()> {
        const IDENT: &str = "Bootstrapper::UpgradeRoblox";

        if self.app_data.state().version_guid.is_empty() {
            self.set_status("Installing {product}...");
        } else {
            self.set_status("Upgrading {product}...");
        }

        std::fs::create_dir_all(paths::downloads())?;
        std::fs::create_dir_all(paths::versions())?;
        std::fs::create_dir_all(package_index_dir())?;

        self.is_installing.store(true, Ordering::Relaxed);

        let is_bg = self.launch.background_updater.active;
        if !is_bg && !self.is_studio_launch() {
            win::kill_by_name("RobloxPlayerBeta");
            win::kill_by_name("RobloxCrashHandler");
        }

        if !is_bg
            && self.latest_version_directory.exists()
            && let Err(e) = std::fs::remove_dir_all(&self.latest_version_directory)
        {
            log::warn!("[{IDENT}] Failed to delete the latest version directory: {e}");
        }
        std::fs::create_dir_all(&self.latest_version_directory)?;

        let cached: HashSet<String> = std::fs::read_dir(paths::downloads())
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();

        let required: u64 = self
            .manifest
            .iter()
            .map(|p| {
                p.size
                    + if cached.contains(&p.signature) {
                        0
                    } else {
                        p.packed_size
                    }
            })
            .sum();
        if win::free_disk_space(&paths::base()).is_some_and(|f| f < required) {
            win::error(
                "There isn't enough disk space to install Roblox. Please free up some space and try again.",
            );
            app::terminate(ErrorCode::InstallFailure);
        }

        let ignored = REMOTE_DATA.get().ignored_packages;
        let mut packages: Vec<Package> = self
            .manifest
            .iter()
            .filter(|p| !ignored.contains(&p.name))
            .cloned()
            .collect();
        packages.sort_by_key(|p| std::cmp::Reverse(p.packed_size));

        self.total_packed.store(
            packages.iter().map(|p| p.packed_size).sum(),
            Ordering::Relaxed,
        );
        self.total_downloaded.store(0, Ordering::Relaxed);
        self.update_download_progress();

        let reuse = self.reuse_source();
        let threads = SETTINGS.get().optimizations.download_threads.clamp(1, 32) as usize;
        let started = Instant::now();
        let reused = self.process_packages(packages, threads, reuse.as_ref())?;
        if self.cancelled() {
            return Ok(());
        }
        log::info!(
            "[{IDENT}] Packages ready in {:.1}s ({reused} reused from the previous version)",
            started.elapsed().as_secs_f32()
        );

        self.set_progress(None);
        self.set_status("Configuring {product}...");

        self.maybe_install_webview2()?;

        let old_exe = paths::versions()
            .join(self.app_data.state().version_guid)
            .join(self.app_data.executable_name());
        let new_exe = self
            .latest_version_directory
            .join(self.app_data.executable_name());
        registry::migrate_compat_flags(&old_exe.to_string_lossy(), &new_exe.to_string_lossy());

        let size_kb = self
            .manifest
            .iter()
            .map(|p| p.size + p.packed_size)
            .sum::<u64>()
            / 1024;
        self.app_data.update_state(|s| {
            s.version_guid = self.latest_version_guid.clone();
            s.package_hashes = self
                .manifest
                .iter()
                .map(|p| (p.name.clone(), p.signature.clone()))
                .collect();
            s.size = size_kb;
        });

        cleanup_versions_folder(is_bg);

        if !SETTINGS.get().debug_disable_version_package_cleanup {
            let state = ROBLOX_STATE.get();
            let in_use: HashSet<&String> = state
                .player
                .package_hashes
                .values()
                .chain(state.studio.package_hashes.values())
                .collect();
            for hash in &cached {
                if !in_use.contains(hash) {
                    log::info!("[{IDENT}] Deleting unused package {hash}");
                    let _ = std::fs::remove_file(paths::downloads().join(hash));
                    let _ = std::fs::remove_file(package_index_dir().join(format!("{hash}.txt")));
                }
            }
        }

        let total = {
            let s = ROBLOX_STATE.get();
            s.player.size + s.studio.size
        };
        registry::set_estimated_size(total);
        registry::register_client_location(
            self.is_studio_launch(),
            Some(&self.latest_version_directory),
        );

        STATE.write().force_reinstall = false;
        STATE.save();
        ROBLOX_STATE.save();

        self.is_installing.store(false, Ordering::Relaxed);
        Ok(())
    }

    fn process_packages(
        &self,
        packages: Vec<Package>,
        threads: usize,
        reuse: Option<&ReuseSource>,
    ) -> Result<u64> {
        let queue = Mutex::new(VecDeque::from(packages));
        let first_error: Mutex<Option<anyhow::Error>> = Mutex::new(None);
        let reused_count = AtomicU64::new(0);

        std::thread::scope(|scope| {
            for _ in 0..threads.max(1) {
                scope.spawn(|| {
                    loop {
                        if self.cancelled() || first_error.lock().unwrap().is_some() {
                            return;
                        }
                        let Some(package) = queue.lock().unwrap().pop_front() else {
                            return;
                        };
                        if let Some(source) = reuse
                            && self.try_reuse_package(&package, source)
                        {
                            reused_count.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                        let result = self.download_package(&package).and_then(|_| {
                            if package.name != "WebView2RuntimeInstaller.zip" {
                                self.extract_package(&package, None)
                            } else {
                                Ok(())
                            }
                        });
                        if let Err(e) = result {
                            first_error.lock().unwrap().get_or_insert(e);
                            return;
                        }
                    }
                });
            }
        });

        match first_error.into_inner().unwrap() {
            Some(e) => Err(e),
            None => Ok(reused_count.into_inner()),
        }
    }

    fn maybe_install_webview2(&self) -> Result<()> {
        const IDENT: &str = "Bootstrapper::InstallWebView2";
        if !STATE.get().prompt_webview2_install || registry::webview2_installed() {
            return Ok(());
        }
        let Some(package) = self
            .manifest
            .iter()
            .find(|p| p.name == "WebView2RuntimeInstaller.zip")
        else {
            return Ok(());
        };
        let ask = "Roblox needs the WebView2 runtime for some features (like the in-game browser), and it isn't installed.\n\nInstall it now?";
        if !win::ask_yes_no(ask, MessageLevel::Warning) {
            STATE.write().prompt_webview2_install = false;
            return Ok(());
        }
        log::info!("[{IDENT}] Installing WebView2 runtime...");
        self.download_package(package)?;
        self.extract_package(package, None)?;
        let dir = self.latest_version_directory.join(
            self.package_map
                .get(&package.name)
                .cloned()
                .unwrap_or_default(),
        );
        self.set_status("Installing WebView2, this may take a while...");
        let status = std::process::Command::new(dir.join("MicrosoftEdgeWebview2Setup.exe"))
            .args(["/silent", "/install"])
            .current_dir(&dir)
            .status();
        log::info!("[{IDENT}] Finished installing runtime ({status:?})");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    fn reuse_source(&self) -> Option<ReuseSource> {
        if !SETTINGS.get().optimizations.reuse_unchanged_packages || SETTINGS.get().static_directory
        {
            return None;
        }
        let state = self.app_data.state();
        if state.version_guid.is_empty() || state.version_guid == self.latest_version_guid {
            return None;
        }
        let dir = paths::versions().join(&state.version_guid);
        if !dir.join(self.app_data.executable_name()).exists() {
            return None;
        }
        let modded = ROBLOX_STATE
            .get()
            .mod_manifest
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .collect();
        Some(ReuseSource {
            dir,
            hashes: state.package_hashes,
            modded,
        })
    }

    fn try_reuse_package(&self, package: &Package, source: &ReuseSource) -> bool {
        const IDENT: &str = "Bootstrapper::ReusePackage";
        if source.hashes.get(&package.name) != Some(&package.signature) {
            return false;
        }
        let Some(prefix) = self.package_map.get(&package.name) else {
            return false;
        };
        let Ok(index) =
            std::fs::read_to_string(package_index_dir().join(format!("{}.txt", package.signature)))
        else {
            return false;
        };
        let files: Vec<&str> = index.lines().filter(|l| !l.is_empty()).collect();
        if files.is_empty() {
            return false;
        }

        for rel in &files {
            if source
                .modded
                .contains(&format!("{prefix}{rel}").to_ascii_lowercase())
            {
                return false;
            }
        }

        let src_root = source.dir.join(prefix);
        let dst_root = self.latest_version_directory.join(prefix);
        for rel in &files {
            if self.cancelled() {
                return false;
            }
            let src = src_root.join(rel);
            let dst = dst_root.join(rel);
            if let Some(parent) = dst.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::remove_file(&dst);
            if std::fs::hard_link(&src, &dst).is_err() && std::fs::copy(&src, &dst).is_err() {
                log::info!(
                    "[{IDENT}] {} missing {rel}, falling back to extraction",
                    package.name
                );
                return false;
            }
        }

        log::info!("[{IDENT}] Reused {} ({} files)", package.name, files.len());
        self.total_downloaded
            .fetch_add(package.packed_size, Ordering::Relaxed);
        self.update_download_progress();
        true
    }

    fn download_package(&self, package: &Package) -> Result<()> {
        let ident = format!("Bootstrapper::DownloadPackage.{}", package.name);
        if self.cancelled() {
            return Ok(());
        }

        let path = package.download_path();
        if path.exists() {
            match utilities::md5_file(&path) {
                Ok(hash) if hash == package.signature => {
                    log::info!("[{ident}] Package is already downloaded, skipping...");
                    self.total_downloaded
                        .fetch_add(package.packed_size, Ordering::Relaxed);
                    self.update_download_progress();
                    return Ok(());
                }
                Ok(hash) => {
                    log::warn!(
                        "[{ident}] Package is corrupted ({hash} != {}), re-downloading",
                        package.signature
                    );
                    let _ = std::fs::remove_file(&path);
                }
                Err(e) => {
                    log::warn!("[{ident}] Couldn't hash cached package: {e}");
                    let _ = std::fs::remove_file(&path);
                }
            }
        } else {
            let roblox_copy = self
                .app_data
                .app_data_directory()
                .join("Downloads")
                .join(&package.signature);
            if roblox_copy.exists() && std::fs::copy(&roblox_copy, &path).is_ok() {
                if utilities::md5_file(&path).ok().as_deref() == Some(package.signature.as_str()) {
                    log::info!("[{ident}] Copied existing copy from Roblox's own downloads");
                    self.total_downloaded
                        .fetch_add(package.packed_size, Ordering::Relaxed);
                    self.update_download_progress();
                    return Ok(());
                }
                let _ = std::fs::remove_file(&path);
            }
        }

        let mut url = DEPLOYMENT.get_location(&format!(
            "{}/{}-{}",
            self.app_data.cdn_extension(),
            self.latest_version_guid,
            package.name
        ));

        const MAX_TRIES: u32 = 5;
        for attempt in 1..=MAX_TRIES {
            if self.cancelled() {
                return Ok(());
            }
            let mut read_total = 0u64;
            let result = (|| -> Result<()> {
                let response = crate::common::http::DOWNLOAD_AGENT.get(&url).call()?;
                let mut reader = response
                    .into_body()
                    .into_with_config()
                    .limit(u64::MAX)
                    .reader();
                let tmp = path.with_extension("part");
                let mut file =
                    std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
                let mut hasher = Md5::new();
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    if self.cancelled() {
                        drop(file);
                        let _ = std::fs::remove_file(&tmp);
                        return Ok(());
                    }
                    let n = reader.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    hasher.update(&buf[..n]);
                    file.write_all(&buf[..n])?;
                    read_total += n as u64;
                    self.total_downloaded.fetch_add(n as u64, Ordering::Relaxed);
                    self.update_download_progress();
                }
                file.flush()?;
                drop(file);
                let hash = utilities::hex(&hasher.finalize());
                if hash != package.signature {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(ChecksumError {
                        url: url.clone(),
                        expected: package.signature.clone(),
                        got: hash,
                    }
                    .into());
                }
                std::fs::rename(&tmp, &path)?;
                Ok(())
            })();

            match result {
                Ok(()) => {
                    log::info!("[{ident}] Finished downloading! ({read_total} bytes total)");
                    return Ok(());
                }
                Err(e) => {
                    log::warn!(
                        "[{ident}] Attempt {attempt}/{MAX_TRIES} failed after {read_total} bytes: {e:#}"
                    );
                    self.total_downloaded
                        .fetch_sub(read_total, Ordering::Relaxed);
                    self.update_download_progress();

                    if e.is::<ChecksumError>() && attempt >= 2 {
                        return Err(
                            e.context("Roblox's CDN served a corrupted package. Try again later.")
                        );
                    }
                    if attempt >= MAX_TRIES {
                        return Err(e);
                    }
                    if e.downcast_ref::<ureq::Error>()
                        .is_some_and(|u| matches!(u, ureq::Error::Io(_)))
                        && url.starts_with("https://")
                    {
                        log::info!("[{ident}] Retrying download over HTTP...");
                        url = url.replacen("https://", "http://", 1);
                    }
                    std::thread::sleep(Duration::from_millis(500 * attempt as u64));
                }
            }
        }
        Ok(())
    }

    fn extract_package(&self, package: &Package, only: Option<&HashSet<String>>) -> Result<()> {
        const IDENT: &str = "Bootstrapper::ExtractPackage";
        let Some(prefix) = self.package_map.get(&package.name) else {
            log::warn!(
                "[{IDENT}] WARNING: {} was not found in the package map!",
                package.name
            );
            return Ok(());
        };
        let target = self.latest_version_directory.join(prefix);
        log::info!("[{IDENT}] Extracting {}...", package.name);

        let file = std::fs::File::open(package.download_path())
            .with_context(|| format!("opening {}", package.download_path().display()))?;
        let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))?;
        let mut written: Vec<String> = Vec::with_capacity(archive.len());

        for i in 0..archive.len() {
            if self.cancelled() {
                return Ok(());
            }
            let mut entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name()?.into_owned();
            let Some(rel) = safe_relative_path(&name) else {
                log::warn!("[{IDENT}] Skipping unsafe entry {name}");
                continue;
            };
            if let Some(filter) = only
                && !filter.contains(&rel)
            {
                continue;
            }
            let dest = target.join(&rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            utilities::assert_not_read_only(&dest);
            let _ = std::fs::remove_file(&dest);
            let result = std::fs::File::create(&dest).and_then(|f| {
                let mut w = std::io::BufWriter::with_capacity(256 * 1024, f);
                std::io::copy(&mut entry, &mut w)?;
                w.flush()
            });
            match result {
                Ok(()) => written.push(rel),
                Err(e) if rel.to_ascii_lowercase().ends_with(".ttf") => {
                    log::warn!("[{IDENT}] Failed to extract {rel}: {e}");
                    self.extraction_ok.store(false, Ordering::Relaxed);
                }
                Err(e) => {
                    return Err(
                        anyhow!(e).context(format!("extracting {rel} from {}", package.name))
                    );
                }
            }
        }

        if only.is_none() {
            let _ = std::fs::write(
                package_index_dir().join(format!("{}.txt", package.signature)),
                written.join("\n"),
            );
        }
        log::info!("[{IDENT}] Finished extracting {}", package.name);
        Ok(())
    }

    fn apply_modifications(&self) -> Result<bool> {
        const IDENT: &str = "Bootstrapper::ApplyModifications";
        self.set_status("Applying modifications...");

        let mods_dir = paths::modifications();
        std::fs::create_dir_all(&mods_dir)?;
        mods::apply_presets();

        let version_dir = &self.latest_version_directory;
        if version_dir.as_os_str().is_empty() {
            return Ok(true);
        }

        let mod_families = mods_dir.join(r"content\fonts\families");
        if paths::custom_font().exists() {
            let families = version_dir.join(r"content\fonts\families");
            std::fs::create_dir_all(&families)?;
            std::fs::create_dir_all(&mod_families)?;
            for entry in std::fs::read_dir(&families)?.flatten() {
                let mod_path = mod_families.join(entry.file_name());
                if mod_path.exists() {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(entry.path()) else {
                    continue;
                };
                let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&text) else {
                    continue;
                };
                let mut changed = false;
                if let Some(faces) = json.get_mut("faces").and_then(|f| f.as_array_mut()) {
                    for face in faces {
                        if face.get("assetId").and_then(|a| a.as_str())
                            != Some("rbxasset://fonts/CustomFont.ttf")
                        {
                            face["assetId"] = "rbxasset://fonts/CustomFont.ttf".into();
                            changed = true;
                        }
                    }
                }
                if changed {
                    std::fs::write(&mod_path, serde_json::to_string_pretty(&json)?)?;
                }
            }
        } else if mod_families.exists() {
            let _ = std::fs::remove_dir_all(&mod_families);
        }

        if !mods_dir.join("AppSettings.xml").exists() {
            std::fs::create_dir_all(version_dir)?;
            std::fs::write(
                version_dir.join("AppSettings.xml"),
                APP_SETTINGS_XML.replace("roblox.com", &deployment::roblox_domain()),
            )?;
        }

        let use_ffm = SETTINGS.get().use_fast_flag_manager && !REMOTE_DATA.get().kill_flags;
        let mut success = true;
        let mut mod_files: Vec<String> = Vec::new();

        for file in utilities::walk_files(&mods_dir) {
            if self.cancelled() {
                return Ok(true);
            }
            let Ok(rel_path) = file.strip_prefix(&mods_dir) else {
                continue;
            };
            let rel = rel_path.to_string_lossy().replace('/', "\\");

            if rel == "README.txt" {
                let _ = std::fs::remove_file(&file);
                continue;
            }
            if !use_ffm && rel.eq_ignore_ascii_case(r"ClientSettings\ClientAppSettings.json") {
                continue;
            }
            if rel.ends_with(".lock") {
                continue;
            }
            let blacklisted = [
                r"content\avatar\heads",
                r"content\avatar\compositing",
                r"content\avatar\meshes",
            ]
            .iter()
            .any(|b| rel.contains(b));
            if rel.ends_with(".mesh") && blacklisted {
                log::info!("[{IDENT}] Skipping file: {rel}");
                continue;
            }

            mod_files.push(rel.clone());
            let target = version_dir.join(&rel);

            if target.exists()
                && utilities::md5_file(&file).ok() == utilities::md5_file(&target).ok()
            {
                continue;
            }
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            utilities::assert_not_read_only(&target);
            let _ = std::fs::remove_file(&target);
            match std::fs::copy(&file, &target) {
                Ok(_) => {
                    utilities::assert_not_read_only(&target);
                    log::info!("[{IDENT}] {rel} has been copied to the version folder");
                }
                Err(e) => {
                    log::warn!("[{IDENT}] Failed to apply modification ({rel}): {e}");
                    success = false;
                }
            }
        }

        let mut restore: HashMap<String, HashSet<String>> = HashMap::new();
        let previous = ROBLOX_STATE.get().mod_manifest.clone();
        for location in previous {
            if mod_files.contains(&location) {
                continue;
            }
            let entry = self
                .package_map
                .iter()
                .filter(|(_, dir)| !dir.is_empty() && location.starts_with(dir.as_str()))
                .max_by_key(|(_, dir)| dir.len());
            match entry {
                Some((package, dir)) => {
                    log::info!(
                        "[{IDENT}] {location} was removed as a mod, restoring from {package}"
                    );
                    restore
                        .entry(package.clone())
                        .or_default()
                        .insert(location[dir.len()..].to_string());
                }
                None => {
                    log::info!(
                        "[{IDENT}] {location} was removed as a mod but does not belong to a package"
                    );
                    let _ = std::fs::remove_file(version_dir.join(&location));
                }
            }
        }
        for (name, files) in restore {
            if self.cancelled() {
                return Ok(true);
            }
            if let Some(package) = self.manifest.iter().find(|p| p.name == name) {
                self.download_package(package)?;
                self.extract_package(package, Some(&files))?;
            }
        }

        if self.launch.background_updater.active || !ROBLOX_STATE.has_file_on_disk_changed() {
            ROBLOX_STATE.write().mod_manifest = mod_files;
            ROBLOX_STATE.save();
        } else {
            log::info!("[{IDENT}] RobloxState disk mismatch, not saving ModManifest");
        }

        if !success {
            log::warn!("[{IDENT}] Failed to apply all modifications");
        }
        Ok(success)
    }

    fn start_roblox(&mut self, cancel_handle: &CancelHandle) -> Result<()> {
        const IDENT: &str = "Bootstrapper::StartRoblox";
        self.set_status("Starting Roblox...");

        if self.launch_mode == LaunchMode::Player {
            roblox_storage::apply();

            self.join_data = game_join::parse_launch_command(&self.launch_command_line);
            log::info!(
                "[{IDENT}] Join type {:?}, origin '{}'",
                self.join_data.join_type,
                self.join_data.join_origin
            );

            let s = SETTINGS.snapshot();
            if s.enable_better_matchmaking
                && self.join_data.join_type == GameJoinType::RequestGame
                && let Some(place_id) = self.join_data.place_id
            {
                let following_friend = matches!(
                    self.join_data.join_origin.as_str(),
                    "friendServerListJoin" | "placesListInHomePage"
                ) && win::ask_yes_no(
                    "It looks like you're joining a friend. Join their server instead of the closest one?",
                    MessageLevel::Info,
                );
                if !following_friend {
                    self.set_status("Finding the closest server...");
                    match matchmaking::best_server(
                        place_id,
                        s.enable_better_matchmaking_randomization,
                    ) {
                        Ok(Some(choice)) => {
                            let url = game_join::build_place_launcher_url(
                                place_id,
                                Some(&choice.server_id),
                            );
                            self.launch_command_line = self.launch_command_line.replace(
                                &self.join_data.place_launcher_url,
                                &urlencoding::encode(&url),
                            );
                            self.set_status(&format!(
                                "Joining a server in {} (~{} ms)",
                                choice.city,
                                choice.estimated_ping_ms()
                            ));
                            std::thread::sleep(Duration::from_millis(900));
                        }
                        Ok(None) => {
                            log::info!("[{IDENT}] No nearby server listed, letting Roblox choose")
                        }
                        Err(e) => log::warn!(
                            "[{IDENT}] Better matchmaking unavailable ({e:#}), joining normally"
                        ),
                    }
                }
            }

            if s.force_roblox_language
                && let Some(c) = Regex::new("gameLocale:([a-z_]+)")
                    .unwrap()
                    .captures(&self.launch_command_line)
            {
                let locale = c[1].to_string();
                self.launch_command_line = Regex::new("(?i)robloxLocale:en_us")
                    .unwrap()
                    .replace(&self.launch_command_line, format!("robloxLocale:{locale}"))
                    .into_owned();
            }

            if !deployment::is_default_roblox_domain() && self.launch_command_line.is_empty() {
                self.launch_command_line = "roblox://navigation/home".into();
            }
        }

        let exe = self.app_data.executable_path();
        let workdir = self.app_data.directory();

        if self.launch_mode == LaunchMode::Player {
            optimizer::apply_before_launch(&exe);
        }

        if self.launch_mode == LaunchMode::StudioAuth {
            spawn_raw(&exe, &self.launch_command_line, &workdir)?;
            return Ok(());
        }

        let log_dir = self.app_data.app_data_directory().join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let existing_logs = list_logs(&log_dir);

        let integrations = SETTINGS.get().custom_integrations.clone();
        let mut autoclose = Vec::new();
        for integration in integrations.iter().filter(|i| i.pre_launch) {
            if let Some(pid) = launch_integration(integration)
                && integration.auto_close
            {
                autoclose.push(pid);
            }
            if integration.delay > 0 {
                std::thread::sleep(Duration::from_millis(integration.delay));
            }
        }

        let run_as_admin = self.launch_mode == LaunchMode::Player
            && registry::should_run_as_admin(&exe.to_string_lossy());
        let pid = match if run_as_admin {
            crate::platform::shell::run_elevated(&exe, &self.launch_command_line, &workdir)
        } else {
            spawn_raw(&exe, &self.launch_command_line, &workdir)
        } {
            Ok(pid) => pid,
            Err(e) if e.to_string().contains("cancelled") => return Ok(()),
            Err(e) => {
                let _ = std::fs::remove_file(&exe);
                return Err(e);
            }
        };
        self.app_pid.store(pid as u64, Ordering::Relaxed);
        cancel_handle.pid.store(pid as u64, Ordering::Relaxed);

        let handle = win::window::wait_for_main_window(pid, Duration::from_secs(60)).unwrap_or(0);
        log::info!("[{IDENT}] Started Roblox (PID {pid}), waiting for log file");

        let mut log_file = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(15) {
            if let Some(new) = list_logs(&log_dir)
                .into_iter()
                .find(|p| !existing_logs.contains(p))
            {
                log_file = Some(new);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let Some(log_file) = log_file else {
            log::warn!("[{IDENT}] Unable to identify log file");
            return Ok(());
        };
        log::info!("[{IDENT}] Got log file as {}", log_file.display());

        if self.is_studio_launch() {
            return Ok(());
        }

        for integration in integrations.iter().filter(|i| !i.pre_launch) {
            if let Some(pid) = launch_integration(integration)
                && integration.auto_close
            {
                autoclose.push(pid);
            }
        }

        let s = SETTINGS.snapshot();
        if s.enable_activity_tracking
            || s.enable_window_manipulation
            || self.launch.test_mode.active
            || !autoclose.is_empty()
            || s.optimizations.needs_watcher()
            || s.racing_wheel.enabled
        {
            let data = WatcherData {
                process_id: pid,
                log_file: log_file.to_string_lossy().into_owned(),
                autoclose_pids: autoclose,
                handle: handle as i64,
                private_server: self.join_data.private_server(),
            };
            let encoded =
                base64::engine::general_purpose::STANDARD.encode(serde_json::to_vec(&data)?);
            let exe = if paths::application().exists() {
                paths::application()
            } else {
                paths::process()
            };
            let mut cmd = std::process::Command::new(exe);
            cmd.arg("-watcher").arg(encoded);
            if self.launch.test_mode.active {
                cmd.arg("-testmode");
            }
            cmd.spawn().context("starting watcher")?;
        }

        std::thread::sleep(Duration::from_millis(1000));
        Ok(())
    }

    pub fn cancel_handle(&self) -> CancelHandle {
        CancelHandle {
            cancel: self.cancel.clone(),
            installing: Arc::new(AtomicBool::new(false)),
            pid: Arc::new(AtomicU64::new(0)),
            directory: Arc::new(Mutex::new(None)),
        }
    }

    pub fn launch_settings(&self) -> &LaunchSettings {
        &self.launch
    }

    pub fn launch_mode(&self) -> LaunchMode {
        self.launch_mode
    }

    pub fn status(&self, message: &str) {
        self.set_status(message);
    }

    pub fn disable_cancel(&self) {
        self.set_cancel_enabled(false);
    }
}

impl CancelHandle {
    pub fn cancel(&self) {
        if self.cancel.swap(true, Ordering::Relaxed) {
            return;
        }
        log::info!("[Bootstrapper::Cancel] Cancelling launch...");
        if self.installing.load(Ordering::Relaxed) {
            if let Some((dir, studio)) = self.directory.lock().unwrap().clone() {
                std::thread::sleep(Duration::from_millis(300));
                registry::register_client_location(studio, None);
                if let Err(e) = std::fs::remove_dir_all(&dir) {
                    log::warn!("[Bootstrapper::Cancel] Could not fully clean up installation: {e}");
                }
            }
        } else {
            let pid = self.pid.load(Ordering::Relaxed);
            if pid != 0 {
                win::kill_process(pid as u32);
            }
        }
    }
}

struct ReuseSource {
    dir: PathBuf,
    hashes: BTreeMap<String, String>,
    modded: HashSet<String>,
}

#[derive(Debug)]
struct ChecksumError {
    url: String,
    expected: String,
    got: String,
}

impl std::fmt::Display for ChecksumError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Failed to verify download of {}\n\nExpected hash: {}\nGot hash: {}",
            self.url, self.expected, self.got
        )
    }
}

impl std::error::Error for ChecksumError {}

fn package_index_dir() -> PathBuf {
    paths::base().join("PackageIndex")
}

pub fn safe_relative_path(name: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." => return None,
            p if p.contains(':') => return None,
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("\\"))
}

fn list_logs(dir: &Path) -> HashSet<PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("log")))
                .collect()
        })
        .unwrap_or_default()
}

fn spawn_raw(exe: &Path, args: &str, workdir: &Path) -> Result<u32> {
    let mut cmd = std::process::Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if !args.is_empty() {
            cmd.raw_arg(args);
        }
    }
    cmd.current_dir(workdir);
    let child = cmd
        .spawn()
        .with_context(|| format!("starting {}", exe.display()))?;
    Ok(child.id())
}

fn launch_integration(integration: &crate::common::settings::CustomIntegration) -> Option<u32> {
    log::info!(
        "[Bootstrapper::StartRoblox] Launching custom integration '{}' ({} {})",
        integration.name,
        integration.location,
        integration.launch_args
    );
    let path = Path::new(&integration.location);
    let workdir = path.parent().unwrap_or(Path::new("."));
    match crate::platform::shell::shell_execute(
        path,
        &integration.launch_args.replace("\r\n", " "),
        workdir,
    ) {
        Ok(pid) => pid,
        Err(e) => {
            log::warn!(
                "[Bootstrapper::StartRoblox] Failed to launch integration '{}': {e:#}",
                integration.name
            );
            None
        }
    }
}

pub fn cleanup_versions_folder(is_background_updater: bool) {
    const IDENT: &str = "Bootstrapper::CleanupVersionsFolder";
    if is_background_updater {
        log::info!("[{IDENT}] Background updater tried to cleanup, stopping!");
        return;
    }
    let Ok(entries) = std::fs::read_dir(paths::versions()) else {
        return;
    };
    let static_dir = SETTINGS.get().static_directory;
    let (player, studio) = {
        let s = ROBLOX_STATE.get();
        (s.player.version_guid.clone(), s.studio.version_guid.clone())
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let keep = if static_dir {
            name == "WindowsPlayer" || name == "WindowsStudio64"
        } else {
            name == player || name == studio
        };
        if keep {
            continue;
        }
        let in_use = [app::ROBLOX_PLAYER_APP_NAME, app::ROBLOX_STUDIO_APP_NAME]
            .iter()
            .map(|n| path.join(n))
            .any(|exe| exe.exists() && std::fs::remove_file(&exe).is_err());
        if in_use {
            continue;
        }
        if let Err(e) = std::fs::remove_dir_all(&path) {
            log::warn!("[{IDENT}] Failed to delete {}: {e}", path.display());
        }
    }
}

fn start_background_updater() {
    log::info!("[Bootstrapper::StartBackgroundUpdater] Starting background updater");
    let _ = std::process::Command::new(paths::process())
        .arg("-backgroundupdater")
        .spawn();
}

fn kill_background_updater() {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    let Some(mut sys) = win::new_system() else {
        return;
    };
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    let me = std::process::id();
    for (pid, process) in sys.processes() {
        if pid.as_u32() != me
            && process
                .cmd()
                .iter()
                .any(|a| a.to_string_lossy() == "-backgroundupdater")
        {
            log::info!("[Bootstrapper] Killing background updater (PID {pid})");
            process.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::safe_relative_path;

    #[test]
    fn zip_paths() {
        assert_eq!(
            safe_relative_path("content/fonts/a.ttf").as_deref(),
            Some(r"content\fonts\a.ttf")
        );
        assert_eq!(
            safe_relative_path(r"shaders\x.pack").as_deref(),
            Some(r"shaders\x.pack")
        );
        assert_eq!(safe_relative_path("../evil.dll"), None);
        assert_eq!(safe_relative_path(r"C:\Windows\evil.dll"), None);
        assert_eq!(safe_relative_path("/"), None);
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    #[test]
    #[ignore]
    fn download_extract_and_reuse() {
        let scratch = std::env::temp_dir().join(format!("ruststrap-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        paths::initialize(scratch.clone());
        std::fs::create_dir_all(paths::downloads()).unwrap();
        std::fs::create_dir_all(package_index_dir()).unwrap();

        DEPLOYMENT.initialize_connectivity().unwrap();
        let info = DEPLOYMENT
            .get_info(Some(deployment::DEFAULT_CHANNEL), false)
            .unwrap();
        let manifest = parse_package_manifest(
            &DEPLOYMENT
                .get_package_manifest("", &info.version_guid)
                .unwrap(),
        )
        .unwrap();

        let progress: SharedProgress = Arc::new(Mutex::new(Progress::default()));
        let mut bs = Bootstrapper::new(LaunchSettings::default(), LaunchMode::Player, progress);
        bs.latest_version_guid = info.version_guid.clone();
        bs.latest_version_directory = paths::versions().join(&info.version_guid);
        bs.package_map = crate::roblox::remote_data::PackageMaps::default().for_binary(false);
        bs.manifest = manifest.clone();

        let mut small: Vec<Package> = manifest
            .iter()
            .filter(|p| bs.package_map.contains_key(&p.name))
            .cloned()
            .collect();
        small.sort_by_key(|p| p.packed_size);
        small.truncate(2);

        for p in &small {
            bs.download_package(p).unwrap();
            assert_eq!(
                utilities::md5_file(&p.download_path()).unwrap(),
                p.signature
            );
            bs.extract_package(p, None).unwrap();
            let index =
                std::fs::read_to_string(package_index_dir().join(format!("{}.txt", p.signature)))
                    .unwrap();
            let first = index.lines().next().expect("package has files");
            let prefix = &bs.package_map[&p.name];
            assert!(
                bs.latest_version_directory
                    .join(prefix)
                    .join(first)
                    .exists()
            );
            println!(
                "{}: {} bytes packed, {} files",
                p.name,
                p.packed_size,
                index.lines().count()
            );
        }

        let source = ReuseSource {
            dir: bs.latest_version_directory.clone(),
            hashes: small
                .iter()
                .map(|p| (p.name.clone(), p.signature.clone()))
                .collect(),
            modded: HashSet::new(),
        };
        bs.latest_version_directory = paths::versions().join("version-next");
        let start = Instant::now();
        for p in &small {
            assert!(
                bs.try_reuse_package(p, &source),
                "reuse failed for {}",
                p.name
            );
        }
        println!("reused {} packages in {:?}", small.len(), start.elapsed());

        let _ = std::fs::remove_dir_all(&scratch);
    }
}
