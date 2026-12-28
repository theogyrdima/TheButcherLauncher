//! Game update manifest (update.json in the GitHub repo), automatic download
//! from Google Drive (or a direct URL) with progress, SHA-256 verification and
//! extraction of the archive into the game folder.
//!
//! Uses only Windows built-in tools: `curl.exe` for HTTPS downloads and
//! `tar.exe` (bsdtar) / PowerShell `Expand-Archive` for extraction.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

/// Manifest in the public launcher repository (branch `main`).
pub const MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/theogyrdima/TheButcherLauncher/main/update.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GameManifest {
    #[serde(default)]
    pub version: String,
    /// Google Drive file id (the part between `/d/` and `/view` in the share link).
    #[serde(default)]
    pub gdrive_file_id: String,
    /// Optional direct download URL (Yandex Disk direct link, own hosting, etc.).
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub file_name: String,
    /// Archive size in bytes (used for the progress bar; 0 = unknown).
    #[serde(default)]
    pub size: u64,
    /// Optional SHA-256 of the archive (hex).
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub notes: String,
}

impl GameManifest {
    pub fn clean_version(&self) -> String {
        self.version.trim().trim_start_matches(['v', 'V']).to_owned()
    }

    pub fn has_source(&self) -> bool {
        !self.gdrive_file_id.trim().is_empty() || !self.url.trim().is_empty()
    }

    pub fn file_name(&self) -> String {
        let n = self.file_name.trim().replace('\\', "/");
        let base = n.rsplit('/').next().unwrap_or("").trim();
        if base.is_empty() {
            format!("MiStrike-{}.zip", self.clean_version())
        } else {
            base.to_owned()
        }
    }

    /// Candidate download URLs, Google Drive first (two endpoint variants),
    /// then the optional direct URL.
    pub fn source_urls(&self) -> Vec<String> {
        let mut out = Vec::new();
        let id = self.gdrive_file_id.trim();
        if !id.is_empty() {
            out.push(format!(
                "https://drive.usercontent.google.com/download?id={id}&export=download&confirm=t"
            ));
            out.push(format!(
                "https://drive.google.com/uc?export=download&confirm=t&id={id}"
            ));
        }
        let direct = self.url.trim();
        if !direct.is_empty() {
            out.push(direct.to_owned());
        }
        out
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InstalledGame {
    #[serde(default)]
    pub version: String,
}

pub fn state_file() -> PathBuf {
    crate::settings::settings_dir().join("installed_game.json")
}

pub fn load_installed() -> Option<InstalledGame> {
    fs::read_to_string(state_file())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
}

pub fn installed_version() -> String {
    load_installed().map(|g| g.version).unwrap_or_default()
}

pub fn save_installed(game: &InstalledGame) -> std::io::Result<()> {
    let path = state_file();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(game).unwrap_or_default();
    fs::write(path, json)
}

pub fn clear_installed() {
    let _ = fs::remove_file(state_file());
}

/// Compares dotted version strings ("1.10.0" > "1.9.3").
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches(['v', 'V'])
            .split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let mut va = parse(a);
    let mut vb = parse(b);
    let n = va.len().max(vb.len());
    va.resize(n, 0);
    vb.resize(n, 0);
    va.cmp(&vb)
}

// ---------------------------------------------------------------------------
// SHA-256 (streaming, no extra dependencies)
// ---------------------------------------------------------------------------

struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    len: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            len: 0,
        }
    }

    fn compress(h: &mut [u32; 8], block: &[u8]) {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.len = self.len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress(&mut self.h, &block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let (block, rest) = data.split_at(64);
            Self::compress(&mut self.h, block);
            data = rest;
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize_raw(mut self) -> [u8; 32] {
        let bit_len = self.len.wrapping_mul(8);
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            let pad = 64 - self.buf_len;
            self.update(&zeros[..pad]);
        }
        let pad = 56 - self.buf_len;
        if pad > 0 {
            let zeros = [0u8; 64];
            self.update(&zeros[..pad]);
        }
        self.update(&bit_len.to_be_bytes());
        let mut out = [0u8; 32];
        for (i, word) in self.h.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn finalize(self) -> String {
        self.finalize_raw()
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect()
    }
}

/// Raw SHA-256 digest (used for PKCE and JWT signature verification).
pub fn sha256_raw(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize_raw()
}

#[cfg(test)]
pub fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize()
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize())
}

// ---------------------------------------------------------------------------
// Helpers: hidden child processes, HTML form detection for Google Drive
// ---------------------------------------------------------------------------

pub(crate) fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.stdin(Stdio::null());
    cmd
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn looks_like_html(path: &Path) -> bool {
    let mut f = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut buf = [0u8; 128];
    let n = f.read(&mut buf).unwrap_or(0);
    let head = String::from_utf8_lossy(&buf[..n]);
    let trimmed = head.trim_start().to_ascii_lowercase();
    trimmed.starts_with("<!doctype") || trimmed.starts_with("<html") || trimmed.starts_with("<?xml") || trimmed.starts_with('<')
}

fn tag_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let pat = format!("{}=", name.to_ascii_lowercase());
    let bytes = tag.as_bytes();
    let mut idx = 0usize;
    while let Some(pos) = lower[idx..].find(&pat) {
        let abs = idx + pos;
        let boundary_ok = abs == 0
            || !(bytes[abs - 1].is_ascii_alphanumeric() || bytes[abs - 1] == b'-' || bytes[abs - 1] == b'_');
        if boundary_ok {
            let after = &tag[abs + pat.len()..];
            let q = after.chars().next()?;
            if q == '"' || q == '\'' {
                let end = after[1..].find(q)?;
                return Some(after[1..1 + end].to_owned());
            }
            let end = after
                .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .unwrap_or(after.len());
            return Some(after[..end].to_owned());
        }
        idx = abs + pat.len();
    }
    None
}

fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Google Drive returns an HTML "confirm download" form for some large files;
/// builds the real download URL from the hidden inputs of that form.
pub fn confirm_url_from_html_file(path: &Path) -> Option<String> {
    let mut s = String::new();
    fs::File::open(path).ok()?.take(1024 * 1024).read_to_string(&mut s).ok()?;
    confirm_url_from_html(&s)
}

pub fn confirm_url_from_html(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    if !lower.contains("<form") || !lower.contains("drive.usercontent.google.com") && !lower.contains("drive.google.com") {
        return None;
    }
    let form_start = lower.find("<form")?;
    let rest_form = &html[form_start..];
    let tag_end = rest_form.find('>')?;
    let form_tag = &rest_form[..tag_end];
    let action = html_unescape(&tag_attr(form_tag, "action")?);
    if !action.contains("drive.usercontent.google.com/download") && !action.contains("drive.google.com") {
        return None;
    }
    let mut params: Vec<(String, String)> = Vec::new();
    let mut rest = html;
    while let Some(pos) = rest.find("<input") {
        rest = &rest[pos + 6..];
        let Some(tag_end) = rest.find('>') else { break; };
        let tag = &rest[..tag_end];
        rest = &rest[tag_end + 1..];
        let (Some(name), Some(value)) = (tag_attr(tag, "name"), tag_attr(tag, "value")) else {
            continue;
        };
        params.push((html_unescape(&name), html_unescape(&value)));
    }
    if params.is_empty() {
        return None;
    }
    let query: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
        .collect();
    let sep = if action.contains('?') { '&' } else { '?' };
    Some(format!("{action}{sep}{}", query.join("&")))
}

// ---------------------------------------------------------------------------
// Manifest fetch
// ---------------------------------------------------------------------------

pub fn manifest_url() -> String {
    std::env::var("THE_BUTCHER_MANIFEST_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| MANIFEST_URL.to_owned())
}

pub fn fetch_manifest_async() -> Receiver<Result<GameManifest, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(fetch_manifest_sync());
    });
    rx
}

pub fn fetch_manifest_sync() -> Result<GameManifest, String> {
    let tmp = std::env::temp_dir().join("the-butcher-update.json");
    let _ = fs::remove_file(&tmp);
    let url = manifest_url();
    let out = hidden_command("curl.exe")
        .args([
            "-fsSL",
            "--max-time",
            "25",
            "-H",
            "Cache-Control: no-cache",
            "-o",
            &tmp.to_string_lossy(),
            &url,
        ])
        .output()
        .map_err(|e| format!("curl.exe недоступен: {e}"))?;
    if !out.status.success() {
        return Err("не удалось получить update.json (проверьте подключение к интернету)".to_owned());
    }
    let raw = fs::read_to_string(&tmp).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&tmp);
    let manifest: GameManifest =
        serde_json::from_str(&raw).map_err(|_| "update.json имеет неверный формат".to_owned())?;
    if manifest.version.trim().is_empty() {
        return Err("в update.json не указана версия игры".to_owned());
    }
    Ok(manifest)
}

// ---------------------------------------------------------------------------
// Download
// ---------------------------------------------------------------------------

fn curl_download(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let out = hidden_command("curl.exe")
        .args([
            "-L",
            "--fail",
            "--silent",
            "--show-error",
            "--retry",
            "2",
            "--retry-delay",
            "1",
            "--connect-timeout",
            "25",
            "-o",
            &dest.to_string_lossy(),
            url,
        ])
        .output()
        .map_err(|e| format!("curl.exe недоступен: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let last = stderr.lines().last().unwrap_or("").trim();
        let msg = last
            .strip_prefix("curl: ")
            .unwrap_or(last)
            .trim_matches('"')
            .to_owned();
        Err(if msg.is_empty() {
            "ошибка загрузки файла".to_owned()
        } else {
            format!("ошибка загрузки: {msg}")
        })
    }
}

fn verify_archive(manifest: &GameManifest, path: &Path) -> Result<(), String> {
    let actual = file_size(path);
    if actual == 0 {
        return Err("получен пустой файл".to_owned());
    }
    if manifest.size > 0 && actual != manifest.size {
        return Err(format!(
            "размер файла не совпадает (получено {actual} из {})",
            manifest.size
        ));
    }
    let want = manifest.sha256.trim().to_ascii_lowercase();
    if !want.is_empty() {
        let got = sha256_file(path).map_err(|e| e.to_string())?;
        if got != want {
            return Err("контрольная сумма SHA-256 не совпадает".to_owned());
        }
    }
    Ok(())
}

pub fn download_async(manifest: GameManifest, temp_path: PathBuf) -> Receiver<Result<PathBuf, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(download_sync(&manifest, &temp_path));
    });
    rx
}

fn download_sync(manifest: &GameManifest, temp_path: &Path) -> Result<PathBuf, String> {
    let candidates = manifest.source_urls();
    if candidates.is_empty() {
        return Err("в update.json не указан файл игры (gdrive_file_id или url)".to_owned());
    }
    let mut last_err = "не удалось скачать файл игры".to_owned();
    for url in &candidates {
        let _ = fs::remove_file(temp_path);
        match curl_download(url, temp_path) {
            Ok(()) => {
                if looks_like_html(temp_path) {
                    // Google Drive may answer with a "confirm download" HTML form.
                    let mut form_err: Option<String> = None;
                    if let Some(form_url) = confirm_url_from_html_file(temp_path) {
                        let _ = fs::remove_file(temp_path);
                        if curl_download(&form_url, temp_path).is_ok()
                            && !looks_like_html(temp_path)
                            && file_size(temp_path) > 0
                        {
                            match verify_archive(manifest, temp_path) {
                                Ok(()) => return Ok(temp_path.to_path_buf()),
                                Err(e) => form_err = Some(e),
                            }
                        }
                    }
                    last_err = form_err.unwrap_or_else(|| {
                        "сервер вернул страницу вместо файла (проверьте, что доступ по ссылке открыт всем)".to_owned()
                    });
                    continue;
                }
                match verify_archive(manifest, temp_path) {
                    Ok(()) => return Ok(temp_path.to_path_buf()),
                    Err(e) => last_err = e,
                }
            }
            Err(e) => last_err = e,
        }
    }
    let _ = fs::remove_file(temp_path);
    Err(last_err)
}

// ---------------------------------------------------------------------------
// Extraction
// ---------------------------------------------------------------------------

pub fn extract_async(archive: PathBuf, game_dir: PathBuf) -> Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(extract_sync(&archive, &game_dir));
    });
    rx
}

fn extract_sync(archive: &Path, game_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(game_dir).map_err(|e| format!("не удалось создать папку игры: {e}"))?;
    // 1) bsdtar (tar.exe) is shipped with Windows 10 1803+ and extracts zip files.
    if let Ok(out) = hidden_command("tar.exe")
        .args([
            "-xf",
            &archive.to_string_lossy(),
            "-C",
            &game_dir.to_string_lossy(),
        ])
        .output()
    {
        if out.status.success() {
            return Ok(());
        }
    }
    // 2) Fallback: PowerShell Expand-Archive.
    let ps_escape = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let command = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        ps_escape(archive),
        ps_escape(game_dir)
    );
    let out = hidden_command("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &command,
        ])
        .output()
        .map_err(|e| format!("не удалось запустить распаковку: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().last().unwrap_or("").trim();
        Err(if last.is_empty() {
            "не удалось распаковать архив".to_owned()
        } else {
            format!("не удалось распаковать архив: {last}")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert_eq!(compare_versions("1.0.0", "1.0.0"), Ordering::Equal);
        assert_eq!(compare_versions("v1.10.0", "1.9.3"), Ordering::Greater);
        assert_eq!(compare_versions("1.0", "1.0.1"), Ordering::Less);
        assert_eq!(compare_versions("2.0.0", "10.0.0"), Ordering::Less);
        assert_eq!(compare_versions("1.2.3", "1.2.3.0"), Ordering::Equal);
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn google_drive_urls_and_confirm_form() {
        let m = GameManifest {
            version: "v1.2.3".into(),
            gdrive_file_id: "FILE_123".into(),
            url: "https://example.com/game.zip".into(),
            ..Default::default()
        };
        assert_eq!(m.clean_version(), "1.2.3");
        assert_eq!(m.file_name(), "MiStrike-1.2.3.zip");
        let urls = m.source_urls();
        assert_eq!(m.file_name(), "MiStrike-1.2.3.zip");
        assert_eq!(urls.len(), 3);
        assert!(urls[0].starts_with("https://drive.usercontent.google.com/download?id=FILE_123"));
        assert_eq!(urls[2], "https://example.com/game.zip");

        let html = r#"<!DOCTYPE html><html><body>
            <form id="download-form" action="https://drive.usercontent.google.com/download" method="get">
            <input type="submit" value="Download anyway"/>
            <input type="hidden" name="id" value="FILE_123">
            <input type="hidden" name="export" value="download">
            <input type="hidden" name="confirm" value="t">
            <input type="hidden" name="uuid" value="abc-123">
            </form></body></html>"#;
        let url = confirm_url_from_html(html).expect("form parsed");
        assert_eq!(
            url,
            "https://drive.usercontent.google.com/download?id=FILE_123&export=download&confirm=t&uuid=abc-123"
        );
        assert!(confirm_url_from_html("<html><body>no form</body></html>").is_none());
    }

    #[test]
    fn download_and_extract_roundtrip() {
        use std::io::Write;
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
        use std::sync::Arc;
        use std::time::Duration;

        let root = std::env::temp_dir().join(format!("butcher_update_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let src = root.join("src");
        fs::create_dir_all(src.join("data")).unwrap();
        fs::write(src.join("MiStrike.exe"), b"FAKE-EXE-CONTENT").unwrap();
        fs::write(src.join("data/level.dat"), b"LEVEL-DATA").unwrap();

        // Build a small zip with bsdtar.
        let zip_path = root.join("game.zip");
        let st = hidden_command("tar.exe")
            .args([
                "-a",
                "-c",
                "-f",
                &zip_path.to_string_lossy(),
                "-C",
                &src.to_string_lossy(),
                ".",
            ])
            .status()
            .unwrap();
        assert!(st.success());
        let bytes = fs::read(&zip_path).unwrap();
        let hash = sha256_bytes(&bytes);

        // Minimal HTTP server serving the archive at /game.zip and an HTML page at /confirm.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = bytes.clone();
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_srv = stop.clone();
        let server = thread::spawn(move || {
            while !stop_srv.load(AtomicOrdering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut req = [0u8; 1024];
                        let n = stream.read(&mut req).unwrap_or(0);
                        let text = String::from_utf8_lossy(&req[..n]);
                        let path = text.split_whitespace().nth(1).unwrap_or("/").to_owned();
                        if path == "/game.zip" {
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                served.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(&served);
                        } else {
                            let body = b"<html><body>hello</body></html>";
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(body);
                        }
                        let _ = stream.flush();
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        let manifest = GameManifest {
            version: "1.0.0".into(),
            url: format!("http://127.0.0.1:{port}/game.zip"),
            size: bytes.len() as u64,
            sha256: hash.clone(),
            ..Default::default()
        };
        let temp = root.join("cache/download.zip");
        let archive = download_async(manifest.clone(), temp.clone())
            .recv()
            .unwrap()
            .expect("download ok");
        assert_eq!(fs::read(&archive).unwrap(), bytes);

        // Bad SHA-256 must fail.
        let mut bad = manifest.clone();
        bad.sha256 = "0".repeat(64);
        let temp2 = root.join("cache/bad.zip");
        let res = download_async(bad, temp2).recv().unwrap();
        assert!(res.is_err());

        // HTML instead of a file must fail (unless it is a Drive confirm form, which this is not).
        let mut html_only = manifest.clone();
        html_only.url = format!("http://127.0.0.1:{port}/page.html");
        html_only.size = 0;
        html_only.sha256.clear();
        let res = download_async(html_only, root.join("cache/html.zip")).recv().unwrap();
        assert!(res.is_err());

        // Extract into a folder that already has an older version of a file.
        let game_dir = root.join("game");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("MiStrike.exe"), b"OLD").unwrap();
        extract_async(archive, game_dir.clone()).recv().unwrap().expect("extract ok");
        assert_eq!(fs::read(game_dir.join("MiStrike.exe")).unwrap(), b"FAKE-EXE-CONTENT");
        assert_eq!(fs::read(game_dir.join("data/level.dat")).unwrap(), b"LEVEL-DATA");

        stop.store(true, AtomicOrdering::Relaxed);
        let _ = server.join();
        let _ = fs::remove_dir_all(&root);
    }
}
