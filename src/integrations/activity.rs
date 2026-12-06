use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, NaiveDateTime, Utc};
use regex::Regex;
use serde::Deserialize;

use crate::roblox::game_join::PrivateServerData;

const GAME_MESSAGE_ENTRY: &str = "[FLog::CreatorOutput] [BloxstrapRPC]";
const GAME_JOINING_ENTRY: &str = "[FLog::Output] ! Joining game";
const GAME_TELEPORTING_ENTRY: &str =
    "[FLog::UgcExperienceController] UgcExperienceController: doTeleport: joinScriptUrl";
const GAME_JOINING_UNIVERSE_ENTRY: &str = "[FLog::GameJoinLoadTime] Report game_join_loadtime:";
const GAME_JOINING_UDMUX_ENTRY: &str = "[FLog::Network] UDMUX Address = ";
const GAME_JOINED_ENTRY: &str = "[FLog::Network] serverId:";
const GAME_DISCONNECTED_ENTRY: &str = "[FLog::Network] Time to disconnect replication data:";
const GAME_LEAVING_ENTRY: &str = "[FLog::SingleSurfaceApp] leaveUGCGameInternal";
const GAME_SERVER_UPTIME_ENTRY: &str = "[FLog::Output] Server Prefix: ";

static JOINING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"! Joining game '([0-9a-f\-]{36})' place ([0-9]+) at ([0-9\.]+)").unwrap()
});
static REFERRAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"referral_page:([^,]+)").unwrap());
static TELEPORT_JOIN_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"JoinTypeId"%3a(\d+)%2c"#).unwrap());
static UNIVERSE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"universeid:([0-9]+).*userid:([0-9]+)").unwrap());
static UDMUX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"UDMUX Address = ([0-9\.]+), Port = [0-9]+ \| RCC Server Address = ([0-9\.]+), Port = [0-9]+").unwrap()
});
static JOINED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"serverId: ([0-9\.]+)\|[0-9]+").unwrap());
static MESSAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[BloxstrapRPC\] (.*)").unwrap());
static UPTIME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Server Prefix:.+_(\d{8}T\d{6}Z)_RCC_[0-9a-z]+").unwrap());

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ServerType {
    #[default]
    Public,
    Private,
    Reserved,
}

#[derive(Clone, Debug, Default)]
pub struct ActivityData {
    pub universe_id: i64,
    pub place_id: i64,
    pub job_id: String,
    pub user_id: i64,
    pub machine_address: String,
    pub is_teleport: bool,
    pub server_type: ServerType,
    pub access_code: String,
    pub link_code: String,
    pub time_joined: Option<DateTime<Local>>,
    pub time_left: Option<DateTime<Local>>,
    pub server_start: Option<DateTime<Utc>>,
    pub rpc_launch_data: String,
    pub root_time_joined: Option<DateTime<Local>>,
}

impl ActivityData {
    pub fn invite_deeplink(&self) -> String {
        if self.server_type == ServerType::Private && !self.link_code.is_empty() {
            return format!(
                "https://www.roblox.com/games/{}?privateServerLinkCode={}",
                self.place_id, self.link_code
            );
        }
        let mut link = format!(
            "https://www.roblox.com/games/start?placeId={}&gameInstanceId={}",
            self.place_id, self.job_id
        );
        if !self.rpc_launch_data.is_empty() {
            link.push_str(&format!(
                "&launchData={}",
                urlencoding::encode(&self.rpc_launch_data)
            ));
        }
        link
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct RpcMessage {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub data: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ActivityEvent {
    GameJoin,
    GameLeave,
    AppClose,
    Rpc(RpcMessage),
    ServerUptimeKnown,
}

#[derive(Default)]
pub struct ActivityWatcher {
    pub in_game: bool,
    pub data: ActivityData,
    pub history: Vec<ActivityData>,
    pub private_server: Option<PrivateServerData>,
    private_code_used: bool,
    teleport_marker: bool,
    reserved_teleport_marker: bool,
    last_rpc: Option<Instant>,
    entries_read: u64,
}

impl ActivityWatcher {
    pub fn new(private_server: Option<PrivateServerData>) -> Self {
        Self {
            private_server,
            ..Default::default()
        }
    }

    pub fn read_entry(&mut self, entry: &str) -> Option<ActivityEvent> {
        const IDENT: &str = "ActivityWatcher::ReadLogEntry";
        self.entries_read += 1;
        if self.entries_read.is_multiple_of(500) {
            log::info!("[{IDENT}] Read {} log entries", self.entries_read);
        }

        let idx = entry.find(' ')?;
        let msg = &entry[idx + 1..];

        if msg.starts_with(GAME_LEAVING_ENTRY) {
            log::info!("[{IDENT}] User is back into the desktop app");
            if self.data.place_id != 0 && !self.in_game {
                log::info!("[{IDENT}] User appears to be leaving from a cancelled/errored join");
                self.data = ActivityData::default();
            }
            return Some(ActivityEvent::AppClose);
        }

        if !self.in_game && self.data.place_id == 0 {
            if msg.starts_with(GAME_JOINING_ENTRY) {
                let Some(c) = JOINING.captures(msg) else {
                    log::info!("[{IDENT}] Failed to assert format for game join entry: {msg}");
                    return None;
                };
                self.data.place_id = c[2].parse().unwrap_or(0);
                self.data.job_id = c[1].to_string();
                self.data.machine_address = c[3].to_string();
                if std::mem::take(&mut self.teleport_marker) {
                    self.data.is_teleport = true;
                }
                if std::mem::take(&mut self.reserved_teleport_marker) {
                    self.data.server_type = ServerType::Reserved;
                }
                log::info!("[{IDENT}] Joining game (place {})", self.data.place_id);
            }
            return None;
        }

        if !self.in_game {
            if msg.starts_with(GAME_JOINING_UNIVERSE_ENTRY) {
                let Some(c) = UNIVERSE.captures(msg) else {
                    log::info!("[{IDENT}] Failed to assert format for game join universe entry");
                    return None;
                };
                self.data.universe_id = c[1].parse().unwrap_or(0);
                self.data.user_id = c[2].parse().unwrap_or(0);

                if let Some(r) = REFERRAL.captures(msg) {
                    let referral = r[1].to_ascii_lowercase();
                    if referral.contains("requestprivategame")
                        || referral.contains("gamedetailpagejshybridevent")
                    {
                        self.data.server_type = ServerType::Private;
                        if !self.private_code_used
                            && let Some(ps) = &self.private_server
                            && ps.place_id == self.data.place_id
                        {
                            self.data.access_code = ps.access_code.clone();
                            self.data.link_code = ps.link_code.clone().unwrap_or_default();
                            self.private_code_used = true;
                        }
                    }
                }

                if let Some(last) = self.history.first()
                    && self.data.universe_id == last.universe_id
                    && self.data.is_teleport
                {
                    self.data.root_time_joined = last.root_time_joined.or(last.time_joined);
                }
            } else if msg.starts_with(GAME_JOINING_UDMUX_ENTRY) {
                match UDMUX.captures(msg) {
                    Some(c) if c[2] == self.data.machine_address => {
                        self.data.machine_address = c[1].to_string();
                        log::info!("[{IDENT}] Server is UDMUX protected");
                    }
                    _ => log::info!("[{IDENT}] Failed to assert format for game join UDMUX entry"),
                }
            } else if msg.starts_with(GAME_JOINED_ENTRY) {
                match JOINED.captures(msg) {
                    Some(c) if c[1] == self.data.machine_address => {
                        log::info!("[{IDENT}] Joined game (place {})", self.data.place_id);
                        self.in_game = true;
                        self.data.time_joined = Some(Local::now());
                        return Some(ActivityEvent::GameJoin);
                    }
                    _ => log::info!("[{IDENT}] Failed to assert format for game joined entry"),
                }
            }
            return None;
        }

        if msg.starts_with(GAME_DISCONNECTED_ENTRY) {
            log::info!(
                "[{IDENT}] Disconnected from game (place {})",
                self.data.place_id
            );
            let mut finished = std::mem::take(&mut self.data);
            finished.time_left = Some(Local::now());
            self.history.insert(0, finished);
            self.history.truncate(50);
            self.in_game = false;
            return Some(ActivityEvent::GameLeave);
        }

        if msg.starts_with(GAME_TELEPORTING_ENTRY) {
            log::info!("[{IDENT}] Initiating teleport to server");
            self.teleport_marker = true;
            if let Some(id) = TELEPORT_JOIN_TYPE
                .captures(msg)
                .and_then(|c| c[1].parse::<i32>().ok())
                && (id == 3 || id == 4)
            {
                self.reserved_teleport_marker = true;
                log::info!("[{IDENT}] Detected reserved server teleport");
            }
            return None;
        }

        if msg.starts_with(GAME_MESSAGE_ENTRY) {
            let raw = MESSAGE.captures(msg)?.get(1)?.as_str().to_string();
            if self
                .last_rpc
                .is_some_and(|t| t.elapsed() <= Duration::from_secs(1))
            {
                log::info!("[{IDENT}] Dropping message as ratelimit has been hit");
                return None;
            }
            let Ok(message) = serde_json::from_str::<RpcMessage>(&raw) else {
                log::info!("[{IDENT}] Failed to parse message! (JSON deserialization failed)");
                return None;
            };
            if message.command.is_empty() {
                return None;
            }
            if message.command == "SetLaunchData" {
                let data = message.data.as_str()?;
                if data.len() > 200 {
                    log::info!("[{IDENT}] Data cannot be longer than 200 characters");
                    return None;
                }
                self.data.rpc_launch_data = data.to_string();
            }
            self.last_rpc = Some(Instant::now());
            return Some(ActivityEvent::Rpc(message));
        }

        if msg.starts_with(GAME_SERVER_UPTIME_ENTRY) {
            let c = UPTIME.captures(msg)?;
            if let Ok(t) = NaiveDateTime::parse_from_str(&c[1], "%Y%m%dT%H%M%SZ") {
                self.data.server_start = Some(t.and_utc());
            }
            return Some(ActivityEvent::ServerUptimeKnown);
        }

        None
    }
}

pub fn tail(path: &Path, stop: &AtomicBool, mut on_line: impl FnMut(&str)) -> std::io::Result<()> {
    let file = std::fs::OpenOptions::new().read(true).open(path)?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut pending = String::new();

    while !stop.load(Ordering::Relaxed) {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            std::thread::sleep(Duration::from_millis(500));
            let pos = reader.stream_position()?;
            reader.seek(SeekFrom::Start(pos))?;
            continue;
        }
        if !line.ends_with('\n') {
            pending.push_str(&line);
            continue;
        }
        if pending.is_empty() {
            on_line(line.trim_end_matches(['\r', '\n']));
        } else {
            pending.push_str(&line);
            on_line(pending.trim_end_matches(['\r', '\n']));
            pending.clear();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TS: &str = "2026-12-05T12:00:00.000Z,1.0,abcd,6";

    fn line(msg: &str) -> String {
        format!("{TS} {msg}")
    }

    fn join(w: &mut ActivityWatcher) {
        assert_eq!(
            w.read_entry(&line("[FLog::Output] ! Joining game '0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7' place 1818 at 128.116.1.2")),
            None
        );
        w.read_entry(&line("[FLog::GameJoinLoadTime] Report game_join_loadtime: placeid:1818, universeid:13058, referral_page:RequestGame, userid:42, other:1"));
        assert_eq!(
            w.read_entry(&line("[FLog::Network] serverId: 128.116.1.2|53640")),
            Some(ActivityEvent::GameJoin)
        );
    }

    #[test]
    fn join_and_leave() {
        let mut w = ActivityWatcher::new(None);
        join(&mut w);
        assert!(w.in_game);
        assert_eq!(w.data.place_id, 1818);
        assert_eq!(w.data.universe_id, 13058);
        assert_eq!(w.data.user_id, 42);
        assert_eq!(w.data.job_id, "0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7");
        assert_eq!(
            w.read_entry(&line(
                "[FLog::Network] Time to disconnect replication data: 0.0123"
            )),
            Some(ActivityEvent::GameLeave)
        );
        assert!(!w.in_game);
        assert_eq!(w.history.len(), 1);
        assert_eq!(w.data.place_id, 0);
    }

    #[test]
    fn udmux_rewrites_address() {
        let mut w = ActivityWatcher::new(None);
        w.read_entry(&line("[FLog::Output] ! Joining game '0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7' place 5 at 10.0.0.1"));
        w.read_entry(&line("[FLog::Network] UDMUX Address = 128.116.9.9, Port = 1 | RCC Server Address = 10.0.0.1, Port = 2"));
        assert_eq!(w.data.machine_address, "128.116.9.9");
        assert_eq!(
            w.read_entry(&line("[FLog::Network] serverId: 128.116.9.9|1")),
            Some(ActivityEvent::GameJoin)
        );
    }

    #[test]
    fn rpc_message_and_ratelimit() {
        let mut w = ActivityWatcher::new(None);
        join(&mut w);
        let ev = w.read_entry(&line(
            r#"[FLog::CreatorOutput] [BloxstrapRPC] {"command":"SetLaunchData","data":"hello"}"#,
        ));
        assert!(matches!(ev, Some(ActivityEvent::Rpc(ref m)) if m.command == "SetLaunchData"));
        assert_eq!(w.data.rpc_launch_data, "hello");
        assert_eq!(
            w.read_entry(&line(
                r#"[FLog::CreatorOutput] [BloxstrapRPC] {"command":"SetRichPresence","data":{}}"#
            )),
            None
        );
    }

    #[test]
    fn private_server_detection() {
        let ps = PrivateServerData {
            place_id: 1818,
            access_code: "abc".into(),
            link_code: Some("99".into()),
        };
        let mut w = ActivityWatcher::new(Some(ps));
        w.read_entry(&line("[FLog::Output] ! Joining game '0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7' place 1818 at 1.2.3.4"));
        w.read_entry(&line("[FLog::GameJoinLoadTime] Report game_join_loadtime: universeid:1, referral_page:RequestPrivateGame, userid:2"));
        assert_eq!(w.data.server_type, ServerType::Private);
        assert_eq!(w.data.access_code, "abc");
        assert_eq!(w.data.link_code, "99");
    }

    #[test]
    fn cancelled_join_resets() {
        let mut w = ActivityWatcher::new(None);
        w.read_entry(&line("[FLog::Output] ! Joining game '0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7' place 7 at 1.2.3.4"));
        assert_eq!(
            w.read_entry(&line("[FLog::SingleSurfaceApp] leaveUGCGameInternal")),
            Some(ActivityEvent::AppClose)
        );
        assert_eq!(w.data.place_id, 0);
    }

    #[test]
    fn server_uptime() {
        let mut w = ActivityWatcher::new(None);
        join(&mut w);
        assert_eq!(
            w.read_entry(&line(
                "[FLog::Output] Server Prefix: abc_20261205T101112Z_RCC_deadbeef"
            )),
            Some(ActivityEvent::ServerUptimeKnown)
        );
        assert_eq!(
            w.data.server_start.unwrap().to_rfc3339(),
            "2026-12-05T10:11:12+00:00"
        );
    }

    #[test]
    fn multiline_garbage_ignored() {
        let mut w = ActivityWatcher::new(None);
        assert_eq!(w.read_entry("no-space-here"), None);
    }
}
