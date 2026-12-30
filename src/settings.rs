//! Persistent launcher settings, game path validation and command-line parsing.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

pub const APP_NAME: &str = "TheButcherLauncher";
pub const APP_VERSION: &str = "1.10.0";
pub const SETTINGS_DIR_NAME: &str = "TheButcherLauncher";

/// Built-in Discord Application ID of TheButcherLauncher.
pub const DEFAULT_DISCORD_APP_ID: &str = "1586770905374392382";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AfterLaunch {
    Minimize,
    Close,
    Keep,
}

impl Default for AfterLaunch {
    fn default() -> Self {
        Self::Minimize
    }
}

impl AfterLaunch {
    pub const ALL: [AfterLaunch; 3] = [AfterLaunch::Minimize, AfterLaunch::Close, AfterLaunch::Keep];

    pub fn title(self) -> &'static str {
        match self {
            AfterLaunch::Minimize => "Свернуть лаунчер",
            AfterLaunch::Close => "Закрыть лаунчер",
            AfterLaunch::Keep => "Оставить открытым",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            AfterLaunch::Minimize => "Лаунчер свернётся в панель задач и вернётся, когда игра завершится.",
            AfterLaunch::Close => "Лаунчер закроется сразу после успешного старта MiStrike.",
            AfterLaunch::Keep => "Лаунчер останется открытым и будет показывать статус игры.",
        }
    }
}

/// Rebindable keyboard shortcuts. Values are egui key names ("Enter", "F1",
/// "1", "A", "Escape", ...). The Help page lets the user rebind each action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub launch: String,
    pub home: String,
    pub settings: String,
    pub help: String,
    pub help_alt: String,
    pub back: String,
    pub account: String,
    pub mibucks: String,
    pub friends: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            launch: "Enter".to_owned(),
            home: "1".to_owned(),
            settings: "2".to_owned(),
            help: "5".to_owned(),
            help_alt: "F1".to_owned(),
            back: "Escape".to_owned(),
            account: "4".to_owned(),
            mibucks: "3".to_owned(),
            friends: "6".to_owned(),
        }
    }
}

pub const HOTKEY_ACTIONS: usize = 9;

impl Hotkeys {
    /// Short descriptions shown in the "Горячие клавиши" card.
    pub const LABELS: [&'static str; HOTKEY_ACTIONS] = [
        "Запустить игру",
        "Главная",
        "Настройки",
        "MiBucks",
        "Друзья",
        "Аккаунт",
        "Помощь",
        "Помощь (доп.)",
        "Назад на главную",
    ];

    pub fn get(&self, index: usize) -> &str {
        match index {
            0 => &self.launch,
            1 => &self.home,
            2 => &self.settings,
            3 => &self.mibucks,
            4 => &self.friends,
            5 => &self.account,
            6 => &self.help,
            7 => &self.help_alt,
            _ => &self.back,
        }
    }

    pub fn set(&mut self, index: usize, key: &str) {
        match index {
            0 => self.launch = key.to_owned(),
            1 => self.home = key.to_owned(),
            2 => self.settings = key.to_owned(),
            3 => self.mibucks = key.to_owned(),
            4 => self.friends = key.to_owned(),
            5 => self.account = key.to_owned(),
            6 => self.help = key.to_owned(),
            7 => self.help_alt = key.to_owned(),
            _ => self.back = key.to_owned(),
        }
    }

    /// Assigns `id` to the action; if another action already uses that key, the
    /// two bindings are swapped.
    pub fn rebind(&mut self, action: usize, id: &str) {
        let old = self.get(action).to_owned();
        for i in 0..HOTKEY_ACTIONS {
            if i != action && self.get(i) == id {
                self.set(i, &old);
            }
        }
        self.set(action, id);
    }
}

/// Migrates the old section hotkey layout (3 = Help, 5 = MiBucks) to the
/// visual sidebar order (3 = MiBucks, 4 = Account, 5 = Help). Custom bindings
/// are left untouched.
pub fn migrate_hotkeys(hk: &mut Hotkeys) -> bool {
    let mut changed = false;
    if hk.friends.trim().is_empty() {
        hk.friends = "6".to_owned();
        changed = true;
    }
    if hk.home == "1"
        && hk.settings == "2"
        && hk.help == "3"
        && hk.account == "4"
        && hk.mibucks == "5"
    {
        hk.mibucks = "3".to_owned();
        hk.help = "5".to_owned();
        changed = true;
    }
    changed
}

/// Display label for a stored hotkey id ("Escape" → "Esc", "Space" → "Пробел", ...).
pub fn hotkey_label(id: &str) -> String {
    match id {
        "Escape" => "Esc".to_owned(),
        "Space" => "Пробел".to_owned(),
        "Backspace" => "Backspace".to_owned(),
        "ArrowUp" => "↑".to_owned(),
        "ArrowDown" => "↓".to_owned(),
        "ArrowLeft" => "←".to_owned(),
        "ArrowRight" => "→".to_owned(),
        "Delete" => "Del".to_owned(),
        "Insert" => "Ins".to_owned(),
        "PageUp" => "PgUp".to_owned(),
        "PageDown" => "PgDn".to_owned(),
        other => other.to_owned(),
    }
}

/// Converts a stored key id into an egui key.
pub fn key_from_id(id: &str) -> Option<eframe::egui::Key> {
    eframe::egui::Key::from_name(id.trim())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub game_path: String,
    pub launch_args: String,
    pub after_launch: AfterLaunch,
    /// User-rebindable keyboard shortcuts.
    pub hotkeys: Hotkeys,
    /// Discord Rich Presence integration.
    pub discord_rpc: bool,
    /// Start TheButcherLauncher hidden in the tray when signing in to Windows.
    pub autostart: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            game_path: default_game_path(),
            launch_args: String::new(),
            after_launch: AfterLaunch::Minimize,
            hotkeys: Hotkeys::default(),
            discord_rpc: true,
            autostart: false,
        }
    }
}

impl Settings {
    /// Load settings from disk. Missing or damaged files fall back to defaults.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path).or_else(|_| {
            let _ = fs::remove_file(&tmp);
            self.save_direct(path)
        })
    }

    fn save_direct(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(path, json)
    }
}

/// Registers (or removes) the launcher in the current user's Windows Run key.
/// Hidden start is passed as `--hidden`; the tray icon is always available to
/// open the launcher again.
pub fn apply_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(not(windows))]
    {
        let _ = enabled;
        return Err("Автозапуск поддерживается только в Windows".to_owned());
    }
    #[cfg(windows)]
    {
        const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        const VALUE: &str = "TheButcherLauncher";
        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Не удалось определить путь лаунчера: {e}"))?;
            let command = format!("\"{}\" --hidden", exe.display());
            let out = crate::game_update::hidden_command("reg.exe")
                .args([
                    "add",
                    RUN_KEY,
                    "/v",
                    VALUE,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &command,
                    "/f",
                ])
                .output()
                .map_err(|e| format!("Не удалось запустить reg.exe: {e}"))?;
            if !out.status.success() {
                return Err("Windows не приняла запись автозапуска".to_owned());
            }
        } else {
            let exists = crate::game_update::hidden_command("reg.exe")
                .args(["query", RUN_KEY, "/v", VALUE])
                .output()
                .map(|out| out.status.success())
                .unwrap_or(false);
            if exists {
                let out = crate::game_update::hidden_command("reg.exe")
                    .args(["delete", RUN_KEY, "/v", VALUE, "/f"])
                    .output()
                    .map_err(|e| format!("Не удалось запустить reg.exe: {e}"))?;
                if !out.status.success() {
                    return Err("Windows не дала удалить автозапуск".to_owned());
                }
            }
        }
        Ok(())
    }
}

/// Default visible root folder for the launcher and its game library.
#[cfg(windows)]
const PREFERRED_DATA_DIR: &str = r"C:\Program Files\TheButcherLauncher";

/// Directory where the launcher keeps its files (settings, account, cache,
/// backups, WebView2 profile) and the `Library` folder with games.
///
/// Default: `C:\Program Files\TheButcherLauncher` (created once with a UAC
/// prompt and granted to the current user, falling back to
/// `%APPDATA%\TheButcherLauncher` if elevation is declined).
/// `THE_BUTCHER_DATA_DIR` overrides the root for tests/portable setups.
pub fn settings_dir() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(resolve_root).clone()
}

fn resolve_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("THE_BUTCHER_DATA_DIR") {
        let p = PathBuf::from(dir);
        if !p.as_os_str().is_empty() {
            let _ = fs::create_dir_all(&p);
            return p;
        }
    }
    #[cfg(not(all(windows, not(test))))]
    {
        return std::env::temp_dir().join("TheButcherLauncher-test-data");
    }
    #[cfg(all(windows, not(test)))]
    {
        let preferred = PathBuf::from(PREFERRED_DATA_DIR);
        if ensure_dir_writable(&preferred) {
            migrate_legacy_root(&preferred);
            return preferred;
        }
        request_elevated_root_setup(&preferred);
        if ensure_dir_writable(&preferred) {
            migrate_legacy_root(&preferred);
            return preferred;
        }
        // Fallback: per-user AppData folder if the user declined elevation.
        if let Some(appdata) = std::env::var_os("APPDATA") {
            PathBuf::from(appdata).join(SETTINGS_DIR_NAME)
        } else {
            current_exe_dir().join("launcher-data")
        }
    }
}

fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".write-test-{}", std::process::id()));
    match fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn ensure_dir_writable(dir: &Path) -> bool {
    if dir.is_dir() {
        return dir_is_writable(dir);
    }
    fs::create_dir_all(dir).is_ok() && dir_is_writable(dir)
}

fn copy_recursively(src: &Path, dst: &Path) -> bool {
    if src.is_dir() {
        if fs::create_dir_all(dst).is_err() {
            return false;
        }
        let Ok(entries) = fs::read_dir(src) else { return false; };
        for entry in entries.flatten() {
            if !copy_recursively(&entry.path(), &dst.join(entry.file_name())) {
                return false;
            }
        }
        true
    } else {
        if let Some(parent) = dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::copy(src, dst).is_ok()
    }
}

/// Moves every missing launcher file from an old root (`old`) into `new_root`,
/// merging folder by folder. Existing files in `new_root` win, so a partially
/// populated new folder (e.g. only `settings.json`) does not block the rest of
/// the old data from being moved.
fn merge_legacy_root(new_root: &Path, old: &Path) {
    if new_root == old || !old.is_dir() {
        return;
    }
    if let Ok(entries) = fs::read_dir(old) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name == "cache" {
                continue;
            }
            let dst = new_root.join(&name);
            if dst.exists() {
                // Ignore empty placeholder folders left by an interrupted run.
                let empty_dir = dst.is_dir()
                    && fs::read_dir(&dst)
                        .map(|mut it| it.next().is_none())
                        .unwrap_or(false);
                if !empty_dir || fs::remove_dir(&dst).is_err() {
                    continue;
                }
            }
            if fs::rename(entry.path(), &dst).is_err() {
                if copy_recursively(&entry.path(), &dst) {
                    let _ = fs::remove_dir_all(entry.path());
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
    let _ = fs::remove_dir_all(old.join("cache"));
    let _ = fs::remove_dir_all(old);
    let _ = fs::remove_dir(old);
}

/// Moves existing launcher files from the old `%APPDATA%\TheButcherLauncher`
/// root into the new root (`C:\Program Files\TheButcherLauncher`). Runs on
/// every launch so files left over from a previous partial migration are moved.
#[cfg(all(windows, not(test)))]
fn migrate_legacy_root(new_root: &Path) {
    let Some(appdata) = std::env::var_os("APPDATA") else { return; };
    let old = PathBuf::from(appdata).join(SETTINGS_DIR_NAME);
    merge_legacy_root(new_root, &old);
}

#[cfg(all(windows, not(test)))]
fn request_elevated_root_setup(dir: &Path) {
    // One-time UAC helper: create the folder in Program Files and grant the
    // current user full control (inheritable), so subsequent non-elevated runs
    // (and WebView2) can write settings, cache and games there.
    let dir_ps = dir.display().to_string().replace('\'', "''");
    let inner = format!(
        "$ErrorActionPreference='Stop'; New-Item -ItemType Directory -Force -Path '{dir_ps}' | Out-Null; $me=[System.Security.Principal.WindowsIdentity]::GetCurrent().Name; icacls '{dir_ps}' /grant ($me + ':(OI)(CI)F') /T /C | Out-Null"
    );
    let encoded = base64_utf16le(&inner);
    let outer = format!(
        "$ErrorActionPreference='Stop'; Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-EncodedCommand','{encoded}'"
    );
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &outer,
    ])
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.status();
}

fn base64_utf16le(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

pub fn settings_file() -> PathBuf {
    settings_dir().join("settings.json")
}

/// Root of the launcher's game library: `<TheButcherLauncher>\Library`.
pub fn library_dir() -> PathBuf {
    settings_dir().join("Library")
}

/// Default install folder for MiStrike inside the library:
/// `<TheButcherLauncher>\Library\MiStrike`.
pub fn preferred_game_dir() -> PathBuf {
    library_dir().join("MiStrike")
}

/// Default `MiStrike.exe` path inside the library (on the system drive, C: by default).
pub fn default_game_path() -> String {
    preferred_game_dir().join("MiStrike.exe").display().to_string()
}

/// Given the folder picked in the install dialog, returns the MiStrike install
/// folder. A folder already named `MiStrike` is used as-is; otherwise the game
/// is installed into `<picked>\MiStrike`.
pub fn install_dir_from_pick(picked: &Path) -> PathBuf {
    let is_game_dir = picked
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("MiStrike"))
        .unwrap_or(false);
    if is_game_dir {
        picked.to_path_buf()
    } else {
        picked.join("MiStrike")
    }
}

/// Looks for an installed game in the launcher library (MiStrike first, then
/// any other `Library\<Game>\MiStrike.exe`). Used on startup so a fresh
/// launcher does not silently bind to an old build outside its library.
pub fn auto_find_game_in_library() -> Option<PathBuf> {
    let preferred = PathBuf::from(default_game_path());
    if preferred.is_file() {
        return Some(preferred);
    }
    let mut dirs: Vec<PathBuf> = fs::read_dir(library_dir())
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let candidate = dir.join("MiStrike.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn current_exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Strip surrounding whitespace and wrapping quotes from a user-provided path.
pub fn clean_path(input: &str) -> String {
    let trimmed = input.trim();
    let unquoted = if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    unquoted.trim().to_owned()
}

#[derive(Clone, Debug)]
pub struct GameFile {
    pub size_bytes: u64,
    pub modified: Option<DateTime<Local>>,
}

#[derive(Clone, Debug)]
pub enum PathCheck {
    Valid(GameFile),
    Empty,
    Missing,
    NotFile,
    NotExe,
    NoAccess,
}

impl PathCheck {
    pub fn check(path: &str) -> Self {
        let clean = clean_path(path);
        if clean.is_empty() {
            return PathCheck::Empty;
        }
        let p = Path::new(&clean);
        let meta = match fs::metadata(p) {
            Ok(m) => m,
            Err(e) => {
                return match e.kind() {
                    std::io::ErrorKind::PermissionDenied => PathCheck::NoAccess,
                    _ => PathCheck::Missing,
                };
            }
        };
        if !meta.is_file() {
            return PathCheck::NotFile;
        }
        let is_exe = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("exe"))
            .unwrap_or(false);
        if !is_exe {
            return PathCheck::NotExe;
        }
        let modified = meta
            .modified()
            .ok()
            .map(|t: SystemTime| DateTime::<Local>::from(t));
        PathCheck::Valid(GameFile {
            size_bytes: meta.len(),
            modified,
        })
    }

    pub fn is_valid(&self) -> bool {
        matches!(self, PathCheck::Valid(_))
    }

    pub fn file(&self) -> Option<&GameFile> {
        match self {
            PathCheck::Valid(f) => Some(f),
            _ => None,
        }
    }

    pub fn help_text(&self) -> &'static str {
        match self {
            PathCheck::Valid(_) => "",
            PathCheck::Empty => "Укажите полный путь к файлу MiStrike.exe.",
            PathCheck::Missing => "Файл не найден. Укажите путь к MiStrike.exe или нажмите «Найти».",
            PathCheck::NotFile => "Указанный путь ведёт к папке, а не к исполняемому файлу.",
            PathCheck::NotExe => "Выберите исполняемый файл с расширением .exe.",
            PathCheck::NoAccess => "Нет доступа к файлу. Проверьте права или выберите другой путь.",
        }
    }

    pub fn is_error(&self) -> bool {
        !self.is_valid()
    }
}

/// Split a command-line string into arguments, respecting single and double quotes.
pub fn split_args(input: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut has_token = false;

    for ch in input.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => match ch {
                '"' | '\'' => {
                    quote = Some(ch);
                    has_token = true;
                }
                c if c.is_whitespace() => {
                    if has_token {
                        args.push(std::mem::take(&mut current));
                        has_token = false;
                    }
                }
                c => {
                    current.push(c);
                    has_token = true;
                }
            },
        }
    }

    if quote.is_some() {
        return Err("Незакрытая кавычка в параметрах запуска".to_owned());
    }
    if has_token {
        args.push(current);
    }
    Ok(args)
}

pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    let ru = |s: String| s.replace('.', ",");
    if b < KB {
        format!("{bytes} Б")
    } else if b < MB {
        let kb = b / KB;
        if kb < 10.0 {
            format!("{} КБ", ru(format!("{kb:.1}")))
        } else {
            format!("{kb:.0} КБ")
        }
    } else if b < GB {
        let mb = b / MB;
        if mb < 100.0 {
            format!("{} МБ", ru(format!("{mb:.1}")))
        } else {
            format!("{mb:.0} МБ")
        }
    } else {
        format!("{} ГБ", ru(format!("{:.2}", b / GB)))
    }
}

pub fn format_duration(total_secs: u64) -> String {
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn file_display_name(path: &str) -> String {
    let clean = clean_path(path);
    Path::new(&clean)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .map(|s| s.to_owned())
        .unwrap_or_else(|| "MiStrike.exe".to_owned())
}

pub fn file_parent_display(path: &str) -> String {
    let clean = clean_path(path);
    Path::new(&clean)
        .parent()
        .map(|p| p.display().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Путь не указан".to_owned())
}

/// Try to find MiStrike.exe near the launcher and in typical build locations.
pub fn auto_find_game(include_default: bool) -> Option<PathBuf> {
    // The launcher library always comes first.
    if let Some(found) = auto_find_game_in_library() {
        return Some(found);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if include_default {
        candidates.push(PathBuf::from(default_game_path()));
    }

    let exe_dir = current_exe_dir();
    for anc in exe_dir.ancestors().take(5) {
        candidates.push(anc.join("MiStrike.exe"));
        candidates.push(anc.join("MiStrikeRelease").join("MiStrike.exe"));
        candidates.push(
            anc.join("MiStrikeBuild")
                .join("MiStrikeRelease")
                .join("MiStrike.exe"),
        );
    }

    for letter in b'D'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        candidates.push(PathBuf::from(&root).join(r"MiStrikeBuild\MiStrikeRelease\MiStrike.exe"));
        candidates.push(PathBuf::from(&root).join(r"MiStrikeRelease\MiStrike.exe"));
        candidates.push(PathBuf::from(&root).join(r"MiStrike\MiStrike.exe"));
        candidates.push(PathBuf::from(&root).join(r"Games\MiStrikeRelease\MiStrike.exe"));
        candidates.push(PathBuf::from(&root).join(r"Games\MiStrike\MiStrike.exe"));
        candidates.push(
            PathBuf::from(&root)
                .join("Program Files")
                .join("MiStrike")
                .join("MiStrike.exe"),
        );
    }

    let mut seen: Vec<PathBuf> = Vec::new();
    for c in candidates {
        if seen.iter().any(|s| s == &c) {
            continue;
        }
        seen.push(c.clone());
        if c.is_file() {
            return Some(c);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Discord Application ID helpers
// ---------------------------------------------------------------------------

/// A Discord snowflake Application ID is a 17–21 digit number.
pub fn valid_discord_app_id(id: &str) -> bool {
    let t = id.trim();
    (15..=21).contains(&t.len()) && t.chars().all(|c| c.is_ascii_digit())
}

/// The Discord Application ID embedded into the launcher.
/// A valid `THE_BUTCHER_DISCORD_APP_ID` environment variable can override it for development.
pub fn discord_app_id() -> String {
    if let Ok(env_id) = std::env::var("THE_BUTCHER_DISCORD_APP_ID") {
        let trimmed = env_id.trim();
        if valid_discord_app_id(trimmed) {
            return trimmed.to_owned();
        }
    }
    DEFAULT_DISCORD_APP_ID.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_rebind_swaps_conflicts() {
        let mut hk = Hotkeys::default();
        // Rebinding "Главная" (1) to "Enter" swaps with "Запустить игру".
        hk.rebind(1, "Enter");
        assert_eq!(hk.home, "Enter");
        assert_eq!(hk.launch, "1");
        // Rebinding to a free key ("H") just assigns it.
        hk.rebind(2, "H");
        assert_eq!(hk.settings, "H");
        assert_eq!(hk.home, "Enter");
        // Every default key id must resolve to an egui key.
        let d = Hotkeys::default();
        for i in 0..HOTKEY_ACTIONS {
            assert!(key_from_id(d.get(i)).is_some(), "bad default {}", d.get(i));
        }
        assert!(key_from_id("H").is_some());
        assert_eq!(hotkey_label("Escape"), "Esc");
        assert_eq!(hotkey_label("Space"), "Пробел");
    }

    #[test]
    fn install_dir_appends_mistrike_unless_already_named() {
        assert_eq!(
            install_dir_from_pick(Path::new(r"D:\Games")),
            PathBuf::from(r"D:\Games\MiStrike")
        );
        assert_eq!(
            install_dir_from_pick(Path::new(r"D:\Games\MiStrike")),
            PathBuf::from(r"D:\Games\MiStrike")
        );
        assert_eq!(
            install_dir_from_pick(Path::new(r"C:\TheButcherLauncher\Library\mistrike")),
            PathBuf::from(r"C:\TheButcherLauncher\Library\mistrike")
        );
    }

    #[test]
    fn merge_legacy_root_moves_missing_files_even_if_settings_exist() {
        let base = std::env::temp_dir().join(format!("tb-merge-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let old = base.join("old");
        let new = base.join("new");
        fs::create_dir_all(old.join("webview2")).unwrap();
        fs::create_dir_all(old.join("cache")).unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::write(old.join("settings.json"), "old-settings").unwrap();
        fs::write(new.join("settings.json"), "new-settings").unwrap();
        fs::write(old.join("account.json"), "account").unwrap();
        fs::write(old.join("webview2").join("cookie"), "cookie").unwrap();
        fs::write(old.join("cache").join("dl.zip"), "junk").unwrap();

        merge_legacy_root(&new, &old);

        assert_eq!(fs::read_to_string(new.join("settings.json")).unwrap(), "new-settings");
        assert_eq!(fs::read_to_string(new.join("account.json")).unwrap(), "account");
        assert_eq!(
            fs::read_to_string(new.join("webview2").join("cookie")).unwrap(),
            "cookie"
        );
        assert!(!new.join("cache").exists());
        assert!(!old.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn base64_utf16le_matches_powershell_encoding() {
        assert_eq!(base64_utf16le("A"), "QQA=");
        assert_eq!(base64_utf16le("Д"), "FAQ=");
        assert_eq!(base64_utf16le(""), "");
        assert_eq!(base64_utf16le("ab"), "YQBiAA==");
    }

    #[test]
    fn settings_without_hotkeys_use_defaults() {
        let json = r#"{"game_path":"X","launch_args":"","after_launch":"Keep","discord_rpc":false}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.hotkeys.launch, "Enter");
        assert_eq!(s.hotkeys.back, "Escape");
        assert_eq!(s.hotkeys.account, "4");
        assert_eq!(s.hotkeys.mibucks, "3");
        assert_eq!(s.hotkeys.help, "5");
        let round: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(round.hotkeys.home, "1");
    }

    #[test]
    fn migrates_legacy_hotkeys_and_keeps_custom_bindings() {
        let mut hk = Hotkeys::default();
        hk.mibucks = "5".to_owned();
        hk.help = "3".to_owned();
        hk.account = "4".to_owned();
        assert!(migrate_hotkeys(&mut hk));
        assert_eq!(hk.mibucks, "3");
        assert_eq!(hk.help, "5");
        assert_eq!(hk.account, "4");
        assert!(!migrate_hotkeys(&mut hk));

        let mut custom = Hotkeys::default();
        custom.help = "H".to_owned();
        custom.mibucks = "M".to_owned();
        assert!(!migrate_hotkeys(&mut custom));
        assert_eq!(custom.help, "H");
        assert_eq!(custom.mibucks, "M");
    }
}
