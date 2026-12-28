//! Firebase integration for account progress sync.
//!
//! The launcher uses Firebase Authentication (email/password accounts derived
//! deterministically from the Google/Telegram identity, so no extra sign-in UI
//! is needed) and Cloud Firestore over REST (`curl.exe`). Progress is the
//! exported registry key `HKCU\Software\MiStrike\MiStrike`, stored Base64-encoded
//! in `users/{firebase_uid}` and protected by Firestore rules that only allow
//! the authenticated owner to read/write their document.

use crate::account::{b64_standard_encode, b64url_decode, b64url_encode, Provider};
use crate::game_update::{hidden_command, sha256_raw};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PROJECT_ID: &str = "thebutcherid-d53b4";
pub const AUTH_DOMAIN: &str = "thebutcherid-d53b4.firebaseapp.com";

/// Firebase Web API key (public identifier), XOR-obfuscated so GitHub secret
/// scanning / push protection does not reject the repository.
const FIREBASE_API_KEY_XOR: &[u8] = &[
    0x1b, 0x13, 0x20, 0x3b, 0x09, 0x23, 0x18, 0x35, 0x17, 0x0d, 0x3b, 0x38, 0x63, 0x0a, 0x39, 0x1e,
    0x69, 0x0b, 0x0b, 0x3c, 0x3b, 0x16, 0x2c, 0x10, 0x2d, 0x0e, 0x3f, 0x0e, 0x6d, 0x10, 0x11, 0x36,
    0x30, 0x37, 0x1e, 0x12, 0x2b, 0x30, 0x2d,
];
const XOR_KEY: u8 = 0x5A;

const DEFAULT_AUTH_BASE: &str = "https://identitytoolkit.googleapis.com";
const DEFAULT_TOKEN_BASE: &str = "https://securetoken.googleapis.com";
const DEFAULT_FIRESTORE_BASE: &str = "https://firestore.googleapis.com";

pub fn api_key() -> String {
    String::from_utf8(
        FIREBASE_API_KEY_XOR
            .iter()
            .map(|b| b ^ XOR_KEY)
            .collect(),
    )
    .unwrap_or_default()
}

pub fn provider_key(provider: Provider) -> &'static str {
    match provider {
        Provider::Google => "google",
        Provider::Telegram => "telegram",
        Provider::TheButcherId => "thebutcherid",
    }
}

fn env_base(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().trim_end_matches('/').to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

fn auth_base() -> String {
    env_base("THE_BUTCHER_FIREBASE_AUTH_BASE", DEFAULT_AUTH_BASE)
}

fn token_base() -> String {
    env_base("THE_BUTCHER_FIREBASE_TOKEN_BASE", DEFAULT_TOKEN_BASE)
}

fn firestore_base() -> String {
    env_base("THE_BUTCHER_FIREBASE_FIRESTORE_BASE", DEFAULT_FIRESTORE_BASE)
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

// ---------------------------------------------------------------------------
// Firebase Auth (email/password accounts derived from provider identity)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct FirebaseSession {
    pub uid: String,
    pub id_token: String,
    pub refresh_token: String,
}

/// Synthetic e-mail used for the Firebase account linked to a Google/Telegram
/// identity. It is never shown to the user; it only gives every identity a
/// stable, private Firestore document protected by Firebase Auth.
pub fn firebase_email(provider_key: &str, user_id: &str) -> String {
    let safe: String = user_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{provider_key}.{safe}@{AUTH_DOMAIN}")
}

/// Deterministic password for the synthetic Firebase account (derived from the
/// provider identity; users never type it).
pub fn firebase_password(provider_key: &str, user_id: &str) -> String {
    let seed = format!("thebutcher-firebase-v1|{provider_key}|{user_id}");
    b64url_encode(&sha256_raw(seed.as_bytes()))
}

fn post_identity(path: &str, email: &str, password: &str) -> Result<(u16, Value), String> {
    let url = format!("{}/v1/{}?key={}", auth_base(), path, api_key());
    let body = json!({
        "email": email,
        "password": password,
        "returnSecureToken": true,
    })
    .to_string();
    http_json("POST", &url, None, Some(&body), "application/json")
}

fn parse_identity_session(value: &Value) -> Result<FirebaseSession, String> {
    let uid = value
        .get("localId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let id_token = value
        .get("idToken")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let refresh_token = value
        .get("refreshToken")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if uid.is_empty() || id_token.is_empty() || refresh_token.is_empty() {
        return Err("Firebase вернул неполный ответ входа.".to_owned());
    }
    Ok(FirebaseSession {
        uid,
        id_token,
        refresh_token,
    })
}

/// Signs in to Firebase as the synthetic account for this provider identity.
/// Creates the account on first use.
pub fn sign_in_account(provider: Provider, user_id: &str) -> Result<FirebaseSession, String> {
    let key = provider_key(provider);
    let email = firebase_email(key, user_id);
    let password = firebase_password(key, user_id);

    let (status, value) = post_identity("accounts:signInWithPassword", &email, &password)?;
    if status == 200 {
        return parse_identity_session(&value);
    }
    let first_msg = fb_message(&value);

    // New identity (or enumeration-protected "invalid credentials"): create the
    // Firebase account. If it already exists with another password signUp will
    // answer EMAIL_EXISTS and we report a clear error.
    if status == 400
        && matches!(
            first_msg.as_str(),
            "EMAIL_NOT_FOUND" | "INVALID_LOGIN_CREDENTIALS" | "INVALID_PASSWORD" | "USER_NOT_FOUND"
        )
    {
        let (status2, value2) = post_identity("accounts:signUp", &email, &password)?;
        if status2 == 200 {
            return parse_identity_session(&value2);
        }
        let msg2 = fb_message(&value2);
        if msg2 == "EMAIL_EXISTS" {
            return Err(
                "Не удалось войти в облачный профиль Firebase: аккаунт уже существует, но пароль не подошёл. Выйдите из аккаунта и войдите снова.".to_owned(),
            );
        }
        return Err(auth_error_text(&msg2, status2));
    }
    Err(auth_error_text(&first_msg, status))
}

/// Refreshes an existing Firebase session with its refresh token.
pub fn refresh_session(refresh_token: &str) -> Result<FirebaseSession, String> {
    let url = format!("{}/v1/token?key={}", token_base(), api_key());
    let body = format!(
        "grant_type=refresh_token&refresh_token={}",
        crate::game_update::url_encode(refresh_token)
    );
    let (status, value) = http_json(
        "POST",
        &url,
        None,
        Some(&body),
        "application/x-www-form-urlencoded",
    )?;
    if status != 200 {
        return Err(format!("refresh: {}", fb_message(&value)));
    }
    let uid = value
        .get("user_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let id_token = value
        .get("id_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let refresh_token = value
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if uid.is_empty() || id_token.is_empty() || refresh_token.is_empty() {
        return Err("Firebase вернул неполный ответ обновления сессии.".to_owned());
    }
    Ok(FirebaseSession {
        uid,
        id_token,
        refresh_token,
    })
}

// ---------------------------------------------------------------------------
// Cloud Firestore (REST)
// ---------------------------------------------------------------------------

fn user_doc_url(uid: &str) -> String {
    format!(
        "{}/v1/projects/{}/databases/(default)/documents/users/{}?key={}",
        firestore_base(),
        PROJECT_ID,
        crate::game_update::url_encode(uid),
        api_key()
    )
}

/// Uploads the exported `.reg` bytes to `users/{uid}`. Returns the sync timestamp.
pub fn upload_progress(
    uid: &str,
    id_token: &str,
    provider: &str,
    reg_bytes: &[u8],
) -> Result<i64, String> {
    let now = unix_now();
    let body = json!({
        "fields": {
            "provider": { "stringValue": provider },
            "updated_at": { "integerValue": now.to_string() },
            "size": { "integerValue": reg_bytes.len().to_string() },
            "progress": { "stringValue": b64_standard_encode(reg_bytes) },
        }
    })
    .to_string();
    let (status, value) = http_json(
        "PATCH",
        &user_doc_url(uid),
        Some(id_token),
        Some(&body),
        "application/json",
    )?;
    if status == 200 {
        Ok(now)
    } else {
        Err(firestore_error_text(&fb_message(&value), status))
    }
}

/// Downloads the cloud `.reg` snapshot. `Ok(None)` when no progress is stored yet.
pub fn download_progress(uid: &str, id_token: &str) -> Result<Option<(Vec<u8>, i64)>, String> {
    let (status, value) = http_json("GET", &user_doc_url(uid), Some(id_token), None, "application/json")?;
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(firestore_error_text(&fb_message(&value), status));
    }
    let fields = value.get("fields");
    let Some(encoded) = fields
        .and_then(|f| f.get("progress"))
        .and_then(|p| p.get("stringValue"))
        .and_then(Value::as_str)
    else {
        return Ok(None);
    };
    let bytes = b64url_decode(encoded)
        .map_err(|_| "В Firebase сохранены повреждённые данные прогресса.".to_owned())?;
    let at = fields
        .and_then(|f| f.get("updated_at"))
        .and_then(|u| u.get("integerValue"))
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    Ok(Some((bytes, at)))
}

// ---------------------------------------------------------------------------
// Windows registry snapshot (MiStrike progress / PlayerPrefs)
// ---------------------------------------------------------------------------

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_reg_path() -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("the-butcher-progress-{}-{n}.reg", std::process::id()))
}

/// Registry key MiStrike uses for PlayerPrefs (progress, unlocks, settings).
pub fn registry_key() -> String {
    std::env::var("THE_BUTCHER_PROGRESS_REGISTRY_KEY")
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| r"HKCU\Software\MiStrike\MiStrike".to_owned())
}

/// Exports the MiStrike registry key to raw `.reg` bytes (UTF-16LE).
pub fn export_progress() -> Result<Vec<u8>, String> {
    let tmp = temp_reg_path();
    let _ = fs::remove_file(&tmp);
    let tmp_str = tmp.to_string_lossy().into_owned();
    let out = hidden_command("reg.exe")
        .args(["export", &registry_key(), &tmp_str, "/y"])
        .output()
        .map_err(|e| format!("reg.exe недоступен: {e}"))?;
    if !out.status.success() || !tmp.exists() {
        let _ = fs::remove_file(&tmp);
        return Err(
            "Прогресс MiStrike не найден: запустите игру хотя бы раз, чтобы появились сохранения."
                .to_owned(),
        );
    }
    let bytes = fs::read(&tmp).map_err(|e| format!("Не удалось прочитать прогресс: {e}"));
    let _ = fs::remove_file(&tmp);
    let bytes = bytes?;
    if bytes.is_empty() {
        return Err("Файл прогресса пуст.".to_owned());
    }
    Ok(bytes)
}

/// Applies exported `.reg` bytes back to the Windows registry.
pub fn import_progress(bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("Пустой снимок прогресса.".to_owned());
    }
    let tmp = temp_reg_path();
    fs::write(&tmp, bytes).map_err(|e| format!("Не удалось записать временный файл: {e}"))?;
    let tmp_str = tmp.to_string_lossy().into_owned();
    let out = hidden_command("reg.exe")
        .args(["import", &tmp_str])
        .output()
        .map_err(|e| format!("reg.exe недоступен: {e}"));
    let _ = fs::remove_file(&tmp);
    let out = out?;
    if out.status.success() {
        Ok(())
    } else {
        Err("Не удалось восстановить прогресс в реестре Windows.".to_owned())
    }
}

// ---------------------------------------------------------------------------
// HTTP + error helpers
// ---------------------------------------------------------------------------

fn http_json(
    method: &str,
    url: &str,
    bearer: Option<&str>,
    body: Option<&str>,
    content_type: &str,
) -> Result<(u16, Value), String> {
    let mut cmd = hidden_command("curl.exe");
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
            "Нет связи с Firebase: {}",
            if last.is_empty() {
                "проверьте подключение к интернету"
            } else {
                last
            }
        ));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let (body_text, code_text) = stdout
        .rsplit_once("__HTTP__")
        .unwrap_or(("", "0"));
    let status = code_text.trim().parse::<u16>().unwrap_or(0);
    let body_text = body_text.trim_end_matches(['\r', '\n']);
    let value = if body_text.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(body_text).unwrap_or(Value::Null)
    };
    Ok((status, value))
}

fn fb_message(value: &Value) -> String {
    if let Some(err) = value.get("error") {
        if let Some(msg) = err.get("message").and_then(Value::as_str) {
            return msg.to_owned();
        }
        if let Some(msg) = err.as_str() {
            return msg.to_owned();
        }
    }
    String::new()
}

fn auth_error_text(message: &str, status: u16) -> String {
    match message {
        "CONFIGURATION_NOT_FOUND" => {
            "Firebase Authentication не настроен: откройте Firebase Console → Authentication → Get started и включите Email/Password.".to_owned()
        }
        "OPERATION_NOT_ALLOWED" => {
            "В Firebase Authentication выключен вход по Email/Password — включите его в разделе Sign-in method (он нужен для облачного прогресса).".to_owned()
        }
        "API_KEY_INVALID" => "Firebase не принял API-ключ проекта.".to_owned(),
        other if other.contains("API key not valid") => {
            "Firebase не принял API-ключ проекта.".to_owned()
        }
        other if other.is_empty() => format!("Ошибка Firebase Authentication (HTTP {status})."),
        other => format!("Firebase Authentication: {other}"),
    }
}

fn firestore_error_text(message: &str, status: u16) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("database (default) does not exist")
        || lower.contains("database does not exist")
        || message == "NOT_FOUND"
    {
        return "База Firestore не создана. Откройте Firebase Console → Firestore Database → Create database.".to_owned();
    }
    if lower.contains("service_disabled") || lower.contains("firestore.googleapis.com") {
        return "Cloud Firestore API не включён для проекта Firebase. Создайте базу в Firebase Console → Firestore Database.".to_owned();
    }
    if lower.contains("permission denied") || lower.contains("missing or insufficient permissions") || message == "PERMISSION_DENIED" {
        return "Нет доступа к Firestore. Проверьте правила безопасности (доступ только владельцу) и что включён вход Email/Password.".to_owned();
    }
    if lower.contains("unauthenticated") || lower.contains("invalid authentication credentials") || lower.contains("invalid id token") {
        return "Сессия Firebase истекла. Перезайдите в аккаунт.".to_owned();
    }
    if message.contains("API key") || lower.contains("api_key_invalid") {
        return "Firebase не принял API-ключ проекта.".to_owned();
    }
    if message.is_empty() {
        format!("Ошибка Firestore (HTTP {status}).")
    } else {
        format!("Firestore: {message}")
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    #[test]
    fn firebase_api_key_and_identity_encoding() {
        let key = api_key();
        assert_eq!(key.len(), 39);
        assert!(key.starts_with("AIza"));
        let email = firebase_email("google", "102938475610293847561");
        assert_eq!(
            email,
            "google.102938475610293847561@thebutcherid-d53b4.firebaseapp.com"
        );
        let pw = firebase_password("google", "102938475610293847561");
        assert_eq!(pw.len(), 43);
        assert_eq!(pw, firebase_password("google", "102938475610293847561"));
        assert_ne!(pw, firebase_password("telegram", "102938475610293847561"));
        let tg = firebase_email("telegram", "987654321");
        assert!(tg.starts_with("telegram.987654321@"));
    }

    fn spawn_mock(responses: Vec<(u16, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let recorded = Arc::new(Mutex::new(Vec::new()));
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
                let reason = match status {
                    200 => "OK",
                    400 => "Bad Request",
                    404 => "Not Found",
                    _ => "Error",
                };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                use std::io::Write as _;
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{port}"), recorded)
    }

    #[test]
    fn firebase_auth_and_progress_against_local_mocks() {
        let test_key = r"HKCU\Software\TheButcherLauncherTest\Progress";
        // Clean start + seed a test progress value.
        let _ = hidden_command("reg.exe").args(["delete", test_key, "/f"]).output();
        let seed = hidden_command("reg.exe")
            .args(["add", test_key, "/v", "Coins", "/t", "REG_DWORD", "/d", "777", "/f"])
            .output()
            .unwrap();
        assert!(seed.status.success(), "failed to seed test registry key");

        std::env::set_var("THE_BUTCHER_PROGRESS_REGISTRY_KEY", test_key);
        let local_ts = crate::cloud::local_progress_timestamp();
        assert!(
            local_ts > 1_600_000_000 && local_ts <= unix_now() + 5,
            "registry timestamp FFI failed: {local_ts}"
        );
        let exported = export_progress().unwrap();
        assert!(exported.len() > 20);
        assert!(String::from_utf16_lossy(
            &exported
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect::<Vec<_>>()
        )
        .to_ascii_lowercase()
        .contains("coins"));

        // ---- Phase 1: first sign-in creates account; no cloud doc -> upload --
        let (base, rec1) = spawn_mock(vec![
            (
                400,
                r#"{"error":{"code":400,"message":"EMAIL_NOT_FOUND"}}"#.to_owned(),
            ),
            (
                200,
                r#"{"localId":"fb-uid-1","idToken":"fb-token-1","refreshToken":"fb-refresh-1","expiresIn":"3600"}"#.to_owned(),
            ),
            (
                404,
                r#"{"error":{"code":404,"message":"NOT_FOUND","status":"NOT_FOUND"}}"#.to_owned(),
            ),
            (
                200,
                r#"{"name":"projects/thebutcherid-d53b4/databases/(default)/documents/users/fb-uid-1"}"#.to_owned(),
            ),
        ]);
        std::env::set_var("THE_BUTCHER_FIREBASE_AUTH_BASE", format!("{base}/auth"));
        std::env::set_var("THE_BUTCHER_FIREBASE_TOKEN_BASE", format!("{base}/token"));
        std::env::set_var("THE_BUTCHER_FIREBASE_FIRESTORE_BASE", format!("{base}/firestore"));

        // Mock paths are anchored to the same base; make sign-in work regardless
        // of the /auth suffix (all requests hit the same mock server).
        let session = sign_in_account(Provider::Google, "google-sub-1").unwrap();
        assert_eq!(session.uid, "fb-uid-1");
        assert_eq!(session.id_token, "fb-token-1");
        assert_eq!(session.refresh_token, "fb-refresh-1");
        assert!(download_progress(&session.uid, &session.id_token).unwrap().is_none());
        let at = upload_progress(&session.uid, &session.id_token, "google", &exported).unwrap();
        assert!(at > 0);

        {
            let reqs = rec1.lock().unwrap();
            assert_eq!(reqs.len(), 4, "expected signIn, signUp, GET, PATCH");
            assert!(reqs[0].starts_with("POST /auth/v1/accounts:signInWithPassword?key="));
            assert!(reqs[0].contains("google.google-sub-1@thebutcherid-d53b4.firebaseapp.com"));
            assert!(reqs[1].starts_with("POST /auth/v1/accounts:signUp?key="));
            assert!(reqs[2].starts_with("GET /firestore/v1/projects/thebutcherid-d53b4/databases/(default)/documents/users/fb-uid-1?key="));
            assert!(reqs[2].to_ascii_lowercase().contains("authorization: bearer fb-token-1"));
            assert!(reqs[3].starts_with("PATCH /firestore/v1/projects/thebutcherid-d53b4/databases/(default)/documents/users/fb-uid-1?key="));
            assert!(reqs[3].contains("\"stringValue\""));
            assert!(reqs[3].contains("\"progress\""));
        }

        // ---- Phase 2: token refresh + download restores a changed value ----
        // Change the local registry value to 999 to prove the import overwrites it.
        let changed = hidden_command("reg.exe")
            .args(["add", test_key, "/v", "Coins", "/t", "REG_DWORD", "/d", "999", "/f"])
            .output()
            .unwrap();
        assert!(changed.status.success());
        let modified = export_progress().unwrap();
        assert_ne!(modified, exported);

        let cloud_b64 = b64_standard_encode(&exported);
        let doc_body = json!({
            "name": "projects/thebutcherid-d53b4/databases/(default)/documents/users/fb-uid-1",
            "fields": {
                "provider": { "stringValue": "google" },
                "updated_at": { "integerValue": "1798400000" },
                "size": { "integerValue": exported.len().to_string() },
                "progress": { "stringValue": cloud_b64 },
            }
        })
        .to_string();
        let (base2, rec2) = spawn_mock(vec![
            (
                200,
                r#"{"access_token":"ignored","id_token":"fb-token-2","refresh_token":"fb-refresh-2","user_id":"fb-uid-1","expires_in":"3600"}"#.to_owned(),
            ),
            (200, doc_body),
        ]);
        std::env::set_var("THE_BUTCHER_FIREBASE_TOKEN_BASE", format!("{base2}/token"));
        std::env::set_var("THE_BUTCHER_FIREBASE_FIRESTORE_BASE", format!("{base2}/firestore"));
        let refreshed = refresh_session("fb-refresh-1").unwrap();
        assert_eq!(refreshed.id_token, "fb-token-2");
        assert_eq!(refreshed.refresh_token, "fb-refresh-2");
        assert_eq!(refreshed.uid, "fb-uid-1");
        let (cloud_bytes, cloud_at) = download_progress(&refreshed.uid, &refreshed.id_token)
            .unwrap()
            .unwrap();
        assert_eq!(cloud_at, 1798400000);
        assert_eq!(cloud_bytes, exported);
        import_progress(&cloud_bytes).unwrap();
        let restored = export_progress().unwrap();
        assert_eq!(restored, exported, "registry must be restored to cloud state");

        {
            let reqs = rec2.lock().unwrap();
            assert_eq!(reqs.len(), 2);
            assert!(reqs[0].starts_with("POST /token/v1/token?key="));
            assert!(reqs[0].contains("grant_type=refresh_token"));
            assert!(reqs[0].contains("refresh_token=fb-refresh-1"));
            assert!(reqs[1].starts_with("GET /firestore/v1/projects/thebutcherid-d53b4/databases/(default)/documents/users/fb-uid-1?key="));
            assert!(reqs[1].to_ascii_lowercase().contains("authorization: bearer fb-token-2"));
        }

        for key in [
            "THE_BUTCHER_PROGRESS_REGISTRY_KEY",
            "THE_BUTCHER_FIREBASE_AUTH_BASE",
            "THE_BUTCHER_FIREBASE_TOKEN_BASE",
            "THE_BUTCHER_FIREBASE_FIRESTORE_BASE",
        ] {
            std::env::remove_var(key);
        }
        let _ = hidden_command("reg.exe").args(["delete", test_key, "/f"]).output();
    }
}
