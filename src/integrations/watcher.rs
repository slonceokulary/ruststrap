use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use anyhow::{Context, Result};
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::common::app::{self, SETTINGS};
use crate::common::settings::{IconPreset, Settings};
use crate::integrations::activity::{ActivityEvent, ActivityWatcher};
use crate::integrations::rpc::{PresenceCommand, RichPresence};
use crate::integrations::tray::{MenuState, Tray, TrayCommand, TrayHandler};
use crate::performance::optimizer::RuntimeOptimizer;
use crate::platform::win::{self, NamedMutex};
use crate::roblox::game_join::PrivateServerData;
use crate::{
    bootstrap::cleaner, common::paths, integrations::matchmaking, integrations::tray,
    roblox::roblox_storage,
};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, rename_all = "PascalCase")]
pub struct WatcherData {
    pub process_id: u32,
    pub log_file: String,
    pub autoclose_pids: Vec<u32>,
    pub handle: i64,
    pub private_server: Option<PrivateServerData>,
}

impl WatcherData {
    pub fn decode(arg: &str) -> Result<Self> {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(arg)
            .context("watcher data is not base64")?;
        serde_json::from_slice(&bytes).context("watcher data is invalid")
    }
}

struct Session {
    pid: u32,
    settings: Settings,
    optimizer: RuntimeOptimizer,
    activity: Arc<Mutex<ActivityWatcher>>,
    events: mpsc::Receiver<ActivityEvent>,
    rpc: Option<mpsc::Sender<PresenceCommand>>,
    rpc_visible: bool,
    location: Arc<Mutex<Option<String>>>,
    notified_job: Option<String>,
}

impl TrayHandler for Session {
    fn tick(&mut self, tray: &Tray) -> bool {
        self.optimizer.tick();

        while let Ok(event) = self.events.try_recv() {
            match event {
                ActivityEvent::GameJoin if self.settings.show_server_details => {
                    let data = self.activity.lock().unwrap().data.clone();
                    *self.location.lock().unwrap() = None;
                    let location = self.location.clone();
                    std::thread::spawn(move || {
                        let found = matchmaking::server_location(&data.machine_address);
                        *location.lock().unwrap() = Some(found.unwrap_or_else(|| "Unknown".into()));
                    });
                }
                ActivityEvent::GameLeave => {
                    *self.location.lock().unwrap() = None;
                    self.notified_job = None;
                }
                _ => {}
            }
        }

        if self.settings.show_server_details {
            let (in_game, job) = {
                let a = self.activity.lock().unwrap();
                (a.in_game, a.data.job_id.clone())
            };
            let location = self.location.lock().unwrap().clone();
            if in_game
                && self.notified_job.as_deref() != Some(job.as_str())
                && let Some(location) = location
            {
                tray.notify(
                    crate::ui::i18n::tr("Connected to server"),
                    &format!("{}: {location}", crate::ui::i18n::tr("Location")),
                );
                self.notified_job = Some(job);
            }
        }

        win::is_process_alive(self.pid)
    }

    fn menu(&self) -> MenuState {
        let a = self.activity.lock().unwrap();
        let in_game = a.in_game && !a.data.job_id.is_empty();
        let server_details = in_game.then(|| match self.location.lock().unwrap().clone() {
            Some(location) => format!("{}: {location}", crate::ui::i18n::tr("Server")),
            None => crate::ui::i18n::tr("Server details").to_string(),
        });
        MenuState {
            title: format!("{} {}", app::PROJECT_NAME, app::VERSION),
            rich_presence: self.rpc.as_ref().map(|_| self.rpc_visible),
            can_invite: in_game,
            server_details,
            can_rejoin: !a.history.is_empty(),
        }
    }

    fn command(&mut self, _tray: &Tray, command: TrayCommand) {
        match command {
            TrayCommand::ToggleRichPresence => {
                self.rpc_visible = !self.rpc_visible;
                if let Some(tx) = &self.rpc {
                    let _ = tx.send(PresenceCommand::SetVisible(self.rpc_visible));
                }
            }
            TrayCommand::CopyInvite => {
                let link = self.activity.lock().unwrap().data.invite_deeplink();
                tray::copy_to_clipboard(&link);
            }
            TrayCommand::ServerDetails => {
                let data = self.activity.lock().unwrap().data.clone();
                let location = self
                    .location
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| "Not available".into());
                let uptime = data
                    .server_start
                    .map(|start| {
                        let secs = (chrono::Utc::now() - start).num_seconds().max(0);
                        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
                    })
                    .unwrap_or_else(|| "Not available".into());
                let text = format!(
                    "Instance ID: {}\nServer type: {:?}\nLocation: {location}\nUptime: {uptime}\n\nCopy the instance ID?",
                    data.job_id, data.server_type
                );
                if win::ask_yes_no(&text, win::MessageLevel::Info) {
                    tray::copy_to_clipboard(&data.job_id);
                }
            }
            TrayCommand::RejoinLast => {
                let last = self.activity.lock().unwrap().history.first().cloned();
                if let Some(last) = last {
                    let link = format!(
                        "roblox://experiences/start?placeId={}&gameInstanceId={}",
                        last.place_id, last.job_id
                    );
                    let _ = std::process::Command::new(launcher_exe()).arg(link).spawn();
                }
            }
            TrayCommand::CloseRoblox => {
                win::kill_process(self.pid);
            }
        }
    }
}

fn launcher_exe() -> std::path::PathBuf {
    let installed = paths::application();
    if installed.exists() {
        installed
    } else {
        paths::process()
    }
}

pub fn run(arg: Option<&str>, test_mode: bool) -> Result<()> {
    const IDENT: &str = "Watcher";

    let Some(_lock) =
        NamedMutex::acquire(&format!("{}-Watcher", app::PROJECT_NAME), Duration::ZERO)
    else {
        log::info!("[{IDENT}] Watcher instance already exists");
        return Ok(());
    };

    let data = WatcherData::decode(arg.context("Watcher data not specified")?)?;
    let settings = SETTINGS.snapshot();
    log::info!("[{IDENT}] Watching Roblox PID {}", data.process_id);

    let optimizer = RuntimeOptimizer::start(data.process_id, data.handle as isize);

    if settings.enable_window_manipulation && data.handle != 0 {
        apply_window_tweaks(data.handle as isize, data.process_id, &settings);
    }

    let stop = Arc::new(AtomicBool::new(false));
    let wheel_thread = settings.racing_wheel.enabled.then(|| {
        let wheel = settings.racing_wheel.clone();
        let stop = stop.clone();
        let pid = data.process_id;
        std::thread::spawn(move || crate::integrations::wheel::run_bridge(wheel, stop, pid))
    });
    let activity = Arc::new(Mutex::new(ActivityWatcher::new(
        data.private_server.clone(),
    )));
    let (tray_tx, tray_rx) = mpsc::channel::<ActivityEvent>();
    let rpc_enabled = settings.enable_activity_tracking && settings.use_discord_rich_presence;
    let (rpc_tx, rpc_rx) = mpsc::channel::<PresenceCommand>();

    if settings.enable_activity_tracking && !data.log_file.is_empty() {
        let stop = stop.clone();
        let activity = activity.clone();
        let log_file = data.log_file.clone();
        let pid = data.process_id;
        let disable_app = settings.use_disable_app_patch;
        let rpc_tx = rpc_enabled.then(|| rpc_tx.clone());
        std::thread::spawn(move || {
            let result = crate::integrations::activity::tail(
                std::path::Path::new(&log_file),
                &stop,
                |line| {
                    let event = activity.lock().unwrap().read_entry(line);
                    if let Some(event) = event {
                        if event == ActivityEvent::AppClose && disable_app {
                            log::info!("[{IDENT}] Received desktop app exit, closing Roblox");
                            win::kill_process(pid);
                        }
                        if let Some(tx) = &rpc_tx {
                            let _ = tx.send(PresenceCommand::Activity(event.clone()));
                        }
                        let _ = tray_tx.send(event);
                    }
                },
            );
            if let Err(e) = result {
                log::warn!("[{IDENT}] Log tailing stopped: {e}");
            }
        });
    }

    let rpc_thread = rpc_enabled.then(|| {
        let activity = activity.clone();
        std::thread::spawn(move || {
            let mut rpc = RichPresence::new();
            for message in rpc_rx {
                match message {
                    PresenceCommand::SetVisible(visible) => rpc.set_visible(visible),
                    PresenceCommand::Stop => break,
                    PresenceCommand::Activity(event) => {
                        log::info!("[DiscordRichPresence] Activity event: {event:?}");
                        let (in_game, snapshot) = {
                            let a = activity.lock().unwrap();
                            (a.in_game, a.data.clone())
                        };
                        match event {
                            ActivityEvent::GameJoin | ActivityEvent::GameLeave => {
                                rpc.set_current_game(in_game, &snapshot)
                            }
                            ActivityEvent::Rpc(message) => rpc.process_message(&message, &snapshot),
                            _ => {}
                        }
                    }
                }
            }
        })
    });
    win::trim_self();

    let session = Session {
        pid: data.process_id,
        settings: settings.clone(),
        optimizer,
        activity: activity.clone(),
        events: tray_rx,
        rpc: rpc_enabled.then(|| rpc_tx.clone()),
        rpc_visible: true,
        location: Arc::new(Mutex::new(None)),
        notified_job: None,
    };
    tray::run(app::PROJECT_NAME, session);

    log::info!("[{IDENT}] Roblox has exited");
    stop.store(true, Ordering::Relaxed);
    if let Some(t) = wheel_thread {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !t.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = rpc_tx.send(PresenceCommand::Stop);
    if let Some(t) = rpc_thread {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !t.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    roblox_storage::apply();

    for pid in &data.autoclose_pids {
        log::info!("[{IDENT}] Closing auto-close integration (PID {pid})");
        win::kill_process(*pid);
    }

    if settings.cleaner_options.max_age_days().is_some() {
        cleaner::do_cleaning();
    }

    if test_mode {
        let _ = std::process::Command::new(paths::process())
            .args(["-settings", "-testmode"])
            .spawn();
    }
    Ok(())
}

pub fn icon_file(preset: IconPreset, custom: &str) -> Option<String> {
    if preset == IconPreset::Custom {
        return (!custom.is_empty()).then(|| custom.to_string());
    }
    let bytes = preset.bytes()?;
    let path = paths::base().join("Icons").join(format!("{preset:?}.ico"));
    if !path.exists() {
        let _ = std::fs::create_dir_all(path.parent()?);
        std::fs::write(&path, bytes).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
}

fn apply_window_tweaks(hwnd: isize, pid: u32, settings: &Settings) {
    const IDENT: &str = "WindowManipulation";

    if settings.fake_borderless_fullscreen {
        log::info!("[{IDENT}] Setting Roblox to borderless fullscreen");
        win::window::fake_borderless(hwnd);
    }

    if let Some(icon) = icon_file(settings.roblox_icon, &settings.roblox_icon_custom_location)
        && !win::window::set_icon_from_file(hwnd, &icon)
    {
        log::warn!("[{IDENT}] Couldn't load icon {icon}");
    }

    let title = settings.roblox_title.clone();
    if title != "Roblox" && !title.is_empty() {
        win::window::set_title(hwnd, &title);
        std::thread::spawn(move || {
            while win::is_process_alive(pid) {
                if win::window::get_title(hwnd) != title {
                    log::info!("[{IDENT}] Setting Roblox title back to {title}");
                    win::window::set_title(hwnd, &title);
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watcher_data_roundtrip() {
        let d = WatcherData {
            process_id: 5,
            log_file: "x.log".into(),
            autoclose_pids: vec![1, 2],
            handle: 9,
            private_server: None,
        };
        let enc = base64::engine::general_purpose::STANDARD.encode(serde_json::to_vec(&d).unwrap());
        let back = WatcherData::decode(&enc).unwrap();
        assert_eq!(back.process_id, 5);
        assert_eq!(back.autoclose_pids, vec![1, 2]);
    }
}
