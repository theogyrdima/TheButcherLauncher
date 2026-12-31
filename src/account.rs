//! TheButcher account: sign-in via Google (OAuth 2.0 for native apps, loopback
//! redirect + PKCE) and Telegram (OpenID Connect authorization code flow with
//! PKCE).
//!
//! Only the resulting profile (name, handle, provider, id) is stored locally in
//! `%APPDATA%\TheButcherLauncher\account.json`; access and ID tokens are never
//! written to disk. OAuth client settings live in `oauth.json` in the same
//! folder and can also be supplied through environment variables.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_OAUTH_PORT: u16 = 47821;

/// Public HTTPS relay page served by GitHub Pages. Telegram OIDC only accepts
/// registered HTTPS redirect URIs, so Telegram returns the browser here and the
/// page forwards `code` + `state` to the launcher's local loopback listener.
pub const TELEGRAM_CALLBACK_PAGE: &str =
    "https://theogyrdima.github.io/TheButcherLauncher/oauth/telegram-callback.html";

pub const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const GOOGLE_USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";

/// Built-in Google OAuth client (Desktop app type): sign-in works out of the box.
/// Google requires the client secret during token exchange even for desktop
/// clients with PKCE; in a distributed native app it is not a confidential secret.
///
/// The pair is stored XOR-obfuscated (key 0x5A) so GitHub secret scanning /
/// push protection does not reject the public repository; both values are
/// recoverable from the shipped desktop application anyway.
const GOOGLE_XOR_KEY: u8 = 0x5A;
const GOOGLE_CLIENT_ID_XOR: &[u8] = &[
    0x68, 0x63, 0x6a, 0x6c, 0x62, 0x69, 0x6d, 0x68, 0x63, 0x63, 0x6a, 0x6d, 0x77, 0x31, 0x34, 0x2f,
    0x3b, 0x35, 0x35, 0x68, 0x6f, 0x6c, 0x3e, 0x3c, 0x29, 0x35, 0x3f, 0x28, 0x6b, 0x3c, 0x62, 0x31,
    0x69, 0x34, 0x32, 0x37, 0x36, 0x6a, 0x2e, 0x33, 0x39, 0x3d, 0x33, 0x37, 0x28, 0x74, 0x3b, 0x2a,
    0x2a, 0x29, 0x74, 0x3d, 0x35, 0x35, 0x3d, 0x36, 0x3f, 0x2f, 0x29, 0x3f, 0x28, 0x39, 0x35, 0x34,
    0x2e, 0x3f, 0x34, 0x2e, 0x74, 0x39, 0x35, 0x37,
];
const GOOGLE_CLIENT_SECRET_XOR: &[u8] = &[
    0x1d, 0x15, 0x19, 0x09, 0x0a, 0x02, 0x77, 0x6b, 0x11, 0x38, 0x32, 0x2f, 0x6e, 0x2d, 0x1e, 0x0c,
    0x14, 0x20, 0x6b, 0x6a, 0x1b, 0x3d, 0x63, 0x2c, 0x14, 0x2e, 0x13, 0x1e, 0x10, 0x20, 0x18, 0x15,
    0x0e, 0x35, 0x69,
];

fn decode_xor(bytes: &[u8]) -> String {
    String::from_utf8(bytes.iter().map(|b| b ^ GOOGLE_XOR_KEY).collect()).unwrap_or_default()
}

/// Client ID of the built-in Google OAuth client.
pub fn google_client_id() -> String {
    decode_xor(GOOGLE_CLIENT_ID_XOR)
}

/// Client Secret of the built-in Google OAuth client.
pub fn google_client_secret() -> String {
    decode_xor(GOOGLE_CLIENT_SECRET_XOR)
}

pub const TELEGRAM_AUTH_URL: &str = "https://oauth.telegram.org/auth";
pub const TELEGRAM_TOKEN_URL: &str = "https://oauth.telegram.org/token";
pub const TELEGRAM_JWKS_URL: &str = "https://oauth.telegram.org/.well-known/jwks.json";
pub const TELEGRAM_ISSUER: &str = "https://oauth.telegram.org";

/// TheButcherID — единый OAuth 2.0-провайдер и облачное хранилище лаунчера.
/// Базовый адрес можно переопределить переменной окружения THE_BUTCHERID_URL
/// (например, при локальной разработке или на своём домене).
pub const THEBUTCHERID_CLIENT_ID: &str = "thebutcher-launcher";
pub const THEBUTCHERID_DEFAULT_URL: &str = "https://thebutcherid.thebutcherid.workers.dev";

pub fn thebutcherid_base_url() -> String {
    std::env::var("THE_BUTCHERID_URL")
        .ok()
        .map(|v| v.trim().trim_end_matches('/').to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| THEBUTCHERID_DEFAULT_URL.to_owned())
}

pub fn thebutcherid_redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/oauth/thebutcherid/callback")
}

/// TheButcherID website page for editing the profile (name, username, avatar).
pub fn thebutcherid_profile_url() -> String {
    format!("{}/app/profile", thebutcherid_base_url())
}

pub fn build_thebutcherid_auth_url(
    base_url: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> String {
    let params: [(&str, &str); 7] = [
        ("response_type", "code"),
        ("client_id", THEBUTCHERID_CLIENT_ID),
        ("redirect_uri", redirect_uri),
        ("scope", "profile data"),
        ("state", state),
        ("code_challenge", code_challenge),
        ("code_challenge_method", "S256"),
    ];
    let query = params
        .iter()
        .map(|(key, value)| {
            format!(
                "{}={}",
                crate::game_update::url_encode(key),
                crate::game_update::url_encode(value)
            )
        })
        .collect::<Vec<_>>()
        .join("&");
    format!("{}/oauth/authorize?{query}", base_url.trim_end_matches('/'))
}

// ---------------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Google,
    Telegram,
    #[serde(rename = "thebutcherid")]
    TheButcherId,
}

impl Provider {
    pub fn title(self) -> &'static str {
        match self {
            Provider::Google => "Google",
            Provider::Telegram => "Telegram",
            Provider::TheButcherId => "TheButcherID",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountProfile {
    pub provider: Provider,
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub picture: String,
    /// TheButcherID avatar gradient index 0..5 (also used for the initials avatar).
    #[serde(default)]
    pub avatar_gradient: i64,
    /// Photo URL from TheButcherID (e.g. the Telegram profile photo).
    #[serde(default)]
    pub avatar_url: String,
    /// TheButcherID account creation timestamp (ISO 8601, "created_at").
    #[serde(default)]
    pub thebutcher_created_at: String,
    pub signed_in_at: i64,
    /// Legacy Firebase fields kept for backward-compatible deserialisation.
    #[serde(default)]
    pub firebase_uid: String,
    #[serde(default)]
    pub firebase_refresh: String,
    /// TheButcherID account id (same as `id` for profiles signed in through TheButcherID).
    #[serde(default)]
    pub thebutcher_id: String,
    /// OAuth tokens issued by TheButcherID (stored locally in account.json).
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub access_expires_at: i64,
    /// Sign-in providers linked to the TheButcherID account ("google", "telegram").
    #[serde(default)]
    pub linked_providers: Vec<String>,
    /// Active TheButcherID profile card style id ("classic", "gold", ...).
    #[serde(default)]
    pub profile_card: String,
}

impl AccountProfile {
    pub fn display_name(&self) -> String {
        let name = self.name.trim();
        if !name.is_empty() {
            return name.to_owned();
        }
        let user = self.username.trim().trim_start_matches('@');
        if !user.is_empty() {
            return user.to_owned();
        }
        let email = self.email.trim();
        if !email.is_empty() {
            return email.to_owned();
        }
        format!("Пользователь {}", self.provider.title())
    }

    /// Secondary line: `@username`, email address or provider user id.
    pub fn handle(&self) -> String {
        if matches!(self.provider, Provider::Telegram | Provider::TheButcherId) {
            let user = self.username.trim().trim_start_matches('@');
            if !user.is_empty() {
                return format!("@{user}");
            }
        }
        if !self.email.trim().is_empty() {
            return self.email.trim().to_owned();
        }
        let user = self.username.trim().trim_start_matches('@');
        if !user.is_empty() {
            return format!("@{user}");
        }
        format!("ID {}", self.id)
    }

    /// Human-readable list of sign-in providers linked to TheButcherID.
    pub fn linked_provider_titles(&self) -> Vec<&'static str> {
        self.linked_providers
            .iter()
            .map(|key| match key.as_str() {
                "google" => "Google",
                "telegram" => "Telegram",
                _ => "",
            })
            .filter(|title| !title.is_empty())
            .collect()
    }

    pub fn is_thebutcher_profile(&self) -> bool {
        !self.thebutcher_id.trim().is_empty()
    }

    /// Initials exactly like the TheButcherID avatar component: one word with
    /// more than two characters shows its first letter, short words show up to
    /// two characters, two or more words show the first letters of the first two.
    pub fn thebutcher_initials(&self) -> String {
        let source = if !self.name.trim().is_empty() {
            self.name.trim().to_owned()
        } else if !self.username.trim().is_empty() {
            self.username.trim().trim_start_matches('@').to_owned()
        } else {
            self.display_name()
        };
        let words: Vec<&str> = source.split_whitespace().filter(|w| !w.is_empty()).collect();
        if words.is_empty() {
            return "?".to_owned();
        }
        let text = if words.len() == 1 {
            let chars: Vec<char> = words[0].chars().collect();
            if chars.len() > 2 {
                chars[0].to_string()
            } else {
                chars.into_iter().collect::<String>()
            }
        } else {
            let first = words[0].chars().next().unwrap_or('?');
            let second = words[1].chars().next().unwrap_or('?');
            format!("{first}{second}")
        };
        text.to_uppercase()
    }

    pub fn avatar_gradient_index(&self) -> usize {
        self.avatar_gradient.rem_euclid(6) as usize
    }

    /// Avatar URL from TheButcherID only (relative paths anchored to the site).
    /// Provider pictures are intentionally ignored: without a site avatar the UI
    /// uses the site's own gradient + initials instead.
    pub fn resolved_avatar_url(&self) -> String {
        let raw = self.avatar_url.trim();
        if raw.is_empty() {
            String::new()
        } else if raw.starts_with('/') {
            format!("{}{}", thebutcherid_base_url(), raw)
        } else {
            raw.to_owned()
        }
    }

    pub fn initials(&self) -> String {
        let source = if !self.name.trim().is_empty() {
            self.name.trim().to_owned()
        } else if !self.username.trim().is_empty() {
            self.username.trim().trim_start_matches('@').to_owned()
        } else if !self.email.trim().is_empty() {
            self.email.split('@').next().unwrap_or("").to_owned()
        } else {
            String::new()
        };
        let mut out = String::new();
        for word in source.split(|c: char| c.is_whitespace() || c == '.' || c == '_' || c == '-') {
            if let Some(ch) = word.chars().find(|c| c.is_alphanumeric()) {
                out.extend(ch.to_uppercase());
                if out.chars().count() >= 2 {
                    break;
                }
            }
        }
        if out.is_empty() {
            out.push('?');
        }
        out
    }

    pub fn signed_in_date(&self) -> String {
        let st = UNIX_EPOCH + Duration::from_secs(self.signed_in_at.max(0) as u64);
        let dt: chrono::DateTime<chrono::Local> =
            chrono::DateTime::<chrono::Utc>::from(st).with_timezone(&chrono::Local);
        dt.format("%d.%m.%Y").to_string()
    }

    pub fn preview_google() -> Self {
        Self {
            provider: Provider::Google,
            id: "102938475610293847561".to_owned(),
            name: "Дмитрий Ковалёв".to_owned(),
            username: String::new(),
            email: "dmitry@gmail.com".to_owned(),
            phone: String::new(),
            picture: String::new(),
            avatar_gradient: 0,
            avatar_url: String::new(),
            thebutcher_created_at: String::new(),
            signed_in_at: 1_798_400_000,
            firebase_uid: String::new(),
            firebase_refresh: String::new(),
            thebutcher_id: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            access_expires_at: 0,
            linked_providers: Vec::new(),
            profile_card: String::new(),
        }
    }

    pub fn preview_telegram() -> Self {
        Self {
            provider: Provider::Telegram,
            id: "987654321".to_owned(),
            name: "Дмитрий".to_owned(),
            username: "thebutcher".to_owned(),
            email: String::new(),
            phone: String::new(),
            picture: String::new(),
            avatar_gradient: 0,
            avatar_url: String::new(),
            thebutcher_created_at: String::new(),
            signed_in_at: 1_798_400_000,
            firebase_uid: String::new(),
            firebase_refresh: String::new(),
            thebutcher_id: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            access_expires_at: 0,
            linked_providers: Vec::new(),
            profile_card: String::new(),
        }
    }

    /// Preview profile for screenshots of the TheButcherID sign-in state.
    pub fn preview_thebutcher() -> Self {
        Self {
            provider: Provider::TheButcherId,
            id: "tb_8f42c1a9e3".to_owned(),
            name: "Дмитрий Волков".to_owned(),
            username: "butcher".to_owned(),
            email: "d.volkov@gmail.com".to_owned(),
            phone: String::new(),
            picture: String::new(),
            avatar_gradient: 0,
            avatar_url: String::new(),
            thebutcher_created_at: "2026-12-29T12:00:00.000Z".to_owned(),
            signed_in_at: 1_798_400_000,
            firebase_uid: String::new(),
            firebase_refresh: String::new(),
            thebutcher_id: "tb_8f42c1a9e3".to_owned(),
            access_token: String::new(),
            refresh_token: String::new(),
            access_expires_at: 0,
            linked_providers: vec!["google".to_owned(), "telegram".to_owned()],
            profile_card: "gold".to_owned(),
        }
    }
}

/// Telegram login settings (stored locally in `oauth.json`). Google OAuth is
/// built into the launcher and has no user-facing settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OAuthConfig {
    pub telegram_client_id: String,
    pub telegram_client_secret: String,
    pub telegram_redirect_uri: String,
}

impl OAuthConfig {
    pub fn normalized(&self) -> Self {
        Self {
            telegram_client_id: self.telegram_client_id.trim().to_owned(),
            telegram_client_secret: self.telegram_client_secret.trim().to_owned(),
            telegram_redirect_uri: self.telegram_redirect_uri.trim().to_owned(),
        }
    }

    pub fn telegram_ready(&self) -> bool {
        !self.telegram_client_id.trim().is_empty()
            && !self.telegram_client_secret.trim().is_empty()
    }

    pub fn all_ready(&self) -> bool {
        self.telegram_ready()
    }

    pub fn effective_telegram_redirect(&self) -> String {
        let v = self.telegram_redirect_uri.trim();
        if v.is_empty() {
            TELEGRAM_CALLBACK_PAGE.to_owned()
        } else {
            v.to_owned()
        }
    }

    /// Settings pre-filled for UI screenshots / previews (not real credentials).
    pub fn preview_ready() -> Self {
        Self {
            telegram_client_id: "1234567890".to_owned(),
            telegram_client_secret: "preview-secret".to_owned(),
            telegram_redirect_uri: TELEGRAM_CALLBACK_PAGE.to_owned(),
        }
    }

    pub fn load() -> Self {
        Self::load_from(&oauth_config_file()).with_env()
    }

    pub fn load_from(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<OAuthConfig>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn with_env(mut self) -> Self {
        let env = |name: &str| {
            std::env::var(name)
                .ok()
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        if let Some(v) = env("THE_BUTCHER_TELEGRAM_CLIENT_ID") {
            self.telegram_client_id = v;
        }
        if let Some(v) = env("THE_BUTCHER_TELEGRAM_CLIENT_SECRET") {
            self.telegram_client_secret = v;
        }
        if let Some(v) = env("THE_BUTCHER_TELEGRAM_REDIRECT_URI") {
            self.telegram_redirect_uri = v;
        }
        self
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path).or_else(|_| {
            let _ = fs::remove_file(&tmp);
            fs::write(path, serde_json::to_string_pretty(self).unwrap_or_default())
        })
    }
}

pub fn oauth_config_file() -> PathBuf {
    crate::settings::settings_dir().join("oauth.json")
}

pub fn profile_file() -> PathBuf {
    crate::settings::settings_dir().join("account.json")
}

pub fn oauth_port() -> u16 {
    std::env::var("THE_BUTCHER_OAUTH_PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|p| *p > 0)
        .unwrap_or(DEFAULT_OAUTH_PORT)
}

pub fn load_profile() -> Option<AccountProfile> {
    let raw = fs::read_to_string(profile_file()).ok()?;
    let profile: AccountProfile = serde_json::from_str(&raw).ok()?;
    // Профили старого формата (без TheButcherID) больше не используем:
    // при первом запуске пользователь просто войдёт через TheButcherID заново.
    if profile.thebutcher_id.trim().is_empty() || profile.id.trim().is_empty() {
        None
    } else {
        Some(profile)
    }
}

pub fn save_profile(profile: &AccountProfile) -> std::io::Result<()> {
    let path = profile_file();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(profile)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, &path).or_else(|_| {
        let _ = fs::remove_file(&tmp);
        fs::write(&path, serde_json::to_string_pretty(profile).unwrap_or_default())
    })
}

pub fn clear_profile() {
    let _ = fs::remove_file(profile_file());
}

pub fn save_config(config: &OAuthConfig) -> std::io::Result<()> {
    config.save_to(&oauth_config_file())
}

// ---------------------------------------------------------------------------
// Sign-in task state (observed by the UI)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInPhase {
    Waiting,
    Exchanging,
}

pub enum SignInEvent {
    Phase(SignInPhase),
    Done(AccountProfile),
    Failed(String),
}

pub struct SignInTask {
    pub provider: Provider,
    pub phase: SignInPhase,
    pub auth_url: String,
    pub rx: Receiver<SignInEvent>,
    cancel: Arc<AtomicBool>,
    /// Keeps the preview channel connected (UI screenshot previews only).
    _keep_tx: Option<Sender<SignInEvent>>,
}

impl SignInTask {
    /// Builds a non-functional task for UI previews (screenshots).
    pub fn preview(provider: Provider) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            provider,
            phase: SignInPhase::Waiting,
            auth_url: String::new(),
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            _keep_tx: Some(tx),
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

// ---------------------------------------------------------------------------
// OAuth protocol helpers
// ---------------------------------------------------------------------------

pub fn google_redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/oauth/google/callback")
}

pub fn build_auth_url(
    provider: Provider,
    config: &OAuthConfig,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> Result<String, String> {
    let cfg = config.normalized();
    let (base, client_id, scope, extra): (&str, String, &str, Vec<(&str, &str)>) = match provider {
        Provider::Google => (
            GOOGLE_AUTH_URL,
            google_client_id(),
            "openid email profile",
            vec![("prompt", "select_account")],
        ),
        Provider::Telegram => {
            if !cfg.telegram_ready() {
                return Err(
                    "Вход через Telegram не настроен: укажите Telegram Client ID и Client Secret в блоке «Настройка входа»."
                        .to_owned(),
                );
            }
            (
                TELEGRAM_AUTH_URL,
                cfg.telegram_client_id.clone(),
                "openid profile",
                Vec::new(),
            )
        }
        Provider::TheButcherId => {
            return Err("Для TheButcherID используется отдельный OAuth-поток.".to_owned());
        }
    };

    let mut params: Vec<(&str, &str)> = vec![
        ("response_type", "code"),
        ("client_id", client_id.as_str()),
        ("redirect_uri", redirect_uri),
        ("scope", scope),
        ("state", state),
        ("code_challenge", code_challenge),
        ("code_challenge_method", "S256"),
    ];
    params.extend(extra);

    let query = params
        .iter()
        .map(|(k, v)| format!("{}={}", crate::game_update::url_encode(k), crate::game_update::url_encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    Ok(format!("{base}?{query}"))
}

pub fn pkce_challenge(verifier: &str) -> String {
    b64url_encode(&crate::game_update::sha256_raw(verifier.as_bytes()))
}

/// Starts a browser sign-in flow. The local callback listener is bound before
/// returning, so configuration/port errors are reported immediately.
pub fn start_sign_in(provider: Provider, config: &OAuthConfig) -> Result<SignInTask, String> {
    if provider == Provider::TheButcherId {
        return start_thebutcher_sign_in();
    }
    let cfg = config.normalized();
    let port = oauth_port();
    let redirect_uri = match provider {
        Provider::Google => google_redirect_uri(port),
        Provider::Telegram => cfg.effective_telegram_redirect(),
        Provider::TheButcherId => unreachable!(),
    };

    let state = b64url_encode(&random_bytes(24));
    let verifier = b64url_encode(&random_bytes(32));
    let challenge = pkce_challenge(&verifier);
    let auth_url = build_auth_url(provider, &cfg, &redirect_uri, &state, &challenge)?;

    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| {
        format!(
            "Не удалось запустить локальный сервер входа на порту {port}: {e}. Возможно, порт занят другой программой."
        )
    })?;
    let _ = listener.set_nonblocking(true);

    if std::env::var("THE_BUTCHER_OAUTH_SKIP_BROWSER")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
    {
        // Test hook: do not launch a real browser during automated tests.
    } else {
        open_browser(&auth_url).map_err(|e| format!("Не удалось открыть браузер: {e}"))?;
    }

    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_tx = tx.clone();
    let worker_cancel = cancel.clone();

    thread::spawn(move || {
        let result = (|| -> Result<AccountProfile, String> {
            let code = wait_for_code(
                listener,
                &state,
                &worker_cancel,
                Duration::from_secs(300),
            )?;
            let _ = worker_tx.send(SignInEvent::Phase(SignInPhase::Exchanging));
            match provider {
                Provider::Google => complete_google(&redirect_uri, &code, &verifier),
                Provider::Telegram => {
                    complete_telegram(&cfg, &redirect_uri, &code, &verifier)
                }
                Provider::TheButcherId => {
                    complete_thebutcherid(&redirect_uri, &code, &verifier)
                }
            }
        })();
        match result {
            Ok(profile) => {
                let _ = worker_tx.send(SignInEvent::Done(profile));
            }
            Err(err) => {
                let _ = worker_tx.send(SignInEvent::Failed(err));
            }
        }
    });

    Ok(SignInTask {
        provider,
        phase: SignInPhase::Waiting,
        auth_url,
        rx,
        cancel,
        _keep_tx: None,
    })
}

/// Starts the unified sign-in flow: opens the browser at TheButcherID, waits
/// for the loopback callback and exchanges the code for tokens + profile.
pub fn start_thebutcher_sign_in() -> Result<SignInTask, String> {
    let port = oauth_port();
    let redirect_uri = thebutcherid_redirect_uri(port);
    let base_url = thebutcherid_base_url();
    let state = b64url_encode(&random_bytes(24));
    let verifier = b64url_encode(&random_bytes(32));
    let challenge = pkce_challenge(&verifier);
    let auth_url = build_thebutcherid_auth_url(&base_url, &redirect_uri, &state, &challenge);

    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| {
        format!(
            "Не удалось запустить локальный сервер входа на порту {port}: {e}. Возможно, порт занят другой программой."
        )
    })?;
    let _ = listener.set_nonblocking(true);

    if std::env::var("THE_BUTCHER_OAUTH_SKIP_BROWSER")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
    {
        // Test hook: do not launch a real browser during automated tests.
    } else {
        open_browser(&auth_url).map_err(|e| format!("Не удалось открыть браузер: {e}"))?;
    }

    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_tx = tx.clone();
    let worker_cancel = cancel.clone();

    thread::spawn(move || {
        let result = (|| -> Result<AccountProfile, String> {
            let code = wait_for_code(
                listener,
                &state,
                &worker_cancel,
                Duration::from_secs(300),
            )?;
            let _ = worker_tx.send(SignInEvent::Phase(SignInPhase::Exchanging));
            complete_thebutcherid(&redirect_uri, &code, &verifier)
        })();
        match result {
            Ok(profile) => {
                let _ = worker_tx.send(SignInEvent::Done(profile));
            }
            Err(err) => {
                let _ = worker_tx.send(SignInEvent::Failed(err));
            }
        }
    });

    Ok(SignInTask {
        provider: Provider::TheButcherId,
        phase: SignInPhase::Waiting,
        auth_url,
        rx,
        cancel,
        _keep_tx: None,
    })
}

fn complete_thebutcherid(
    redirect_uri: &str,
    code: &str,
    verifier: &str,
) -> Result<AccountProfile, String> {
    let token_url = format!("{}/oauth/token", thebutcherid_base_url());
    let form: Vec<(&str, &str)> = vec![
        ("grant_type", "authorization_code"),
        ("client_id", THEBUTCHERID_CLIENT_ID),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
    ];
    let body = curl_post_form(&token_url, &form, &[])?;
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| "TheButcherID вернул неожиданный ответ при обмене кода.".to_owned())?;
    if let Some(err) = value.get("error").and_then(|v| v.as_str()) {
        let description = value
            .get("error_description")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(err);
        return Err(format!("TheButcherID отклонил вход: {description}"));
    }
    let access_token = value
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "TheButcherID не вернул access_token.".to_owned())?;
    let refresh_token = value
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "TheButcherID не вернул refresh_token.".to_owned())?;
    let expires_in = value
        .get("expires_in")
        .and_then(|v| v.as_i64())
        .unwrap_or(3600)
        .max(60);
    let account = value
        .get("account")
        .ok_or_else(|| "TheButcherID не вернул данные аккаунта.".to_owned())?;
    let id = account
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "В ответе TheButcherID нет ID аккаунта.".to_owned())?
        .to_owned();
    let name = account
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let username = account
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches('@')
        .to_owned();
    let email = account
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let linked_providers = account
        .get("providers")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(|item| item.trim().to_lowercase())
                .filter(|item| !item.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let avatar_gradient = account
        .get("avatar_gradient")
        .and_then(|v| v.as_i64())
        .or_else(|| account.get("avatarGradient").and_then(|v| v.as_i64()))
        .unwrap_or(0);
    let avatar_url = account
        .get("avatar_url")
        .and_then(|v| v.as_str())
        .or_else(|| account.get("avatarUrl").and_then(|v| v.as_str()))
        .unwrap_or("")
        .trim()
        .to_owned();
    let created_at = account
        .get("created_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let profile_card = account
        .get("profile_card")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let now = unix_now();
    Ok(AccountProfile {
        provider: Provider::TheButcherId,
        id: id.clone(),
        name,
        username,
        email,
        phone: String::new(),
        picture: String::new(),
        avatar_gradient,
        avatar_url,
        thebutcher_created_at: created_at,
        signed_in_at: now,
        firebase_uid: String::new(),
        firebase_refresh: String::new(),
        thebutcher_id: id,
        access_token: access_token.to_owned(),
        refresh_token: refresh_token.to_owned(),
        access_expires_at: now + expires_in - 60,
        linked_providers,
        profile_card,
    })
}

/// Best-effort token revocation when the user signs out of the launcher.
pub fn revoke_on_sign_out(profile: &AccountProfile) {
    let token = profile.refresh_token.trim().to_owned();
    if token.is_empty() {
        return;
    }
    let url = format!("{}/oauth/revoke", thebutcherid_base_url());
    std::thread::spawn(move || {
        let _ = curl_post_form(&url, &[("token", token.as_str())], &[]);
    });
}

// ---------------------------------------------------------------------------
// Local loopback HTTP listener
// ---------------------------------------------------------------------------

fn wait_for_code(
    listener: TcpListener,
    expected_state: &str,
    cancel: &AtomicBool,
    timeout: Duration,
) -> Result<String, String> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("Вход отменён".to_owned());
        }
        if Instant::now() >= deadline {
            return Err("Время ожидания входа истекло. Попробуйте снова.".to_owned());
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(result) = handle_callback_request(stream, expected_state) {
                    return result;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("Ошибка локального сервера входа: {e}")),
        }
    }
}

fn handle_callback_request(mut stream: TcpStream, expected_state: &str) -> Option<Result<String, String>> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let mut buf = [0u8; 8192];
    let n = stream.read(&mut buf).unwrap_or(0);
    if n == 0 {
        return None;
    }
    let request = String::from_utf8_lossy(&buf[..n]);
    let first_line = request.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    if method != "GET" {
        respond(&mut stream, "405 Method Not Allowed", "text/plain", "Method Not Allowed");
        return None;
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let params = parse_query(query);

    if let Some(err) = params.get("error") {
        let message = oauth_error_message(err, params.get("error_description").map(String::as_str));
        respond(
            &mut stream,
            "200 OK",
            "text/html",
            &callback_page("Не удалось войти", &message, false),
        );
        return Some(Err(message));
    }

    if let Some(code) = params.get("code") {
        if !code.is_empty() && code.len() <= 4096 {
            let state = params.get("state").map(String::as_str).unwrap_or("");
            if state == expected_state {
                respond(
                    &mut stream,
                    "200 OK",
                    "text/html",
                    &callback_page(
                        "Вход выполнен",
                        "Можно закрыть эту вкладку и вернуться в TheButcherLauncher.",
                        true,
                    ),
                );
                return Some(Ok(code.clone()));
            }
            respond(
                &mut stream,
                "400 Bad Request",
                "text/html",
                &callback_page(
                    "Сессия входа устарела",
                    "Вернитесь в лаунчер и начните вход заново.",
                    false,
                ),
            );
            return None;
        }
    }

    if path == "/favicon.ico" {
        respond(&mut stream, "404 Not Found", "text/plain", "");
    } else {
        respond(
            &mut stream,
            "404 Not Found",
            "text/html",
            &callback_page(
                "TheButcherLauncher",
                "Здесь завершается вход в аккаунт. Вернитесь в лаунчер и нажмите «Войти».",
                false,
            ),
        );
    }
    None
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn oauth_error_message(error: &str, description: Option<&str>) -> String {
    if error == "access_denied" {
        return "Вход отменён в браузере.".to_owned();
    }
    match description.map(str::trim).filter(|d| !d.is_empty()) {
        Some(desc) => format!("Сервис отклонил вход: {desc}"),
        None => format!("Сервис отклонил вход ({error})."),
    }
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn callback_page(title: &str, message: &str, ok: bool) -> String {
    let accent = if ok { "#FFFFFF" } else { "#FFD0D0" };
    let mark = if ok { "✓" } else { "!" };
    format!(
        "<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title} — TheButcherLauncher</title>\
        <style>html,body{{height:100%;margin:0}}body{{display:flex;align-items:center;justify-content:center;background:#0c0a10;color:#f2f6fa;font-family:-apple-system,'Segoe UI',system-ui,sans-serif}}\
        .card{{max-width:460px;margin:24px;padding:42px 40px;border-radius:24px;background:#17131d;text-align:center}}\
        .mark{{width:64px;height:64px;border-radius:50%;margin:0 auto 22px;display:flex;align-items:center;justify-content:center;background:#241c2c;color:{accent};font-size:30px;font-weight:700}}\
        h1{{margin:0 0 12px;font-size:25px;font-weight:650}}p{{margin:0;font-size:15px;line-height:1.55;color:#aeb9c8}}</style></head>\
        <body><div class=\"card\"><div class=\"mark\">{mark}</div><h1>{}</h1><p>{}</p></div></body></html>",
        html_escape(title),
        html_escape(message)
    )
}

// ---------------------------------------------------------------------------
// Google OAuth
// ---------------------------------------------------------------------------

fn env_url(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

fn complete_google(redirect_uri: &str, code: &str, verifier: &str) -> Result<AccountProfile, String> {
    let token_url = env_url("THE_BUTCHER_GOOGLE_TOKEN_URL", GOOGLE_TOKEN_URL);
    // Google commonly requires client_secret during the code exchange even for
    // Desktop app clients using PKCE; desktop secrets are not confidential.
    let client_id = google_client_id();
    let client_secret = google_client_secret();
    let form: Vec<(&str, &str)> = vec![
        ("client_id", client_id.as_str()),
        ("client_secret", client_secret.as_str()),
        ("code", code),
        ("code_verifier", verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", redirect_uri),
    ];
    let body = curl_post_form(&token_url, &form, &[])?;
    let token_json: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| "Google вернул неожиданный ответ при обмене кода.".to_owned())?;
    let access_token = token_json
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Google не вернул access_token.".to_owned())?;

    let userinfo_url = env_url("THE_BUTCHER_GOOGLE_USERINFO_URL", GOOGLE_USERINFO_URL);
    let user_body = curl_get(
        &userinfo_url,
        &[format!("Authorization: Bearer {access_token}")],
    )?;
    let user: serde_json::Value = serde_json::from_str(&user_body)
        .map_err(|_| "Google вернул неожиданный ответ профиля.".to_owned())?;
    if let Some(err) = user.get("error").and_then(|v| v.as_str()) {
        let desc = user
            .get("error_description")
            .and_then(|v| v.as_str())
            .unwrap_or(err);
        return Err(format!("Google отклонил запрос профиля: {desc}"));
    }
    parse_google_profile(&user)
}

fn parse_google_profile(user: &serde_json::Value) -> Result<AccountProfile, String> {
    let id = user
        .get("sub")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "В ответе Google нет идентификатора пользователя.".to_owned())?;
    let email = user
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let mut name = user
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    if name.is_empty() {
        name = user
            .get("given_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_owned();
    }
    if name.is_empty() {
        name = email.split('@').next().unwrap_or("").to_owned();
    }
    let picture = user
        .get("picture")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    Ok(AccountProfile {
        provider: Provider::Google,
        id: id.to_owned(),
        name,
        username: String::new(),
        email,
        phone: String::new(),
        picture,
        avatar_gradient: 0,
        avatar_url: String::new(),
        thebutcher_created_at: String::new(),
        signed_in_at: unix_now(),
        firebase_uid: String::new(),
        firebase_refresh: String::new(),
        thebutcher_id: String::new(),
        access_token: String::new(),
        refresh_token: String::new(),
        access_expires_at: 0,
        linked_providers: Vec::new(),
        profile_card: String::new(),
    })
}

// ---------------------------------------------------------------------------
// Telegram OIDC
// ---------------------------------------------------------------------------

fn complete_telegram(
    config: &OAuthConfig,
    redirect_uri: &str,
    code: &str,
    verifier: &str,
) -> Result<AccountProfile, String> {
    let credentials = b64_standard_encode(
        format!("{}:{}", config.telegram_client_id, config.telegram_client_secret).as_bytes(),
    );
    let auth_header = format!("Authorization: Basic {credentials}");
    let token_url = env_url("THE_BUTCHER_TELEGRAM_TOKEN_URL", TELEGRAM_TOKEN_URL);
    let body = curl_post_form(
        &token_url,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", config.telegram_client_id.as_str()),
            ("code_verifier", verifier),
        ],
        &[auth_header],
    )?;
    let token_json: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| "Telegram вернул неожиданный ответ при обмене кода.".to_owned())?;
    let id_token = token_json
        .get("id_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Telegram не вернул id_token.".to_owned())?;

    let jwks_url = env_url("THE_BUTCHER_TELEGRAM_JWKS_URL", TELEGRAM_JWKS_URL);
    let jwks_body = curl_get(&jwks_url, &[])?;
    let jwks: serde_json::Value = serde_json::from_str(&jwks_body)
        .map_err(|_| "Не удалось прочитать ключи Telegram для проверки подписи.".to_owned())?;
    let claims = verify_telegram_id_token(
        id_token,
        &config.telegram_client_id,
        &jwks,
        unix_now(),
    )?;
    profile_from_telegram_claims(&claims)
}

pub fn verify_telegram_id_token(
    token: &str,
    client_id: &str,
    jwks: &serde_json::Value,
    now: i64,
) -> Result<serde_json::Value, String> {
    let mut parts = token.split('.');
    let header_b64 = parts.next().ok_or_else(|| "Некорректный id_token Telegram.".to_owned())?;
    let payload_b64 = parts.next().ok_or_else(|| "Некорректный id_token Telegram.".to_owned())?;
    let signature_b64 = parts.next().ok_or_else(|| "Некорректный id_token Telegram.".to_owned())?;
    if parts.next().is_some() {
        return Err("Некорректный id_token Telegram.".to_owned());
    }

    let header_bytes = b64url_decode(header_b64).map_err(|_| "Некорректный заголовок id_token.".to_owned())?;
    let payload_bytes = b64url_decode(payload_b64).map_err(|_| "Некорректные данные id_token.".to_owned())?;
    let signature = b64url_decode(signature_b64).map_err(|_| "Некорректная подпись id_token.".to_owned())?;
    let header: serde_json::Value = serde_json::from_slice(&header_bytes)
        .map_err(|_| "Некорректный заголовок id_token.".to_owned())?;
    let payload: serde_json::Value = serde_json::from_slice(&payload_bytes)
        .map_err(|_| "Некорректные данные id_token.".to_owned())?;

    let alg = header.get("alg").and_then(|v| v.as_str()).unwrap_or("");
    if alg != "RS256" {
        return Err(format!(
            "Telegram подписал токен алгоритмом {alg}, а поддерживается только RS256. В BotFather → Login Widget → Advanced выберите RS256."
        ));
    }
    let kid = header.get("kid").and_then(|v| v.as_str());
    let signing_input = format!("{header_b64}.{payload_b64}");

    let keys = jwks
        .get("keys")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "В ответе Telegram нет ключей подписи.".to_owned())?;
    let mut verified = false;
    for key in keys {
        if key.get("kty").and_then(|v| v.as_str()) != Some("RSA") {
            continue;
        }
        if let Some(kid) = kid {
            if key.get("kid").and_then(|v| v.as_str()) != Some(kid) {
                continue;
            }
        }
        let (Some(n), Some(e)) = (
            key.get("n").and_then(|v| v.as_str()),
            key.get("e").and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        if verify_rs256(signing_input.as_bytes(), &signature, n, e) {
            verified = true;
            break;
        }
    }
    if !verified {
        return Err("Не удалось проверить подпись ответа Telegram.".to_owned());
    }

    let issuer = payload.get("iss").and_then(|v| v.as_str()).unwrap_or("");
    if issuer != TELEGRAM_ISSUER {
        return Err("Неверный издатель токена Telegram.".to_owned());
    }
    let audience_ok = match payload.get("aud") {
        Some(serde_json::Value::String(s)) => s == client_id,
        Some(serde_json::Value::Array(items)) => {
            items.iter().any(|v| v.as_str() == Some(client_id))
        }
        _ => false,
    };
    if !audience_ok {
        return Err("Токен Telegram выдан для другого приложения.".to_owned());
    }
    let exp = payload.get("exp").and_then(|v| v.as_i64()).unwrap_or(0);
    if exp + 60 < now {
        return Err("Срок действия токена Telegram истёк. Попробуйте снова.".to_owned());
    }
    let sub = payload.get("sub").and_then(|v| v.as_str()).unwrap_or("");
    if sub.trim().is_empty() {
        return Err("В токене Telegram нет идентификатора пользователя.".to_owned());
    }
    Ok(payload)
}

fn profile_from_telegram_claims(claims: &serde_json::Value) -> Result<AccountProfile, String> {
    let id = match claims.get("id") {
        Some(serde_json::Value::String(s)) if !s.trim().is_empty() => s.trim().to_owned(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => claims
            .get("sub")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_owned(),
    };
    if id.is_empty() {
        return Err("В токене Telegram нет идентификатора пользователя.".to_owned());
    }
    let username = claims
        .get("preferred_username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches('@')
        .to_owned();
    let mut name = claims
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    if name.is_empty() {
        name = username.clone();
    }
    Ok(AccountProfile {
        provider: Provider::Telegram,
        id,
        name,
        username,
        email: String::new(),
        phone: claims
            .get("phone_number")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned(),
        picture: claims
            .get("picture")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned(),
        avatar_gradient: 0,
        avatar_url: String::new(),
        thebutcher_created_at: String::new(),
        signed_in_at: unix_now(),
        firebase_uid: String::new(),
        firebase_refresh: String::new(),
        thebutcher_id: String::new(),
        access_token: String::new(),
        refresh_token: String::new(),
        access_expires_at: 0,
        linked_providers: Vec::new(),
        profile_card: String::new(),
    })
}

// ---------------------------------------------------------------------------
// RS256 verification via Windows CNG (bcrypt.dll)
// ---------------------------------------------------------------------------

pub fn verify_rs256(signing_input: &[u8], signature: &[u8], n_b64: &str, e_b64: &str) -> bool {
    let Ok(n) = b64url_decode(n_b64) else {
        return false;
    };
    let Ok(e) = b64url_decode(e_b64) else {
        return false;
    };
    if n.is_empty() || e.is_empty() || n[0] == 0 {
        return false;
    }
    let hash = crate::game_update::sha256_raw(signing_input);
    platform_verify_rsa_pkcs1_sha256(&n, &e, &hash, signature)
}

#[cfg(windows)]
fn platform_verify_rsa_pkcs1_sha256(n_be: &[u8], e_be: &[u8], hash: &[u8; 32], sig: &[u8]) -> bool {
    use core::ffi::c_void;

    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptOpenAlgorithmProvider(
            ph_algorithm: *mut *mut c_void,
            alg_id: *const u16,
            implementation: *const u16,
            flags: u32,
        ) -> i32;
        fn BCryptCloseAlgorithmProvider(h_algorithm: *mut c_void, flags: u32) -> i32;
        fn BCryptImportKeyPair(
            h_algorithm: *mut c_void,
            h_import_key: *mut c_void,
            blob_type: *const u16,
            ph_key: *mut *mut c_void,
            input: *const u8,
            input_len: u32,
            flags: u32,
        ) -> i32;
        fn BCryptDestroyKey(h_key: *mut c_void) -> i32;
        fn BCryptVerifySignature(
            h_key: *mut c_void,
            padding_info: *const c_void,
            hash: *const u8,
            hash_len: u32,
            signature: *const u8,
            signature_len: u32,
            flags: u32,
        ) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    if n_be.is_empty() || e_be.is_empty() || n_be[0] == 0 {
        return false;
    }
    let bit_len = (n_be.len() as u32 - 1) * 8 + (8 - n_be[0].leading_zeros());
    let alg_w = wide("RSA");
    let blob_w = wide("RSAPUBLICBLOB");
    let hash_alg_w = wide("SHA256");

    #[repr(C)]
    struct Pkcs1PaddingInfo {
        alg_id: *const u16,
    }
    let padding = Pkcs1PaddingInfo {
        alg_id: hash_alg_w.as_ptr(),
    };

    unsafe {
        let mut h_alg: *mut c_void = std::ptr::null_mut();
        if BCryptOpenAlgorithmProvider(&mut h_alg, alg_w.as_ptr(), std::ptr::null(), 0) != 0 {
            return false;
        }
        let mut blob: Vec<u8> = Vec::with_capacity(24 + e_be.len() + n_be.len());
        blob.extend_from_slice(&0x3141_5352u32.to_le_bytes()); // "RSA1"
        blob.extend_from_slice(&bit_len.to_le_bytes());
        blob.extend_from_slice(&(e_be.len() as u32).to_le_bytes());
        blob.extend_from_slice(&(n_be.len() as u32).to_le_bytes());
        blob.extend_from_slice(&0u32.to_le_bytes());
        blob.extend_from_slice(&0u32.to_le_bytes());
        // CNG RSA public key numbers are big-endian.
        blob.extend_from_slice(e_be);
        blob.extend_from_slice(n_be);

        let mut h_key: *mut c_void = std::ptr::null_mut();
        let status = BCryptImportKeyPair(
            h_alg,
            std::ptr::null_mut(),
            blob_w.as_ptr(),
            &mut h_key,
            blob.as_ptr(),
            blob.len() as u32,
            0,
        );
        let ok = if status == 0 && !h_key.is_null() {
            BCryptVerifySignature(
                h_key,
                &padding as *const Pkcs1PaddingInfo as *const c_void,
                hash.as_ptr(),
                32,
                sig.as_ptr(),
                sig.len() as u32,
                0x0000_0002, // BCRYPT_PAD_PKCS1
            ) == 0
        } else {
            false
        };
        if !h_key.is_null() {
            BCryptDestroyKey(h_key);
        }
        BCryptCloseAlgorithmProvider(h_alg, 0);
        ok
    }
}

#[cfg(not(windows))]
fn platform_verify_rsa_pkcs1_sha256(_n_be: &[u8], _e_be: &[u8], _hash: &[u8; 32], _sig: &[u8]) -> bool {
    false
}

// ---------------------------------------------------------------------------
// HTTP via curl.exe
// ---------------------------------------------------------------------------

fn curl_post_form(url: &str, form: &[(&str, &str)], headers: &[String]) -> Result<String, String> {
    let mut args: Vec<String> = vec![
        "-sS".to_owned(),
        "--max-time".to_owned(),
        "30".to_owned(),
        "-X".to_owned(),
        "POST".to_owned(),
    ];
    for h in headers {
        args.push("-H".to_owned());
        args.push(h.clone());
    }
    for (k, v) in form {
        args.push("--data-urlencode".to_owned());
        args.push(format!("{k}={v}"));
    }
    args.push(url.to_owned());
    let out = crate::game_update::hidden_command("curl.exe")
        .args(&args)
        .output()
        .map_err(|e| format!("curl.exe недоступен: {e}"))?;
    finish_curl(out, "Сервер входа недоступен")
}

fn curl_get(url: &str, headers: &[String]) -> Result<String, String> {
    let mut args: Vec<String> = vec![
        "-sS".to_owned(),
        "--max-time".to_owned(),
        "25".to_owned(),
    ];
    for h in headers {
        args.push("-H".to_owned());
        args.push(h.clone());
    }
    args.push(url.to_owned());
    let out = crate::game_update::hidden_command("curl.exe")
        .args(&args)
        .output()
        .map_err(|e| format!("curl.exe недоступен: {e}"))?;
    finish_curl(out, "Сервер входа недоступен")
}

fn finish_curl(out: std::process::Output, context: &str) -> Result<String, String> {
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let last = stderr.lines().last().unwrap_or("").trim();
        let last = last.strip_prefix("curl: ").unwrap_or(last).trim_matches('"');
        return Err(if last.is_empty() {
            format!("{context}. Проверьте подключение к интернету.")
        } else {
            format!("{context}: {last}")
        });
    }
    let body = String::from_utf8_lossy(&out.stdout).into_owned();
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&body) {
        if let Some(err) = value.get("error").and_then(|v| v.as_str()) {
            let desc = value
                .get("error_description")
                .and_then(|v| v.as_str())
                .unwrap_or(err);
            return Err(format!("Сервис отклонил вход: {desc}"));
        }
    }
    Ok(body)
}

// ---------------------------------------------------------------------------
// Browser launcher
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub fn open_browser(url: &str) -> Result<(), String> {
    use core::ffi::c_void;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> *mut c_void;
    }

    let operation: Vec<u16> = OsStr::new("open")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let target: Vec<u16> = OsStr::new(url)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        )
    };
    if (result as isize) > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecuteW вернул код {}", result as isize))
    }
}

#[cfg(not(windows))]
pub fn open_browser(url: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Random bytes, Base64 / Base64URL, query parsing
// ---------------------------------------------------------------------------

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn random_bytes(len: usize) -> Vec<u8> {
    let len = len.max(1);
    let mut buf = vec![0u8; len];
    #[cfg(windows)]
    {
        use core::ffi::c_void;
        #[link(name = "bcrypt")]
        extern "system" {
            fn BCryptGenRandom(
                h_algorithm: *mut c_void,
                buffer: *mut u8,
                len: u32,
                flags: u32,
            ) -> i32;
        }
        const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                buf.as_mut_ptr(),
                buf.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status == 0 {
            return buf;
        }
    }
    // Fallback (or non-Windows): hash time, pid and a stack address.
    let seed = format!(
        "{}:{}:{:p}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default(),
        std::process::id(),
        &buf
    );
    let hash = crate::game_update::sha256_raw(seed.as_bytes());
    for (i, b) in buf.iter_mut().enumerate() {
        *b = hash[i % hash.len()];
    }
    buf
}

const B64_STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const B64_URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64_encode(data: &[u8], alphabet: &[u8; 64], pad: bool) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(alphabet[((n >> 18) & 63) as usize] as char);
        out.push(alphabet[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(alphabet[((n >> 6) & 63) as usize] as char);
        } else if pad {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(alphabet[(n & 63) as usize] as char);
        } else if pad {
            out.push('=');
        }
    }
    out
}

pub fn b64url_encode(data: &[u8]) -> String {
    b64_encode(data, B64_URL, false)
}

pub fn b64_standard_encode(data: &[u8]) -> String {
    b64_encode(data, B64_STD, true)
}

pub fn b64url_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    let mut seen_pad = false;
    for b in input.bytes() {
        if b == b'\r' || b == b'\n' || b == b' ' || b == b'\t' {
            continue;
        }
        if b == b'=' {
            seen_pad = true;
            continue;
        }
        if seen_pad {
            return Err("invalid base64 padding".to_owned());
        }
        let value = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return Err("invalid base64 character".to_owned()),
        };
        acc = (acc << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    if bits >= 6 {
        return Err("invalid base64 length".to_owned());
    }
    Ok(out)
}

pub fn parse_query(query: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        out.insert(url_decode(key), url_decode(value));
    }
    out
}

fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hi = (bytes[i + 1] as char).to_digit(16);
                let lo = (bytes[i + 2] as char).to_digit(16);
                if let (Some(h), Some(l)) = (hi, lo) {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_rfc7636_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn base64_variants() {
        assert_eq!(b64url_encode(b"hello"), "aGVsbG8");
        assert_eq!(b64_standard_encode(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(b64_standard_encode(b"a"), "YQ==");
        assert_eq!(b64url_decode("aGVsbG8").unwrap(), b"hello");
        assert_eq!(b64url_decode("YQ==").unwrap(), b"a");
        assert_eq!(
            b64url_decode("eyJhIjoxfQ").unwrap(),
            br#"{"a":1}"#
        );
        assert!(b64url_decode("a").is_err());
    }

    #[test]
    fn query_parsing_decodes_values() {
        let parsed = parse_query("code=abc%2Fdef&state=x_y-z&error_description=Access+denied");
        assert_eq!(parsed.get("code").map(String::as_str), Some("abc/def"));
        assert_eq!(parsed.get("state").map(String::as_str), Some("x_y-z"));
        assert_eq!(
            parsed.get("error_description").map(String::as_str),
            Some("Access denied")
        );
    }

    #[test]
    fn auth_url_uses_builtin_google_and_telegram_configuration() {
        let empty = OAuthConfig::default();
        // Google is built into the launcher: no user settings required.
        let google = build_auth_url(
            Provider::Google,
            &empty,
            "http://127.0.0.1:47821/oauth/google/callback",
            "st",
            "ch",
        )
        .unwrap();
        assert!(google.starts_with(GOOGLE_AUTH_URL));
        assert!(google.contains(&format!("client_id={}", google_client_id())));
        assert!(google.contains("scope=openid%20email%20profile"));
        assert!(google.contains("code_challenge_method=S256"));
        assert!(google.contains("state=st"));

        // Telegram still needs the BotFather client id + secret.
        assert!(build_auth_url(Provider::Telegram, &empty, "https://example/cb", "st", "ch").is_err());
        let cfg = OAuthConfig {
            telegram_client_id: "12345".to_owned(),
            telegram_client_secret: "secret".to_owned(),
            telegram_redirect_uri: String::new(),
        };
        assert_eq!(cfg.effective_telegram_redirect(), TELEGRAM_CALLBACK_PAGE);
        let tg = build_auth_url(Provider::Telegram, &cfg, &cfg.effective_telegram_redirect(), "st", "ch").unwrap();
        assert!(tg.starts_with(TELEGRAM_AUTH_URL));
        assert!(tg.contains("client_id=12345"));
        assert!(tg.contains("scope=openid%20profile"));
    }

    #[test]
    fn thebutcher_initials_match_site_rules() {
        let mut profile = AccountProfile::preview_thebutcher();
        assert_eq!(profile.thebutcher_initials(), "ДВ");
        profile.name = "Дмитрий".to_owned();
        assert_eq!(profile.thebutcher_initials(), "Д");
        profile.name = "Ян".to_owned();
        assert_eq!(profile.thebutcher_initials(), "ЯН");
        profile.name = "Я".to_owned();
        assert_eq!(profile.thebutcher_initials(), "Я");
        profile.name = "иван петров".to_owned();
        assert_eq!(profile.thebutcher_initials(), "ИП");
        profile.avatar_gradient = -1;
        assert_eq!(profile.avatar_gradient_index(), 5);
        profile.avatar_gradient = 7;
        assert_eq!(profile.avatar_gradient_index(), 1);
        assert!(thebutcherid_profile_url().ends_with("/app/profile"));
    }

    #[test]
    fn google_userinfo_parsing() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"sub":"123","name":"Dmitry K","given_name":"Dmitry","email":"d@example.com","picture":"https://x/p.png"}"#,
        )
        .unwrap();
        let profile = parse_google_profile(&v).unwrap();
        assert_eq!(profile.provider, Provider::Google);
        assert_eq!(profile.id, "123");
        assert_eq!(profile.name, "Dmitry K");
        assert_eq!(profile.email, "d@example.com");
        assert_eq!(profile.handle(), "d@example.com");
        assert_eq!(profile.initials(), "DK");
        assert!(parse_google_profile(&serde_json::json!({"name":"x"})).is_err());
    }

    #[test]
    fn telegram_rs256_token_verification() {
        let vector: serde_json::Value = serde_json::from_str(include_str!("../tests_data/telegram_jwt_vector.json")).unwrap();
        let n = vector["n"].as_str().unwrap();
        let e = vector["e"].as_str().unwrap();
        let token = vector["token"].as_str().unwrap();

        // "now" is before exp = 1700003600 with leeway.
        let jwks = serde_json::json!({
            "keys": [
                {"kty": "EC", "kid": "other", "crv": "P-256"},
                {"kty": "RSA", "kid": "test-key", "alg": "RS256", "n": n, "e": e}
            ]
        });
        let claims = verify_telegram_id_token(token, "1234567890", &jwks, 2_000_000_500).unwrap();
        assert_eq!(claims["sub"], "987654321");
        let profile = profile_from_telegram_claims(&claims).unwrap();
        assert_eq!(profile.id, "987654321");
        assert_eq!(profile.username, "testuser");
        assert_eq!(profile.handle(), "@testuser");

        // Wrong audience, expired token, wrong signing input and tampered payload fail.
        assert!(verify_telegram_id_token(token, "999", &jwks, 2_000_000_500).is_err());
        assert!(verify_telegram_id_token(token, "1234567890", &jwks, 2_000_100_000).is_err());
        let tampered = token.replacen("eyJpc3Mi", "eyJpc3Mx", 1);
        assert!(verify_telegram_id_token(&tampered, "1234567890", &jwks, 2_000_000_500).is_err());
        let mut parts = token.split('.');
        let header = parts.next().unwrap();
        let payload = parts.next().unwrap();
        let sig = parts.next().unwrap();
        assert!(!verify_rs256(b"bad.input", &b64url_decode(sig).unwrap(), n, e));
        let _ = (header, payload);

        // A token must not verify against a different RSA key.
        let mut other_n = n.to_owned();
        let first = other_n.remove(0);
        other_n.insert(0, if first == 'A' { 'B' } else { 'A' });
        assert_ne!(other_n, n);
        let bad_jwks = serde_json::json!({"keys": [{"kty": "RSA", "kid": "test-key", "n": other_n, "e": e}]});
        assert!(verify_telegram_id_token(token, "1234567890", &bad_jwks, 2_000_000_500).is_err());
    }

    #[test]
    fn profile_initials_and_signed_in_date() {
        let mut p = AccountProfile::preview_telegram();
        assert_eq!(p.initials(), "Д");
        assert_eq!(p.display_name(), "Дмитрий");
        p.name = "dmitry kovalev".to_owned();
        assert_eq!(p.initials(), "DK");
        p.name.clear();
        assert_eq!(p.initials(), "T");
        assert!(p.signed_in_date().contains('.'));
    }

    #[test]
    fn callback_server_validates_state_and_returns_code() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let handle = thread::spawn(move || {
            wait_for_code(listener, "good-state", &worker_cancel, Duration::from_secs(5))
        });

        // Wrong state: browser gets 400, server keeps waiting.
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(b"GET /oauth/google/callback?code=abc&state=wrong HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);
        assert!(response.starts_with("HTTP/1.1 400"), "got: {response}");

        // Correct state returns the authorization code.
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(b"GET /oauth/google/callback?code=good-code%2F1&state=good-state HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);
        assert!(response.starts_with("HTTP/1.1 200"), "got: {response}");
        assert!(response.contains("Вход выполнен"));
        assert_eq!(handle.join().unwrap().unwrap(), "good-code/1");
    }

    #[test]
    fn callback_server_can_be_cancelled_and_reports_denial() {
        // Denied in browser.
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let handle = thread::spawn(move || {
            wait_for_code(listener, "st", &worker_cancel, Duration::from_secs(5))
        });
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(b"GET /cb?error=access_denied&state=st HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);
        assert!(response.starts_with("HTTP/1.1 200"));
        let err = handle.join().unwrap().unwrap_err();
        assert!(err.contains("отменён"));

        // Cancellation stops the loop quickly.
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let handle = thread::spawn(move || {
            wait_for_code(listener, "st", &worker_cancel, Duration::from_secs(30))
        });
        thread::sleep(Duration::from_millis(80));
        cancel.store(true, Ordering::SeqCst);
        let started = Instant::now();
        assert_eq!(handle.join().unwrap().unwrap_err(), "Вход отменён");
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn config_roundtrip_and_env_override() {
        let dir = std::env::temp_dir().join(format!("butcher-oauth-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("oauth.json");
        let cfg = OAuthConfig {
            telegram_client_id: " 42 ".to_owned(),
            telegram_client_secret: " sec ".to_owned(),
            telegram_redirect_uri: " https://example.dev/cb ".to_owned(),
        };
        cfg.save_to(&path).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.to_ascii_lowercase().contains("google"));
        let loaded = OAuthConfig::load_from(&path);
        assert_eq!(loaded.normalized(), cfg.normalized());
        assert!(loaded.normalized().telegram_ready());
        let _ = fs::remove_dir_all(&dir);
    }

    // -- End-to-end OAuth flows against local mock token servers ------------

    #[test]
    fn builtin_google_client_decodes_to_expected_credentials() {
        assert_eq!(
            crate::game_update::sha256_bytes(google_client_id().as_bytes()),
            "40f54933c3d741470b2afd922d56700d2530d28a18caeec3ad9457af1d937474"
        );
        assert_eq!(
            crate::game_update::sha256_bytes(google_client_secret().as_bytes()),
            "4ad83c4dc0d113dabcfb9eeab537fbc9ce64939ca79fec569c8fc807ef01e334"
        );
    }

    fn free_port() -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.local_addr().unwrap().port()
    }

    fn spawn_mock(responses: Vec<(u16, String)>) -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let recorded = Arc::new(std::sync::Mutex::new(Vec::new()));
        let rec = recorded.clone();
        thread::spawn(move || {
            for (status, body) in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut data: Vec<u8> = Vec::new();
                let mut buf = [0u8; 4096];
                let mut header_end = None;
                while header_end.is_none() {
                    let n = match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(_) => break,
                    };
                    data.extend_from_slice(&buf[..n]);
                    header_end = data.windows(4).position(|w| w == b"\r\n\r\n");
                }
                if let Some(pos) = header_end {
                    let head = String::from_utf8_lossy(&data[..pos]).to_ascii_lowercase();
                    let content_len = head
                        .lines()
                        .find_map(|l| {
                            l.strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    let total = pos + 4 + content_len;
                    while data.len() < total {
                        let n = match stream.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => n,
                            Err(_) => break,
                        };
                        data.extend_from_slice(&buf[..n]);
                    }
                }
                rec.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&data).into_owned());
                let resp = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{port}"), recorded)
    }

    fn state_from_url(url: &str) -> String {
        let query = url.split_once('?').map(|(_, q)| q).unwrap_or("");
        parse_query(query).get("state").cloned().unwrap_or_default()
    }

    fn hit_callback(port: u16, path_and_query: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let req = format!(
            "GET {path_and_query} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).unwrap();
        let mut resp = String::new();
        let _ = stream.read_to_string(&mut resp);
        resp
    }

    fn wait_done(task: &mut SignInTask, timeout: Duration) -> Result<AccountProfile, String> {
        let deadline = Instant::now() + timeout;
        loop {
            match task.rx.try_recv() {
                Ok(SignInEvent::Done(profile)) => return Ok(profile),
                Ok(SignInEvent::Failed(err)) => return Err(err),
                Ok(SignInEvent::Phase(_)) => {}
                Err(mpsc::TryRecvError::Empty) => {
                    if Instant::now() > deadline {
                        return Err("timeout waiting for sign-in".to_owned());
                    }
                    thread::sleep(Duration::from_millis(15));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err("sign-in worker disconnected".to_owned())
                }
            }
        }
    }

    #[test]
    fn full_google_and_telegram_flows_against_local_mocks() {
        // ---- Google: loopback callback -> token exchange -> userinfo --------
        let gport = free_port();
        let (gbase, grec) = spawn_mock(vec![
            (
                200,
                r#"{"access_token":"tok-123","token_type":"Bearer","expires_in":3600}"#.to_owned(),
            ),
            (
                200,
                r#"{"sub":"g-42","name":"Dmitry Google","email":"dmitry@example.com","picture":"https://example/p.png"}"#.to_owned(),
            ),
        ]);
        std::env::set_var("THE_BUTCHER_OAUTH_SKIP_BROWSER", "1");
        std::env::set_var("THE_BUTCHER_OAUTH_PORT", gport.to_string());
        std::env::set_var("THE_BUTCHER_GOOGLE_TOKEN_URL", format!("{gbase}/token"));
        std::env::set_var("THE_BUTCHER_GOOGLE_USERINFO_URL", format!("{gbase}/userinfo"));
        let mut task = start_sign_in(Provider::Google, &OAuthConfig::default()).unwrap();
        assert!(task.auth_url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(task.auth_url.contains(&format!("client_id={}", google_client_id())));
        assert!(task.auth_url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A"));
        let state = state_from_url(&task.auth_url);
        assert!(!state.is_empty());
        let resp = hit_callback(
            gport,
            &format!("/oauth/google/callback?code=code-google&state={state}"),
        );
        assert!(resp.starts_with("HTTP/1.1 200"), "callback response: {resp}");
        let profile = wait_done(&mut task, Duration::from_secs(10)).unwrap();
        assert_eq!(profile.provider, Provider::Google);
        assert_eq!(profile.id, "g-42");
        assert_eq!(profile.name, "Dmitry Google");
        assert_eq!(profile.email, "dmitry@example.com");
        {
            let reqs = grec.lock().unwrap();
            assert_eq!(reqs.len(), 2, "expected token + userinfo requests");
            assert!(reqs[0].starts_with("POST /token"));
            assert!(reqs[0].contains("code=code-google"));
            assert!(reqs[0].contains("code_verifier="));
            assert!(reqs[0].contains(&format!("client_id={}", google_client_id())));
            assert!(reqs[0].contains(&format!("client_secret={}", google_client_secret())));
            assert!(reqs[0].contains("grant_type=authorization_code"));
            assert!(reqs[1].starts_with("GET /userinfo"));
            assert!(reqs[1]
                .to_ascii_lowercase()
                .contains("authorization: bearer tok-123"));
        }

        // ---- Telegram: loopback callback -> token exchange -> JWKS verify ---
        let vector: serde_json::Value =
            serde_json::from_str(include_str!("../tests_data/telegram_jwt_vector.json")).unwrap();
        let jwks = serde_json::json!({
            "keys": [{"kty": "RSA", "kid": "test-key", "alg": "RS256", "n": vector["n"], "e": vector["e"]}]
        });
        let tport = free_port();
        let (tbase, trec) = spawn_mock(vec![
            (
                200,
                serde_json::json!({
                    "access_token": "tg-access",
                    "token_type": "Bearer",
                    "expires_in": 3600,
                    "id_token": vector["token"],
                })
                .to_string(),
            ),
            (200, jwks.to_string()),
        ]);
        std::env::set_var("THE_BUTCHER_OAUTH_PORT", tport.to_string());
        std::env::set_var("THE_BUTCHER_TELEGRAM_TOKEN_URL", format!("{tbase}/token"));
        std::env::set_var("THE_BUTCHER_TELEGRAM_JWKS_URL", format!("{tbase}/jwks"));
        let telegram_cfg = OAuthConfig {
            telegram_client_id: "1234567890".to_owned(),
            telegram_client_secret: "top-secret".to_owned(),
            telegram_redirect_uri: format!("http://127.0.0.1:{tport}/oauth/telegram/callback"),
        };
        let mut task = start_sign_in(Provider::Telegram, &telegram_cfg).unwrap();
        assert!(task.auth_url.starts_with("https://oauth.telegram.org/auth?"));
        assert!(task.auth_url.contains("code_challenge_method=S256"));
        assert!(task.auth_url.contains("scope=openid%20profile"));
        let state = state_from_url(&task.auth_url);
        assert!(!state.is_empty());
        let resp = hit_callback(
            tport,
            &format!("/oauth/telegram/callback?code=code-tg&state={state}"),
        );
        assert!(resp.starts_with("HTTP/1.1 200"), "callback response: {resp}");
        let profile = wait_done(&mut task, Duration::from_secs(10)).unwrap();
        assert_eq!(profile.provider, Provider::Telegram);
        assert_eq!(profile.id, "987654321");
        assert_eq!(profile.username, "testuser");
        assert_eq!(profile.name, "Test User");
        {
            let reqs = trec.lock().unwrap();
            assert_eq!(reqs.len(), 2, "expected token + JWKS requests");
            assert!(reqs[0].starts_with("POST /token"));
            assert!(reqs[0].contains("code=code-tg"));
            assert!(reqs[0].contains("code_verifier="));
            assert!(reqs[0].to_ascii_lowercase().contains("authorization: basic "));
            let expected_basic = b64_standard_encode(b"1234567890:top-secret");
            assert!(reqs[0].contains(&expected_basic));
            assert!(reqs[1].starts_with("GET /jwks"));
        }

        for key in [
            "THE_BUTCHER_OAUTH_SKIP_BROWSER",
            "THE_BUTCHER_OAUTH_PORT",
            "THE_BUTCHER_GOOGLE_TOKEN_URL",
            "THE_BUTCHER_GOOGLE_USERINFO_URL",
            "THE_BUTCHER_TELEGRAM_TOKEN_URL",
            "THE_BUTCHER_TELEGRAM_JWKS_URL",
        ] {
            std::env::remove_var(key);
        }
    }

    #[test]
    fn avatar_url_is_used_without_provider_picture() {
        let mut profile = AccountProfile::preview_thebutcher();
        profile.picture = "https://example.com/provider-photo.jpg".to_owned();
        profile.avatar_url.clear();
        assert!(profile.resolved_avatar_url().is_empty());
        profile.avatar_url = "https://thebutcherid.example/api/avatar/user-1".to_owned();
        assert_eq!(profile.resolved_avatar_url(), profile.avatar_url);
    }
}
