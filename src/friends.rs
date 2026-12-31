//! Friends synced through TheButcherID: friend requests, presence/rooms and
//! "play together" invites. The launcher only talks to `/api/client/friends*`
//! and `/api/client/presence` with the OAuth bearer token; all state lives on
//! TheButcherID so it is shared between devices and the website.

use crate::account::AccountProfile;
use crate::cloud;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub avatar_url: String,
    #[serde(default)]
    pub avatar_kind: String,
    #[serde(default)]
    pub avatar_gradient: i64,
    #[serde(default)]
    pub since: Option<String>,
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub presence_online: bool,
    #[serde(default)]
    pub presence_state: String,
    #[serde(default)]
    pub game: String,
    #[serde(default)]
    pub join_code: String,
    #[serde(default)]
    pub lobby_count: i64,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default)]
    pub telegram_username: String,
    /// Only returned by `/api/client/friends/search`.
    #[serde(default)]
    pub relation: String,
}

impl FriendProfile {
    /// Photo URL from TheButcherID, with relative paths anchored to the site.
    pub fn resolved_avatar_url(&self) -> String {
        let raw = self.avatar_url.trim();
        if raw.is_empty() {
            String::new()
        } else if raw.starts_with('/') {
            format!("{}{}", crate::account::thebutcherid_base_url(), raw)
        } else {
            raw.to_owned()
        }
    }

    pub fn handle(&self) -> String {
        if self.username.trim().is_empty() {
            String::new()
        } else {
            format!("@{}", self.username.trim())
        }
    }

    pub fn display_name(&self) -> String {
        let name = self.name.trim();
        if !name.is_empty() {
            name.to_owned()
        } else if !self.username.trim().is_empty() {
            format!("@{}", self.username.trim())
        } else {
            "Игрок".to_owned()
        }
    }

    pub fn initials(&self) -> String {
        let source = if !self.name.trim().is_empty() {
            self.name.trim()
        } else {
            self.username.trim()
        };
        let mut parts = source.split_whitespace().filter(|p| !p.is_empty());
        let first = parts.next().unwrap_or("?");
        let second = parts.next();
        let mut out = String::new();
        if let Some(ch) = first.chars().find(|c| c.is_alphanumeric()) {
            out.extend(ch.to_uppercase());
        }
        if let Some(part) = second {
            if let Some(ch) = part.chars().find(|c| c.is_alphanumeric()) {
                out.extend(ch.to_uppercase());
            }
        }
        if out.is_empty() {
            if let Some(ch) = source.chars().find(|c| c.is_alphanumeric()) {
                out.extend(ch.to_uppercase());
            }
        }
        if out.is_empty() {
            "?".to_owned()
        } else {
            out
        }
    }

    pub fn is_online(&self) -> bool {
        self.online || self.presence_online
    }

    /// Presence reported explicitly by the launcher (`/api/client/presence`).
    ///
    /// The website also marks a user as online when they simply have an active
    /// browser session; in that case `/api/client/friends` may echo
    /// `presenceState: "online"` even though `presenceOnline` is false and the
    /// user has never opened the launcher. Never treat that as launcher
    /// presence (and never advertise their room), otherwise friends see
    /// "TheButcherLauncher открыт" for someone who does not have it installed.
    fn launcher_presence_state(&self) -> Option<&str> {
        if self.presence_online {
            Some(self.presence_state.as_str())
        } else {
            None
        }
    }

    /// True when the friend has a joinable internet Relay room.
    pub fn is_hosting_relay(&self) -> bool {
        let code = self.join_code.trim();
        self.presence_online
            && !code.is_empty()
            && code.len() >= 4
            && !code.to_uppercase().starts_with("LAN:")
    }

    pub fn status_title(&self) -> &'static str {
        if let Some(state) = self.launcher_presence_state() {
            match state {
                "hosting" if self.is_hosting_relay() => "Комната открыта",
                "hosting" => "Хост LAN-комнаты",
                "joined" | "in_game" => "В игре",
                "joining" | "starting_host" => "Подключается к игре",
                _ => "В сети",
            }
        } else if self.online {
            "В сети"
        } else {
            "Не в сети"
        }
    }

    pub fn status_detail(&self) -> String {
        if let Some(state) = self.launcher_presence_state() {
            match state {
                "hosting" if self.is_hosting_relay() => {
                    format!("Код комнаты: {} · {} / 20", self.join_code.trim(), self.lobby_count.max(1))
                }
                "hosting" => "Локальная комната — подключение по коду из игры".to_owned(),
                "joined" | "in_game" => "Играет в MiStrike".to_owned(),
                "joining" | "starting_host" => "Запускает сетевую игру…".to_owned(),
                "online" | "menu" => "TheButcherLauncher открыт".to_owned(),
                _ => "TheButcherLauncher открыт".to_owned(),
            }
        } else if self.online {
            "На сайте TheButcherID".to_owned()
        } else {
            "Не в сети".to_owned()
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendsState {
    #[serde(default)]
    pub friends: Vec<FriendProfile>,
    #[serde(default)]
    pub incoming_requests: Vec<FriendProfile>,
    #[serde(default)]
    pub outgoing_requests: Vec<FriendProfile>,
    #[serde(default)]
    pub incoming_play_invites: Vec<FriendProfile>,
    #[serde(default)]
    pub outgoing_play_invites: Vec<FriendProfile>,
    #[serde(default)]
    pub play_sessions: Vec<FriendProfile>,
    /// Whole connected co-op squad (all members, not only direct play pairs).
    #[serde(default)]
    pub play_team: Vec<FriendProfile>,
    #[serde(default)]
    pub online_count: i64,
}

impl FriendsState {
    pub fn friend(&self, id: &str) -> Option<&FriendProfile> {
        self.friends.iter().find(|f| f.id == id)
    }
    pub fn has_incoming_request(&self, id: &str) -> bool {
        self.incoming_requests.iter().any(|f| f.id == id)
    }
    pub fn has_outgoing_request(&self, id: &str) -> bool {
        self.outgoing_requests.iter().any(|f| f.id == id)
    }
    pub fn incoming_play_invite(&self, id: &str) -> bool {
        self.incoming_play_invites.iter().any(|f| f.id == id)
    }
    pub fn outgoing_play_invite(&self, id: &str) -> bool {
        self.outgoing_play_invites.iter().any(|f| f.id == id)
    }
    pub fn play_session(&self, id: &str) -> bool {
        self.play_sessions.iter().any(|f| f.id == id)
    }
    /// Current co-op squad. The server returns the whole connected team in
    /// `playTeam`; older workers only return direct `playSessions`.
    pub fn team_members(&self) -> &[FriendProfile] {
        if !self.play_team.is_empty() {
            &self.play_team
        } else {
            &self.play_sessions
        }
    }
    pub fn is_in_team(&self, id: &str) -> bool {
        self.team_members().iter().any(|f| f.id == id)
    }
    pub fn find_any(&self, id: &str) -> Option<&FriendProfile> {
        self.friends
            .iter()
            .find(|f| f.id == id)
            .or_else(|| self.play_team.iter().find(|f| f.id == id))
            .or_else(|| self.play_sessions.iter().find(|f| f.id == id))
            .or_else(|| self.incoming_play_invites.iter().find(|f| f.id == id))
            .or_else(|| self.outgoing_play_invites.iter().find(|f| f.id == id))
    }
}

/// Game -> launcher multiplayer state (`mistrike_coop.json`).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CoopStatus {
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub is_host: bool,
    #[serde(default)]
    pub is_relay: bool,
    #[serde(default)]
    pub join_code: String,
    #[serde(default)]
    pub lobby_count: i64,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub updated_at: i64,
}

impl CoopStatus {
    pub fn hosting_relay(&self) -> bool {
        self.state == "hosting" && self.is_host && self.is_relay && self.join_code.trim().len() >= 4
    }
}

/// Launcher -> game command (`mistrike_coop_cmd.json`).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CoopCommand {
    #[serde(default)]
    pub seq: i64,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub code: String,
}

pub fn coop_status_path() -> PathBuf {
    crate::settings::settings_dir().join("mistrike_coop.json")
}

pub fn coop_command_path() -> PathBuf {
    crate::settings::settings_dir().join("mistrike_coop_cmd.json")
}

pub fn read_coop_status() -> Option<CoopStatus> {
    let raw = std::fs::read_to_string(coop_status_path()).ok()?;
    serde_json::from_str::<CoopStatus>(&raw).ok()
}

pub fn write_coop_command(action: &str, code: &str) -> Result<(), String> {
    let previous = std::fs::read_to_string(coop_command_path())
        .ok()
        .and_then(|raw| serde_json::from_str::<CoopCommand>(&raw).ok())
        .map(|cmd| cmd.seq)
        .unwrap_or(0);
    let seq = unix_ms().max(previous.saturating_add(1));
    let command = CoopCommand {
        seq,
        action: action.to_owned(),
        code: code.to_owned(),
    };
    let path = coop_command_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = serde_json::to_string(&command).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path)
        .or_else(|_| {
            let _ = std::fs::remove_file(&path);
            std::fs::rename(&tmp, &path)
        })
        .map_err(|e| e.to_string())
}

fn parse_state(status: u16, value: Value) -> Result<FriendsState, String> {
    if status != 200 {
        return Err(cloud::api_error_text(&value, status));
    }
    serde_json::from_value::<FriendsState>(value)
        .map_err(|e| format!("Некорректный ответ TheButcherID: {e}"))
}

fn post_friend(profile: &mut AccountProfile, path: &str, body: Value) -> Result<FriendsState, String> {
    let (status, value) = cloud::client_api(profile, "POST", path, Some(&body))?;
    parse_state(status, value)
}

pub fn fetch_state(profile: &mut AccountProfile) -> Result<FriendsState, String> {
    let (status, value) = cloud::client_api(profile, "GET", "/api/client/friends", None)?;
    parse_state(status, value)
}

pub fn search(profile: &mut AccountProfile, query: &str) -> Result<Vec<FriendProfile>, String> {
    let q = query.trim().trim_start_matches('@');
    if q.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let path = format!("/api/client/friends/search?q={}", crate::game_update::url_encode(q));
    let (status, value) = cloud::client_api(profile, "GET", &path, None)?;
    if status != 200 {
        return Err(cloud::api_error_text(&value, status));
    }
    let list = value
        .get("users")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()));
    serde_json::from_value::<Vec<FriendProfile>>(list)
        .map_err(|e| format!("Некорректный ответ TheButcherID: {e}"))
}

pub fn add_friend(profile: &mut AccountProfile, username: &str) -> Result<FriendsState, String> {
    post_friend(profile, "/api/client/friends/add", json!({ "username": username.trim() }))
}

pub fn respond_request(
    profile: &mut AccountProfile,
    friend_id: &str,
    accept: bool,
) -> Result<FriendsState, String> {
    post_friend(
        profile,
        "/api/client/friends/respond",
        json!({ "friendId": friend_id, "accept": accept }),
    )
}

pub fn cancel_request(profile: &mut AccountProfile, friend_id: &str) -> Result<FriendsState, String> {
    post_friend(
        profile,
        "/api/client/friends/cancel",
        json!({ "friendId": friend_id }),
    )
}

pub fn remove_friend(profile: &mut AccountProfile, friend_id: &str) -> Result<FriendsState, String> {
    post_friend(
        profile,
        "/api/client/friends/remove",
        json!({ "friendId": friend_id }),
    )
}

pub fn play_invite(profile: &mut AccountProfile, friend_id: &str) -> Result<FriendsState, String> {
    post_friend(
        profile,
        "/api/client/friends/play/invite",
        json!({ "friendId": friend_id }),
    )
}

pub fn play_respond(
    profile: &mut AccountProfile,
    friend_id: &str,
    accept: bool,
) -> Result<FriendsState, String> {
    post_friend(
        profile,
        "/api/client/friends/play/respond",
        json!({ "friendId": friend_id, "accept": accept }),
    )
}

pub fn play_cancel(profile: &mut AccountProfile, friend_id: &str) -> Result<FriendsState, String> {
    post_friend(
        profile,
        "/api/client/friends/play/cancel",
        json!({ "friendId": friend_id }),
    )
}

pub fn play_end(profile: &mut AccountProfile, friend_id: &str) -> Result<FriendsState, String> {
    post_friend(
        profile,
        "/api/client/friends/play/end",
        json!({ "friendId": friend_id }),
    )
}

pub fn play_leave(profile: &mut AccountProfile) -> Result<FriendsState, String> {
    post_friend(profile, "/api/client/friends/play/leave", json!({}))
}

pub fn update_presence(
    profile: &mut AccountProfile,
    state: &str,
    join_code: &str,
    lobby_count: i64,
) -> Result<(), String> {
    let body = json!({
        "state": state,
        "game": "mistrike",
        "join_code": join_code,
        "lobby_count": lobby_count,
    });
    let (status, value) =
        cloud::client_api(profile, "POST", "/api/client/presence", Some(&body))?;
    if status != 200 {
        return Err(cloud::api_error_text(&value, status));
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub enum FriendsTask {
    Refresh,
    Add(String),
    Respond(String, bool),
    Cancel(String),
    Remove(String),
    PlayInvite(String),
    PlayRespond(String, bool),
    PlayCancel(String),
    PlayEnd(String),
    PlayLeave,
}

pub fn run_task(
    profile: &mut AccountProfile,
    task: &FriendsTask,
) -> Result<FriendsState, String> {
    match task {
        FriendsTask::Refresh => fetch_state(profile),
        FriendsTask::Add(username) => add_friend(profile, username),
        FriendsTask::Respond(id, accept) => respond_request(profile, id, *accept),
        FriendsTask::Cancel(id) => cancel_request(profile, id),
        FriendsTask::Remove(id) => remove_friend(profile, id),
        FriendsTask::PlayInvite(id) => play_invite(profile, id),
        FriendsTask::PlayRespond(id, accept) => play_respond(profile, id, *accept),
        FriendsTask::PlayCancel(id) => play_cancel(profile, id),
        FriendsTask::PlayEnd(id) => play_end(profile, id),
        FriendsTask::PlayLeave => play_leave(profile),
    }
}

/// Deterministic demo data for screenshots (`THE_BUTCHER_FRIENDS_PREVIEW=1`).
pub fn preview_state() -> FriendsState {
    let friend = |id: &str,
                  name: &str,
                  username: &str,
                  gradient: i64,
                  online: bool,
                  state: &str,
                  join_code: &str,
                  lobby: i64| FriendProfile {
        id: id.to_owned(),
        name: name.to_owned(),
        username: username.to_owned(),
        avatar_gradient: gradient,
        since: Some("2026-12-20T12:00:00.000Z".to_owned()),
        at: Some("2026-12-20T12:00:00.000Z".to_owned()),
        online,
        presence_online: online,
        presence_state: state.to_owned(),
        game: if online { "mistrike".to_owned() } else { String::new() },
        join_code: join_code.to_owned(),
        lobby_count: lobby,
        ..Default::default()
    };
    FriendsState {
        friends: vec![
            friend("tb_preview_1", "Иван Петров", "ivan_p", 1, true, "hosting", "K7M2QX", 3),
            friend("tb_preview_2", "Мария", "mary", 2, true, "online", "", 0),
            friend("tb_preview_3", "Алексей", "alex_99", 4, false, "offline", "", 0),
        ],
        incoming_requests: vec![friend(
            "tb_preview_4",
            "Никита",
            "nikita",
            3,
            true,
            "online",
            "",
            0,
        )],
        outgoing_requests: vec![],
        incoming_play_invites: vec![],
        outgoing_play_invites: vec![],
        play_sessions: vec![],
        play_team: vec![],
        online_count: 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_worker_friends_state() {
        let raw = r#"{
            "friends": [{
                "id": "tb_2", "name": "Иван", "username": "ivan", "avatarUrl": "",
                "avatarKind": "image", "avatarGradient": 2, "since": "2026-12-30T10:00:00.000Z",
                "at": "2026-12-30T10:00:00.000Z", "online": true, "presenceOnline": true,
                "presenceState": "hosting", "game": "mistrike", "joinCode": "ABC123",
                "lobbyCount": 2, "lastSeenAt": "2026-12-30T10:00:05.000Z"
            }],
            "incomingRequests": [], "outgoingRequests": [], "incomingPlayInvites": [],
            "outgoingPlayInvites": [], "playSessions": [], "onlineCount": 1
        }"#;
        let state: FriendsState = serde_json::from_str(raw).unwrap();
        let friend = state.friend("tb_2").unwrap();
        assert_eq!(friend.display_name(), "Иван");
        assert_eq!(friend.handle(), "@ivan");
        assert!(friend.is_online());
        assert!(friend.is_hosting_relay());
        assert_eq!(friend.status_detail(), "Код комнаты: ABC123 · 2 / 20");
        assert_eq!(friend.initials(), "И");
        assert_eq!(state.online_count, 1);
    }

    #[test]
    fn lan_room_is_not_offered_as_relay_join() {
        let mut friend = FriendProfile {
            username: "friend".to_owned(),
            online: true,
            presence_online: true,
            presence_state: "hosting".to_owned(),
            join_code: "LAN:7777".to_owned(),
            ..Default::default()
        };
        assert!(!friend.is_hosting_relay());
        assert_eq!(friend.status_title(), "Хост LAN-комнаты");
        friend.join_code = "ABCD12".to_owned();
        assert!(friend.is_hosting_relay());
        assert_eq!(friend.status_title(), "Комната открыта");
    }

    #[test]
    fn website_session_does_not_claim_launcher_presence() {
        let raw = r#"{
            "id": "tb_3", "name": "Браузер", "username": "browser",
            "online": true, "presenceOnline": false, "presenceState": "online",
            "game": "", "joinCode": "", "lobbyCount": 0,
            "lastSeenAt": "2026-12-30T10:00:05.000Z"
        }"#;
        let friend: FriendProfile = serde_json::from_str(raw).unwrap();
        assert!(friend.is_online());
        assert!(!friend.is_hosting_relay());
        assert_eq!(friend.status_title(), "В сети");
        assert_eq!(friend.status_detail(), "На сайте TheButcherID");
        assert!(!friend.status_detail().contains("TheButcherLauncher"));
    }

    #[test]
    fn parses_play_team() {
        let raw = r#"{
            "friends": [], "incomingRequests": [], "outgoingRequests": [],
            "incomingPlayInvites": [], "outgoingPlayInvites": [],
            "playSessions": [{ "id": "tb_2", "username": "ivan" }],
            "playTeam": [
                { "id": "tb_2", "username": "ivan", "presenceOnline": true, "presenceState": "hosting", "joinCode": "ABC123" },
                { "id": "tb_3", "username": "mary" }
            ],
            "onlineCount": 0
        }"#;
        let state: FriendsState = serde_json::from_str(raw).unwrap();
        assert_eq!(state.team_members().len(), 2);
        assert!(state.is_in_team("tb_3"));
        assert!(state.find_any("tb_3").is_some());
        assert!(state.find_any("tb_2").unwrap().is_hosting_relay());
    }

    #[test]
    fn stale_presence_state_without_presence_online_is_ignored() {
        let friend = FriendProfile {
            username: "legacy".to_owned(),
            online: true,
            presence_online: false,
            presence_state: "hosting".to_owned(),
            join_code: "ABCD12".to_owned(),
            ..Default::default()
        };
        assert!(!friend.is_hosting_relay());
        assert_eq!(friend.status_title(), "В сети");
        assert_eq!(friend.status_detail(), "На сайте TheButcherID");
    }
}
