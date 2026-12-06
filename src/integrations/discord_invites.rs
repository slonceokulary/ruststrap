use std::sync::LazyLock;
use std::time::{Duration, Instant};

use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use md5::{Digest, Md5};
use regex::Regex;
use serde_json::json;

use crate::common::app::SETTINGS;
use crate::integrations::activity::{ActivityData, ServerType};
use crate::{common::paths, common::utilities};

pub const APPLICATION_ID: &str = "1300914368070029433";
const MAX_SECRET_LENGTH: usize = 128;

static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^([0-9]{1,20}):([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$",
    )
    .unwrap()
});
static PRIVATE_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9]{1,20}):private:([a-zA-Z0-9-]{1,64})(?::([a-zA-Z0-9-]{1,40}))?$").unwrap()
});
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9-]{1,64}$").unwrap());

pub fn can_host(activity: &ActivityData) -> bool {
    SETTINGS.get().allow_discord_invites && host_allowed(activity)
}

fn host_allowed(activity: &ActivityData) -> bool {
    !activity.job_id.is_empty()
        && (activity.server_type == ServerType::Public
            || (activity.server_type == ServerType::Private
                && CODE.is_match(&activity.access_code)))
}

pub fn party_id(activity: &ActivityData) -> String {
    utilities::hex(&Md5::digest(activity.job_id.as_bytes()))
}

pub fn create_secret(activity: &ActivityData) -> String {
    if activity.server_type != ServerType::Private {
        return format!("{}:{}", activity.place_id, activity.job_id);
    }
    let mut secret = format!("{}:private:{}", activity.place_id, activity.access_code);
    if activity.link_code.len() <= 40
        && CODE.is_match(&activity.link_code)
        && secret.len() + activity.link_code.len() < MAX_SECRET_LENGTH
    {
        secret.push(':');
        secret.push_str(&activity.link_code);
    }
    secret
}

pub fn deeplink_for(secret: &str) -> Option<String> {
    if let Some(c) = SECRET.captures(secret) {
        return Some(format!(
            "roblox://experiences/start?placeId={}&gameInstanceId={}",
            &c[1], &c[2]
        ));
    }
    let c = PRIVATE_SECRET.captures(secret)?;
    let mut link = format!(
        "roblox://experiences/start?placeId={}&accessCode={}",
        &c[1], &c[2]
    );
    if let Some(code) = c.get(3) {
        link.push_str("&linkCode=");
        link.push_str(code.as_str());
    }
    Some(link)
}

#[cfg(windows)]
pub fn register() {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let exe = paths::application().to_string_lossy().into_owned();
    let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(format!(r"Software\Classes\discord-{APPLICATION_ID}"))
    else {
        return;
    };
    let _ = key.set_value("", &format!("URL:Run game {APPLICATION_ID} protocol"));
    let _ = key.set_value("URL Protocol", &"");
    if let Ok((icon, _)) = key.create_subkey("DefaultIcon") {
        let _ = icon.set_value("", &exe);
    }
    if let Ok((cmd, _)) = key.create_subkey(r"shell\open\command") {
        let _ = cmd.set_value("", &format!("\"{exe}\" -discordjoin"));
    }
}

pub fn run_join() -> bool {
    const IDENT: &str = "DiscordInvites::WaitForJoinSecret";
    let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
    std::thread::spawn(move || {
        let mut client = DiscordIpcClient::new(APPLICATION_ID);
        if client.connect().is_err() {
            let _ = tx.send(None);
            return;
        }
        let subscribe = json!({ "cmd": "SUBSCRIBE", "evt": "ACTIVITY_JOIN", "args": {}, "nonce": format!("{:x}", rand::random::<u64>()) });
        if client.send(subscribe, 1).is_err() {
            let _ = tx.send(None);
            return;
        }
        let deadline = Instant::now() + Duration::from_secs(35);
        while Instant::now() < deadline {
            let Ok((_, msg)) = client.recv() else { break };
            if msg.get("evt").and_then(|e| e.as_str()) == Some("ACTIVITY_JOIN")
                && let Some(secret) = msg.pointer("/data/secret").and_then(|s| s.as_str())
            {
                let _ = tx.send(Some(secret.to_string()));
                return;
            }
        }
        let _ = tx.send(None);
    });

    log::info!("[{IDENT}] Waiting for Discord to send the invite");
    let secret = rx.recv_timeout(Duration::from_secs(40)).ok().flatten();
    let Some(link) = secret.as_deref().and_then(deeplink_for) else {
        log::info!("[{IDENT}] No valid invite received");
        return false;
    };
    log::info!("[DiscordInvites::Join] Joining from a Discord invite");
    let exe = if paths::application().exists() {
        paths::application()
    } else {
        paths::process()
    };
    std::process::Command::new(exe).arg(link).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(kind: ServerType) -> ActivityData {
        ActivityData {
            place_id: 1818,
            job_id: "0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7".into(),
            server_type: kind,
            access_code: "abc-123".into(),
            link_code: "999".into(),
            ..Default::default()
        }
    }

    #[test]
    fn public_secret_roundtrip() {
        let s = create_secret(&data(ServerType::Public));
        assert_eq!(s, "1818:0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7");
        assert_eq!(
            deeplink_for(&s).as_deref(),
            Some(
                "roblox://experiences/start?placeId=1818&gameInstanceId=0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7"
            )
        );
    }

    #[test]
    fn private_secret_roundtrip() {
        let s = create_secret(&data(ServerType::Private));
        assert_eq!(s, "1818:private:abc-123:999");
        assert_eq!(
            deeplink_for(&s).as_deref(),
            Some("roblox://experiences/start?placeId=1818&accessCode=abc-123&linkCode=999")
        );
    }

    #[test]
    fn rejects_garbage_and_reserved() {
        assert_eq!(deeplink_for("1818:not-a-guid"), None);
        assert_eq!(deeplink_for("calc.exe"), None);
        assert!(!host_allowed(&data(ServerType::Reserved)));
        assert!(host_allowed(&data(ServerType::Public)));
    }
}
