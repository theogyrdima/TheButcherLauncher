//! Cloud storage in the TheButcherID account.
//!
//! The launcher talks to TheButcherID over its OAuth 2.0 API:
//!   GET/PUT `/api/client/data/{key}` with `Authorization: Bearer <access_token>`.
//! Access tokens are short-lived; `refresh_tokens` rotates access + refresh tokens.
//!
//! Documents stored in the account:
//!   `mistrike`          — exported Windows registry key `HKCU\Software\MiStrike\MiStrike`
//!                         (game progress, unlocks and game settings) as Base64 `.reg`.
//!   `launcher.settings` — portable launcher preferences (after_launch, launch_args,
//!                         hotkeys, discord_rpc). `game_path` stays local to each PC.

use crate::account::{self, AccountProfile};
use crate::firebase;
use crate::settings::{AfterLaunch, Hotkeys, Settings};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write;
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PROGRESS_KEY: &str = "mistrike";
pub const SETTINGS_KEY: &str = "launcher.settings";
pub const GRAM_GAMES_KEY: &str = "gram-tracker-games";
pub const DEVICE_NAME: &str = "TheButcherLauncher";

#[derive(Clone)]
struct CachedTokens {
    user_id: String,
    access_token: String,
    refresh_token: String,
    access_expires_at: i64,
}

fn token_cache() -> &'static Mutex<Option<CachedTokens>> {
    static CACHE: OnceLock<Mutex<Option<CachedTokens>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn api_gate() -> &'static Mutex<()> {
    static GATE: OnceLock<Mutex<()>> = OnceLock::new();
    GATE.get_or_init(|| Mutex::new(()))
}

/// Drops tokens cached for the current process (sign-out / account change).
pub fn clear_token_cache() {
    if let Ok(mut cache) = token_cache().lock() {
        *cache = None;
    }
}

/// Shares the newest rotated OAuth tokens between background jobs so parallel
/// requests never lose a rotation. Keeps the profile's own tokens if they are
/// newer than the cached ones (for example after reading a fresh account.json).
pub(crate) fn sync_profile_tokens(profile: &mut AccountProfile) {
    if profile.id.trim().is_empty() {
        return;
    }
    let Ok(mut cache) = token_cache().lock() else {
        return;
    };
    match cache.as_mut() {
        Some(cached) if cached.user_id == profile.id => {
            if profile.access_token.trim().is_empty()
                || cached.access_expires_at >= profile.access_expires_at
            {
                if !cached.access_token.is_empty() {
                    profile.access_token = cached.access_token.clone();
                }
                profile.refresh_token = cached.refresh_token.clone();
                profile.access_expires_at = cached.access_expires_at;
            } else {
                cached.access_token = profile.access_token.clone();
                cached.refresh_token = profile.refresh_token.clone();
                cached.access_expires_at = profile.access_expires_at;
            }
        }
        _ => {
            *cache = Some(CachedTokens {
                user_id: profile.id.clone(),
                access_token: profile.access_token.clone(),
                refresh_token: profile.refresh_token.clone(),
                access_expires_at: profile.access_expires_at,
            });
        }
    }
}

fn remember_tokens(profile: &AccountProfile) {
    if profile.id.trim().is_empty() {
        return;
    }
    if let Ok(mut cache) = token_cache().lock() {
        *cache = Some(CachedTokens {
            user_id: profile.id.clone(),
            access_token: profile.access_token.clone(),
            refresh_token: profile.refresh_token.clone(),
            access_expires_at: profile.access_expires_at,
        });
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn sha256_hex(data: &[u8]) -> String {
    crate::game_update::sha256_raw(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn iso_to_unix(value: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.timestamp())
        .unwrap_or_else(|_| unix_now())
}

fn api_url(path: &str) -> String {
    format!("{}{}", account::thebutcherid_base_url(), path)
}

pub(crate) fn api_error_text(value: &Value, status: u16) -> String {
    if let Some(message) = value
        .get("error_description")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return message.to_owned();
    }
    if let Some(message) = value
        .get("error")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return message.to_owned();
    }
    format!("TheButcherID вернул ошибку {status}.")
}

/// Minimal HTTP client using the system `curl.exe` (same approach as firebase.rs).
fn http_request(
    method: &str,
    url: &str,
    bearer: Option<&str>,
    body: Option<&str>,
    content_type: &str,
) -> Result<(u16, Value), String> {
    let mut cmd = crate::game_update::hidden_command("curl.exe");
    cmd.args([
        "-sS",
        "--max-time",
        "35",
        "-X",
        method,
        "-w",
        "\n__HTTP__%{http_code}",
    ]);
    if let Some(token) = bearer {
        cmd.args(["-H", &format!("Authorization: Bearer {token}")]);
    }
    if body.is_some() {
        cmd.args(["-H", &format!("Content-Type: {content_type}")]);
        cmd.args(["--data-binary", "@-"]);
    }
    cmd.arg(url);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    if body.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    let mut child = cmd.spawn().map_err(|e| format!("curl.exe недоступен: {e}"))?;
    if let Some(text) = body {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("Ошибка curl.exe: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let last = stderr.lines().last().unwrap_or("").trim();
        let last = last.strip_prefix("curl: ").unwrap_or(last).trim_matches('"');
        return Err(format!(
            "Нет связи с TheButcherID: {}",
            if last.is_empty() {
                "проверьте подключение к интернету"
            } else {
                last
            }
        ));
    }

    let raw = String::from_utf8_lossy(&out.stdout);
    let (payload, code) = raw
        .rsplit_once("\n__HTTP__")
        .ok_or_else(|| "TheButcherID вернул ответ в неожиданном формате.".to_owned())?;
    let status = code.trim().parse::<u16>().unwrap_or(0);
    let value = serde_json::from_str(payload.trim()).unwrap_or(Value::Null);
    Ok((status, value))
}

fn apply_token_payload(profile: &mut AccountProfile, value: &Value) -> Result<(), String> {
    let access = value
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "TheButcherID не вернул access_token.".to_owned())?;
    let refresh = value
        .get("refresh_token")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "TheButcherID не вернул refresh_token.".to_owned())?;
    let expires_in = value
        .get("expires_in")
        .and_then(Value::as_i64)
        .unwrap_or(3600)
        .max(120);
    profile.access_token = access.to_owned();
    profile.refresh_token = refresh.to_owned();
    profile.access_expires_at = unix_now() + expires_in - 60;
    if let Some(account) = value.get("account") {
        apply_account_payload(profile, account);
    }
    remember_tokens(profile);
    Ok(())
}

/// Applies the `account` object returned by TheButcherID (`/oauth/token`,
/// `/api/client/me`) to the local profile: name, @username, email, avatar
/// gradient and linked sign-in providers.
pub fn apply_account_payload(profile: &mut AccountProfile, account: &Value) {
    if let Some(id) = account
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        profile.id = id.to_owned();
        profile.thebutcher_id = id.to_owned();
    }
    if let Some(name) = account.get("name").and_then(Value::as_str) {
        profile.name = name.trim().to_owned();
    }
    if let Some(username) = account.get("username").and_then(Value::as_str) {
        profile.username = username.trim().trim_start_matches('@').to_owned();
    }
    if let Some(email) = account.get("email").and_then(Value::as_str) {
        profile.email = email.trim().to_owned();
    }
    if let Some(gradient) = account
        .get("avatar_gradient")
        .and_then(Value::as_i64)
        .or_else(|| account.get("avatarGradient").and_then(Value::as_i64))
    {
        profile.avatar_gradient = gradient;
    }
    if let Some(url) = account
        .get("avatar_url")
        .and_then(Value::as_str)
        .or_else(|| account.get("avatarUrl").and_then(Value::as_str))
    {
        profile.avatar_url = url.trim().to_owned();
    }
    if let Some(created_at) = account.get("created_at").and_then(Value::as_str) {
        profile.thebutcher_created_at = created_at.trim().to_owned();
    }
    if let Some(card) = account.get("profile_card").and_then(Value::as_str) {
        profile.profile_card = card.trim().to_owned();
    }
    if let Some(providers) = account.get("providers").and_then(Value::as_array) {
        profile.linked_providers = providers
            .iter()
            .filter_map(Value::as_str)
            .map(|item| item.trim().to_lowercase())
            .filter(|item| !item.is_empty())
            .collect();
    }
}

/// Refreshes the profile (name, @username, avatar gradient, linked providers,
/// active profile card) from `GET /api/client/me` and returns recovered
/// TheButcherID shop activity events. Also refreshes rotated OAuth tokens.
pub fn fetch_client_me_events(
    profile: &mut AccountProfile,
) -> (Result<(), String>, Vec<crate::wallet::LedgerEntry>) {
    let (status, value) = match api_request(profile, "GET", "/api/client/me", None) {
        Ok(pair) => pair,
        Err(err) => return (Err(err), Vec::new()),
    };
    if status != 200 {
        return (Err(api_error_text(&value, status)), Vec::new());
    }
    let mut events = Vec::new();
    if let Some(account) = value.get("account") {
        apply_account_payload(profile, account);
        events = crate::wallet::parse_thebutcher_shop_events(account);
    }
    (Ok(()), events)
}

/// Refreshes the profile (name, @username, avatar gradient, linked providers)
/// from `GET /api/client/me`. Also refreshes rotated OAuth tokens when needed.
pub fn fetch_client_me(profile: &mut AccountProfile) -> Result<(), String> {
    fetch_client_me_events(profile).0
}

/// Refreshes the TheButcherID access token using the stored refresh token.
/// The server rotates both tokens; the caller must persist the updated profile.
pub fn refresh_tokens(profile: &mut AccountProfile) -> Result<(), String> {
    if profile.refresh_token.trim().is_empty() {
        return Err("Сессия TheButcherID истекла. Войдите в аккаунт снова.".to_owned());
    }
    let form = format!(
        "grant_type=refresh_token&client_id={}&refresh_token={}",
        crate::game_update::url_encode(account::THEBUTCHERID_CLIENT_ID),
        crate::game_update::url_encode(profile.refresh_token.trim())
    );
    let (status, value) = http_request(
        "POST",
        &api_url("/oauth/token"),
        None,
        Some(&form),
        "application/x-www-form-urlencoded",
    )?;
    if status != 200 {
        return Err(format!(
            "Не удалось обновить сессию TheButcherID: {}",
            api_error_text(&value, status)
        ));
    }
    apply_token_payload(profile, &value)
}

pub(crate) fn client_api(
    profile: &mut AccountProfile,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<(u16, Value), String> {
    api_request(profile, method, path, body)
}

/// Creates a one-time ticket that opens the embedded TheButcherID MiBucks
/// section in WebView2 with a fresh web session (the ticket is valid 2 min).
pub fn create_embed_ticket(profile: &mut AccountProfile) -> Result<String, String> {
    let (status, value) = api_request(profile, "POST", "/api/client/embed-ticket", Some(&json!({})))?;
    if status != 200 {
        return Err(api_error_text(&value, status));
    }
    value
        .get("ticket")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|ticket| !ticket.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "TheButcherID не выдал код доступа к разделу.".to_owned())
}

/// Creates a one-time ticket for the embedded TheButcherID Chats section.
pub fn create_chat_embed_ticket(profile: &mut AccountProfile) -> Result<String, String> {
    let (status, value) = api_request(
        profile,
        "POST",
        "/api/client/embed-ticket",
        Some(&json!({ "target": "chats" })),
    )?;
    if status != 200 {
        return Err(api_error_text(&value, status));
    }
    value
        .get("ticket")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|ticket| !ticket.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "TheButcherID не выдал код доступа к чатам.".to_owned())
}

fn api_request(
    profile: &mut AccountProfile,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<(u16, Value), String> {
    // OAuth refresh tokens rotate on every refresh. Serialize TheButcherID
    // requests and share the latest tokens so background jobs (cloud sync,
    // friends, presence, embedded MiBucks) never race each other.
    let _gate = api_gate().lock().unwrap_or_else(|poison| poison.into_inner());
    sync_profile_tokens(profile);
    if profile.access_token.trim().is_empty() || unix_now() >= profile.access_expires_at - 30 {
        refresh_tokens(profile)?;
    }
    let url = api_url(path);
    let payload = body.map(Value::to_string);
    let (mut status, mut value) = http_request(
        method,
        &url,
        Some(profile.access_token.trim()),
        payload.as_deref(),
        "application/json",
    )?;
    if status == 401 {
        // Access token expired or was rotated by another request — refresh once.
        refresh_tokens(profile)?;
        let payload = body.map(Value::to_string);
        let retry = http_request(
            method,
            &url,
            Some(profile.access_token.trim()),
            payload.as_deref(),
            "application/json",
        )?;
        status = retry.0;
        value = retry.1;
    }
    Ok((status, value))
}

#[derive(Clone, Debug)]
pub struct CloudDoc {
    pub value: Value,
    pub version: i64,
    pub updated_at: String,
    pub updated_by: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UploadResult {
    Saved { version: i64, updated_at: String },
    Conflict { current_version: i64 },
}

/// Downloads a document from the TheButcherID account. `Ok(None)` when absent.
pub fn download_doc(
    profile: &mut AccountProfile,
    key: &str,
) -> Result<Option<CloudDoc>, String> {
    let (status, value) = api_request(profile, "GET", &format!("/api/client/data/{key}"), None)?;
    match status {
        200 => Ok(Some(CloudDoc {
            value: value.get("value").cloned().unwrap_or(Value::Null),
            version: value.get("version").and_then(Value::as_i64).unwrap_or(0),
            updated_at: value
                .get("updated_at")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            updated_by: value
                .get("updated_by")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        })),
        404 => Ok(None),
        _ => Err(api_error_text(&value, status)),
    }
}

/// Downloads the GRAM Tracker Block Blast rewards (`gram-tracker-games` cloud
/// document) and converts them into MiBucks ledger events. Best-effort: network
/// or auth errors return an empty list.
pub fn fetch_gram_blockblast_events(
    profile: &mut AccountProfile,
) -> Vec<crate::wallet::LedgerEntry> {
    match download_doc(profile, GRAM_GAMES_KEY) {
        Ok(Some(doc)) => crate::wallet::parse_gram_blockblast_events(&doc.value),
        _ => Vec::new(),
    }
}

/// Uploads a document. `base_version = Some(n)` enables optimistic concurrency
/// control (0 means "create new"); `None` overwrites the current version.
pub fn upload_doc(
    profile: &mut AccountProfile,
    key: &str,
    value: &Value,
    base_version: Option<i64>,
) -> Result<UploadResult, String> {
    let mut body = json!({ "value": value, "device": DEVICE_NAME });
    if let Some(version) = base_version {
        body["base_version"] = json!(version);
    }
    let (status, response) =
        api_request(profile, "PUT", &format!("/api/client/data/{key}"), Some(&body))?;
    match status {
        200 => Ok(UploadResult::Saved {
            version: response.get("version").and_then(Value::as_i64).unwrap_or(0),
            updated_at: response
                .get("updated_at")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        }),
        409 => Ok(UploadResult::Conflict {
            current_version: response
                .get("current_version")
                .and_then(Value::as_i64)
                .unwrap_or(0),
        }),
        _ => Err(api_error_text(&response, status)),
    }
}

// ---------------------------------------------------------------------------
// MiStrike progress (Windows registry snapshot)
// ---------------------------------------------------------------------------

pub fn export_progress() -> Result<Vec<u8>, String> {
    firebase::export_progress()
}

pub fn import_progress(bytes: &[u8]) -> Result<(), String> {
    firebase::import_progress(bytes)
}

/// Last write time (Unix seconds) of the MiStrike registry key on this PC.
/// Used to decide automatically whether local or cloud progress is newer.
#[cfg(windows)]
pub fn local_progress_timestamp() -> i64 {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            hkey: isize,
            sub_key: *const u16,
            options: u32,
            sam: u32,
            result: *mut isize,
        ) -> i32;
        fn RegQueryInfoKeyW(
            hkey: isize,
            class: *mut u16,
            class_len: *mut u32,
            reserved: *mut u32,
            sub_keys: *mut u32,
            max_sub_key_len: *mut u32,
            max_class_len: *mut u32,
            values: *mut u32,
            max_value_name_len: *mut u32,
            max_value_len: *mut u32,
            security_descriptor: *mut u32,
            last_write_time: *mut FileTime,
        ) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }

    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const KEY_READ: u32 = 0x20019;
    const EPOCH_DIFF_100NS: u64 = 116_444_736_000_000_000;

    let key = firebase::registry_key();
    let Some(sub) = key
        .strip_prefix("HKCU\\")
        .or_else(|| key.strip_prefix("HKEY_CURRENT_USER\\"))
    else {
        return 0;
    };
    let wide: Vec<u16> = OsStr::new(sub)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut hkey: isize = 0;
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return 0;
        }
        let mut ft = FileTime { low: 0, high: 0 };
        let status = RegQueryInfoKeyW(
            hkey,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut ft,
        );
        RegCloseKey(hkey);
        if status != 0 {
            return 0;
        }
        let ticks = ((ft.high as u64) << 32) | ft.low as u64;
        if ticks <= EPOCH_DIFF_100NS {
            return 0;
        }
        ((ticks - EPOCH_DIFF_100NS) / 10_000_000) as i64
    }
}

#[cfg(not(windows))]
pub fn local_progress_timestamp() -> i64 {
    0
}

pub fn progress_payload(reg_bytes: &[u8]) -> Value {
    json!({
        "format": "windows-reg",
        "encoding": "base64",
        "data": account::b64_standard_encode(reg_bytes),
        "size": reg_bytes.len(),
        "sha256": sha256_hex(reg_bytes),
    })
}

/// Adds the explicit MiBucks wallet fields (reported by the game) next to the
/// registry snapshot so the balance is directly readable in TheButcherID.
pub fn progress_payload_with_wallet(
    reg_bytes: &[u8],
    wallet: Option<&crate::wallet::WalletInfo>,
) -> Value {
    let mut payload = progress_payload(reg_bytes);
    if let Some(wallet) = wallet {
        payload["coins"] = json!(wallet.coins.max(0));
        payload["skin"] = json!(wallet.skin);
        payload["unlocked_mask"] = json!(wallet.unlocked_mask);
        payload["wallet_updated_at"] = json!(wallet.updated_at);
    }
    payload
}

pub fn progress_bytes(value: &Value) -> Result<Vec<u8>, String> {
    if let Some(format) = value.get("format").and_then(Value::as_str) {
        if format != "windows-reg" {
            return Err(format!(
                "В аккаунте сохранён прогресс неизвестного формата «{format}»."
            ));
        }
    }
    let encoded = value
        .get("data")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "В облачном прогрессе нет данных.".to_owned())?;
    let bytes = account::b64url_decode(encoded)
        .map_err(|_| "Облачный прогресс повреждён (некорректный Base64).".to_owned())?;
    if bytes.is_empty() {
        return Err("Облачный прогресс пуст.".to_owned());
    }
    if let Some(expected) = value
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        let actual = sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err("Облачный прогресс повреждён (контрольная сумма не совпадает).".to_owned());
        }
    }
    Ok(bytes)
}

pub fn downloaded_at(doc: &CloudDoc) -> i64 {
    iso_to_unix(&doc.updated_at)
}

// ---------------------------------------------------------------------------
// Launcher settings (portable subset)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SyncedSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_launch: Option<AfterLaunch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_args: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkeys: Option<Hotkeys>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discord_rpc: Option<bool>,
}

impl SyncedSettings {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            after_launch: Some(settings.after_launch),
            launch_args: Some(settings.launch_args.clone()),
            hotkeys: Some(settings.hotkeys.clone()),
            discord_rpc: Some(settings.discord_rpc),
        }
    }

    pub fn to_value(&self) -> Value {
        let mut value = serde_json::to_value(self).unwrap_or_else(|_| json!({}));
        if let Some(object) = value.as_object_mut() {
            object.insert("schema".to_owned(), json!(1));
        }
        value
    }

    pub fn from_value(value: &Value) -> Self {
        serde_json::from_value(value.clone()).unwrap_or_default()
    }

    /// Applies portable fields from cloud settings to local settings.
    /// `game_path` is machine-specific and is never taken from the cloud.
    pub fn apply_to(&self, settings: &mut Settings) -> bool {
        let mut changed = false;
        if let Some(value) = self.after_launch {
            if settings.after_launch != value {
                settings.after_launch = value;
                changed = true;
            }
        }
        if let Some(value) = &self.launch_args {
            if &settings.launch_args != value {
                settings.launch_args = value.clone();
                changed = true;
            }
        }
        if let Some(value) = &self.hotkeys {
            if &settings.hotkeys != value {
                settings.hotkeys = value.clone();
                changed = true;
            }
        }
        if let Some(value) = self.discord_rpc {
            if settings.discord_rpc != value {
                settings.discord_rpc = value;
                changed = true;
            }
        }
        changed
    }
}

// ---------------------------------------------------------------------------
// Tests (local mock server, no real network)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::sync::Mutex;
    use std::thread;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn apply_account_payload_updates_profile_fields() {
        let mut profile = AccountProfile::preview_thebutcher();
        profile.name = "Старое имя".to_owned();
        profile.username = "old_nick".to_owned();
        profile.email = "old@example.com".to_owned();
        profile.avatar_gradient = 0;
        profile.linked_providers = vec!["google".to_owned()];
        apply_account_payload(
            &mut profile,
            &json!({
                "id": "tb_8f42c1a9e3",
                "name": "Новое Имя",
                "username": "@new_nick",
                "email": "new@example.com",
                "avatar_url": "https://t.me/i/userpic/320/butcher.jpg",
                "avatar_gradient": 5,
                "providers": ["Google", "telegram"]
            }),
        );
        assert_eq!(profile.name, "Новое Имя");
        assert_eq!(profile.username, "new_nick");
        assert_eq!(profile.email, "new@example.com");
        assert_eq!(profile.avatar_url, "https://t.me/i/userpic/320/butcher.jpg");
        assert_eq!(profile.avatar_gradient, 5);
        assert_eq!(profile.linked_providers, vec!["google", "telegram"]);
    }

    #[test]
    fn fetch_client_me_refreshes_profile() {
        let _guard = ENV_LOCK.lock().unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 8192];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let body = json!({
                "api_version": 1,
                "account": {
                    "id": "tb_8f42c1a9e3",
                    "name": "Дмитрий Волков",
                    "username": "butcher",
                    "email": "d.volkov@gmail.com",
                    "avatar_gradient": 3,
                    "providers": ["google", "telegram"]
                },
                "data": []
            })
            .to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
            req
        });
        std::env::set_var("THE_BUTCHERID_URL", format!("http://127.0.0.1:{port}"));
        let mut profile = AccountProfile::preview_thebutcher();
        profile.name.clear();
        profile.username.clear();
        profile.avatar_gradient = 0;
        profile.linked_providers.clear();
        profile.access_token = "valid-access".to_owned();
        profile.access_expires_at = unix_now() + 3600;
        profile.refresh_token = "valid-refresh".to_owned();
        fetch_client_me(&mut profile).unwrap();
        let req = server.join().unwrap();
        assert!(req.starts_with("GET /api/client/me "));
        assert!(req.to_ascii_lowercase().contains("authorization: bearer valid-access"));
        assert_eq!(profile.name, "Дмитрий Волков");
        assert_eq!(profile.username, "butcher");
        assert_eq!(profile.avatar_gradient, 3);
        assert_eq!(profile.linked_providers, vec!["google", "telegram"]);
        std::env::remove_var("THE_BUTCHERID_URL");
    }

    #[test]
    fn progress_payload_roundtrip_and_checksum() {
        let bytes = b"Windows Registry Editor Version 5.00\r\n".to_vec();
        let payload = progress_payload(&bytes);
        assert_eq!(progress_bytes(&payload).unwrap(), bytes);
        let mut broken = payload.clone();
        broken["data"] = json!("AAAA");
        assert!(progress_bytes(&broken).is_err() || progress_bytes(&broken).unwrap() != bytes);
        let mut bad_format = payload.clone();
        bad_format["format"] = json!("unknown");
        assert!(progress_bytes(&bad_format).is_err());
    }

    #[test]
    fn synced_settings_roundtrip_keeps_game_path_local() {
        let mut settings = Settings::default();
        settings.game_path = r"D:\MyGames\MiStrike.exe".to_owned();
        settings.discord_rpc = false;
        settings.after_launch = AfterLaunch::Keep;
        let mut hotkeys = Hotkeys::default();
        hotkeys.launch = "F5".to_owned();
        settings.hotkeys = hotkeys.clone();

        let cloud = SyncedSettings::from_settings(&settings);
        let value = cloud.to_value();
        assert_eq!(value["schema"], json!(1));
        assert!(value.get("game_path").is_none());

        let parsed = SyncedSettings::from_value(&value);
        let mut target = Settings::default();
        target.game_path = r"E:\Local\MiStrike.exe".to_owned();
        assert!(parsed.apply_to(&mut target));
        assert_eq!(target.game_path, r"E:\Local\MiStrike.exe");
        assert!(!target.discord_rpc);
        assert_eq!(target.after_launch, AfterLaunch::Keep);
        assert_eq!(target.hotkeys.launch, "F5");
        assert!(!parsed.apply_to(&mut target));
    }

    /// Spins up a tiny mock TheButcherID API and verifies the cloud client
    /// (auto-refresh on 401, retry, upload conflict).
    #[test]
    fn cloud_client_refreshes_and_retries() {
        let _guard = ENV_LOCK.lock().unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel::<()>();
        let server = thread::spawn(move || {
            let mut tokens_issued = 0;
            let mut requests = 0;
            // 1: GET with expired access -> 401; 2: refresh -> 200; 3: GET retry -> 200; 4: PUT conflict -> 409
            for _ in 0..4 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first = req.lines().next().unwrap_or("").to_owned();
                requests += 1;
                let (status, body) = if first.starts_with("POST /oauth/token") {
                    tokens_issued += 1;
                    (
                        "200 OK",
                        json!({
                            "access_token": "new-access",
                            "refresh_token": "new-refresh",
                            "expires_in": 3600,
                            "token_type": "Bearer"
                        })
                        .to_string(),
                    )
                } else if first.starts_with("GET /api/client/data/mistrike") && requests == 1 {
                    (
                        "401 Unauthorized",
                        json!({ "error": "expired", "code": "token_expired" }).to_string(),
                    )
                } else if first.starts_with("GET /api/client/data/mistrike") {
                    (
                        "200 OK",
                        json!({ "key": "mistrike", "value": { "ok": true }, "version": 3, "updated_at": "2026-01-01T00:00:00.000Z" }).to_string(),
                    )
                } else {
                    // PUT conflict
                    (
                        "409 Conflict",
                        json!({ "error": "conflict", "code": "conflict", "current_version": 4 }).to_string(),
                    )
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                if requests >= 4 {
                    let _ = tx.send(());
                }
            }
        });

        std::env::set_var("THE_BUTCHERID_URL", format!("http://127.0.0.1:{port}"));
        let mut profile = AccountProfile::preview_thebutcher();
        profile.refresh_token = "old-refresh".to_owned();
        profile.access_token = "old-access".to_owned();
        profile.access_expires_at = unix_now() + 3600;

        let doc = download_doc(&mut profile, PROGRESS_KEY).unwrap().unwrap();
        assert_eq!(doc.version, 3);
        assert_eq!(profile.access_token, "new-access");
        assert_eq!(profile.refresh_token, "new-refresh");

        let res = upload_doc(&mut profile, PROGRESS_KEY, &json!({"x": 1}), Some(3)).unwrap();
        assert_eq!(res, UploadResult::Conflict { current_version: 4 });
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        server.join().unwrap();
        std::env::remove_var("THE_BUTCHERID_URL");
    }
}
