use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GameJoinType {
    #[default]
    Unknown,
    RequestGame,
    RequestGameJob,
    RequestPrivateGame,
    RequestFollowUser,
    RequestPlayTogetherGame,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PrivateServerData {
    pub place_id: i64,
    pub access_code: String,
    pub link_code: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameJoinData {
    pub join_type: GameJoinType,
    pub place_launcher_url: String,
    pub place_id: Option<i64>,
    pub job_id: Option<String>,
    pub user_id: Option<i64>,
    pub access_code: Option<String>,
    pub link_code: Option<String>,
    pub join_origin: String,
}

impl GameJoinData {
    pub fn private_server(&self) -> Option<PrivateServerData> {
        match (self.join_type, self.place_id, &self.access_code) {
            (GameJoinType::RequestPrivateGame, Some(place_id), Some(code)) => {
                Some(PrivateServerData {
                    place_id,
                    access_code: code.clone(),
                    link_code: self.link_code.clone(),
                })
            }
            _ => None,
        }
    }
}

const COMMON_INT: &str = "([0-9]+)";
const COMMON_ID: &str = "([a-zA-Z0-9-]+?)(&|\\+|$)";

fn match_str(url: &str, query: &str, pattern: &str) -> String {
    Regex::new(&format!("{}{pattern}", regex::escape(query)))
        .ok()
        .and_then(|re| re.captures(url))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_default()
}

fn match_i64(url: &str, query: &str) -> i64 {
    match_str(url, query, COMMON_INT).parse().unwrap_or(0)
}

pub fn parse_launch_command(command: &str) -> GameJoinData {
    let mut data = GameJoinData::default();

    if !command.starts_with("roblox-player:") {
        return data;
    }

    let re = Regex::new(r"placelauncherurl:(.+?)(\+|$)").unwrap();
    let Some(raw) = re.captures(command).and_then(|c| c.get(1)) else {
        return data;
    };
    data.place_launcher_url = raw.as_str().to_string();

    let url = urlencoding::decode(raw.as_str())
        .map(|c| c.into_owned())
        .unwrap_or_default();
    if url.is_empty() {
        return data;
    }

    let Some(kind) = Regex::new(r"request=(.+?)&")
        .unwrap()
        .captures(&url)
        .and_then(|c| c.get(1))
    else {
        return data;
    };

    match kind.as_str() {
        "RequestGame" => {
            data.join_type = GameJoinType::RequestGame;
            let place_id = match_i64(&url, "placeId=");
            if place_id == 0 {
                return data;
            }
            data.place_id = Some(place_id);
            data.join_origin = match_str(&url, "joinAttemptOrigin=", COMMON_ID);
        }
        "RequestGameJob" => {
            data.join_type = GameJoinType::RequestGameJob;
            let job_id = match_str(&url, "gameId=", COMMON_ID);
            let place_id = match_i64(&url, "placeId=");
            if job_id.is_empty() || place_id == 0 {
                return data;
            }
            data.place_id = Some(place_id);
            data.job_id = Some(job_id);
            data.join_origin = match_str(&url, "joinAttemptOrigin=", COMMON_ID);
        }
        "RequestPrivateGame" => {
            data.join_type = GameJoinType::RequestPrivateGame;
            let access_code = match_str(&url, "accessCode=", COMMON_ID);
            let link_code = match_str(&url, "linkCode=", COMMON_ID);
            let place_id = match_i64(&url, "placeId=");
            if access_code.is_empty() || place_id == 0 {
                return data;
            }
            data.place_id = Some(place_id);
            data.access_code = Some(access_code);
            data.link_code = (!link_code.is_empty()).then_some(link_code);
        }
        "RequestFollowUser" => {
            data.join_type = GameJoinType::RequestFollowUser;
            let user_id = match_i64(&url, "userId=");
            if user_id == 0 {
                return data;
            }
            data.user_id = Some(user_id);
        }
        "RequestPlayTogetherGame" => {
            data.join_type = GameJoinType::RequestPlayTogetherGame;
            let place_id = match_i64(&url, "placeId=");
            let conversation = match_str(&url, "conversationId=", COMMON_ID);
            if conversation.is_empty() || place_id == 0 {
                return data;
            }
            data.place_id = Some(place_id);
            data.job_id = Some(conversation);
        }
        _ => {}
    }

    data
}

pub const PLACE_LAUNCHER_BASE: &str = "https://www.roblox.com/Game/PlaceLauncher.ashx";

pub fn build_place_launcher_url(place_id: i64, job_id: Option<&str>) -> String {
    let mut url = format!("{PLACE_LAUNCHER_BASE}?request=RequestGameJob&placeId={place_id}");
    if let Some(job) = job_id {
        url.push_str("&gameId=");
        url.push_str(job);
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uri(inner: &str) -> String {
        format!(
            "roblox-player:1+launchmode:play+gameinfo:TOKEN+launchtime:1+placelauncherurl:{}+browsertrackerid:1+robloxLocale:en_us",
            urlencoding::encode(inner)
        )
    }

    #[test]
    fn request_game() {
        let d = parse_launch_command(&uri(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestGame&browserTrackerId=1&placeId=1818&isPlayTogetherGame=false&joinAttemptId=x&joinAttemptOrigin=PlayButton",
        ));
        assert_eq!(d.join_type, GameJoinType::RequestGame);
        assert_eq!(d.place_id, Some(1818));
        assert_eq!(d.join_origin, "PlayButton");
    }

    #[test]
    fn request_game_job() {
        let d = parse_launch_command(&uri(
            "https://www.roblox.com/Game/PlaceLauncher.ashx?request=RequestGameJob&placeId=42&gameId=abcd-1234&joinAttemptOrigin=friendServerListJoin",
        ));
        assert_eq!(d.join_type, GameJoinType::RequestGameJob);
        assert_eq!(d.job_id.as_deref(), Some("abcd-1234"));
        assert_eq!(d.join_origin, "friendServerListJoin");
    }

    #[test]
    fn private_game() {
        let d = parse_launch_command(&uri(
            "https://www.roblox.com/Game/PlaceLauncher.ashx?request=RequestPrivateGame&placeId=7&accessCode=aaaa-bbbb&linkCode=123",
        ));
        assert_eq!(d.join_type, GameJoinType::RequestPrivateGame);
        let ps = d.private_server().unwrap();
        assert_eq!(ps.place_id, 7);
        assert_eq!(ps.access_code, "aaaa-bbbb");
        assert_eq!(ps.link_code.as_deref(), Some("123"));
    }

    #[test]
    fn follow_user() {
        let d = parse_launch_command(&uri(
            "https://www.roblox.com/Game/PlaceLauncher.ashx?request=RequestFollowUser&userId=99&joinAttemptId=1",
        ));
        assert_eq!(d.join_type, GameJoinType::RequestFollowUser);
        assert_eq!(d.user_id, Some(99));
    }

    #[test]
    fn non_player_uri_is_unknown() {
        assert_eq!(
            parse_launch_command("roblox://navigation/home").join_type,
            GameJoinType::Unknown
        );
        assert_eq!(parse_launch_command("").join_type, GameJoinType::Unknown);
    }
}
