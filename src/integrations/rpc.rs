use std::collections::HashMap;

use discord_rich_presence::activity::{
    Activity, Assets, Button, Party, Secrets, StatusDisplayType, Timestamps,
};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde::Deserialize;
use serde_json::Value;

use crate::common::app::SETTINGS;
use crate::integrations::activity::{ActivityData, ActivityEvent, RpcMessage, ServerType};
use crate::{common::http, integrations::discord_invites};

const APPLICATION_ID: &str = discord_invites::APPLICATION_ID;

pub enum PresenceCommand {
    Activity(ActivityEvent),
    SetVisible(bool),
    Stop,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Presence {
    details: String,
    state: String,
    start: Option<i64>,
    end: Option<i64>,
    large_image: String,
    large_text: String,
    small_image: String,
    small_text: String,
    buttons: Vec<(String, String)>,
    party: Option<(String, i32)>,
    join_secret: Option<String>,
}

#[derive(Deserialize)]
struct ApiArray<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct Creator {
    #[serde(default)]
    name: String,
    #[serde(default, rename = "hasVerifiedBadge")]
    verified: bool,
}

#[derive(Deserialize)]
struct Game {
    #[serde(default)]
    name: String,
    creator: Creator,
    #[serde(default, rename = "maxPlayers")]
    max_players: i32,
}

#[derive(Deserialize)]
struct Thumb {
    #[serde(default, rename = "imageUrl")]
    image_url: Option<String>,
}

#[derive(Deserialize)]
struct User {
    #[serde(default)]
    name: String,
    #[serde(default, rename = "displayName")]
    display_name: String,
}

struct UniverseInfo {
    name: String,
    creator: String,
    verified: bool,
    icon: String,
    max_players: i32,
}

pub struct RichPresence {
    client: Option<DiscordIpcClient>,
    current: Option<Presence>,
    original: Option<Presence>,
    universe_cache: HashMap<i64, std::sync::Arc<UniverseInfo>>,
    asset_cache: HashMap<u64, String>,
    visible: bool,
}

fn first_thumb(url: &str) -> Option<String> {
    http::get_json::<ApiArray<Thumb>>(url)
        .ok()?
        .data
        .into_iter()
        .next()?
        .image_url
}

impl RichPresence {
    pub fn new() -> Self {
        let client = DiscordIpcClient::new(APPLICATION_ID);
        let mut me = Self {
            client: None,
            current: None,
            original: None,
            universe_cache: HashMap::new(),
            asset_cache: HashMap::new(),
            visible: true,
        };
        if SETTINGS.get().allow_discord_invites {
            discord_invites::register();
        }
        let mut client = client;
        match client.connect() {
            Ok(()) => {
                log::info!("[DiscordRichPresence] Established connection with Discord RPC");
                me.client = Some(client);
            }
            Err(e) => log::info!(
                "[DiscordRichPresence] Discord isn't reachable ({e}); will retry on next update"
            ),
        }
        me
    }

    fn ensure_connected(&mut self) -> bool {
        if self.client.is_some() {
            return true;
        }
        let mut client = DiscordIpcClient::new(APPLICATION_ID);
        if client.connect().is_ok() {
            self.client = Some(client);
            true
        } else {
            false
        }
    }

    fn universe(&mut self, universe_id: i64) -> Option<std::sync::Arc<UniverseInfo>> {
        if let Some(u) = self.universe_cache.get(&universe_id) {
            return Some(u.clone());
        }
        let game = http::get_json::<ApiArray<Game>>(&format!(
            "https://games.roblox.com/v1/games?universeIds={universe_id}"
        ))
        .ok()?
        .data
        .into_iter()
        .next()?;
        let icon = first_thumb(&format!(
            "https://thumbnails.roblox.com/v1/games/icons?universeIds={universe_id}&returnPolicy=PlaceHolder&size=512x512&format=Png&isCircular=false"
        ))
        .unwrap_or_else(|| "roblox".into());
        let info = std::sync::Arc::new(UniverseInfo {
            name: game.name,
            creator: game.creator.name,
            verified: game.creator.verified,
            icon,
            max_players: game.max_players,
        });
        self.universe_cache.insert(universe_id, info.clone());
        Some(info)
    }

    fn buttons(data: &ActivityData) -> Vec<(String, String)> {
        let mut buttons = Vec::new();
        let s = SETTINGS.get();
        if !s.hide_rpc_buttons
            && (data.server_type == ServerType::Public
                || (data.server_type == ServerType::Reserved && !data.rpc_launch_data.is_empty()))
        {
            buttons.push(("Join server".to_string(), data.invite_deeplink()));
        } else {
            buttons.push((
                "See game page".to_string(),
                format!("https://www.roblox.com/games/{}", data.place_id),
            ));
        }
        buttons.push((
            format!("Get {}", crate::common::app::PROJECT_NAME),
            format!(
                "https://github.com/{}",
                crate::common::app::PROJECT_REPOSITORY
            ),
        ));
        buttons
    }

    pub fn set_current_game(&mut self, in_game: bool, data: &ActivityData) {
        const IDENT: &str = "DiscordRichPresence::SetCurrentGame";
        if !in_game {
            log::info!("[{IDENT}] Not in game, clearing presence");
            self.current = None;
            self.original = None;
            self.update();
            return;
        }

        let universe = self.universe(data.universe_id).unwrap_or_else(|| {
            log::info!(
                "[{IDENT}] Couldn't load details for universe {}, using a generic presence",
                data.universe_id
            );
            std::sync::Arc::new(UniverseInfo {
                name: "Roblox".into(),
                creator: "Roblox".into(),
                verified: false,
                icon: "roblox".into(),
                max_players: 0,
            })
        });
        log::info!(
            "[{IDENT}] Setting presence for '{}' (place {})",
            universe.name,
            data.place_id
        );

        let (mut small_image, mut small_text) = (
            "roblox".to_string(),
            format!("via {}", crate::common::app::PROJECT_NAME),
        );
        if SETTINGS.get().show_account_on_rich_presence && data.user_id != 0 {
            if let Ok(user) = http::get_json::<User>(&format!(
                "https://users.roblox.com/v1/users/{}",
                data.user_id
            )) {
                small_text = format!("Playing on {} (@{})", user.display_name, user.name);
            }
            if let Some(url) = first_thumb(&format!(
                "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={}&size=180x180&format=Png&isCircular=false",
                data.user_id
            )) {
                small_image = url;
            }
        }

        let state = match data.server_type {
            ServerType::Private => "In a private server".to_string(),
            ServerType::Reserved => "In a reserved server".to_string(),
            ServerType::Public => format!(
                "by {}{}",
                universe.creator,
                if universe.verified { " ☑️" } else { "" }
            ),
        };
        let mut name = universe.name.clone();
        if name.chars().count() < 2 {
            name.push_str("\u{2800}\u{2800}\u{2800}");
        }
        let started = data
            .root_time_joined
            .or(data.time_joined)
            .map(|t| t.timestamp_millis());

        let hosting = discord_invites::can_host(data);
        if hosting {
            log::info!("[{IDENT}] Letting Discord friends join this server");
        }
        let presence = Presence {
            details: name,
            state,
            start: started,
            end: None,
            large_image: universe.icon.clone(),
            large_text: universe.name.clone(),
            small_image,
            small_text,
            buttons: if hosting {
                Vec::new()
            } else {
                Self::buttons(data)
            },
            party: hosting.then(|| (discord_invites::party_id(data), universe.max_players.max(2))),
            join_secret: hosting.then(|| discord_invites::create_secret(data)),
        };
        self.original = Some(presence.clone());
        self.current = Some(presence);
        self.update();
    }

    fn asset_url(&mut self, asset_id: u64) -> Option<String> {
        if let Some(u) = self.asset_cache.get(&asset_id) {
            return Some(u.clone());
        }
        let url = first_thumb(&format!(
            "https://thumbnails.roblox.com/v1/assets?assetIds={asset_id}&returnPolicy=PlaceHolder&size=512x512&format=Png&isCircular=false"
        ))?;
        if self.asset_cache.len() > 20 {
            self.asset_cache.clear();
        }
        self.asset_cache.insert(asset_id, url.clone());
        Some(url)
    }

    pub fn process_message(&mut self, message: &RpcMessage, data: &ActivityData) {
        let (Some(current), Some(original)) = (self.current.clone(), self.original.clone()) else {
            return;
        };
        let mut p = current;

        match message.command.as_str() {
            "SetLaunchData" => p.buttons = Self::buttons(data),
            "SetRichPresence" => {
                let d = &message.data;
                let text = |key: &str, cur: &mut String, orig: &str| match d
                    .get(key)
                    .and_then(Value::as_str)
                {
                    Some("<reset>") => *cur = orig.to_string(),
                    Some(v) => *cur = v.to_string(),
                    None => {}
                };
                text("details", &mut p.details, &original.details);
                text("state", &mut p.state, &original.state);

                match d.get("timeStart").and_then(Value::as_i64) {
                    Some(0) => p.start = None,
                    Some(t) => p.start = Some(t * 1000),
                    None => {}
                }
                match d.get("timeEnd").and_then(Value::as_i64) {
                    Some(0) => p.end = None,
                    Some(t) => p.end = Some(t * 1000),
                    None => {}
                }

                for (key, is_large) in [("largeImage", true), ("smallImage", false)] {
                    let Some(img) = d.get(key) else { continue };
                    let (cur_img, cur_txt, orig_img, orig_txt) = if is_large {
                        (
                            &mut p.large_image,
                            &mut p.large_text,
                            &original.large_image,
                            &original.large_text,
                        )
                    } else {
                        (
                            &mut p.small_image,
                            &mut p.small_text,
                            &original.small_image,
                            &original.small_text,
                        )
                    };
                    if img.get("clear").and_then(Value::as_bool) == Some(true) {
                        cur_img.clear();
                        cur_txt.clear();
                    } else if img.get("reset").and_then(Value::as_bool) == Some(true) {
                        *cur_img = orig_img.clone();
                        *cur_txt = orig_txt.clone();
                    } else {
                        if let Some(id) = img.get("assetId").and_then(Value::as_u64)
                            && let Some(url) = self.asset_url(id)
                        {
                            *if is_large {
                                &mut p.large_image
                            } else {
                                &mut p.small_image
                            } = url;
                        }
                        if let Some(t) = img.get("hoverText").and_then(Value::as_str) {
                            *if is_large {
                                &mut p.large_text
                            } else {
                                &mut p.small_text
                            } = t.to_string();
                        }
                    }
                }
            }
            _ => return,
        }

        self.current = Some(p);
        self.update();
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.update();
    }

    fn update(&mut self) {
        const IDENT: &str = "DiscordRichPresence::UpdatePresence";
        for attempt in 0..2 {
            if !self.ensure_connected() {
                log::info!("[{IDENT}] Discord isn't running, skipping update");
                return;
            }
            match self.send_current() {
                Ok(reply) => {
                    if reply.get("evt").and_then(Value::as_str) == Some("ERROR") {
                        let msg = reply
                            .pointer("/data/message")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown error");
                        log::warn!("[{IDENT}] Discord rejected the presence: {msg}");
                    } else {
                        log::info!(
                            "[{IDENT}] Presence {}",
                            if self.current.is_some() {
                                "updated"
                            } else {
                                "cleared"
                            }
                        );
                    }
                    return;
                }
                Err(e) => {
                    log::info!(
                        "[{IDENT}] Discord connection lost ({e}), attempt {}",
                        attempt + 1
                    );
                    self.client = None;
                }
            }
        }
    }

    fn send_current(&mut self) -> Result<Value, discord_rich_presence::error::Error> {
        let presence = if self.visible {
            self.current.clone()
        } else {
            None
        };
        let client = self.client.as_mut().unwrap();
        let result = match &presence {
            None => client.clear_activity(),
            Some(p) => {
                let mut assets = Assets::new();
                if !p.large_image.is_empty() {
                    assets = assets.large_image(&p.large_image);
                }
                if !p.large_text.is_empty() {
                    assets = assets.large_text(&p.large_text);
                }
                if !p.small_image.is_empty() {
                    assets = assets.small_image(&p.small_image);
                }
                if !p.small_text.is_empty() {
                    assets = assets.small_text(&p.small_text);
                }
                let mut ts = Timestamps::new();
                if let Some(s) = p.start {
                    ts = ts.start(s);
                }
                if let Some(e) = p.end {
                    ts = ts.end(e);
                }
                let buttons: Vec<Button> =
                    p.buttons.iter().map(|(l, u)| Button::new(l, u)).collect();
                let mut activity = Activity::new()
                    .name(crate::common::app::PROJECT_NAME)
                    .details(&p.details)
                    .state(&p.state)
                    .assets(assets)
                    .timestamps(ts);
                if !buttons.is_empty() {
                    activity = activity.buttons(buttons);
                }
                activity = activity.status_display_type(
                    match SETTINGS.get().rich_presence_status_display {
                        crate::common::settings::StatusDisplay::Name => StatusDisplayType::Name,
                        crate::common::settings::StatusDisplay::State => StatusDisplayType::State,
                        crate::common::settings::StatusDisplay::Details => {
                            StatusDisplayType::Details
                        }
                    },
                );
                if let Some((id, max)) = &p.party {
                    activity = activity.party(Party::new().id(id).size([1, *max]));
                }
                if let Some(secret) = &p.join_secret {
                    activity = activity.secrets(Secrets::new().join(secret));
                }
                client.set_activity(activity)
            }
        };
        result?;
        Ok(client.recv()?.1)
    }
}

pub fn test_presence() -> String {
    let mut client = DiscordIpcClient::new(APPLICATION_ID);
    if let Err(e) = client.connect() {
        return format!("Couldn't reach Discord ({e}). Is the Discord desktop app running?");
    }
    let activity = Activity::new()
        .name(crate::common::app::PROJECT_NAME)
        .details("Testing Ruststrap")
        .state("Rich Presence works")
        .assets(Assets::new().large_image("roblox").large_text("Roblox"))
        .timestamps(Timestamps::new().start(chrono::Utc::now().timestamp_millis()));
    if let Err(e) = client.set_activity(activity) {
        return format!("Discord didn't accept the update ({e})");
    }
    let reply = match client.recv() {
        Ok((_, reply)) => reply,
        Err(e) => return format!("Discord didn't answer ({e})"),
    };
    if reply.get("evt").and_then(Value::as_str) == Some("ERROR") {
        let msg = reply
            .pointer("/data/message")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return format!("Discord rejected the presence: {msg}");
    }
    std::thread::sleep(std::time::Duration::from_secs(10));
    let _ = client.clear_activity();
    let _ = client.recv();
    let _ = client.close();
    "Rich Presence works: Discord showed the test activity for 10 seconds.".into()
}

impl Drop for RichPresence {
    fn drop(&mut self) {
        if let Some(c) = self.client.as_mut() {
            let _ = c.clear_activity();
            let _ = c.close();
        }
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    #[test]
    #[ignore]
    fn rpc_roundtrip() {
        let mut client = DiscordIpcClient::new(APPLICATION_ID);
        client.connect().expect("discord running");
        let activity = Activity::new()
            .details("Ruststrap RPC test")
            .state("by Ruststrap")
            .assets(Assets::new().large_image("https://tr.rbxcdn.com/180DAY-4d6ec1de6db3c2ba10ae4f52b1fbb5f4/512/512/Image/Png/noFilter").large_text("test").small_image("roblox"))
            .timestamps(Timestamps::new().start(chrono::Utc::now().timestamp()))
            .buttons(vec![Button::new("See game page", "https://www.roblox.com/games/1818")]);
        client.set_activity(activity).unwrap();
        let reply = client.recv().unwrap();
        println!("reply: {reply:?}");
        std::thread::sleep(std::time::Duration::from_millis(800));
        client.clear_activity().unwrap();
        println!("clear reply: {:?}", client.recv().unwrap());
        client.close().ok();
    }
}

#[cfg(test)]
mod invite_probe {
    use super::*;

    #[test]
    #[ignore]
    fn rpc_with_party_and_secret() {
        let mut client = DiscordIpcClient::new(APPLICATION_ID);
        client.connect().expect("discord running");
        let activity = Activity::new()
            .details("Ruststrap RPC test")
            .state("by Ruststrap")
            .assets(Assets::new().large_image("roblox"))
            .party(
                Party::new()
                    .id("0123456789abcdef0123456789abcdef")
                    .size([1, 20]),
            )
            .secrets(Secrets::new().join("1818:0f1e2d3c-4b5a-6978-8091-a2b3c4d5e6f7"));
        client.set_activity(activity).unwrap();
        println!("reply: {:?}", client.recv().unwrap());
        client.clear_activity().unwrap();
        let _ = client.recv();
        client.close().ok();
    }
}
