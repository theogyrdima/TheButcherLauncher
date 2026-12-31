//! TheButcherLauncher — application state, launching, animations, Discord RPC sync.

use crate::account::{self, AccountProfile, OAuthConfig, Provider, SignInEvent, SignInTask};
use crate::cloud;
use crate::discord::{DiscordRpc, DiscordState, Presence};
use crate::game_backup;
use crate::friends;
use crate::game_update;
use crate::fx::{self, ease_out_cubic, Ripple, Spark};
use crate::icons::Icon;
use crate::settings::{self, AfterLaunch, PathCheck, Settings};
use crate::snow;
use crate::theme;
use crate::theme::*;
use crate::views;
use crate::wallet;
use eframe::egui::{self, Color32, Context, Pos2, Rect, Sense, Vec2, ViewportCommand, vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Layout constants (logical points, 1180 × 720 transparent viewport)
// ---------------------------------------------------------------------------

pub const WIN_W: f32 = 1180.0;
pub const WIN_H: f32 = 720.0;

// Floating sidebar + main column (mirrors the reference launcher layout).
pub const SIDEBAR_X: f32 = 18.0;
pub const SIDEBAR_Y: f32 = 18.0;
pub const SIDEBAR_W: f32 = 224.0;
pub const SIDEBAR_H: f32 = 684.0;
pub const MAIN_X: f32 = 260.0;
pub const MAIN_Y: f32 = 18.0;
pub const MAIN_W: f32 = 902.0;
pub const MAIN_H: f32 = 684.0;

pub const NAV_X: f32 = 28.0;
pub const NAV_Y0: f32 = 100.0;
pub const NAV_STEP: f32 = 46.0;
pub const NAV_W: f32 = 204.0;
pub const NAV_H: f32 = 42.0;

pub const HERO_TOP_OFFSET: f32 = 82.0;
pub const HERO_PAD_X: f32 = 28.0;
pub const HERO_TAG_Y: f32 = 48.0;
pub const HERO_TITLE_Y: f32 = 88.0;
pub const HERO_DESC_Y: f32 = 166.0;
pub const HERO_META_Y: f32 = 232.0;
pub const HERO_CTA_Y: f32 = 278.0;

pub const HOLD_SECS: f32 = 0.72;
pub const TOAST_LIFE: f32 = 3.6;
pub const PAGE_ANIM_SECS: f32 = 0.36;

/// Converts technical sign-in errors into short messages suitable for the UI.
fn friendly_account_error(err: &str) -> String {
    let text = err.trim();
    if text.is_empty() {
        return "Не удалось войти. Попробуйте ещё раз.".to_owned();
    }
    let lower = text.to_lowercase();
    if text == "Вход отменён" || lower.contains("ожидания входа истекло") {
        return text.to_owned();
    }
    if lower.contains("интернет")
        || lower.contains("связ")
        || lower.contains("недоступ")
        || lower.contains("сервер")
        || lower.contains("сети")
    {
        return "Не удалось войти. Проверьте подключение к интернету и попробуйте снова.".to_owned();
    }
    "Не удалось войти. Попробуйте ещё раз.".to_owned()
}

pub fn main_area() -> Rect {
    Rect::from_min_size(Pos2::new(MAIN_X, MAIN_Y), vec2(MAIN_W, MAIN_H))
}

pub fn sidebar_rect() -> Rect {
    Rect::from_min_size(Pos2::new(SIDEBAR_X, SIDEBAR_Y), vec2(SIDEBAR_W, SIDEBAR_H))
}

pub fn hero_rect() -> Rect {
    let m = main_area();
    Rect::from_min_size(
        Pos2::new(m.left(), m.top() + HERO_TOP_OFFSET),
        vec2(m.width(), m.height() - HERO_TOP_OFFSET),
    )
}

pub fn hero_primary_button_rect() -> Rect {
    let h = hero_rect();
    Rect::from_min_size(Pos2::new(h.left() + HERO_PAD_X, h.top() + HERO_CTA_Y), vec2(176.0, 44.0))
}

/// Pages visible in the sidebar: MiBucks is account-bound and disappears when
/// the user is signed out (Help stays pinned to the bottom).
pub fn visible_pages(signed_in: bool) -> Vec<Page> {
    if signed_in {
        vec![
            Page::Home,
            Page::Settings,
            Page::MiBucks,
            Page::Friends,
            Page::Account,
            Page::Help,
        ]
    } else {
        vec![Page::Home, Page::Settings, Page::Account, Page::Help]
    }
}

pub fn nav_item_rect_for(page: Page, signed_in: bool) -> Rect {
    let y = if page == Page::Help {
        sidebar_rect().bottom() - 18.0 - NAV_H
    } else {
        let pages = visible_pages(signed_in);
        let slot = pages
            .iter()
            .take_while(|p| **p != page)
            .filter(|p| **p != Page::Help)
            .count();
        NAV_Y0 + slot as f32 * NAV_STEP
    };
    Rect::from_min_size(Pos2::new(NAV_X, y), vec2(NAV_W, NAV_H))
}

pub fn nav_y_for(page: Page, signed_in: bool) -> f32 {
    nav_item_rect_for(page, signed_in).top()
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn load_texture(ctx: &Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let img = image::load_from_memory(bytes)
        .unwrap_or_else(|_| image::DynamicImage::new_rgba8(2, 2))
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR)
}

// ---------------------------------------------------------------------------
// State types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Settings,
    MiBucks,
    Friends,
    Account,
    Help,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Home,
        Page::Settings,
        Page::MiBucks,
        Page::Friends,
        Page::Account,
        Page::Help,
    ];

    pub fn index(self) -> usize {
        match self {
            Page::Home => 0,
            Page::Settings => 1,
            Page::MiBucks => 2,
            Page::Friends => 3,
            Page::Account => 4,
            Page::Help => 5,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Home => Icon::Home,
            Page::Settings => Icon::Settings,
            Page::MiBucks => Icon::Wallet,
            Page::Friends => Icon::Users,
            Page::Account => Icon::Account,
            Page::Help => Icon::Help,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Page::Home => "Главная",
            Page::Settings => "Настройки",
            Page::MiBucks => "MiBucks",
            Page::Friends => "Чаты",
            Page::Account => "Аккаунт",
            Page::Help => "Помощь",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiLaunchState {
    Idle,
    Starting,
    Running,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoMode {
    None,
    Running,
    Starting,
    Missing,
    ToastOk,
    ToastError,
    ToastInfo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Info,
}

impl ToastKind {
    pub fn color(self) -> Color32 {
        match self {
            ToastKind::Success => GREEN,
            ToastKind::Error => ERROR,
            ToastKind::Info => RED_BRIGHT,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            ToastKind::Success => Icon::Check,
            ToastKind::Error => Icon::Alert,
            ToastKind::Info => Icon::Info,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub kind: ToastKind,
    pub text: String,
    pub created: Instant,
}

#[derive(Clone, Debug)]
pub struct ExitInfo {
    pub code: Option<i32>,
    pub duration: Duration,
}

pub struct RunningGame {
    pub started_at: Instant,
}

pub struct AfterSpawn {
    pub at: Instant,
    pub mode: AfterLaunch,
    pub fired: bool,
}

pub struct ScreenshotJob {
    pub path: PathBuf,
    pub wait_frames: u32,
    pub frames: u32,
    pub requested: bool,
    pub saved: bool,
}

#[derive(Clone, Debug)]
pub struct LaunchOptions {
    pub screenshot: Option<PathBuf>,
    pub initial_page: Page,
    pub demo: DemoMode,
    pub time_offset: f32,
    pub wait_frames: u32,
    /// Opened from a desktop shortcut (`--launch`): start the game automatically.
    pub auto_launch: bool,
    /// Started by Windows autostart (`--hidden`): stay in the tray until opened.
    pub start_hidden: bool,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            screenshot: None,
            initial_page: Page::Home,
            demo: DemoMode::None,
            time_offset: 0.0,
            wait_frames: 8,
            auto_launch: false,
            start_hidden: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DownloadPhase {
    Downloading,
    Extracting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateCheckKind {
    Passive,
    Manual,
    Install,
}

/// In-app "Выбрать путь установки" dialog shown before installing a missing game.
#[derive(Clone, Debug)]
pub struct InstallDialog {
    pub install_dir: PathBuf,
    pub desktop_shortcut: bool,
    pub start_menu_shortcut: bool,
}

pub struct DownloadTask {
    pub manifest: game_update::GameManifest,
    pub phase: DownloadPhase,
    pub temp_path: PathBuf,
    pub game_dir: PathBuf,
    pub received: u64,
    pub total: u64,
    pub rx_download: Option<Receiver<Result<PathBuf, String>>>,
    pub rx_extract: Option<Receiver<Result<(), String>>>,
    pub last_bytes: u64,
    pub last_time: Instant,
    pub speed_bps: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressOp {
    /// Automatic two-way sync: decides by timestamps/content whether to upload or download.
    AutoLink,
    /// Local progress just changed (game exit): upload it to the account.
    Upload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncDisplay {
    Uploaded,
    Downloaded,
    InSync,
}

#[derive(Clone, Debug)]
pub enum ProgressState {
    Idle,
    Busy(ProgressOp),
    Synced { at: i64, kind: SyncDisplay },
    Error(String),
}

pub enum SyncResultKind {
    Uploaded { at: i64 },
    Downloaded { at: i64, updated_by: String },
    InSync { at: i64 },
    Empty,
}

pub struct ProgressOutcome {
    pub profile: AccountProfile,
    pub result: Result<SyncResultKind, String>,
    pub synced_settings: Option<cloud::SyncedSettings>,
    /// Latest MiBucks wallet snapshot (from the game's file or the registry).
    pub wallet: Option<wallet::WalletInfo>,
    /// How a cloud balance change should be labelled in the MiBucks ledger.
    pub wallet_source: wallet::WalletSource,
    /// Recovered/external events (TheButcherID shop history + GRAM Tracker rewards).
    pub bank_events: Vec<wallet::LedgerEntry>,
    /// One-time ticket for the embedded TheButcherID MiBucks section.
    pub embed_ticket: Option<Result<String, String>>,
}

#[derive(Default)]
pub struct MibucksEmbedState {
    pub ticket: Option<String>,
    pub error: Option<String>,
    pub pending_ticket: bool,
    pub failed: bool,
    pub shown: bool,
    pub ready: bool,
    pub settle_frames: u8,
    #[cfg(windows)]
    pub webview: Option<crate::mibucks_webview::MibucksWebView>,
}

pub struct FriendsOutcome {
    pub profile: AccountProfile,
    pub task: friends::FriendsTask,
    pub result: Result<friends::FriendsState, String>,
}

pub struct ChatTicketOutcome {
    pub profile: AccountProfile,
    pub result: Result<String, String>,
}

#[derive(Default)]
pub struct ChatEmbedState {
    pub ticket: Option<String>,
    pub error: Option<String>,
    pub pending_ticket: bool,
    pub failed: bool,
    pub shown: bool,
    pub ready: bool,
    pub settle_frames: u8,
    #[cfg(windows)]
    pub webview: Option<crate::chat_webview::ChatWebView>,
}

pub struct PresenceOutcome {
    pub profile: AccountProfile,
    pub result: Result<(), String>,
}

#[derive(Clone, Debug)]
pub struct CoopLaunch {
    pub host: bool,
    pub code: String,
}

/// Cached TheButcherID avatar texture decoded from a remote photo.
pub struct AvatarTexture {
    pub texture: egui::TextureHandle,
    pub aspect: f32,
}

struct AvatarImage {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

pub struct LauncherApp {
    // Navigation
    pub page: Page,
    pub page_anim: f32,
    pub page_dir: f32,
    /// Whether the previous page was Home (drives the background cross-fade).
    pub bg_from_home: bool,
    /// Measured rect of the Home "Продолжить игру" pill (for snow on its edge).
    pub tag_pill_rect: Option<Rect>,
    pub nav_y: f32,
    pub nav_active: [f32; 6],
    pub nav_hover: [f32; 6],

    // Settings & game state
    pub settings: Settings,
    pub settings_path: PathBuf,
    pub check: PathCheck,
    pub launch_args_error: Option<String>,
    pub settings_dirty: bool,
    pub settings_changed_at: Option<Instant>,
    pub last_saved_at: Option<Instant>,
    pub save_error: Option<String>,
    pub focus_game_path: bool,

    // Launching
    pub running: Option<RunningGame>,
    pub exit_rx: Option<Receiver<ExitInfo>>,
    pub after_spawn: Option<AfterSpawn>,
    pub minimized_for_game: bool,
    pub last_exit: Option<ExitInfo>,
    pub demo_mode: DemoMode,
    pub demo_started_at: Option<Instant>,
    /// Shortcut launch (`--launch`): start MiStrike as soon as possible.
    pub auto_launch_pending: bool,
    pub auto_launch_reminded: bool,

    // Festive effects & Discord
    pub session_start_ts: i64,
    pub game_start_ts: Option<i64>,
    pub discord: DiscordRpc,

    // Feedback
    pub toast: Option<Toast>,

    // Motion / effects
    pub boot_time: Instant,
    pub last_frame: Instant,
    pub time: f32,
    pub time_offset: f32,
    pub dt: f32,
    pub flash: f32,
    pub launch_flash: f32,
    pub pointer: Option<Pos2>,
    pub pointer_smooth: Vec2,
    pub hero_parallax: Vec2,
    pub sparks: Vec<Spark>,
    pub ripples: Vec<Ripple>,
    pub seed_counter: u32,

    // Screenshot harness (CLI --screenshot)
    pub screenshot: Option<ScreenshotJob>,

    // Artwork textures
    pub window_tex: egui::TextureHandle,
    pub sidebar_glass_tex: egui::TextureHandle,
    pub menu_glass_tex: egui::TextureHandle,

    // TheButcherID avatar photos (account + team members), loaded in background
    avatar_textures: HashMap<String, AvatarTexture>,
    avatar_loading: HashSet<String>,
    avatar_failed: HashSet<String>,
    avatar_tx: mpsc::Sender<(String, Result<AvatarImage, String>)>,
    avatar_rx: mpsc::Receiver<(String, Result<AvatarImage, String>)>,

    // Snow settling on interface panels (sweepable with the cursor)
    pub snow: snow::SnowSystem,

    // "..." game menu popup, hotkey rebinding and background backup/restore
    pub game_menu_open: bool,
    pub game_menu_confirm: bool,
    pub game_menu_t: f32,
    pub capture_hotkey: Option<usize>,
    pub backup_for: Option<String>,
    pub backup_rx: Option<Receiver<Result<(), String>>>,
    pub restore_rx: Option<Receiver<Result<game_backup::RestoreReport, String>>>,
    pub shortcut_rx: Option<Receiver<Result<(), String>>>,
    pub shortcut_done_toast: String,
    pub backup_force: bool,

    // Automatic game download / update (Google Drive via update.json)
    pub update_check_rx: Option<Receiver<Result<game_update::GameManifest, String>>>,
    pub update_check_kind: UpdateCheckKind,
    pub last_update_check: Option<Instant>,
    /// Newer version found by the periodic check: the Home primary button
    /// switches from «Запустить» to «Обновить».
    pub available_update: Option<game_update::GameManifest>,
    /// Last manifest fetched from update.json (version/size for the install dialog).
    pub latest_manifest: Option<game_update::GameManifest>,
    pub install_dialog: Option<InstallDialog>,
    pub pending_desktop_shortcut: bool,
    pub pending_start_menu_shortcut: bool,
    pub download: Option<DownloadTask>,

    // Account: saved profile, OAuth client settings and active sign-in flow
    pub account: Option<AccountProfile>,
    pub account_config: OAuthConfig,
    pub account_setup: OAuthConfig,
    pub account_setup_open: bool,
    pub account_setup_dirty: bool,
    pub account_setup_saved: bool,
    pub account_error: Option<String>,
    pub sign_in: Option<SignInTask>,
    pub account_preview: bool,
    /// Latest MiBucks balance reported by the game (wallet file / registry).
    pub wallet: Option<wallet::WalletInfo>,
    pub wallet_poll_at: Instant,
    /// Persistent MiBucks activity ledger (kept for cloud payload/back-compat).
    pub bank: wallet::BankLedger,
    /// Embedded TheButcherID MiBucks section (WebView2).
    pub mibucks_embed: MibucksEmbedState,
    /// Friends list, requests and play invites synced through TheButcherID.
    pub friends: friends::FriendsState,
    pub friends_loaded: bool,
    pub friends_busy: bool,
    pub friends_error: Option<String>,
    pub friends_nick_input: String,
    pub friends_rx: Option<Receiver<FriendsOutcome>>,
    pub friends_poll_at: Instant,
    pub friends_scroll: f32,
    pub friends_scroll_target: f32,
    pub friends_seen_requests: HashSet<String>,
    pub friends_seen_invites: HashSet<String>,
    pub friends_auto_join: Option<String>,
    pub friends_auto_join_at: Option<Instant>,
    /// Embedded TheButcherID site chats section (WebView2).
    pub chat_embed: ChatEmbedState,
    pub chat_ticket_rx: Option<Receiver<ChatTicketOutcome>>,
    /// Native "Играть вместе" friend picker drawn on top of the chats page.
    pub play_picker_open: bool,
    /// Join code already sent to a running game to put the squad in one lobby.
    pub team_auto_join_code: Option<String>,
    pub presence_rx: Option<Receiver<PresenceOutcome>>,
    pub presence_last_sent: Instant,
    pub presence_last_key: String,
    pub coop: Option<friends::CoopStatus>,
    pub coop_poll_at: Instant,
    pub coop_last_error: String,
    pub pending_coop_launch: Option<CoopLaunch>,
    pub progress_state: ProgressState,
    pub progress_rx: Option<Receiver<Result<ProgressOutcome, String>>>,
    pub progress_owner: String,
    pub was_focused: bool,
    #[cfg(windows)]
    pub profile_webview: Option<crate::profile_webview::ProfileWebView>,
    #[cfg(windows)]
    pub profile_webview_failed: bool,
    #[cfg(windows)]
    pub profile_webview_shown: bool,
    /// Frames the signed-in Account page has been fully settled (used to
    /// reveal the WebView2 card over a clean previous frame).
    #[cfg(windows)]
    pub account_settle_frames: u8,
    /// Tray icon + notification thread handle (None in screenshot mode/failed).
    pub tray: Option<crate::platform::Tray>,
    /// Window is intentionally hidden in the tray after `--hidden` startup.
    pub hidden_to_tray: bool,
    /// Startup without a tray fallback needs one explicit Show command.
    pub pending_show_window: bool,
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: LaunchOptions) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        theme::install_style(&cc.egui_ctx);
        crate::icons::init_icons(&cc.egui_ctx);
        crate::acrylic::apply(cc);

        let shot_mode = opts.screenshot.is_some();
        let settings_path = settings::settings_file();

        let mut settings = if shot_mode {
            Settings::default()
        } else {
            Settings::load(&settings_path)
        };
        let hotkeys_migrated = if shot_mode {
            false
        } else {
            settings::migrate_hotkeys(&mut settings.hotkeys)
        };
        let autostart_enabled = settings.autostart;
        if !shot_mode && autostart_enabled {
            let _ = settings::apply_autostart(true);
        }

        if opts.demo == DemoMode::Missing {
            settings.game_path =
                r"D:\MiStrikeBuild\MiStrikeRelease\NotInstalled\MiStrike.exe".to_owned();
        } else if !shot_mode && !PathCheck::check(&settings.game_path).is_valid() {
            if let Some(found) = settings::auto_find_game_in_library() {
                settings.game_path = found.display().to_string();
            }
        }

        let check = PathCheck::check(&settings.game_path);
        let launch_args_error = settings::split_args(&settings.launch_args).err();

        let mut page = opts.initial_page;

        // Account: saved profile + OAuth config. Skipped in screenshot mode so
        // screenshots are deterministic; THE_BUTCHER_ACCOUNT_PREVIEW previews states.
        let preview_kind = std::env::var("THE_BUTCHER_ACCOUNT_PREVIEW").unwrap_or_default();
        let account_preview = !preview_kind.is_empty();
        let (account, account_config, sign_in) = if shot_mode || account_preview {
            let mut cfg = OAuthConfig::default();
            let mut profile = None;
            let mut task = None;
            match preview_kind.as_str() {
                "signed_in" | "signed_in_google" | "signed_in_telegram" => {
                    cfg = OAuthConfig::preview_ready();
                    let mut preview = AccountProfile::preview_thebutcher();
                    if let Ok(url) = std::env::var("THE_BUTCHER_AVATAR_PREVIEW") {
                        preview.avatar_url = url.trim().to_owned();
                    }
                    profile = Some(preview);
                }
                "waiting" | "waiting_google" | "waiting_telegram" => {
                    cfg = OAuthConfig::preview_ready();
                    task = Some(SignInTask::preview(Provider::TheButcherId));
                }
                "ready" => {
                    cfg = OAuthConfig::preview_ready();
                }
                _ => {}
            }
            (profile, cfg, task)
        } else {
            (account::load_profile(), OAuthConfig::load().normalized(), None)
        };
        let mut account_setup = account_config.clone();
        if account_setup.telegram_redirect_uri.trim().is_empty() {
            account_setup.telegram_redirect_uri = account::TELEGRAM_CALLBACK_PAGE.to_owned();
        }
        let account_setup_open = !account_config.all_ready();
        // MiBucks requires a TheButcherID account; while signed out its section
        // is hidden, so an explicit request opens the sign-in screen instead.
        if matches!(page, Page::MiBucks | Page::Friends) && account.is_none() {
            page = Page::Account;
        }
        let mut nav_active = [0.0f32; 6];
        nav_active[page.index()] = 1.0;
        let signed_in_initial = account.is_some() && sign_in.is_none();
        let initial_nav_y = nav_y_for(page, signed_in_initial);

        let mut demo_mode = opts.demo;
        if !shot_mode {
            demo_mode = DemoMode::None;
        }

        // Preliminary Discord state (the worker refines it after the first update).
        let mut discord = DiscordRpc::new();
        if !settings.discord_rpc {
            discord.state = DiscordState::Disabled;
        } else if !settings::valid_discord_app_id(&settings::discord_app_id()) {
            discord.state = DiscordState::NoAppId;
        } else {
            discord.state = DiscordState::Connecting;
        }

        let window_tex = load_texture(&cc.egui_ctx, "window-bg", include_bytes!("../assets/window_bg.png"));
        let sidebar_glass_tex = load_texture(
            &cc.egui_ctx,
            "sidebar-glass",
            include_bytes!("../assets/sidebar_glass.png"),
        );
        let menu_glass_tex = load_texture(
            &cc.egui_ctx,
            "menu-glass",
            include_bytes!("../assets/menu_glass.png"),
        );

        let bank_preview = ["THE_BUTCHER_MIBUCKS_PREVIEW", "THE_BUTCHER_BANK_PREVIEW"]
            .iter()
            .any(|key| {
                std::env::var(key)
                    .map(|v| !v.is_empty() && v != "0")
                    .unwrap_or(false)
            });
        let mut wallet = if bank_preview {
            Some(wallet::preview_wallet(now_unix()))
        } else if preview_kind.is_empty() {
            wallet::read_wallet()
        } else {
            None
        };
        // A registry-only wallet has no account id: bind it to the signed-in
        // TheButcherID account so its activity and balance share one ledger.
        if let Some(id) = account
            .as_ref()
            .map(|p| p.id.trim())
            .filter(|id| !id.is_empty())
        {
            if let Some(w) = wallet.as_mut() {
                if w.account_id.trim().is_empty() {
                    w.account_id = id.to_owned();
                    if w.username.trim().is_empty() {
                        w.username = account
                            .as_ref()
                            .map(|p| p.username.clone())
                            .unwrap_or_default();
                    }
                }
            }
        }
        let bank = if bank_preview {
            wallet::preview_ledger(now_unix())
        } else if shot_mode || account_preview {
            wallet::BankLedger::default()
        } else {
            let mut ledger = wallet::BankLedger::load();
            if let Some(w) = wallet.as_ref() {
                let source = if w.from_game {
                    wallet::WalletSource::Game
                } else {
                    wallet::WalletSource::Registry
                };
                ledger.apply_wallet(w, now_unix(), source);
            }
            let _ = ledger.save();
            ledger
        };
        let friends_preview = ["THE_BUTCHER_FRIENDS_PREVIEW"]
            .iter()
            .any(|key| {
                std::env::var(key)
                    .map(|v| !v.is_empty() && v != "0")
                    .unwrap_or(false)
            });
        let mut friends_initial = if friends_preview {
            friends::preview_state()
        } else {
            friends::FriendsState::default()
        };
        if std::env::var_os("THE_BUTCHER_TEAM_PREVIEW").is_some() {
            let sample = friends::preview_state();
            let mut team: Vec<friends::FriendProfile> = sample.friends.clone();
            team.truncate(2);
            if !team.is_empty() {
                friends_initial.play_sessions = vec![team[0].clone()];
                friends_initial.play_team = team;
            }
        }
        let (avatar_tx, avatar_rx) = mpsc::channel();
        crate::platform::set_main_window(cc);
        let tray = if shot_mode {
            None
        } else {
            crate::platform::Tray::start()
        };
        let start_hidden = opts.start_hidden && tray.is_some() && !shot_mode;
        let pending_show_window = opts.start_hidden && tray.is_none() && !shot_mode;
        if !shot_mode && std::env::var_os("THE_BUTCHER_NOTIFY_PREVIEW").is_some() {
            crate::platform::notify(
                "TheButcherLauncher",
                "Проверка уведомлений: приглашение сыграть в MiStrike",
            );
        }
        let mut app = Self {
            page,
            page_anim: 1.0,
            page_dir: 1.0,
            bg_from_home: false,
            tag_pill_rect: None,
            nav_y: initial_nav_y,
            nav_active,
            nav_hover: [0.0; 6],

            settings,
            settings_path,
            check,
            launch_args_error,
            settings_dirty: hotkeys_migrated,
            settings_changed_at: None,
            last_saved_at: None,
            save_error: None,
            focus_game_path: false,

            running: None,
            exit_rx: None,
            after_spawn: None,
            minimized_for_game: false,
            last_exit: None,
            demo_mode,
            demo_started_at: None,
            auto_launch_pending: opts.auto_launch && !shot_mode && !account_preview,
            auto_launch_reminded: false,

            session_start_ts: now_unix(),
            game_start_ts: None,
            discord,

            toast: None,

            boot_time: Instant::now(),
            last_frame: Instant::now(),
            time: opts.time_offset,
            time_offset: opts.time_offset,
            dt: 0.016,
            flash: 0.0,
            launch_flash: 0.0,
            pointer: None,
            pointer_smooth: Vec2::ZERO,
            hero_parallax: Vec2::ZERO,
            sparks: Vec::new(),
            ripples: Vec::new(),
            seed_counter: 1,

            window_tex,
            sidebar_glass_tex,
            menu_glass_tex,
            avatar_textures: HashMap::new(),
            avatar_loading: HashSet::new(),
            avatar_failed: HashSet::new(),
            avatar_tx,
            avatar_rx,
            snow: snow::SnowSystem::new(),

            game_menu_open: false,
            game_menu_confirm: false,
            game_menu_t: 0.0,
            capture_hotkey: None,
            backup_for: None,
            backup_rx: None,
            restore_rx: None,
            shortcut_rx: None,
            shortcut_done_toast: String::new(),
            backup_force: false,
            update_check_rx: None,
            update_check_kind: UpdateCheckKind::Passive,
            last_update_check: None,
            available_update: None,
            latest_manifest: None,
            install_dialog: None,
            pending_desktop_shortcut: false,
            pending_start_menu_shortcut: false,
            download: None,

            account,
            account_config,
            account_setup,
            account_setup_open,
            account_setup_dirty: false,
            account_setup_saved: false,
            account_error: None,
            sign_in,
            account_preview,
            wallet,
            wallet_poll_at: Instant::now(),
            bank,
            mibucks_embed: MibucksEmbedState::default(),
            friends: friends_initial,
            friends_loaded: friends_preview,
            friends_busy: false,
            friends_error: None,
            friends_nick_input: String::new(),
            friends_rx: None,
            friends_poll_at: Instant::now() - Duration::from_secs(30),
            friends_scroll: 0.0,
            friends_scroll_target: 0.0,
            friends_seen_requests: HashSet::new(),
            friends_seen_invites: HashSet::new(),
            friends_auto_join: None,
            friends_auto_join_at: None,
            chat_embed: ChatEmbedState {
                pending_ticket: page == Page::Friends && !friends_preview,
                ..ChatEmbedState::default()
            },
            chat_ticket_rx: None,
            play_picker_open: std::env::var_os("THE_BUTCHER_PLAY_PICKER_PREVIEW").is_some(),
            team_auto_join_code: None,
            presence_rx: None,
            presence_last_sent: Instant::now() - Duration::from_secs(30),
            presence_last_key: String::new(),
            coop: None,
            coop_poll_at: Instant::now(),
            coop_last_error: String::new(),
            pending_coop_launch: None,
            progress_state: ProgressState::Idle,
            progress_rx: None,
            progress_owner: String::new(),
            was_focused: false,
            #[cfg(windows)]
            profile_webview: None,
            #[cfg(windows)]
            profile_webview_failed: false,
            #[cfg(windows)]
            profile_webview_shown: false,
            #[cfg(windows)]
            account_settle_frames: 0,
            tray,
            hidden_to_tray: start_hidden,
            pending_show_window,

            screenshot: opts.screenshot.map(|path| ScreenshotJob {
                path,
                wait_frames: opts.wait_frames.max(4),
                frames: 0,
                requested: false,
                saved: false,
            }),
        };

        if matches!(
            preview_kind.as_str(),
            "signed_in" | "signed_in_google" | "signed_in_telegram"
        ) {
            app.progress_state = ProgressState::Synced {
                at: 1_798_400_000,
                kind: SyncDisplay::Uploaded,
            };
        }

        if demo_mode == DemoMode::Running {
            app.demo_started_at = Some(
                Instant::now()
                    .checked_sub(Duration::from_secs(83))
                    .unwrap_or_else(Instant::now),
            );
            app.flash = 0.45;
        } else if demo_mode == DemoMode::Starting {
            app.demo_started_at = Some(Instant::now());
        }

        match demo_mode {
            DemoMode::ToastOk => app.toast(ToastKind::Success, "Игра завершена · 01:42".to_owned()),
            DemoMode::ToastError => app.toast(
                ToastKind::Error,
                "Не удалось запустить игру".to_owned(),
            ),
            DemoMode::ToastInfo => app.toast(ToastKind::Info, "Настройки сохранены".to_owned()),
            _ => {}
        }

        if std::env::var_os("THE_BUTCHER_MENU_PREVIEW").is_some() {
            app.game_menu_open = true;
            app.game_menu_t = 1.0;
        }
        if std::env::var_os("THE_BUTCHER_DL_PREVIEW").is_some() {
            app.download = Some(DownloadTask {
                manifest: game_update::GameManifest {
                    version: "1.0.1".to_owned(),
                    gdrive_file_id: "preview".to_owned(),
                    size: 780_000_000,
                    ..Default::default()
                },
                phase: DownloadPhase::Downloading,
                temp_path: PathBuf::new(),
                game_dir: PathBuf::new(),
                received: 352_000_000,
                total: 780_000_000,
                rx_download: None,
                rx_extract: None,
                last_bytes: 0,
                last_time: Instant::now(),
                speed_bps: 8.4 * 1024.0 * 1024.0,
            });
        }
        if std::env::var_os("THE_BUTCHER_FX_PREVIEW").is_some() {
            let c = hero_primary_button_rect().center();
            app.spawn_launch_effect(c);
        }
        if app.page == Page::MiBucks
            && app.is_signed_in()
            && !app.account_preview
            && !shot_mode
        {
            app.mibucks_embed.pending_ticket = true;
        }
        // Pull the fresh TheButcherID profile (name, @username, avatar) and
        // automatically reconcile cloud/local progress and settings on startup.
        if app.account.is_some() && !app.account_preview && !shot_mode {
            app.start_progress_sync(ProgressOp::AutoLink, &cc.egui_ctx);
        }
        app.kick_backup();
        app
    }

    // -----------------------------------------------------------------------
    // State helpers
    // -----------------------------------------------------------------------

    pub fn launch_state(&self) -> UiLaunchState {
        match self.demo_mode {
            DemoMode::Running => return UiLaunchState::Running,
            DemoMode::Starting => return UiLaunchState::Starting,
            _ => {}
        }
        if self.running.is_some() {
            if let Some(a) = &self.after_spawn {
                if !a.fired {
                    return UiLaunchState::Starting;
                }
            }
            UiLaunchState::Running
        } else {
            UiLaunchState::Idle
        }
    }

    pub fn running_elapsed(&self) -> Option<Duration> {
        if self.demo_mode == DemoMode::Running {
            return self.demo_started_at.map(|t| t.elapsed());
        }
        if self.running.is_some() {
            return self.running.as_ref().map(|r| r.started_at.elapsed());
        }
        None
    }

    // -----------------------------------------------------------------------
    // Feedback
    // -----------------------------------------------------------------------

    pub fn toast(&mut self, kind: ToastKind, text: String) {
        self.toast = Some(Toast {
            kind,
            text,
            created: Instant::now(),
        });
    }

    pub fn next_seed(&mut self) -> u32 {
        self.seed_counter = self.seed_counter.wrapping_add(0x9E37_79B9);
        self.seed_counter
    }

    // -----------------------------------------------------------------------
    // Navigation
    // -----------------------------------------------------------------------

    /// Replaces the current wallet snapshot and keeps the MiBucks ledger in
    /// sync, persisting new operations to mibucks_ledger.json.
    fn set_wallet(&mut self, fresh: Option<wallet::WalletInfo>, source: wallet::WalletSource) -> bool {
        let mut fresh = fresh;
        if let Some(id) = self
            .account
            .as_ref()
            .map(|p| p.id.trim())
            .filter(|id| !id.is_empty())
        {
            if let Some(w) = fresh.as_mut() {
                if w.account_id.trim().is_empty() {
                    w.account_id = id.to_owned();
                    if w.username.trim().is_empty() {
                        w.username = self
                            .account
                            .as_ref()
                            .map(|p| p.username.clone())
                            .unwrap_or_default();
                    }
                }
            }
        }
        let old_coins = self.wallet.as_ref().map(|w| w.coins);
        self.wallet = fresh;
        if self.account_preview || self.screenshot.is_some() {
            return false;
        }
        let Some(w) = self.wallet.clone() else {
            return false;
        };
        let changed = self.bank.apply_wallet(&w, now_unix(), source);
        let coins_changed = old_coins != Some(w.coins);
        if changed {
            let _ = self.bank.save();
            let _ = coins_changed;
        }
        changed
    }

    /// Merges external MiBucks events (GRAM Tracker Block Blast rewards) into
    /// the ledger and persists them.
    fn merge_bank_events(&mut self, account_id: &str, events: Vec<wallet::LedgerEntry>) -> bool {
        if self.account_preview || self.screenshot.is_some() || events.is_empty() {
            return false;
        }
        let wallet = self.wallet.clone();
        if self.bank.merge_events(account_id, wallet.as_ref(), events) {
            let _ = self.bank.save();
            true
        } else {
            false
        }
    }

    pub fn is_signed_in(&self) -> bool {
        self.account.is_some() && self.sign_in.is_none()
    }

    pub fn navigate_to(&mut self, page: Page, ctx: &Context, _click: Option<Pos2>) {
        if matches!(page, Page::MiBucks | Page::Friends) && !self.is_signed_in() {
            // MiBucks and Friends are account-bound (synced through TheButcherID).
            if self.page != Page::Account {
                self.navigate_to(Page::Account, ctx, None);
            }
            return;
        }
        if self.page == page {
            return;
        }
        // Leaving a text field focused would otherwise swallow numeric hotkeys.
        if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        ctx.memory_mut(|m| m.stop_text_input());
        self.bg_from_home = self.page == Page::Home;
        self.page_dir = if page.index() > self.page.index() { 1.0 } else { -1.0 };
        self.page = page;
        self.page_anim = 0.0;
        if page == Page::MiBucks {
            #[cfg(windows)]
            {
                if let Some(webview) = self.mibucks_embed.webview.as_ref() {
                    webview.reload();
                } else {
                    self.mibucks_embed.pending_ticket = self.mibucks_embed.ticket.is_none()
                        && self.mibucks_embed.error.is_none()
                        && !self.mibucks_embed.failed;
                }
            }
        }
        if page == Page::Friends {
            self.friends_poll_at = Instant::now() - Duration::from_secs(60);
            if self.chat_embed.ticket.is_none()
                && self.chat_embed.error.is_none()
                && !self.chat_embed.failed
                && self.chat_embed.webview.is_none()
            {
                self.chat_embed.pending_ticket = true;
            }
        } else {
            self.play_picker_open = false;
        }
        if matches!(page, Page::Account | Page::MiBucks)
            && self.account.is_some()
            && self.sign_in.is_none()
            && !self.account_preview
        {
            // Refresh profile/card, progress and MiBucks activity from TheButcherID.
            self.start_progress_sync(ProgressOp::AutoLink, ctx);
        }
        ctx.request_repaint();
    }

    // -----------------------------------------------------------------------
    // Launching the game
    // -----------------------------------------------------------------------

    /// Powerful fireworks burst for the "Запустить" button: four shockwave rings,
    /// 204 coloured sparks and a brief pink flash over the backdrop.
    fn spawn_launch_effect(&mut self, pos: Pos2) {
        let seed1 = self.next_seed();
        let seed2 = self.next_seed();
        let seed3 = self.next_seed();
        let seed4 = self.next_seed();
        fx::spawn_ripple(&mut self.ripples, pos, WHITE, 160.0, 0.36, 4.4);
        fx::spawn_ripple(&mut self.ripples, pos, GAME_ACCENT_SOFT, 250.0, 0.50, 3.8);
        fx::spawn_ripple(&mut self.ripples, pos, GOLD_BRIGHT, 370.0, 0.70, 3.2);
        fx::spawn_ripple(&mut self.ripples, pos, GAME_ACCENT, 520.0, 0.92, 2.8);
        fx::spawn_burst(&mut self.sparks, pos, GAME_ACCENT_SOFT, 72, 1100.0, seed1);
        fx::spawn_burst(&mut self.sparks, pos, GOLD_BRIGHT, 54, 880.0, seed2);
        fx::spawn_burst(&mut self.sparks, pos, WHITE, 42, 1320.0, seed3);
        fx::spawn_burst(&mut self.sparks, pos, GAME_ACCENT, 36, 720.0, seed4);
        self.launch_flash = 1.0;
    }

    pub fn start_game(&mut self, ctx: &Context, click_pos: Option<Pos2>) {
        self.start_game_inner(ctx, click_pos, true);
    }

    /// Starts the game from a desktop shortcut (`--launch`). If the user is
    /// signed out, opens the Account page and continues automatically after
    /// sign-in.
    fn poll_auto_launch(&mut self, ctx: &Context) {
        if !self.auto_launch_pending || self.screenshot.is_some() {
            return;
        }
        if self.sign_in.is_some() {
            return;
        }
        if !self.is_signed_in() {
            if !self.auto_launch_reminded {
                self.auto_launch_reminded = true;
                self.toast(
                    ToastKind::Info,
                    "Войдите в аккаунт, чтобы запустить MiStrike".to_owned(),
                );
                self.navigate_to(Page::Account, ctx, None);
            }
            return;
        }
        self.auto_launch_pending = false;
        self.start_game_inner(ctx, None, false);
        ctx.request_repaint();
    }

    fn start_game_inner(&mut self, ctx: &Context, click_pos: Option<Pos2>, prefer_update: bool) {
        if self.launch_state() != UiLaunchState::Idle || self.download.is_some() {
            return;
        }
        if self.screenshot.is_some() {
            return;
        }
        if !self.check.is_valid() {
            // No game installed yet: ask where to install it, then download.
            self.begin_install(ctx);
            return;
        }
        if prefer_update && self.available_update.is_some() {
            // A newer version was found by the automatic check: the primary
            // button became «Обновить».
            self.start_available_update(ctx);
            return;
        }

        let args = match settings::split_args(&self.settings.launch_args) {
            Ok(a) => a,
            Err(e) => {
                self.launch_args_error = Some(e.clone());
                self.toast(ToastKind::Error, "Не удалось запустить игру. Проверьте настройки.".to_owned());
                self.navigate_to(Page::Settings, ctx, None);
                return;
            }
        };

        let coop = self
            .pending_coop_launch
            .take()
            .or_else(|| self.team_launch_intent());
        let mut args = args;
        if let Some(launch) = &coop {
            if launch.host {
                args.push("-tb-coop-host".to_owned());
            } else if !launch.code.trim().is_empty() {
                args.push("-tb-coop-join".to_owned());
                args.push(launch.code.trim().to_owned());
            }
        }

        // A new game process must not replay an old friends command.
        let _ = std::fs::remove_file(friends::coop_command_path());
        let exe = PathBuf::from(settings::clean_path(&self.settings.game_path));
        let working_dir = exe.parent().map(|p| p.to_path_buf());
        let mut cmd = Command::new(&exe);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(dir) = working_dir {
            if dir.is_dir() {
                cmd.current_dir(dir);
            }
        }

        let pos = click_pos.unwrap_or_else(|| hero_primary_button_rect().center());

        match cmd.spawn() {
            Ok(mut child) => {
                let started = Instant::now();
                let (tx, rx) = mpsc::channel::<ExitInfo>();
                let ctx_bg = ctx.clone();
                std::thread::spawn(move || {
                    let result = child.wait();
                    let code = result.ok().and_then(|s| s.code());
                    let _ = tx.send(ExitInfo {
                        code,
                        duration: started.elapsed(),
                    });
                    ctx_bg.request_repaint();
                });

                self.running = Some(RunningGame { started_at: started });
                self.exit_rx = Some(rx);
                self.after_spawn = Some(AfterSpawn {
                    at: Instant::now(),
                    mode: self.settings.after_launch,
                    fired: false,
                });
                self.last_exit = None;
                self.minimized_for_game = false;
                self.flash = 1.0;
                self.game_start_ts = Some(now_unix());

                // Powerful launch burst: plays only when the "Запустить" button is clicked.
                if click_pos.is_some() {
                    self.spawn_launch_effect(pos);
                }
            }
            Err(_) => {
                self.toast(ToastKind::Error, "Не удалось запустить игру. Попробуйте ещё раз.".to_owned());
            }
        }
    }

    fn poll_game_exit(&mut self, ctx: &Context) {
        let received = if let Some(rx) = &self.exit_rx {
            rx.try_recv().ok()
        } else {
            None
        };
        if let Some(info) = received {
            self.exit_rx = None;
            self.running = None;
            self.after_spawn = None;
            self.team_auto_join_code = None;
            let was_minimized = self.minimized_for_game;
            self.minimized_for_game = false;
            self.last_exit = Some(info.clone());
            self.flash = 0.9;
            if was_minimized {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            let dur = settings::format_duration(info.duration.as_secs());
            match info.code.unwrap_or(0) {
                0 => self.toast(ToastKind::Success, format!("Игра завершена · {dur}")),
                _code => self.toast(
                    ToastKind::Error,
                    format!("Игра завершилась с ошибкой · {dur}"),
                ),
            }
            // Pick up the wallet balance the game just wrote before uploading it.
            // Even a registry-only snapshot after game exit is real MiStrike
            // progress, so it must be attributed to MiStrike operations.
            let fresh = wallet::read_wallet();
            self.set_wallet(fresh, wallet::WalletSource::Game);
            // Save MiStrike progress to the signed-in account after every game session.
            if self.account.is_some() && self.sign_in.is_none() {
                self.start_progress_sync(ProgressOp::Upload, ctx);
            }
        }
    }

    fn poll_after_spawn(&mut self, ctx: &Context) {
        let action = if let Some(a) = &self.after_spawn {
            if !a.fired && self.running.is_some() && a.at.elapsed().as_secs_f32() >= HOLD_SECS {
                Some(a.mode)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(mode) = action {
            if let Some(a) = self.after_spawn.as_mut() {
                a.fired = true;
            }
            if self.screenshot.is_none() {
                match mode {
                    AfterLaunch::Minimize => {
                        self.minimized_for_game = true;
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                    }
                    AfterLaunch::Close => {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    AfterLaunch::Keep => {}
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // File / path actions
    // -----------------------------------------------------------------------

    pub fn pick_game_file(&mut self, ctx: &Context) {
        if self.screenshot.is_some() {
            return;
        }
        let current = PathBuf::from(settings::clean_path(&self.settings.game_path));
        let mut dialog = rfd::FileDialog::new()
            .set_title("Выберите файл игры MiStrike")
            .add_filter("Файл игры", &["exe"])
            .add_filter("Все файлы", &["*"]);
        if let Some(dir) = current.parent() {
            if dir.is_dir() {
                dialog = dialog.set_directory(dir);
            }
        }
        if let Some(name) = current.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy().to_string());
        }
        if let Some(picked) = dialog.pick_file() {
            let is_exe = picked
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false);
            if is_exe {
                self.settings.game_path = picked.display().to_string();
                self.on_settings_changed();
                if self.check.is_valid() {
                    self.toast(ToastKind::Success, "Файл игры выбран".to_owned());
                    self.flash = 0.45;
                } else {
                    let msg = self.check.help_text().to_owned();
                    self.toast(ToastKind::Error, msg);
                }
            } else {
                self.toast(
                    ToastKind::Error,
                    "Выберите файл игры MiStrike".to_owned(),
                );
            }
        }
        ctx.request_repaint();
    }

    pub fn recheck_game(&mut self, ctx: &Context, _click: Option<Pos2>) {
        self.check = PathCheck::check(&self.settings.game_path);
        match &self.check {
            PathCheck::Valid(_) => {
                self.toast(ToastKind::Success, "Файл игры в порядке".to_owned());
                self.flash = (self.flash + 0.4).min(1.0);
            }
            other => {
                let msg = other.help_text().to_owned();
                self.toast(ToastKind::Error, msg);
            }
        }
        ctx.request_repaint();
    }

    pub fn auto_find_game(&mut self, ctx: &Context, _click: Option<Pos2>) {
        if self.check.is_valid() {
            self.toast(ToastKind::Info, "Игра уже найдена".to_owned());
            return;
        }
        if let Some(found) = settings::auto_find_game(true) {
            self.settings.game_path = found.display().to_string();
            self.on_settings_changed();
            self.flash = 0.6;
            self.toast(ToastKind::Success, "Игра найдена".to_owned());
        } else {
            self.toast(
                ToastKind::Error,
                "Не удалось найти игру. Укажите путь вручную.".to_owned(),
            );
        }
        ctx.request_repaint();
    }

    pub fn reset_settings(&mut self, ctx: &Context, _click: Option<Pos2>) {
        self.settings = Settings::default();
        self.check = PathCheck::check(&self.settings.game_path);
        self.launch_args_error = None;
        self.settings_dirty = true;
        if self.screenshot.is_none() {
            match self.settings.save(&self.settings_path) {
                Ok(()) => {
                    self.settings_dirty = false;
                    self.last_saved_at = Some(Instant::now());
                    self.save_error = None;
                }
                Err(_) => {
                    self.save_error = Some("Не удалось сохранить настройки".to_owned());
                    self.toast(ToastKind::Error, "Не удалось сохранить настройки".to_owned());
                }
            }
        } else {
            self.settings_dirty = false;
        }
        if self.save_error.is_none() {
            self.toast(
                ToastKind::Info,
                "Настройки сброшены к значениям по умолчанию".to_owned(),
            );
        }
        self.flash = (self.flash + 0.3).min(1.0);
        ctx.request_repaint();
    }

    pub fn reset_game_path(&mut self, _click: Option<Pos2>) {
        self.settings.game_path = settings::default_game_path();
        self.on_settings_changed();
        if self.check.is_valid() {
            self.toast(
                ToastKind::Info,
                "Путь к игре сброшен на значение по умолчанию".to_owned(),
            );
        }
    }

    pub fn open_game_folder(&mut self, ctx: &Context, _click: Option<Pos2>) {
        let clean = settings::clean_path(&self.settings.game_path);
        let p = Path::new(&clean);
        let dir_opt = if p.is_dir() {
            Some(p.to_path_buf())
        } else {
            p.parent().map(|d| d.to_path_buf())
        };
        let Some(dir) = dir_opt.filter(|d| !d.as_os_str().is_empty() && d.exists()) else {
            self.toast(
                ToastKind::Error,
                "Папка с игрой не найдена. Проверьте путь в настройках.".to_owned(),
            );
            ctx.request_repaint();
            return;
        };
        if Command::new("explorer.exe").arg(&dir).spawn().is_err() {
            self.toast(ToastKind::Error, "Не удалось открыть папку".to_owned());
        }
        ctx.request_repaint();
    }

    pub fn open_settings_folder(&mut self, ctx: &Context, _click: Option<Pos2>) {
        let dir = settings::settings_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            self.toast(ToastKind::Error, "Не удалось открыть папку настроек".to_owned());
            ctx.request_repaint();
            return;
        }
        if Command::new("explorer.exe").arg(&dir).spawn().is_err() {
            self.toast(ToastKind::Error, "Не удалось открыть папку настроек".to_owned());
        }
        ctx.request_repaint();
    }

    // -----------------------------------------------------------------------
    // Game menu popup ("..." on Home) + maintenance actions
    // -----------------------------------------------------------------------

    pub fn open_game_menu(&mut self) {
        self.game_menu_open = true;
        self.game_menu_confirm = false;
    }

    pub fn close_game_menu(&mut self) {
        self.game_menu_open = false;
        self.game_menu_confirm = false;
    }

    /// Activates a popup-menu row clicked with the mouse.
    pub fn activate_game_menu_item(&mut self, index: usize, ctx: &Context) {
        if self.game_menu_confirm {
            match index {
                0 => self.delete_game(ctx),
                _ => {
                    self.game_menu_confirm = false;
                    ctx.request_repaint();
                }
            }
            return;
        }
        match index {
            0 => {
                self.close_game_menu();
                self.navigate_to(Page::Settings, ctx, None);
            }
            1 => self.game_menu_confirm = true,
            2 => self.create_desktop_shortcut(ctx),
            3 => self.check_updates(ctx),
            _ => self.start_restore(ctx),
        }
        ctx.request_repaint();
    }

    pub fn delete_game(&mut self, ctx: &Context) {
        let clean = settings::clean_path(&self.settings.game_path);
        let exe = Path::new(&clean);
        let dir_opt = exe
            .parent()
            .filter(|d| !d.as_os_str().is_empty() && d.parent().is_some())
            .map(|d| d.to_path_buf());
        self.close_game_menu();
        match dir_opt {
            Some(dir) if dir.is_dir() => match std::fs::remove_dir_all(&dir) {
                Ok(()) => {
                    game_update::clear_installed();
                    self.check = PathCheck::check(&self.settings.game_path);
                    self.toast(ToastKind::Success, "Игра удалена".to_owned());
                }
                Err(_) => self.toast(ToastKind::Error, "Не удалось удалить игру".to_owned()),
            },
            Some(_) => {
                self.check = PathCheck::check(&self.settings.game_path);
                self.toast(ToastKind::Info, "Папка с игрой уже удалена".to_owned());
            }
            None => self.toast(ToastKind::Error, "Не удалось найти папку с игрой".to_owned()),
        }
        ctx.request_repaint();
    }

    pub fn create_desktop_shortcut(&mut self, ctx: &Context) {
        self.create_shortcuts_with(ctx, true, false);
    }

    /// Creates MiStrike shortcuts on the desktop and/or in the Start menu.
    fn create_shortcuts_with(&mut self, ctx: &Context, desktop: bool, start_menu: bool) {
        let clean = settings::clean_path(&self.settings.game_path);
        if !Path::new(&clean).is_file() {
            self.close_game_menu();
            self.toast(
                ToastKind::Error,
                "Файл игры не найден — ярлык не создан".to_owned(),
            );
            ctx.request_repaint();
            return;
        }
        let launcher = match std::env::current_exe() {
            Ok(path) => path.display().to_string(),
            Err(_) => {
                self.close_game_menu();
                self.toast(ToastKind::Error, "Не удалось создать ярлык".to_owned());
                ctx.request_repaint();
                return;
            }
        };
        let script = r#"
$ErrorActionPreference = 'Stop'
$target = $env:THE_BUTCHER_SHORTCUT_TARGET
$ws = New-Object -ComObject WScript.Shell
function New-Lnk([string]$lnk) {
  $s = $ws.CreateShortcut($lnk)
  $s.TargetPath = $target
  $s.WorkingDirectory = Split-Path $target
  $s.IconLocation = $target + ',0'
  $s.Arguments = '--launch'
  $s.Save()
}
if ($env:THE_BUTCHER_SHORTCUT_DESKTOP -eq '1') {
  $desktop = $env:THE_BUTCHER_DESKTOP_DIR
  if ([string]::IsNullOrWhiteSpace($desktop)) { $desktop = [Environment]::GetFolderPath('Desktop') }
  New-Lnk (Join-Path $desktop 'MiStrike.lnk')
}
if ($env:THE_BUTCHER_SHORTCUT_START -eq '1') {
  $programs = $env:THE_BUTCHER_PROGRAMS_DIR
  if ([string]::IsNullOrWhiteSpace($programs)) { $programs = [Environment]::GetFolderPath('Programs') }
  $dir = Join-Path $programs 'TheButcherLauncher'
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  New-Lnk (Join-Path $dir 'MiStrike.lnk')
}
"#;
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("THE_BUTCHER_SHORTCUT_TARGET", &launcher)
        .env("THE_BUTCHER_SHORTCUT_DESKTOP", if desktop { "1" } else { "0" })
        .env("THE_BUTCHER_SHORTCUT_START", if start_menu { "1" } else { "0" })
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        if let Ok(desktop_dir) = std::env::var("THE_BUTCHER_DESKTOP_DIR") {
            cmd.env("THE_BUTCHER_DESKTOP_DIR", desktop_dir);
        }
        if let Ok(programs_dir) = std::env::var("THE_BUTCHER_PROGRAMS_DIR") {
            cmd.env("THE_BUTCHER_PROGRAMS_DIR", programs_dir);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let (working_toast, done_toast) = match (desktop, start_menu) {
            (true, true) => (
                "Создаю ярлыки…",
                "Ярлыки MiStrike добавлены: рабочий стол и меню «Пуск»",
            ),
            (false, true) => (
                "Создаю ярлык…",
                "Ярлык MiStrike добавлен в меню «Пуск»",
            ),
            _ => (
                "Создаю ярлык…",
                "Ярлык MiStrike добавлен на рабочий стол",
            ),
        };
        self.close_game_menu();
        match cmd.spawn() {
            Ok(mut child) => {
                let (tx, rx) = mpsc::channel();
                self.shortcut_rx = Some(rx);
                self.shortcut_done_toast = done_toast.to_owned();
                std::thread::spawn(move || {
                    let res = match child.wait() {
                        Ok(st) if st.success() => Ok(()),
                        Ok(st) => Err(format!("код {}", st.code().unwrap_or(-1))),
                        Err(e) => Err(e.to_string()),
                    };
                    let _ = tx.send(res);
                });
                self.toast(ToastKind::Info, working_toast.to_owned());
            }
            Err(_) => self.toast(ToastKind::Error, "Не удалось создать ярлык".to_owned()),
        }
        ctx.request_repaint();
    }

    /// Creates a desktop shortcut pointing to the launcher executable itself
    /// (`TheButcherLauncher.lnk`), requested from Settings.
    pub fn create_launcher_desktop_shortcut(&mut self, ctx: &Context) {
        if self.screenshot.is_some() {
            return;
        }
        let target = match std::env::current_exe() {
            Ok(path) => path.display().to_string(),
            Err(_) => {
                self.toast(ToastKind::Error, "Не удалось создать ярлык".to_owned());
                ctx.request_repaint();
                return;
            }
        };
        let script = r#"
$ErrorActionPreference = 'Stop'
$target = $env:THE_BUTCHER_SHORTCUT_TARGET
$desktop = $env:THE_BUTCHER_DESKTOP_DIR
if ([string]::IsNullOrWhiteSpace($desktop)) { $desktop = [Environment]::GetFolderPath('Desktop') }
$lnk = Join-Path $desktop 'TheButcherLauncher.lnk'
$ws = New-Object -ComObject WScript.Shell
$s = $ws.CreateShortcut($lnk)
$s.TargetPath = $target
$s.WorkingDirectory = Split-Path $target
$s.IconLocation = $target + ',0'
$s.Arguments = ''
$s.Description = 'TheButcherLauncher'
$s.Save()
"#;
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("THE_BUTCHER_SHORTCUT_TARGET", &target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        if let Ok(desktop_dir) = std::env::var("THE_BUTCHER_DESKTOP_DIR") {
            cmd.env("THE_BUTCHER_DESKTOP_DIR", desktop_dir);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        match cmd.spawn() {
            Ok(mut child) => {
                let (tx, rx) = mpsc::channel();
                self.shortcut_rx = Some(rx);
                self.shortcut_done_toast =
                    "Ярлык TheButcherLauncher добавлен на рабочий стол".to_owned();
                std::thread::spawn(move || {
                    let res = match child.wait() {
                        Ok(st) if st.success() => Ok(()),
                        Ok(st) => Err(format!("код {}", st.code().unwrap_or(-1))),
                        Err(e) => Err(e.to_string()),
                    };
                    let _ = tx.send(res);
                });
                self.toast(ToastKind::Info, "Создаю ярлык…".to_owned());
            }
            Err(_) => self.toast(ToastKind::Error, "Не удалось создать ярлык".to_owned()),
        }
        ctx.request_repaint();
    }

    pub fn check_updates(&mut self, ctx: &Context) {
        self.close_game_menu();
        self.request_update_check(ctx, UpdateCheckKind::Manual);
    }

    /// Called by the Home primary button when the game is not installed:
    /// opens the in-app install dialog with the default folder
    /// `...\TheButcherLauncher\Library\MiStrike` already selected.
    pub fn begin_install(&mut self, ctx: &Context) {
        if self.screenshot.is_some() || self.download.is_some() {
            return;
        }
        let _ = std::fs::create_dir_all(settings::library_dir());
        self.install_dialog = Some(InstallDialog {
            install_dir: settings::preferred_game_dir(),
            desktop_shortcut: true,
            start_menu_shortcut: true,
        });
        ctx.request_repaint();
    }

    /// "Изменить" in the install dialog: opens the folder picker.
    pub fn choose_install_folder(&mut self, ctx: &Context) {
        let Some(current) = self.install_dialog.as_ref().map(|d| d.install_dir.clone()) else {
            return;
        };
        let _ = std::fs::create_dir_all(&current);
        let start = if current.is_dir() {
            current
        } else {
            settings::library_dir()
        };
        if let Some(picked) = rfd::FileDialog::new()
            .set_title("Выберите папку для установки MiStrike")
            .set_directory(&start)
            .pick_folder()
        {
            if let Some(dialog) = self.install_dialog.as_mut() {
                dialog.install_dir = settings::install_dir_from_pick(&picked);
            }
        }
        ctx.request_repaint();
    }

    /// "Начать установку" in the install dialog.
    pub fn start_install(&mut self, ctx: &Context) {
        let Some(dialog) = self.install_dialog.take() else {
            return;
        };
        let install_dir = dialog.install_dir;
        if std::fs::create_dir_all(&install_dir).is_err() {
            self.toast(
                ToastKind::Error,
                "Не удалось начать установку. Выберите другую папку.".to_owned(),
            );
            ctx.request_repaint();
            return;
        }
        self.pending_desktop_shortcut = dialog.desktop_shortcut;
        self.pending_start_menu_shortcut = dialog.start_menu_shortcut;
        self.settings.game_path = install_dir.join("MiStrike.exe").display().to_string();
        self.settings_dirty = true;
        self.settings_changed_at = Some(Instant::now());
        self.check = PathCheck::check(&self.settings.game_path);
        self.available_update = None;
        self.request_update_check(ctx, UpdateCheckKind::Install);
    }

    /// Starts downloading/installing the update found by the periodic check.
    pub fn start_available_update(&mut self, ctx: &Context) {
        if self.download.is_some() {
            return;
        }
        if let Some(manifest) = self.available_update.clone() {
            self.start_download(manifest, ctx);
        } else if self.update_check_rx.is_none() {
            self.request_update_check(ctx, UpdateCheckKind::Manual);
        }
    }

    /// Startup + every 5 seconds: fetch update.json and mark newer versions as
    /// available (the primary button then shows «Обновить»).
    fn maybe_auto_check_updates(&mut self, ctx: &Context) {
        if self.screenshot.is_some() || self.download.is_some() || self.update_check_rx.is_some() {
            return;
        }
        let due = self
            .last_update_check
            .map(|t| t.elapsed() >= Duration::from_secs(5))
            .unwrap_or(true);
        if due {
            self.request_update_check(ctx, UpdateCheckKind::Passive);
        }
    }

    fn game_install_dir(&self) -> PathBuf {
        let clean = settings::clean_path(&self.settings.game_path);
        let p = Path::new(&clean);
        match p.parent().filter(|d| !d.as_os_str().is_empty()) {
            Some(d) => d.to_path_buf(),
            None => settings::preferred_game_dir(),
        }
    }

    /// Checks update.json (GitHub). Passive/Manual checks only mark an update
    /// as available (`available_update`) so the Home button becomes «Обновить»;
    /// `Install` checks start downloading the manifest right away.
    pub fn request_update_check(&mut self, ctx: &Context, kind: UpdateCheckKind) {
        if self.screenshot.is_some() {
            return;
        }
        let announce = kind != UpdateCheckKind::Passive;
        if self.download.is_some() {
            if announce {
                self.toast(ToastKind::Info, "Загрузка уже идёт…".to_owned());
                ctx.request_repaint();
            }
            return;
        }
        if self.update_check_rx.is_some() {
            if kind == UpdateCheckKind::Install
                || (kind == UpdateCheckKind::Manual
                    && self.update_check_kind == UpdateCheckKind::Passive)
            {
                self.update_check_kind = kind;
            }
            if announce {
                self.toast(ToastKind::Info, "Проверка обновлений уже идёт…".to_owned());
                ctx.request_repaint();
            }
            return;
        }
        self.update_check_kind = kind;
        self.last_update_check = Some(Instant::now());
        if self.settings.game_path.trim().is_empty() {
            self.settings.game_path = settings::default_game_path();
            self.on_settings_changed();
        }
        self.update_check_rx = Some(game_update::fetch_manifest_async());
        if announce {
            self.toast(ToastKind::Info, "Проверка обновлений…".to_owned());
            ctx.request_repaint();
        }
    }

    fn handle_manifest(&mut self, manifest: game_update::GameManifest, ctx: &Context) {
        self.latest_manifest = Some(manifest.clone());
        let kind = self.update_check_kind;
        let valid = self.check.is_valid();
        let local = game_update::installed_version();
        let remote = manifest.clean_version();
        let newer = local.is_empty()
            || game_update::compare_versions(&remote, &local) == std::cmp::Ordering::Greater;

        match kind {
            UpdateCheckKind::Install => {
                if !manifest.has_source() {
                    self.toast(
                        ToastKind::Error,
                        "Не удалось подготовить загрузку. Попробуйте позже.".to_owned(),
                    );
                    return;
                }
                self.available_update = None;
                self.start_download(manifest, ctx);
            }
            UpdateCheckKind::Passive | UpdateCheckKind::Manual => {
                if valid && newer && manifest.has_source() {
                    self.available_update = Some(manifest);
                    if kind == UpdateCheckKind::Manual {
                        self.toast(
                            ToastKind::Info,
                            "Доступно обновление MiStrike — нажмите «Обновить»".to_owned(),
                        );
                    }
                } else {
                    self.available_update = None;
                    if kind == UpdateCheckKind::Manual {
                        if !valid {
                            self.toast(
                                ToastKind::Info,
                                "Игра не установлена — нажмите «Установить игру»".to_owned(),
                            );
                        } else if !newer {
                            self.toast(
                                ToastKind::Success,
                                "Установлена актуальная версия".to_owned(),
                            );
                        } else {
                            self.toast(
                                ToastKind::Error,
                                "Не удалось подготовить загрузку. Попробуйте позже.".to_owned(),
                            );
                        }
                    }
                }
            }
        }
        ctx.request_repaint();
    }

    fn start_download(&mut self, manifest: game_update::GameManifest, ctx: &Context) {
        let game_dir = self.game_install_dir();
        let temp_dir = settings::settings_dir().join("cache");
        let _ = std::fs::create_dir_all(&temp_dir);
        let temp_path = temp_dir.join(format!("dl-{}", manifest.file_name()));
        let _ = std::fs::remove_file(&temp_path);
        let total = manifest.size;
        let rx = game_update::download_async(manifest.clone(), temp_path.clone());
        self.download = Some(DownloadTask {
            manifest,
            phase: DownloadPhase::Downloading,
            temp_path,
            game_dir,
            received: 0,
            total,
            rx_download: Some(rx),
            rx_extract: None,
            last_bytes: 0,
            last_time: Instant::now(),
            speed_bps: 0.0,
        });
        self.toast(ToastKind::Info, "Загрузка MiStrike…".to_owned());
        ctx.request_repaint();
    }

    fn poll_download(&mut self, ctx: &Context) {
        if let Some(rx) = self.update_check_rx.take() {
            match rx.try_recv() {
                Ok(Ok(m)) => self.handle_manifest(m, ctx),
                Ok(Err(_)) => {
                    let kind = self.update_check_kind;
                    if kind != UpdateCheckKind::Passive {
                        self.toast(ToastKind::Error, "Не удалось проверить обновления. Попробуйте позже.".to_owned());
                    }
                }
                Err(mpsc::TryRecvError::Empty) => self.update_check_rx = Some(rx),
                Err(mpsc::TryRecvError::Disconnected) => {
                    let kind = self.update_check_kind;
                    if kind != UpdateCheckKind::Passive {
                        self.toast(
                            ToastKind::Error,
                            "Не удалось проверить обновления".to_owned(),
                        );
                    }
                }
            }
        }
        if self.download.is_none() {
            return;
        }
        let mut start_extract: Option<(PathBuf, PathBuf)> = None;
        let mut fail: Option<String> = None;
        let mut finished = false;
        {
            let Some(dl) = self.download.as_mut() else { return; };
            if dl.rx_download.is_none() && dl.rx_extract.is_none() {
                return;
            }
            match dl.phase {
                DownloadPhase::Downloading => {
                    let n = std::fs::metadata(&dl.temp_path).map(|m| m.len()).unwrap_or(0);
                    dl.received = n;
                    let now = Instant::now();
                    let dt = now.duration_since(dl.last_time).as_secs_f32();
                    if dt >= 0.25 {
                        let inst = (n.saturating_sub(dl.last_bytes)) as f32 / dt;
                        dl.speed_bps = if dl.speed_bps <= 0.0 {
                            inst
                        } else {
                            dl.speed_bps * 0.65 + inst * 0.35
                        };
                        dl.last_bytes = n;
                        dl.last_time = now;
                    }
                    if let Some(rx) = &dl.rx_download {
                        match rx.try_recv() {
                            Ok(Ok(path)) => start_extract = Some((path, dl.game_dir.clone())),
                            Ok(Err(e)) => fail = Some(e),
                            Err(mpsc::TryRecvError::Empty) => {}
                            Err(mpsc::TryRecvError::Disconnected) => {
                                fail = Some("загрузка прервана".to_owned())
                            }
                        }
                    }
                }
                DownloadPhase::Extracting => {
                    if let Some(rx) = &dl.rx_extract {
                        match rx.try_recv() {
                            Ok(Ok(())) => finished = true,
                            Ok(Err(e)) => fail = Some(e),
                            Err(mpsc::TryRecvError::Empty) => {}
                            Err(mpsc::TryRecvError::Disconnected) => {
                                fail = Some("распаковка прервана".to_owned())
                            }
                        }
                    }
                }
            }
        }
        if let Some((archive, game_dir)) = start_extract {
            let rx = game_update::extract_async(archive, game_dir);
            if let Some(dl) = self.download.as_mut() {
                dl.phase = DownloadPhase::Extracting;
                dl.rx_download = None;
                dl.rx_extract = Some(rx);
                if dl.total == 0 {
                    dl.total = dl.received;
                }
            }
            ctx.request_repaint();
        }
        if fail.is_some() {
            if let Some(dl) = self.download.take() {
                let _ = std::fs::remove_file(&dl.temp_path);
            }
            self.toast(ToastKind::Error, "Не удалось загрузить игру. Проверьте подключение к интернету и попробуйте ещё раз.".to_owned());
            ctx.request_repaint();
        } else if finished {
            if let Some(dl) = self.download.take() {
                let version = dl.manifest.clean_version();
                let _ = std::fs::remove_file(&dl.temp_path);
                let clean = settings::clean_path(&self.settings.game_path);
                if !Path::new(&clean).is_file() {
                    let candidate = dl.game_dir.join("MiStrike.exe");
                    if candidate.is_file() {
                        self.settings.game_path = candidate.display().to_string();
                    }
                }
                self.available_update = None;
                self.last_update_check = Some(Instant::now());
                let _ = game_update::save_installed(&game_update::InstalledGame {
                    version: version.clone(),
                });
                self.settings_dirty = true;
                self.settings_changed_at = Some(Instant::now());
                self.check = PathCheck::check(&self.settings.game_path);
                // Rebuild the restore backup for the newly installed version.
                self.backup_force = true;
                self.backup_for = None;
                self.kick_backup();
                let desktop_shortcut = self.pending_desktop_shortcut;
                let start_menu_shortcut = self.pending_start_menu_shortcut;
                self.pending_desktop_shortcut = false;
                self.pending_start_menu_shortcut = false;
                if desktop_shortcut || start_menu_shortcut {
                    self.create_shortcuts_with(ctx, desktop_shortcut, start_menu_shortcut);
                }
                self.flash = 0.6;
                self.toast(ToastKind::Success, "MiStrike установлена".to_owned());
                crate::platform::notify(
                    "MiStrike установлена",
                    "Игра готова — можно запускать MiStrike",
                );
            }
            ctx.request_repaint();
        } else {
            ctx.request_repaint();
        }
    }

    pub fn start_restore(&mut self, ctx: &Context) {
        self.close_game_menu();
        let Some(dir) = game_dir_of(&self.settings.game_path) else {
            self.toast(
                ToastKind::Error,
                "Папка игры не найдена — восстановление недоступно".to_owned(),
            );
            ctx.request_repaint();
            return;
        };
        if self.restore_rx.is_some() {
            self.toast(ToastKind::Info, "Восстановление уже выполняется…".to_owned());
            ctx.request_repaint();
            return;
        }
        self.restore_rx = Some(game_backup::restore_async(dir));
        self.toast(ToastKind::Info, "Восстановление файлов игры…".to_owned());
        ctx.request_repaint();
    }

    fn kick_backup(&mut self) {
        if self.screenshot.is_some() || self.demo_mode != DemoMode::None {
            return;
        }
        if std::env::var_os("THE_BUTCHER_NO_BACKUP").is_some() {
            return;
        }
        if self.backup_rx.is_some() {
            return;
        }
        let Some(dir) = game_dir_of(&self.settings.game_path) else {
            return;
        };
        let key = dir.display().to_string();
        if self.backup_for.as_deref() == Some(key.as_str()) {
            return;
        }
        let force = self.backup_force;
        self.backup_force = false;
        self.backup_for = Some(key);
        self.backup_rx = Some(game_backup::ensure_backup_async(dir, force));
    }

    fn poll_maintenance(&mut self) {
        if let Some(rx) = self.backup_rx.take() {
            match rx.try_recv() {
                Ok(Ok(())) => {}
                Ok(Err(_)) => self.toast(ToastKind::Error, "Не удалось подготовить восстановление игры.".to_owned()),
                Err(mpsc::TryRecvError::Empty) => self.backup_rx = Some(rx),
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
        }
        if self.backup_rx.is_none() && self.download.is_none() {
            if let Some(dir) = game_dir_of(&self.settings.game_path) {
                let key = dir.display().to_string();
                if self.backup_for.as_deref() != Some(key.as_str()) {
                    self.kick_backup();
                }
            }
        }
        if let Some(rx) = self.shortcut_rx.take() {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    let msg = if self.shortcut_done_toast.is_empty() {
                        "Ярлык MiStrike создан".to_owned()
                    } else {
                        std::mem::take(&mut self.shortcut_done_toast)
                    };
                    self.toast(ToastKind::Success, msg);
                }
                Ok(Err(_)) => {
                    self.shortcut_done_toast.clear();
                    self.toast(ToastKind::Error, "Не удалось создать ярлык".to_owned());
                }
                Err(mpsc::TryRecvError::Empty) => self.shortcut_rx = Some(rx),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.shortcut_done_toast.clear();
                }
            }
        }
        if let Some(rx) = self.restore_rx.take() {
            match rx.try_recv() {
                Ok(Ok(report)) => {
                    let text = if report.restored == 0 {
                        "Все файлы игры в порядке".to_owned()
                    } else {
                        "Игра восстановлена".to_owned()
                    };
                    self.toast(ToastKind::Success, text);
                }
                Ok(Err(_)) => self.toast(ToastKind::Error, "Не удалось восстановить игру. Попробуйте ещё раз.".to_owned()),
                Err(mpsc::TryRecvError::Empty) => self.restore_rx = Some(rx),
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
        }
    }

    pub fn on_settings_changed(&mut self) {
        self.check = PathCheck::check(&self.settings.game_path);
        self.launch_args_error = settings::split_args(&self.settings.launch_args).err();
        self.kick_backup();
        if self.screenshot.is_none() {
            self.settings_dirty = true;
            self.settings_changed_at = Some(Instant::now());
            self.save_error = None;
        }
    }

    fn autosave(&mut self) {
        if self.screenshot.is_some() || !self.settings_dirty {
            return;
        }
        let due = self
            .settings_changed_at
            .map(|t| t.elapsed() >= Duration::from_millis(350))
            .unwrap_or(true);
        if !due {
            return;
        }
        self.settings_dirty = false;
        match self.settings.save(&self.settings_path) {
            Ok(()) => {
                self.last_saved_at = Some(Instant::now());
                self.save_error = None;
            }
            Err(_) => {
                self.save_error = Some("Не удалось сохранить настройки".to_owned());
                self.toast(ToastKind::Error, "Не удалось сохранить настройки".to_owned());
            }
        }
    }

    // -----------------------------------------------------------------------
    // Account sign-in (Google / Telegram)
    // -----------------------------------------------------------------------

    fn poll_account(&mut self, ctx: &Context) {
        let Some(task) = self.sign_in.as_mut() else {
            return;
        };
        let mut finished: Option<Result<AccountProfile, String>> = None;
        loop {
            match task.rx.try_recv() {
                Ok(SignInEvent::Phase(phase)) => task.phase = phase,
                Ok(SignInEvent::Done(profile)) => {
                    finished = Some(Ok(profile));
                    break;
                }
                Ok(SignInEvent::Failed(err)) => {
                    finished = Some(Err(err));
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    finished = Some(Err(
                        "Не удалось завершить вход. Попробуйте снова.".to_owned(),
                    ));
                    break;
                }
            }
        }
        let Some(result) = finished else {
            return;
        };
        self.sign_in = None;
        match result {
            Ok(profile) => {
                if !self.account_preview {
                    if account::save_profile(&profile).is_err() {
                        self.toast(
                            ToastKind::Error,
                            "Не удалось сохранить данные аккаунта".to_owned(),
                        );
                    }
                }
                let provider = profile.provider.title();
                self.account = Some(profile);
                self.account_error = None;
                self.account_setup_saved = false;
                self.progress_state = ProgressState::Idle;
                self.progress_rx = None;
                self.progress_owner.clear();
                cloud::clear_token_cache();
                self.reset_mibucks_embed();
                self.reset_friends_account_state();
                self.toast(ToastKind::Success, format!("Вы вошли через {provider}"));
                self.start_progress_sync(ProgressOp::AutoLink, ctx);
            }
            Err(err) => {
                let msg = friendly_account_error(&err);
                self.account_error = Some(msg.clone());
                self.toast(ToastKind::Error, msg);
            }
        }
    }

    /// Единый вход: открывает браузер с TheButcherID; после подтверждения
    /// лаунчер получает профиль и токены для облачной синхронизации.
    pub fn start_thebutcher_sign_in(&mut self, _ctx: &Context) {
        if self.sign_in.is_some() {
            return;
        }
        self.account_error = None;
        self.progress_rx = None;
        self.progress_state = ProgressState::Idle;
        self.progress_owner.clear();
        match account::start_thebutcher_sign_in() {
            Ok(task) => {
                self.sign_in = Some(task);
            }
            Err(err) => {
                self.account_error = Some(friendly_account_error(&err));
            }
        }
    }

    pub fn start_account_sign_in(&mut self, provider: Provider, _ctx: &Context) {
        if self.sign_in.is_some() {
            return;
        }
        self.account_error = None;
        self.progress_rx = None;
        self.progress_state = ProgressState::Idle;
        self.progress_owner.clear();
        let cfg = self.account_config.normalized();
        match account::start_sign_in(provider, &cfg) {
            Ok(task) => {
                self.sign_in = Some(task);
            }
            Err(err) => {
                // Google OAuth is built in; only Telegram needs local settings.
                let missing = provider == Provider::Telegram && !cfg.telegram_ready();
                if missing {
                    self.account_setup_open = true;
                }
                let msg = friendly_account_error(&err);
                self.account_error = Some(msg.clone());
                self.toast(ToastKind::Error, msg);
            }
        }
    }

    pub fn cancel_account_sign_in(&mut self) {
        if let Some(task) = self.sign_in.take() {
            task.cancel();
            self.account_error = None;
            self.toast(ToastKind::Info, "Вход отменён".to_owned());
        }
    }

    pub fn reopen_sign_in_browser(&mut self) {
        let Some(task) = &self.sign_in else {
            return;
        };
        if account::open_browser(&task.auth_url).is_err() {
            let msg = "Не удалось открыть браузер. Попробуйте ещё раз.".to_owned();
            self.account_error = Some(msg.clone());
            self.toast(ToastKind::Error, msg);
        }
    }

    pub fn sign_out_account(&mut self) {
        if !self.account_preview {
            if let Some(profile) = self.account.as_ref() {
                account::revoke_on_sign_out(profile);
            }
            account::clear_profile();
        }
        self.account = None;
        self.account_error = None;
        self.account_setup_saved = false;
        self.progress_state = ProgressState::Idle;
        self.progress_rx = None;
        self.progress_owner.clear();
        cloud::clear_token_cache();
        self.reset_mibucks_embed();
        self.reset_friends_account_state();
        if matches!(self.page, Page::MiBucks | Page::Friends) {
            self.page = Page::Account;
            self.page_anim = 0.0;
            self.bg_from_home = false;
        }
        self.toast(ToastKind::Info, "Вы вышли из аккаунта".to_owned());
    }

    // -----------------------------------------------------------------------
    // Account progress & profile sync (TheButcherID cloud)
    // -----------------------------------------------------------------------

    pub fn start_progress_sync(&mut self, op: ProgressOp, ctx: &Context) {
        if self.account_preview || self.screenshot.is_some() {
            return;
        }
        if self.progress_rx.is_some() || self.sign_in.is_some() {
            return;
        }
        let Some(profile) = self.account.clone() else {
            return;
        };
        let settings_ts = std::fs::metadata(&self.settings_path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let want_embed = op == ProgressOp::AutoLink && self.mibucks_embed.pending_ticket;
        if want_embed {
            self.mibucks_embed.pending_ticket = false;
        }
        let owner = profile.id.clone();
        let settings_snapshot = self.settings.clone();
        self.progress_state = ProgressState::Busy(op);
        let (tx, rx) = mpsc::channel();
        self.progress_rx = Some(rx);
        self.progress_owner = owner;
        let ctx_bg = ctx.clone();
        std::thread::spawn(move || {
            let outcome = run_progress_sync(profile, op, settings_snapshot, settings_ts, want_embed);
            let _ = tx.send(outcome);
            ctx_bg.request_repaint();
        });
    }

    fn poll_progress(&mut self) {
        let Some(rx) = &self.progress_rx else {
            return;
        };
        let received = match rx.try_recv() {
            Ok(value) => Some(value),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                "Синхронизация с TheButcherID неожиданно прервалась.".to_owned(),
            )),
        };
        let Some(result) = received else {
            return;
        };
        self.progress_rx = None;
        let owner = std::mem::take(&mut self.progress_owner);
        let same_account = self
            .account
            .as_ref()
            .map(|p| p.id == owner)
            .unwrap_or(false);
        if !same_account {
            return;
        }
        match result {
            Ok(outcome) => {
                let mut save_error: Option<String> = None;
                let ProgressOutcome {
                    profile: mut incoming_profile,
                    result: sync_result,
                    synced_settings,
                    wallet: fresh_wallet,
                    wallet_source,
                    bank_events,
                    embed_ticket,
                } = outcome;
                cloud::sync_profile_tokens(&mut incoming_profile);
                self.set_wallet(fresh_wallet, wallet_source);
                self.merge_bank_events(&incoming_profile.id, bank_events);
                if let Some(ticket_result) = embed_ticket {
                    if self.page == Page::MiBucks
                        && self.mibucks_embed.ticket.is_none()
                        && !self.mibucks_embed.shown
                    {
                        match ticket_result {
                            Ok(ticket) => {
                                self.mibucks_embed.ticket = Some(ticket);
                                self.mibucks_embed.error = None;
                            }
                            Err(err) => self.mibucks_embed.error = Some(err),
                        }
                    }
                }
                if let Some(profile) = self.account.as_mut() {
                    let changed = profile.access_token != incoming_profile.access_token
                        || profile.refresh_token != incoming_profile.refresh_token
                        || profile.access_expires_at != incoming_profile.access_expires_at
                        || profile.name != incoming_profile.name
                        || profile.username != incoming_profile.username
                        || profile.email != incoming_profile.email
                        || profile.avatar_gradient != incoming_profile.avatar_gradient
                        || profile.avatar_url != incoming_profile.avatar_url
                        || profile.profile_card != incoming_profile.profile_card
                        || profile.linked_providers != incoming_profile.linked_providers;
                    *profile = incoming_profile;
                    if changed && !self.account_preview {
                        if account::save_profile(profile).is_err() {
                            save_error = Some("Не удалось сохранить данные аккаунта".to_owned());
                        }
                    }
                }
                if let Some(err) = save_error {
                    self.toast(ToastKind::Error, err);
                }
                let succeeded = sync_result.is_ok();
                if let Some(synced) = synced_settings {
                    if succeeded {
                        self.apply_cloud_settings(&synced);
                    }
                }
                match sync_result {
                    Ok(SyncResultKind::Uploaded { at }) => {
                        self.progress_state = ProgressState::Synced {
                            at,
                            kind: SyncDisplay::Uploaded,
                        };
                        self.toast(
                            ToastKind::Success,
                            "Прогресс сохранён в аккаунт".to_owned(),
                        );
                    }
                    Ok(SyncResultKind::Downloaded { at, .. }) => {
                        self.progress_state = ProgressState::Synced {
                            at,
                            kind: SyncDisplay::Downloaded,
                        };
                        self.toast(
                            ToastKind::Success,
                            "Прогресс загружен из аккаунта".to_owned(),
                        );
                    }
                    Ok(SyncResultKind::InSync { at }) => {
                        self.progress_state = ProgressState::Synced {
                            at,
                            kind: SyncDisplay::InSync,
                        };
                    }
                    Ok(SyncResultKind::Empty) => {
                        self.progress_state = ProgressState::Idle;
                    }
                    Err(_) => {
                        let msg = "Не удалось синхронизировать прогресс. Попробуйте позже.".to_owned();
                        self.progress_state = ProgressState::Error(msg.clone());
                        self.toast(ToastKind::Error, msg);
                    }
                }
            }
            Err(_) => {
                let msg = "Не удалось синхронизировать прогресс. Попробуйте позже.".to_owned();
                self.progress_state = ProgressState::Error(msg.clone());
                self.toast(ToastKind::Error, msg);
            }
        }
    }

    /// Returns a cached TheButcherID avatar texture for the resolved URL.
    pub fn avatar_texture(&self, url: &str) -> Option<(egui::TextureHandle, f32)> {
        let url = url.trim();
        if url.is_empty() {
            return None;
        }
        self.avatar_textures
            .get(url)
            .map(|cached| (cached.texture.clone(), cached.aspect))
    }

    /// Loads avatar photos for the account and current team in the background.
    /// While a photo is loading (or if it fails) the UI draws the gradient initials.
    fn poll_avatars(&mut self, ctx: &Context) {
        while let Ok((url, result)) = self.avatar_rx.try_recv() {
            self.avatar_loading.remove(&url);
            match result {
                Ok(image) if image.width > 0 && image.height > 0 => {
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(
                        [image.width, image.height],
                        &image.rgba,
                    );
                    let texture = ctx.load_texture(
                        format!("avatar:{}", url),
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );
                    let aspect = image.width as f32 / image.height as f32;
                    self.avatar_textures.insert(
                        url,
                        AvatarTexture { texture, aspect },
                    );
                }
                _ => {
                    self.avatar_failed.insert(url);
                }
            }
        }

        let mut wanted: Vec<String> = Vec::new();
        if let Some(account) = &self.account {
            let url = account.resolved_avatar_url();
            if !url.is_empty() {
                wanted.push(url);
            }
        }
        for member in self.friends.team_members() {
            let url = member.resolved_avatar_url();
            if !url.is_empty() && !wanted.iter().any(|u| u == &url) {
                wanted.push(url);
            }
        }
        for url in wanted {
            if self.avatar_textures.contains_key(&url)
                || self.avatar_loading.contains(&url)
                || self.avatar_failed.contains(&url)
            {
                continue;
            }
            self.avatar_loading.insert(url.clone());
            let tx = self.avatar_tx.clone();
            let ctx_bg = ctx.clone();
            std::thread::spawn(move || {
                let result = fetch_avatar_image(&url);
                let _ = tx.send((url, result));
                ctx_bg.request_repaint();
            });
        }
    }

    /// Applies portable launcher preferences received from the TheButcherID
    /// account. `game_path` stays local and is never overwritten.
    fn apply_cloud_settings(&mut self, synced: &cloud::SyncedSettings) {
        if self.screenshot.is_some() {
            return;
        }
        let mut changed = synced.apply_to(&mut self.settings);
        if settings::migrate_hotkeys(&mut self.settings.hotkeys) {
            changed = true;
        }
        if changed {
            self.launch_args_error = settings::split_args(&self.settings.launch_args).err();
            self.settings_dirty = false;
            match self.settings.save(&self.settings_path) {
                Ok(()) => {
                    self.last_saved_at = Some(Instant::now());
                    self.save_error = None;
                }
                Err(_) => {
                    self.save_error = Some("Не удалось сохранить настройки".to_owned());
                    self.toast(
                        ToastKind::Error,
                        "Не удалось сохранить настройки".to_owned(),
                    );
                }
            }
        }
    }

    /// Opens the TheButcherID website profile editor in the default browser.
    pub fn open_profile_editor(&mut self) {
        if account::open_browser(&account::thebutcherid_profile_url()).is_err() {
            let msg = "Не удалось открыть сайт в браузере.".to_owned();
            self.account_error = Some(msg.clone());
            self.toast(ToastKind::Error, msg);
        }
    }

    pub fn save_account_setup(&mut self) {
        let mut entered = self.account_setup.normalized();
        if entered.telegram_redirect_uri.is_empty() {
            entered.telegram_redirect_uri = account::TELEGRAM_CALLBACK_PAGE.to_owned();
        }
        self.account_setup = entered.clone();
        if !self.account_preview {
            if account::save_config(&entered).is_err() {
                self.toast(
                    ToastKind::Error,
                    "Не удалось сохранить настройки".to_owned(),
                );
                return;
            }
        }
        self.account_config = entered;
        self.account_setup_dirty = false;
        self.account_setup_saved = true;
        self.account_error = None;
        self.toast(ToastKind::Success, "Настройки входа сохранены".to_owned());
        if self.account_config.all_ready() {
            self.account_setup_open = false;
        }
    }

    // -----------------------------------------------------------------------
    // Discord Rich Presence sync
    // -----------------------------------------------------------------------

    fn sync_discord(&mut self) {
        let state = self.launch_state();
        let page = self.page;
        let valid = self.check.is_valid();
        let (activity_state, start_ts) = match state {
            UiLaunchState::Starting => (
                "Запускает MiStrike…".to_owned(),
                self.game_start_ts.unwrap_or(self.session_start_ts),
            ),
            UiLaunchState::Running => (
                "Играет в MiStrike".to_owned(),
                self.game_start_ts.unwrap_or(self.session_start_ts),
            ),
            UiLaunchState::Idle => {
                let text = match page {
                    Page::Home => {
                        if valid {
                            "Главная · готов к запуску"
                        } else {
                            "Главная · ищет игру"
                        }
                    }
                    Page::Settings => "Настройки · настраивает запуск",
                    Page::MiBucks => "MiBucks · TheButcherID",
                    Page::Friends => "Чаты · TheButcherID",
                    Page::Help => "Помощь · изучает лаунчер",
                    Page::Account => "Аккаунт · профиль TheButcher",
                };
                (text.to_owned(), self.session_start_ts)
            }
        };
        let presence = Presence {
            enabled: self.settings.discord_rpc,
            app_id: settings::discord_app_id(),
            details: "TheButcherLauncher".to_owned(),
            state: activity_state,
            start_ts,
        };
        self.discord.update(presence);
    }

    // -----------------------------------------------------------------------
    // Motion updates & hotkeys
    // -----------------------------------------------------------------------

    fn update_motion(&mut self, ctx: &Context) {
        self.pointer = ctx.input(|i| i.pointer.hover_pos());
        if let Some(pos) = self.pointer {
            let k = 1.0 - (-self.dt * 11.0).exp();
            self.pointer_smooth += (pos.to_vec2() - self.pointer_smooth) * k;
        }

        let target = if let Some(pos) = self.pointer {
            vec2(
                ((pos.x - WIN_W * 0.5) / (WIN_W * 0.5)).clamp(-1.0, 1.0),
                ((pos.y - WIN_H * 0.5) / (WIN_H * 0.5)).clamp(-1.0, 1.0),
            )
        } else {
            Vec2::ZERO
        };
        let kp = 1.0 - (-self.dt * 4.2).exp();
        self.hero_parallax += (target - self.hero_parallax) * kp;
        if let Ok(spec) = std::env::var("THE_BUTCHER_PARALLAX_PREVIEW") {
            let parts: Vec<f32> = spec
                .split(',')
                .filter_map(|part| part.trim().parse::<f32>().ok())
                .collect();
            if parts.len() == 2 {
                self.hero_parallax = vec2(parts[0], parts[1]);
            }
        }

        self.flash *= (-self.dt * 2.0).exp();
        self.launch_flash *= (-self.dt * 7.0).exp();

        // Smooth Friends list scrolling.
        let k_scroll = 1.0 - (-self.dt * 15.0).exp();
        self.friends_scroll += (self.friends_scroll_target - self.friends_scroll) * k_scroll;
        if (self.friends_scroll_target - self.friends_scroll).abs() < 0.3 {
            self.friends_scroll = self.friends_scroll_target;
        }

        if self.page_anim < 1.0 {
            self.page_anim = (self.page_anim + self.dt / PAGE_ANIM_SECS).min(1.0);
        }

        let signed_in_nav = self.is_signed_in();
        let pages = visible_pages(signed_in_nav);
        let target_y = nav_y_for(self.page, signed_in_nav);
        let kn = 1.0 - (-self.dt * 15.0).exp();
        self.nav_y += (target_y - self.nav_y) * kn;
        for i in 0..Page::ALL.len() {
            let page = Page::ALL[i];
            let viz = pages.contains(&page);
            let active_target = if page == self.page && viz { 1.0 } else { 0.0 };
            self.nav_active[i] += (active_target - self.nav_active[i]) * (1.0 - (-self.dt * 12.0).exp());
            let rect = nav_item_rect_for(page, signed_in_nav);
            let hover_target = if viz && self.pointer.map(|p| rect.contains(p)).unwrap_or(false) {
                1.0
            } else {
                0.0
            };
            self.nav_hover[i] += (hover_target - self.nav_hover[i]) * (1.0 - (-self.dt * 14.0).exp());
        }

        fx::update_effects(&mut self.sparks, &mut self.ripples, self.dt);

        if self.demo_mode == DemoMode::Running {
            self.flash = (self.flash * 0.92 + 0.16).min(0.55);
        }
    }

    #[cfg(windows)]
    fn pump_profile_webview(&mut self, ctx: &Context) {
        let events = self
            .profile_webview
            .as_mut()
            .map(|webview| webview.take_events())
            .unwrap_or_default();
        for event in events {
            match event.as_str() {
                "drag" => ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag),
                "edit" => self.open_profile_editor(),
                "logout_confirm" => {
                    self.sign_out_account();
                    ctx.request_repaint();
                }
                other => {
                    if let Some(key) = other.strip_prefix("key:") {
                        self.handle_webview_key(key, ctx);
                    }
                }
            }
        }
    }

    #[cfg(windows)]
    fn pump_mibucks_webview(&mut self, ctx: &Context) {
        let events = self
            .mibucks_embed
            .webview
            .as_mut()
            .map(|webview| webview.take_events())
            .unwrap_or_default();
        for event in events {
            if event == "drag" {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            } else if let Some(key) = event.strip_prefix("key:") {
                self.handle_webview_key(key, ctx);
            }
        }
    }

    #[cfg(windows)]
    fn pump_chat_webview(&mut self, ctx: &Context) {
        let events = self
            .chat_embed
            .webview
            .as_mut()
            .map(|webview| webview.take_events())
            .unwrap_or_default();
        for event in events {
            if event == "drag" {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            } else if let Some(key) = event.strip_prefix("key:") {
                self.handle_webview_key(key, ctx);
            }
        }
    }

    #[cfg(windows)]
    fn handle_webview_key(&mut self, key: &str, ctx: &Context) {
        let hotkeys = self.settings.hotkeys.clone();
        let pressed = |binding: &str| binding.eq_ignore_ascii_case(key);
        if pressed(&hotkeys.home) {
            self.navigate_to(Page::Home, ctx, None);
        } else if pressed(&hotkeys.settings) {
            self.navigate_to(Page::Settings, ctx, None);
        } else if pressed(&hotkeys.mibucks) {
            self.navigate_to(Page::MiBucks, ctx, None);
        } else if pressed(&hotkeys.friends) {
            self.navigate_to(Page::Friends, ctx, None);
        } else if pressed(&hotkeys.account) {
            self.navigate_to(Page::Account, ctx, None);
        } else if pressed(&hotkeys.help) || pressed(&hotkeys.help_alt) {
            self.navigate_to(Page::Help, ctx, None);
        } else if pressed(&hotkeys.back) && self.page != Page::Home {
            self.navigate_to(Page::Home, ctx, None);
        }
    }

    pub fn reset_mibucks_embed(&mut self) {
        self.mibucks_embed.ticket = None;
        self.mibucks_embed.error = None;
        self.mibucks_embed.pending_ticket = false;
        self.mibucks_embed.failed = false;
        self.mibucks_embed.shown = false;
        self.mibucks_embed.ready = false;
        self.mibucks_embed.settle_frames = 0;
        #[cfg(windows)]
        {
            self.mibucks_embed.webview = None;
        }
    }

    pub fn refresh_mibucks_embed(&mut self, ctx: &Context) {
        #[cfg(windows)]
        if let Some(webview) = self.mibucks_embed.webview.as_ref() {
            webview.reload();
            self.toast(ToastKind::Info, "Обновляем MiBucks…".to_owned());
            ctx.request_repaint();
            return;
        }
        self.retry_mibucks_embed(ctx);
    }

    pub fn retry_mibucks_embed(&mut self, ctx: &Context) {
        if !self.is_signed_in() || self.account_preview || self.screenshot.is_some() {
            return;
        }
        self.reset_mibucks_embed();
        self.mibucks_embed.pending_ticket = true;
        if self.progress_rx.is_none() {
            self.start_progress_sync(ProgressOp::AutoLink, ctx);
        }
        ctx.request_repaint();
    }

    #[cfg(windows)]
    fn sync_mibucks_webview(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let signed_in = self.account.is_some() && self.sign_in.is_none();
        let on_page = self.page == Page::MiBucks;
        let screenshot = self.screenshot.is_some();
        let disabled = crate::mibucks_webview::disabled_by_env();

        if !signed_in {
            if self.mibucks_embed.webview.is_some() {
                self.mibucks_embed.webview = None;
            }
            self.mibucks_embed.shown = false;
            return;
        }

        if on_page
            && !minimized
            && !screenshot
            && !disabled
            && self.mibucks_embed.webview.is_none()
            && !self.mibucks_embed.failed
        {
            if let Some(ticket) = self.mibucks_embed.ticket.take() {
                let url = crate::mibucks_webview::embed_url(&ticket);
                match crate::mibucks_webview::MibucksWebView::create(frame, ctx, &url) {
                    Some(webview) => {
                        self.mibucks_embed.webview = Some(webview);
                        self.mibucks_embed.error = None;
                    }
                    None => {
                        self.mibucks_embed.failed = true;
                        self.mibucks_embed.error = None;
                    }
                }
            }
        }

        let can_show = signed_in
            && on_page
            && self.page_anim >= 1.0
            && !minimized
            && !self.hidden_to_tray
            && !self.game_menu_open
            && !screenshot
            && !disabled;
        if can_show {
            self.mibucks_embed.settle_frames = self.mibucks_embed.settle_frames.saturating_add(1).min(2);
        } else {
            self.mibucks_embed.settle_frames = 0;
        }
        let visible_rect = if can_show && self.mibucks_embed.settle_frames >= 1 {
            self.mibucks_embed
                .webview
                .as_ref()
                .filter(|webview| webview.is_ready())
                .map(|_| views::mibucks::embed_rect_for(main_area()))
        } else {
            None
        };
        if let Some(webview) = self.mibucks_embed.webview.as_mut() {
            webview.sync(ctx, visible_rect);
            self.mibucks_embed.ready = webview.is_ready();
            self.mibucks_embed.shown = webview.is_shown();
        } else {
            self.mibucks_embed.ready = false;
            self.mibucks_embed.shown = false;
        }
    }

    /// Keep the embedded TheButcherID card preloaded and synchronised with the
    /// Account page. The hidden WebView2 is created shortly after startup (or
    /// right after sign-in) so the first visit to Account already has the HTML
    /// card rendered; while it is not shown, `views/account.rs` draws an empty
    /// loading card in the same rectangle.
    #[cfg(windows)]
    fn sync_profile_webview(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let signed_in = self.account.is_some() && self.sign_in.is_none();
        let on_account = self.page == Page::Account;
        let screenshot = self.screenshot.is_some();

        // Preload the hidden WebView2 once a profile exists. A short delay
        // after launch keeps the first frames of the Home page snappy; opening
        // Account (or signing in) creates it immediately.
        let preload_due = self.boot_time.elapsed().as_secs_f32() >= 0.55 || on_account;
        if signed_in
            && !minimized
            && preload_due
            && !screenshot
            && self.profile_webview.is_none()
            && !self.profile_webview_failed
            && !crate::profile_webview::disabled_by_env()
        {
            match crate::profile_webview::ProfileWebView::create(frame, ctx) {
                Some(webview) => self.profile_webview = Some(webview),
                None => self.profile_webview_failed = true,
            }
        }

        let confirm_preview = std::env::var_os("THE_BUTCHER_LOGOUT_PREVIEW").is_some();
        let payload = self
            .account
            .as_ref()
            .map(|profile| crate::profile_webview::profile_payload(profile, confirm_preview));

        // Wait for the Account page transition to finish and for one clean
        // settled frame to be presented before revealing the transparent
        // WebView2 child. Showing it earlier (mid-transition or in the same
        // frame the previous page disappears) lets its transparent margins
        // pick up the old page (game art / Help / Settings) behind the card.
        // The loading placeholder in `views/account.rs` covers this short wait.
        let can_show = signed_in
            && on_account
            && self.page_anim >= 1.0
            && !minimized
            && !self.game_menu_open
            && !screenshot;
        if can_show {
            self.account_settle_frames = self.account_settle_frames.saturating_add(1).min(3);
        } else {
            self.account_settle_frames = 0;
        }
        let visible_rect = if can_show && self.account_settle_frames >= 2 {
            let card = views::account::card_rects_for(main_area()).0;
            Some(card.expand2(vec2(
                crate::profile_webview::MARGIN_X,
                crate::profile_webview::MARGIN_Y,
            )))
        } else {
            None
        };

        if let Some(webview) = self.profile_webview.as_mut() {
            webview.sync(ctx, visible_rect, payload.as_deref());
            self.profile_webview_shown = webview.is_shown();
        } else {
            self.profile_webview_shown = false;
        }
    }

    // -----------------------------------------------------------------------
    // Friends & co-op (all state synced through TheButcherID)
    // -----------------------------------------------------------------------

    pub fn reset_friends_account_state(&mut self) {
        self.friends = friends::FriendsState::default();
        self.friends_loaded = false;
        self.friends_busy = false;
        self.friends_error = None;
        self.friends_nick_input.clear();
        self.friends_rx = None;
        self.friends_poll_at = Instant::now() - Duration::from_secs(30);
        self.friends_scroll = 0.0;
        self.friends_scroll_target = 0.0;
        self.friends_seen_requests.clear();
        self.friends_seen_invites.clear();
        self.friends_auto_join = None;
        self.friends_auto_join_at = None;
        self.chat_embed = ChatEmbedState::default();
        self.chat_ticket_rx = None;
        self.play_picker_open = false;
        self.team_auto_join_code = None;
        self.presence_rx = None;
        self.presence_last_sent = Instant::now() - Duration::from_secs(30);
        self.presence_last_key.clear();
        self.coop = None;
        self.coop_poll_at = Instant::now();
        self.coop_last_error.clear();
        self.pending_coop_launch = None;
    }

    fn apply_account_profile(&mut self, incoming: AccountProfile) {
        let mut incoming = incoming;
        cloud::sync_profile_tokens(&mut incoming);
        let Some(profile) = self.account.as_mut() else {
            return;
        };
        if profile.id != incoming.id {
            return;
        }
        let changed = profile.access_token != incoming.access_token
            || profile.refresh_token != incoming.refresh_token
            || profile.access_expires_at != incoming.access_expires_at
            || profile.name != incoming.name
            || profile.username != incoming.username
            || profile.email != incoming.email
            || profile.avatar_gradient != incoming.avatar_gradient
            || profile.avatar_url != incoming.avatar_url
            || profile.profile_card != incoming.profile_card
            || profile.linked_providers != incoming.linked_providers;
        if self.screenshot.is_some() {
            return;
        }
        *profile = incoming;
        if changed && !self.account_preview {
            if account::save_profile(profile).is_err() {
                self.toast(
                    ToastKind::Error,
                    "Не удалось сохранить данные аккаунта".to_owned(),
                );
            }
        }
    }

    fn start_friends_task(&mut self, task: friends::FriendsTask, user_action: bool, ctx: &Context) {
        if user_action && self.friends_busy {
            return;
        }
        if !user_action && self.friends_rx.is_some() {
            return;
        }
        if !self.is_signed_in() || self.account_preview || self.screenshot.is_some() {
            return;
        }
        let Some(profile) = self.account.clone() else {
            return;
        };
        if user_action {
            self.friends_busy = true;
        }
        let (tx, rx) = mpsc::channel();
        self.friends_rx = Some(rx);
        let ctx_bg = ctx.clone();
        std::thread::spawn(move || {
            let mut profile = profile;
            let result = friends::run_task(&mut profile, &task);
            let _ = tx.send(FriendsOutcome {
                profile,
                task,
                result,
            });
            ctx_bg.request_repaint();
        });
        ctx.request_repaint();
    }

    pub fn friends_add_by_nickname(&mut self, ctx: &Context) {
        if self.friends_busy {
            return;
        }
        let nick = self
            .friends_nick_input
            .trim()
            .trim_start_matches('@')
            .to_lowercase();
        if nick.is_empty() {
            self.toast(ToastKind::Info, "Введите имя друга".to_owned());
            return;
        }
        if !nick.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || nick.len() < 3 {
            self.toast(
                ToastKind::Error,
                "Введите имя друга: минимум 3 латинские буквы, цифры или «_»".to_owned(),
            );
            return;
        }
        self.friends_nick_input.clear();
        self.friends_error = None;
        self.start_friends_task(friends::FriendsTask::Add(nick), true, ctx);
    }

    pub fn friends_respond(&mut self, id: &str, accept: bool, ctx: &Context) {
        if self.friends_busy {
            return;
        }
        self.start_friends_task(
            friends::FriendsTask::Respond(id.to_owned(), accept),
            true,
            ctx,
        );
    }

    pub fn friends_cancel(&mut self, id: &str, ctx: &Context) {
        if self.friends_busy {
            return;
        }
        self.start_friends_task(friends::FriendsTask::Cancel(id.to_owned()), true, ctx);
    }

    pub fn friends_remove(&mut self, id: &str, ctx: &Context) {
        if self.friends_busy {
            return;
        }
        self.start_friends_task(friends::FriendsTask::Remove(id.to_owned()), true, ctx);
    }

    pub fn friends_play_invite(&mut self, id: &str, ctx: &Context) {
        if self.friends_busy || !self.is_signed_in() {
            return;
        }
        self.start_friends_task(
            friends::FriendsTask::PlayInvite(id.to_owned()),
            true,
            ctx,
        );
    }

    pub fn friends_play_respond(&mut self, id: &str, accept: bool, ctx: &Context) {
        if self.friends_busy || !self.is_signed_in() {
            return;
        }
        self.start_friends_task(
            friends::FriendsTask::PlayRespond(id.to_owned(), accept),
            true,
            ctx,
        );
    }

    pub fn friends_play_cancel(&mut self, id: &str, ctx: &Context) {
        if self.friends_busy || !self.is_signed_in() {
            return;
        }
        self.start_friends_task(
            friends::FriendsTask::PlayCancel(id.to_owned()),
            true,
            ctx,
        );
    }

    pub fn friends_play_end(&mut self, id: &str, ctx: &Context) {
        if self.friends_busy || !self.is_signed_in() {
            return;
        }
        self.start_friends_task(
            friends::FriendsTask::PlayEnd(id.to_owned()),
            true,
            ctx,
        );
    }

    pub fn friends_join_friend(&mut self, id: &str, ctx: &Context) {
        let Some(friend) = self.friends.friend(id) else {
            return;
        };
        if !friend.is_hosting_relay() {
            self.toast(ToastKind::Info, "У друга пока нет открытой комнаты".to_owned());
            return;
        }
        let code = friend.join_code.trim().to_owned();
        self.start_coop_join(&code, ctx);
    }

    pub fn open_play_picker(&mut self, ctx: &Context) {
        self.play_picker_open = true;
        self.friends_poll_at = Instant::now() - Duration::from_secs(60);
        ctx.request_repaint();
    }

    pub fn close_play_picker(&mut self, ctx: &Context) {
        self.play_picker_open = false;
        ctx.request_repaint();
    }

    pub fn friends_leave_team(&mut self, ctx: &Context) {
        if self.friends_busy || !self.is_signed_in() {
            return;
        }
        self.team_auto_join_code = None;
        self.start_friends_task(friends::FriendsTask::PlayLeave, true, ctx);
    }

    pub fn refresh_chat_embed(&mut self, ctx: &Context) {
        #[cfg(windows)]
        if let Some(webview) = self.chat_embed.webview.as_ref() {
            webview.reload();
            self.toast(ToastKind::Info, "Обновляем чаты…".to_owned());
            ctx.request_repaint();
            return;
        }
        self.retry_chat_embed(ctx);
    }

    pub fn retry_chat_embed(&mut self, ctx: &Context) {
        if !self.is_signed_in() || self.account_preview || self.screenshot.is_some() {
            return;
        }
        self.chat_embed = ChatEmbedState::default();
        self.chat_embed.pending_ticket = true;
        ctx.request_repaint();
    }

    fn start_chat_ticket_fetch(&mut self, ctx: &Context) {
        if self.chat_ticket_rx.is_some()
            || !self.is_signed_in()
            || self.account_preview
            || self.screenshot.is_some()
        {
            return;
        }
        let Some(profile) = self.account.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.chat_ticket_rx = Some(rx);
        let ctx_bg = ctx.clone();
        std::thread::spawn(move || {
            let mut profile = profile;
            let result = cloud::create_chat_embed_ticket(&mut profile);
            let _ = tx.send(ChatTicketOutcome { profile, result });
            ctx_bg.request_repaint();
        });
    }

    #[cfg(windows)]
    fn poll_chat_ticket(&mut self, ctx: &Context) {
        let Some(rx) = &self.chat_ticket_rx else {
            return;
        };
        let outcome = match rx.try_recv() {
            Ok(value) => Some(Some(value)),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(None),
        };
        let Some(outcome) = outcome else {
            return;
        };
        self.chat_ticket_rx = None;
        let Some(outcome) = outcome else {
            self.chat_embed.error = Some("Не удалось загрузить чаты.".to_owned());
            return;
        };
        let same_account = self
            .account
            .as_ref()
            .map(|p| p.id == outcome.profile.id)
            .unwrap_or(false);
        if same_account {
            self.apply_account_profile(outcome.profile);
            match outcome.result {
                Ok(ticket) => {
                    self.chat_embed.ticket = Some(ticket);
                    self.chat_embed.error = None;
                }
                Err(_) => {
                    self.chat_embed.error = Some("Не удалось загрузить чаты.".to_owned());
                }
            }
        }
        ctx.request_repaint();
    }

    #[cfg(windows)]
    fn sync_chat_webview(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let signed_in = self.account.is_some() && self.sign_in.is_none();
        let on_page = self.page == Page::Friends;
        let screenshot = self.screenshot.is_some();
        let disabled = crate::chat_webview::disabled_by_env();

        self.poll_chat_ticket(ctx);

        if !signed_in {
            self.chat_embed = ChatEmbedState::default();
            return;
        }

        if self.chat_embed.pending_ticket
            && on_page
            && !minimized
            && !screenshot
            && !disabled
            && self.chat_embed.ticket.is_none()
            && self.chat_embed.error.is_none()
            && self.chat_embed.webview.is_none()
        {
            self.chat_embed.pending_ticket = false;
            self.start_chat_ticket_fetch(ctx);
        }

        if on_page
            && !minimized
            && !screenshot
            && !disabled
            && self.chat_embed.webview.is_none()
            && !self.chat_embed.failed
        {
            if let Some(ticket) = self.chat_embed.ticket.take() {
                let url = crate::chat_webview::embed_url(&ticket);
                match crate::chat_webview::ChatWebView::create(frame, ctx, &url) {
                    Some(webview) => {
                        self.chat_embed.webview = Some(webview);
                        self.chat_embed.error = None;
                    }
                    None => {
                        self.chat_embed.failed = true;
                        self.chat_embed.error = None;
                    }
                }
            }
        }

        let can_show = signed_in
            && on_page
            && self.page_anim >= 1.0
            && !minimized
            && !self.hidden_to_tray
            && !self.game_menu_open
            && !self.play_picker_open
            && !screenshot
            && !disabled;
        if can_show {
            self.chat_embed.settle_frames = self.chat_embed.settle_frames.saturating_add(1).min(2);
        } else {
            self.chat_embed.settle_frames = 0;
        }
        let visible_rect = if can_show && self.chat_embed.settle_frames >= 2 {
            self.chat_embed
                .webview
                .as_ref()
                .filter(|webview| webview.is_ready())
                .map(|_| views::friends::content_rect_for(main_area()))
        } else {
            None
        };
        if let Some(webview) = self.chat_embed.webview.as_mut() {
            webview.sync(ctx, visible_rect);
            self.chat_embed.ready = webview.is_ready();
            self.chat_embed.shown = webview.is_shown();
        } else {
            self.chat_embed.ready = false;
            self.chat_embed.shown = false;
        }
    }

    fn team_launch_intent(&self) -> Option<CoopLaunch> {
        if !self.is_signed_in() || self.account_preview || self.screenshot.is_some() {
            return None;
        }
        let team = self.friends.team_members();
        if team.is_empty() {
            return None;
        }
        if let Some(host) = team.iter().find(|f| f.is_hosting_relay()) {
            return Some(CoopLaunch {
                host: false,
                code: host.join_code.trim().to_owned(),
            });
        }
        Some(CoopLaunch {
            host: true,
            code: String::new(),
        })
    }

    fn try_team_auto_join(&mut self, ctx: &Context) {
        if !self.is_signed_in() || self.account_preview || self.screenshot.is_some() {
            self.team_auto_join_code = None;
            return;
        }
        if self.running.is_none() {
            self.team_auto_join_code = None;
            return;
        }
        let host = self
            .friends
            .team_members()
            .iter()
            .find(|f| f.is_hosting_relay())
            .cloned();
        let Some(host) = host else {
            self.team_auto_join_code = None;
            return;
        };
        let code = host.join_code.trim().to_owned();
        if code.len() < 4 {
            return;
        }
        if self.coop.as_ref().map(|c| c.hosting_relay()).unwrap_or(false) {
            return;
        }
        if self
            .coop
            .as_ref()
            .map(|c| c.state == "joined")
            .unwrap_or(false)
        {
            return;
        }
        if self.team_auto_join_code.as_deref() == Some(code.as_str()) {
            return;
        }
        if friends::write_coop_command("join", &code).is_ok() {
            self.team_auto_join_code = Some(code);
            self.presence_last_sent = Instant::now() - Duration::from_secs(30);
            let name = self.friend_name_for(&host.id);
            self.toast(
                ToastKind::Info,
                format!("Подключаемся к игре {name}…"),
            );
            ctx.request_repaint();
        }
    }

    fn friend_name_for(&self, id: &str) -> String {
        self.friends
            .friend(id)
            .map(|f| f.username.clone())
            .filter(|u| !u.is_empty())
            .map(|u| format!("@{u}"))
            .unwrap_or_else(|| "другом".to_owned())
    }

    fn handle_friends_task_success(
        &mut self,
        task: &friends::FriendsTask,
        previous: Option<&friends::FriendsState>,
        ctx: &Context,
    ) {
        match task {
            friends::FriendsTask::Refresh => {}
            friends::FriendsTask::Add(username) => {
                let became_friend = self
                    .friends
                    .friends
                    .iter()
                    .any(|f| f.username.eq_ignore_ascii_case(username))
                    && !previous
                        .map(|p| p.friends.iter().any(|f| f.username.eq_ignore_ascii_case(username)))
                        .unwrap_or(false);
                if became_friend {
                    self.toast(
                        ToastKind::Success,
                        format!("Теперь вы друзья с @{username}"),
                    );
                } else {
                    self.toast(
                        ToastKind::Info,
                        format!("Заявка в друзья отправлена @{username}"),
                    );
                }
            }
            friends::FriendsTask::Respond(id, accept) => {
                let name = self.friend_name_for(id);
                if *accept {
                    self.toast(ToastKind::Success, format!("Заявка от {name} принята"));
                } else {
                    self.toast(ToastKind::Info, format!("Заявка от {name} отклонена"));
                }
            }
            friends::FriendsTask::Cancel(_) => {
                self.toast(ToastKind::Info, "Заявка в друзья отменена".to_owned());
            }
            friends::FriendsTask::Remove(id) => {
                let name = self.friend_name_for(id);
                self.toast(ToastKind::Info, format!("{name} удалён из друзей"));
            }
            friends::FriendsTask::PlayInvite(id) => {
                let name = self.friend_name_for(id);
                self.toast(
                    ToastKind::Info,
                    format!("Приглашение отправлено {name}"),
                );
                self.start_coop_host(ctx);
            }
            friends::FriendsTask::PlayRespond(id, accept) => {
                let name = self.friend_name_for(id);
                if *accept {
                    self.toast(ToastKind::Info, format!("Подключаемся к игре {name}…"));
                    self.friends_auto_join = Some(id.clone());
                    self.friends_auto_join_at = Some(Instant::now());
                    self.try_auto_join(ctx);
                } else {
                    self.toast(ToastKind::Info, "Приглашение отклонено".to_owned());
                }
            }
            friends::FriendsTask::PlayCancel(_) => {
                self.toast(ToastKind::Info, "Приглашение отменено".to_owned());
            }
            friends::FriendsTask::PlayEnd(id) => {
                let name = self.friend_name_for(id);
                self.toast(ToastKind::Info, format!("Совместная игра с {name} завершена"));
            }
            friends::FriendsTask::PlayLeave => {
                self.toast(ToastKind::Info, "Вы покинули команду".to_owned());
            }
        }
    }

    fn update_friend_notifications(
        &mut self,
        previous: Option<&friends::FriendsState>,
        ctx: &Context,
    ) {
        let request_ids: Vec<String> = self
            .friends
            .incoming_requests
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let invite_ids: Vec<String> = self
            .friends
            .incoming_play_invites
            .iter()
            .map(|f| f.id.clone())
            .collect();
        if previous.is_none() {
            self.friends_seen_requests = request_ids.into_iter().collect();
            self.friends_seen_invites = invite_ids.into_iter().collect();
            return;
        }
        let mut notices: Vec<(ToastKind, String)> = Vec::new();
        let mut desktop: Vec<(String, String)> = Vec::new();
        let mut new_friend_request = false;
        let mut new_play_invite = false;
        self.friends_seen_requests
            .retain(|id| request_ids.iter().any(|x| x == id));
        for friend in &self.friends.incoming_requests {
            if self.friends_seen_requests.insert(friend.id.clone()) {
                let who = if friend.handle().is_empty() {
                    friend.display_name()
                } else {
                    friend.handle()
                };
                notices.push((ToastKind::Info, format!("Новая заявка в друзья от {who}")));
                new_friend_request = true;
            }
        }
        self.friends_seen_invites
            .retain(|id| invite_ids.iter().any(|x| x == id));
        for friend in &self.friends.incoming_play_invites {
            if self.friends_seen_invites.insert(friend.id.clone()) {
                let who = if friend.handle().is_empty() {
                    friend.display_name()
                } else {
                    friend.handle()
                };
                let body = format!("{who} приглашает сыграть вместе в MiStrike");
                notices.push((ToastKind::Info, body.clone()));
                desktop.push(("Приглашение в MiStrike".to_owned(), body));
                new_play_invite = true;
            }
        }
        if new_friend_request {
            crate::audio::play_friend_request();
        }
        if new_play_invite {
            crate::audio::play_play_invite();
        }
        if let Some(prev) = previous {
            for friend in &self.friends.friends {
                if !prev.friends.iter().any(|f| f.id == friend.id) {
                    let who = if friend.handle().is_empty() {
                        friend.display_name()
                    } else {
                        friend.handle()
                    };
                    notices.push((ToastKind::Success, format!("Новый друг: {who}")));
                }
            }
            for friend in &self.friends.play_sessions {
                if !prev.play_sessions.iter().any(|f| f.id == friend.id) {
                    let who = if friend.handle().is_empty() {
                        friend.display_name()
                    } else {
                        friend.handle()
                    };
                    notices.push((
                        ToastKind::Success,
                        format!("Теперь вы играете вместе с {who}"),
                    ));
                }
            }
        }
        for (kind, text) in notices {
            self.toast(kind, text);
        }
        for (title, body) in desktop {
            crate::platform::notify(&title, &body);
        }
        ctx.request_repaint();
    }

    fn poll_friends(&mut self, ctx: &Context) {
        let mut outcome = None;
        if let Some(rx) = &self.friends_rx {
            match rx.try_recv() {
                Ok(value) => outcome = Some(value),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.friends_rx = None;
                    self.friends_busy = false;
                    self.friends_error = Some("Не удалось загрузить друзей.".to_owned());
                }
            }
        }
        if let Some(outcome) = outcome {
            self.friends_rx = None;
            self.friends_busy = false;
            self.friends_poll_at = Instant::now();
            let same_account = self
                .account
                .as_ref()
                .map(|p| p.id == outcome.profile.id)
                .unwrap_or(false);
            if same_account {
                self.apply_account_profile(outcome.profile);
                match outcome.result {
                    Ok(state) => {
                        let previous = if self.friends_loaded {
                            Some(self.friends.clone())
                        } else {
                            None
                        };
                        self.friends = state;
                        self.friends_loaded = true;
                        self.friends_error = None;
                        self.handle_friends_task_success(
                            &outcome.task,
                            previous.as_ref(),
                            ctx,
                        );
                        self.update_friend_notifications(previous.as_ref(), ctx);
                    }
                    Err(err) => {
                        self.friends_error = Some("Не удалось загрузить друзей.".to_owned());
                        if !matches!(outcome.task, friends::FriendsTask::Refresh) {
                            let _ = err;
                            self.toast(
                                ToastKind::Error,
                                "Не удалось выполнить действие. Попробуйте ещё раз.".to_owned(),
                            );
                        }
                    }
                }
            }
            ctx.request_repaint();
        }

        if self.is_signed_in() && !self.account_preview && self.screenshot.is_none() {
            let interval = if self.friends_auto_join.is_some() {
                2
            } else if self.page == Page::Friends {
                4
            } else {
                12
            };
            if self.friends_rx.is_none()
                && self.friends_poll_at.elapsed() >= Duration::from_secs(interval)
            {
                self.start_friends_task(friends::FriendsTask::Refresh, false, ctx);
            }
        }
        self.try_auto_join(ctx);
        self.try_team_auto_join(ctx);
    }

    fn try_auto_join(&mut self, ctx: &Context) {
        let Some(friend_id) = self.friends_auto_join.clone() else {
            return;
        };
        if let Some(friend) = self.friends.friend(&friend_id).cloned() {
            if friend.is_hosting_relay() {
                let code = friend.join_code.trim().to_owned();
                self.friends_auto_join = None;
                self.friends_auto_join_at = None;
                self.start_coop_join(&code, ctx);
                return;
            }
        }
        if self
            .friends_auto_join_at
            .map(|at| at.elapsed().as_secs_f32() > 90.0)
            .unwrap_or(true)
        {
            self.friends_auto_join = None;
            self.friends_auto_join_at = None;
            self.toast(
                ToastKind::Info,
                "Комната друга пока не готова. Попробуйте ещё раз.".to_owned(),
            );
        }
    }

    fn poll_coop(&mut self, ctx: &Context) {
        if self.coop_poll_at.elapsed() < Duration::from_millis(700) {
            return;
        }
        self.coop_poll_at = Instant::now();
        if self.running.is_some() {
            if let Some(status) = friends::read_coop_status() {
                let fresh = now_unix() - status.updated_at <= 15;
                if fresh {
                    if !status.error.is_empty() && status.error != self.coop_last_error {
                        self.toast(
                            ToastKind::Error,
                            "Не удалось подключиться к игре. Попробуйте ещё раз.".to_owned(),
                        );
                    }
                    self.coop_last_error = status.error.clone();
                    let changed = self
                        .coop
                        .as_ref()
                        .map(|c| {
                            c.state != status.state
                                || c.join_code != status.join_code
                                || c.lobby_count != status.lobby_count
                                || c.error != status.error
                        })
                        .unwrap_or(true);
                    self.coop = Some(status);
                    if changed {
                        ctx.request_repaint();
                    }
                }
            }
        } else if self.coop.is_some() {
            self.coop = None;
            self.coop_last_error.clear();
            ctx.request_repaint();
        }
    }

    fn presence_snapshot(&self) -> (&'static str, String, i64) {
        if self.running.is_some() {
            if let Some(coop) = &self.coop {
                if coop.hosting_relay() {
                    return (
                        "hosting",
                        coop.join_code.trim().to_uppercase(),
                        coop.lobby_count.max(1),
                    );
                }
                match coop.state.as_str() {
                    "joining" | "starting_host" => return ("joining", String::new(), 0),
                    "joined" => return ("joined", String::new(), 0),
                    _ => {}
                }
            }
            ("in_game", String::new(), 0)
        } else {
            ("online", String::new(), 0)
        }
    }

    fn poll_presence(&mut self) {
        let Some(rx) = self.presence_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(outcome) => {
                self.presence_rx = None;
                self.apply_account_profile(outcome.profile);
                let _ = outcome.result;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.presence_rx = None;
            }
        }
    }

    fn update_presence(&mut self, ctx: &Context) {
        self.poll_presence();
        if !self.is_signed_in() || self.account_preview || self.screenshot.is_some() {
            return;
        }
        let (state, code, lobby) = self.presence_snapshot();
        let key = format!("{state}|{code}");
        let due = key != self.presence_last_key
            || self.presence_last_sent.elapsed().as_secs_f32() >= 8.0;
        if !due || self.presence_rx.is_some() {
            return;
        }
        let Some(profile) = self.account.clone() else {
            return;
        };
        self.presence_last_key = key;
        self.presence_last_sent = Instant::now();
        let state_owned = state.to_owned();
        let (tx, rx) = mpsc::channel();
        self.presence_rx = Some(rx);
        let ctx_bg = ctx.clone();
        std::thread::spawn(move || {
            let mut profile = profile;
            let result = friends::update_presence(&mut profile, &state_owned, &code, lobby);
            let _ = tx.send(PresenceOutcome { profile, result });
            ctx_bg.request_repaint();
        });
    }

    fn start_coop_host(&mut self, ctx: &Context) {
        if self.running.is_some() {
            match friends::write_coop_command("host", "") {
                Ok(()) => self.toast(ToastKind::Info, "Запускаем игру…".to_owned()),
                Err(_) => self.toast(
                    ToastKind::Error,
                    "Не удалось запустить совместную игру. Попробуйте ещё раз.".to_owned(),
                ),
            }
            self.presence_last_sent = Instant::now() - Duration::from_secs(30);
            ctx.request_repaint();
            return;
        }
        if self.download.is_some() {
            self.toast(ToastKind::Info, "Дождитесь окончания загрузки MiStrike".to_owned());
            return;
        }
        if !self.check.is_valid() {
            self.toast(
                ToastKind::Info,
                "Сначала установите MiStrike, чтобы играть вместе".to_owned(),
            );
            self.begin_install(ctx);
            return;
        }
        self.pending_coop_launch = Some(CoopLaunch {
            host: true,
            code: String::new(),
        });
        self.start_game(ctx, None);
        self.presence_last_sent = Instant::now() - Duration::from_secs(30);
        ctx.request_repaint();
    }

    fn start_coop_join(&mut self, code: &str, ctx: &Context) {
        let code = code.trim().to_uppercase();
        if code.len() < 4 {
            self.toast(ToastKind::Error, "Не удалось подключиться к игре".to_owned());
            return;
        }
        if self.running.is_some() {
            match friends::write_coop_command("join", &code) {
                Ok(()) => self.toast(
                    ToastKind::Info,
                    "Подключаемся к игре…".to_owned(),
                ),
                Err(_) => self.toast(
                    ToastKind::Error,
                    "Не удалось запустить совместную игру. Попробуйте ещё раз.".to_owned(),
                ),
            }
            self.presence_last_sent = Instant::now() - Duration::from_secs(30);
            ctx.request_repaint();
            return;
        }
        if self.download.is_some() {
            self.toast(ToastKind::Info, "Дождитесь окончания загрузки MiStrike".to_owned());
            return;
        }
        if !self.check.is_valid() {
            self.toast(
                ToastKind::Info,
                "Сначала установите MiStrike, чтобы играть вместе".to_owned(),
            );
            self.begin_install(ctx);
            return;
        }
        self.pending_coop_launch = Some(CoopLaunch {
            host: false,
            code,
        });
        self.start_game(ctx, None);
        self.presence_last_sent = Instant::now() - Duration::from_secs(30);
        ctx.request_repaint();
    }

    pub fn set_autostart(&mut self, enabled: bool, ctx: &Context) {
        if self.settings.autostart == enabled {
            return;
        }
        match settings::apply_autostart(enabled) {
            Ok(()) => {
                self.settings.autostart = enabled;
                self.on_settings_changed();
                self.toast(
                    ToastKind::Info,
                    if enabled {
                        "Автозапуск включён: лаунчер стартует скрыто в трее".to_owned()
                    } else {
                        "Автозапуск отключён".to_owned()
                    },
                );
            }
            Err(_) => self.toast(ToastKind::Error, "Не удалось изменить автозапуск".to_owned()),
        }
        ctx.request_repaint();
    }

    fn handle_hotkeys(&mut self, ctx: &Context) {
        if self.screenshot.is_some() {
            return;
        }
        if self.install_dialog.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.install_dialog = None;
                ctx.request_repaint();
            }
            return;
        }
        // Rebinding mode: the next pressed key becomes the shortcut (Esc cancels).
        if let Some(action) = self.capture_hotkey {
            let pressed: Vec<egui::Key> = ctx.input(|i| {
                egui::Key::ALL
                    .iter()
                    .copied()
                    .filter(|k| !matches!(k, egui::Key::Copy | egui::Key::Cut | egui::Key::Paste))
                    .filter(|k| i.key_pressed(*k))
                    .collect()
            });
            if pressed.is_empty() {
                return;
            }
            if pressed.contains(&egui::Key::Escape) {
                self.capture_hotkey = None;
                ctx.request_repaint();
                return;
            }
            if let Some(&key) = pressed.first() {
                let id = key.name();
                self.settings.hotkeys.rebind(action, id);
                self.on_settings_changed();
                self.capture_hotkey = None;
                self.toast(
                    ToastKind::Info,
                    format!(
                        "Клавиша «{}»: {}",
                        settings::hotkey_label(id),
                        settings::Hotkeys::LABELS[action]
                    ),
                );
            }
            ctx.request_repaint();
            return;
        }
        // The Play Together picker is modal over the chats page.
        if self.play_picker_open {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.play_picker_open = false;
                ctx.request_repaint();
            }
            return;
        }
        // The game menu popup is modal: Esc closes it, clicks are handled by the menu.
        if self.game_menu_open {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.close_game_menu();
                ctx.request_repaint();
            }
            return;
        }
        let typing = ctx.wants_keyboard_input();
        if typing {
            return;
        }
        let hk = self.settings.hotkeys.clone();
        let pressed = |id: &str| -> bool {
            settings::key_from_id(id)
                .map(|k| ctx.input(|i| i.key_pressed(k)))
                .unwrap_or(false)
        };
        let (k_launch, k_home, k_settings, k_help, k_help_alt, k_back, k_account, k_mibucks, k_friends) = (
            pressed(&hk.launch),
            pressed(&hk.home),
            pressed(&hk.settings),
            pressed(&hk.help),
            pressed(&hk.help_alt),
            pressed(&hk.back),
            pressed(&hk.account),
            pressed(&hk.mibucks),
            pressed(&hk.friends),
        );
        if k_home {
            self.navigate_to(Page::Home, ctx, None);
        } else if k_settings {
            self.navigate_to(Page::Settings, ctx, None);
        } else if k_mibucks {
            self.navigate_to(Page::MiBucks, ctx, None);
        } else if k_friends {
            self.navigate_to(Page::Friends, ctx, None);
        } else if k_account {
            self.navigate_to(Page::Account, ctx, None);
        } else if k_help || k_help_alt {
            self.navigate_to(Page::Help, ctx, None);
        }
        if k_back && self.page != Page::Home {
            self.navigate_to(Page::Home, ctx, None);
        }
        if k_launch && self.page == Page::Home && self.launch_state() == UiLaunchState::Idle {
            self.start_game(ctx, None);
        }
    }

    // -----------------------------------------------------------------------
    // Screenshot harness
    // -----------------------------------------------------------------------

    fn handle_screenshot(&mut self, ctx: &Context) {
        let Some(job) = self.screenshot.as_mut() else {
            return;
        };
        job.frames += 1;
        if job.saved {
            return;
        }
        if !job.requested && job.frames >= job.wait_frames {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
            job.requested = true;
        }
        let grabbed = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(image) = grabbed {
            let [w, h] = image.size;
            let raw = image.as_raw();
            // ColorImage stores premultiplied alpha; convert to straight RGBA for PNG.
            let mut out = raw.to_vec();
            for px in out.chunks_exact_mut(4) {
                let a = px[3];
                if a > 0 && a < 255 {
                    let inv = 255.0 / a as f32;
                    px[0] = ((px[0] as f32) * inv).min(255.0) as u8;
                    px[1] = ((px[1] as f32) * inv).min(255.0) as u8;
                    px[2] = ((px[2] as f32) * inv).min(255.0) as u8;
                }
            }
            if let Some(parent) = job.path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match image::save_buffer(&job.path, &out, w as u32, h as u32, image::ColorType::Rgba8) {
                Ok(()) => eprintln!("Screenshot saved: {} ({w}x{h})", job.path.display()),
                Err(e) => eprintln!("Screenshot failed: {e}"),
            }
            job.saved = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

impl eframe::App for LauncherApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        let now = Instant::now();
        self.dt = now
            .duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        self.last_frame = now;
        self.time = self.time_offset + self.boot_time.elapsed().as_secs_f32();

        if crate::platform::take_show_request() || self.pending_show_window {
            self.pending_show_window = false;
            self.hidden_to_tray = false;
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
        if crate::platform::take_exit_request() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if self.hidden_to_tray {
            // eframe may present the window once on creation even with
            // ViewportBuilder::with_visible(false); keep it hidden until the
            // tray icon requests it.
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        // Smooth popup menu animation (fade + slide).
        let menu_target = if self.game_menu_open { 1.0 } else { 0.0 };
        let diff = menu_target - self.game_menu_t;
        if diff.abs() > 0.0005 {
            let step = self.dt / if self.game_menu_open { 0.16 } else { 0.12 };
            self.game_menu_t = (self.game_menu_t + diff.clamp(-step, step)).clamp(0.0, 1.0);
        } else {
            self.game_menu_t = menu_target;
        }

        self.poll_game_exit(ctx);
        self.poll_after_spawn(ctx);
        self.update_motion(ctx);
        self.handle_hotkeys(ctx);
        self.sync_discord();
        self.poll_maintenance();
        self.poll_download(ctx);
        self.maybe_auto_check_updates(ctx);
        self.poll_account(ctx);
        self.poll_progress();
        self.poll_avatars(ctx);
        if self.mibucks_embed.pending_ticket
            && self.progress_rx.is_none()
            && self.is_signed_in()
            && !self.account_preview
            && self.screenshot.is_none()
        {
            self.start_progress_sync(ProgressOp::AutoLink, ctx);
        }
        self.poll_auto_launch(ctx);
        self.poll_coop(ctx);
        self.poll_friends(ctx);
        self.update_presence(ctx);
        // The game writes its MiBucks wallet while running: pick up fresh values.
        if self.wallet_poll_at.elapsed().as_secs_f32() >= 2.0 {
            self.wallet_poll_at = Instant::now();
            if !self.account_preview && self.screenshot.is_none() {
                // During a game session the wallet file is preferred, but the
                // MiStrike registry save is also watched in case the build does
                // not write mistrike_wallet.json.
                let fresh = if self.running.is_some() {
                    wallet::read_wallet()
                } else {
                    wallet::read_file()
                };
                if let Some(fresh) = fresh {
                    let changed = self
                        .wallet
                        .as_ref()
                        .map(|old| {
                            old.coins != fresh.coins
                                || old.skin != fresh.skin
                                || old.unlocked_mask != fresh.unlocked_mask
                        })
                        .unwrap_or(true);
                    if changed {
                        self.set_wallet(Some(fresh), wallet::WalletSource::Game);
                    }
                }
            }
        }
        #[cfg(windows)]
        self.pump_profile_webview(ctx);
        #[cfg(windows)]
        self.pump_mibucks_webview(ctx);
        #[cfg(windows)]
        self.pump_chat_webview(ctx);
        if matches!(self.page, Page::MiBucks | Page::Friends) && !self.is_signed_in() {
            self.navigate_to(Page::Account, ctx, None);
        }

        // Returning from the browser after editing the profile on TheButcherID:
        // refresh avatar/name/@username and reconcile the cloud automatically.
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        let gained_focus = focused && !self.was_focused;
        self.was_focused = focused;
        if gained_focus
            && matches!(self.page, Page::Account | Page::MiBucks)
            && self.account.is_some()
            && self.sign_in.is_none()
            && !self.account_preview
        {
            self.start_progress_sync(ProgressOp::AutoLink, ctx);
        }

        let full = Rect::from_min_size(Pos2::ZERO, vec2(WIN_W, WIN_H));
        let main = main_area();
        let page = self.page;
        let page_anim = self.page_anim;
        let page_dir = self.page_dir;

        // Snow settles on the current page's panels and can be swept off with
        // the cursor. Snow season runs through January 31 inclusive; after that
        // both falling snow and settled caps are turned off.
        let snow_on = fx::snow_active_now();
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        let signed_in_account = self.account.is_some() && self.sign_in.is_none();
        if snow_on && self.page != Page::Friends {
            self.snow.sync(&snow::ledges_for(
                self.page,
                self.tag_pill_rect,
                signed_in_account,
            ));
        } else {
            self.snow.sync(&[]);
        }
        self.snow.update(self.dt, pointer);

        #[cfg(windows)]
        self.sync_mibucks_webview(ctx, frame);
        #[cfg(windows)]
        self.sync_chat_webview(ctx, frame);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let p = ui.painter().clone();

                // Full-window drag surface: the window can be grabbed from any free spot.
                let drag = ui.interact(full, ui.id().with("window_drag_surface"), Sense::click_and_drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                // Backdrop. Settings / Help are matte glass over the system: the
                // Windows acrylic material blurs everything behind the launcher
                // (strong uniform Gaussian, no readable shapes); a dark tint keeps
                // the theme dark without any white haze. Home cross-fades to the
                // crisp full-window MiStrike artwork.
                p.rect_filled(
                    full,
                    cr(22.0),
                    Color32::from_rgba_unmultiplied(11, 10, 16, 132),
                );
                let eased_bg = ease_out_cubic(page_anim);
                // Only fade the MiStrike artwork when Home is actually involved;
                // switching between Settings and Help never shows it.
                let home_t = if page == Page::Home {
                    eased_bg
                } else if self.bg_from_home {
                    1.0 - eased_bg
                } else {
                    0.0
                };
                if home_t > 0.003 {
                    let a = (home_t.clamp(0.0, 1.0) * 255.0).round() as u8;
                    // Keep the rounded asset corners in static screenshots; in live
                    // windows the OS region clips the corners of the 3D-warped card.
                    if self.screenshot.is_some() && self.hero_parallax.length_sq() < 0.0001 {
                        p.image(
                            self.window_tex.id(),
                            full,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::from_white_alpha(a),
                        );
                    } else {
                        paint_home_backdrop(&p, &self.window_tex, full, self.hero_parallax, a);
                    }
                }

                // Launch flash: a brief pink-white pulse over the backdrop, painted
                // under the UI so the sidebar, button and text stay crisp.
                if self.launch_flash > 0.004 {
                    let a = self.launch_flash.clamp(0.0, 1.0);
                    p.rect_filled(
                        full,
                        cr(22.0),
                        Color32::from_rgba_unmultiplied(255, 224, 238, (a * 70.0).round() as u8),
                    );
                }

                views::chrome::sidebar(self, ui, full);

                let eased = ease_out_cubic(page_anim);
                let shift_x = (1.0 - eased) * 18.0 * page_dir;
                let page_rect = main.translate(vec2(shift_x, 0.0));
                {
                    let mut page_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("page_view", page as u8))
                            .max_rect(page_rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    page_ui.set_clip_rect(main.expand(4.0));
                    page_ui.multiply_opacity(eased);
                    match page {
                        Page::Home => views::home::show(self, &mut page_ui, page_rect),
                        Page::Settings => views::settings::show(self, &mut page_ui, page_rect),
                        Page::MiBucks => views::mibucks::show(self, &mut page_ui, page_rect),
                        Page::Friends => views::friends::show(self, &mut page_ui, page_rect),
                        Page::Help => views::help::show(self, &mut page_ui, page_rect),
                        Page::Account => views::account::show(self, &mut page_ui, page_rect),
                    }
                }

                // Settled snow on panels, falling snow and crumbs brushed off by the cursor.
                self.snow.paint(&p, full);
                fx::paint_snow(&p, full.shrink(4.0), self.time, snow_on);

                fx::paint_effects(&p, &self.sparks, &self.ripples);

                let mut clear_toast = false;
                if let Some(toast) = &self.toast {
                    let age = toast.created.elapsed().as_secs_f32();
                    if age > TOAST_LIFE + 0.35 {
                        clear_toast = true;
                    } else {
                        views::chrome::paint_toast(&p, main, toast, age, self.time);
                    }
                }
                if clear_toast {
                    self.toast = None;
                }

                // Popup game menu ("..." button on Home).
                views::chrome::game_menu(self, ui, full);

                // Install path dialog (before installing a missing game).
                views::home::install_dialog(self, ui, full);

                // Play Together friend menu (opened only from Home).
                if self.play_picker_open {
                    views::play_picker::show(self, ui, full);
                }

                // Festive garland across the whole window (left edge to right edge),
                // drawn last so it hangs above every interface element.
                fx::paint_garland(
                    &p,
                    Pos2::new(18.0, 1.0),
                    Pos2::new(WIN_W - 18.0, 1.0),
                    5.8,
                    30,
                    self.time,
                    full,
                    1.0,
                );
            });

        self.autosave();
        self.handle_screenshot(ctx);
        #[cfg(windows)]
        self.sync_profile_webview(ctx, frame);

        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized || self.hidden_to_tray {
            ctx.request_repaint_after(Duration::from_millis(150));
        } else {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

fn game_dir_of(game_path: &str) -> Option<PathBuf> {
    let clean = settings::clean_path(game_path);
    let p = Path::new(&clean);
    let dir = p.parent()?;
    if dir.as_os_str().is_empty() || !dir.is_dir() {
        return None;
    }
    Some(dir.to_path_buf())
}

/// Background worker: refreshes the TheButcherID profile (name, @username,
/// avatar gradient) and syncs MiStrike progress + portable launcher settings.
/// Returns the refreshed profile (including rotated tokens) even on failure.
fn run_progress_sync(
    mut profile: AccountProfile,
    op: ProgressOp,
    local_settings: Settings,
    local_settings_ts: i64,
    want_embed: bool,
) -> Result<ProgressOutcome, String> {
    // Best-effort profile refresh + recovered TheButcherID shop history.
    let (me_result, shop_events) = cloud::fetch_client_me_events(&mut profile);
    let _ = me_result;
    let mut synced_settings: Option<cloud::SyncedSettings> = None;

    let result = (|| -> Result<SyncResultKind, String> {
        match op {
            ProgressOp::AutoLink => auto_sync_cloud(
                &mut profile,
                &local_settings,
                local_settings_ts,
                &mut synced_settings,
            ),
            ProgressOp::Upload => {
                let bytes = cloud::export_progress()?;
                let account_wallet = wallet::wallet_for_account(&profile.id);
                let payload =
                    cloud::progress_payload_with_wallet(&bytes, account_wallet.as_ref());
                cloud::upload_doc(&mut profile, cloud::PROGRESS_KEY, &payload, None)?;
                let cloud_settings = cloud::SyncedSettings::from_settings(&local_settings);
                cloud::upload_doc(
                    &mut profile,
                    cloud::SETTINGS_KEY,
                    &cloud_settings.to_value(),
                    None,
                )?;
                Ok(SyncResultKind::Uploaded { at: now_unix() })
            }
        }
    })();

    let wallet_source = match &result {
        Ok(SyncResultKind::Downloaded { at, updated_by }) => {
            wallet::classify_cloud_update(updated_by, &profile.profile_card, *at)
        }
        _ => wallet::WalletSource::Registry,
    };
    let mut bank_events = shop_events;
    if op == ProgressOp::AutoLink && result.is_ok() {
        bank_events.extend(cloud::fetch_gram_blockblast_events(&mut profile));
    }
    let embed_ticket = if want_embed {
        Some(cloud::create_embed_ticket(&mut profile))
    } else {
        None
    };
    Ok(ProgressOutcome {
        profile,
        result,
        synced_settings,
        wallet: wallet::read_wallet(),
        wallet_source,
        bank_events,
        embed_ticket,
    })
}

fn upload_local_progress(
    profile: &mut AccountProfile,
    bytes: &[u8],
    base_version: Option<i64>,
) -> Result<SyncResultKind, String> {
    let account_wallet = wallet::wallet_for_account(&profile.id);
    let payload = cloud::progress_payload_with_wallet(bytes, account_wallet.as_ref());
    match cloud::upload_doc(profile, cloud::PROGRESS_KEY, &payload, base_version)? {
        cloud::UploadResult::Saved { .. } => Ok(SyncResultKind::Uploaded { at: now_unix() }),
        cloud::UploadResult::Conflict { .. } => {
            // Another device uploaded while we were syncing — take the cloud copy.
            match cloud::download_doc(profile, cloud::PROGRESS_KEY)? {
                Some(doc) => {
                    let bytes = cloud::progress_bytes(&doc.value)?;
                    cloud::import_progress(&bytes)?;
                    wallet::invalidate_file();
                    Ok(SyncResultKind::Downloaded {
                        at: cloud::downloaded_at(&doc),
                        updated_by: doc.updated_by.clone(),
                    })
                }
                None => Ok(SyncResultKind::Empty),
            }
        }
    }
}

/// Automatic two-way reconciliation used at sign-in, startup and whenever the
/// Account/MiBucks page is opened. No user choice: content hashes detect
/// equality and timestamps decide which side is newer.
fn auto_sync_cloud(
    profile: &mut AccountProfile,
    local_settings: &Settings,
    local_settings_ts: i64,
    synced_settings: &mut Option<cloud::SyncedSettings>,
) -> Result<SyncResultKind, String> {
    // ---- Progress: local registry snapshot vs cloud document -----------------
    let local_progress = cloud::export_progress().ok();
    let local_progress_ts = cloud::local_progress_timestamp();
    let cloud_progress = cloud::download_doc(profile, cloud::PROGRESS_KEY)?;
    let progress_result = match (cloud_progress, local_progress) {
        (Some(doc), Some(local_bytes)) => {
            let cloud_bytes = cloud::progress_bytes(&doc.value)?;
            let cloud_ts = cloud::downloaded_at(&doc);
            if cloud_bytes == local_bytes {
                SyncResultKind::InSync { at: cloud_ts }
            } else if cloud_ts > local_progress_ts {
                // Cloud copy is newer (for example a GRAM Tracker reward or a
                // TheButcherID card purchase on another device).
                let updated_by = doc.updated_by.clone();
                cloud::import_progress(&cloud_bytes)?;
                wallet::invalidate_file();
                SyncResultKind::Downloaded {
                    at: cloud_ts,
                    updated_by,
                }
            } else {
                // Local registry was modified later (game just finished here).
                upload_local_progress(profile, &local_bytes, Some(doc.version))?
            }
        }
        (Some(doc), None) => {
            let cloud_bytes = cloud::progress_bytes(&doc.value)?;
            let updated_by = doc.updated_by.clone();
            let cloud_ts = cloud::downloaded_at(&doc);
            cloud::import_progress(&cloud_bytes)?;
            wallet::invalidate_file();
            SyncResultKind::Downloaded {
                at: cloud_ts,
                updated_by,
            }
        }
        (None, Some(local_bytes)) => upload_local_progress(profile, &local_bytes, Some(0))?,
        (None, None) => SyncResultKind::Empty,
    };

    // ---- Portable launcher settings ------------------------------------------
    let local_cloud_settings = cloud::SyncedSettings::from_settings(local_settings);
    let local_value = local_cloud_settings.to_value();
    match cloud::download_doc(profile, cloud::SETTINGS_KEY)? {
        Some(doc) => {
            let cloud_synced = cloud::SyncedSettings::from_value(&doc.value);
            let cloud_value = cloud_synced.to_value();
            if cloud_value != local_value {
                if cloud::downloaded_at(&doc) > local_settings_ts {
                    *synced_settings = Some(cloud_synced);
                } else {
                    match cloud::upload_doc(
                        profile,
                        cloud::SETTINGS_KEY,
                        &local_value,
                        Some(doc.version),
                    )? {
                        cloud::UploadResult::Saved { .. } => {}
                        cloud::UploadResult::Conflict { .. } => {
                            if let Some(latest) =
                                cloud::download_doc(profile, cloud::SETTINGS_KEY)?
                            {
                                *synced_settings =
                                    Some(cloud::SyncedSettings::from_value(&latest.value));
                            }
                        }
                    }
                }
            }
        }
        None => {
            let _ = cloud::upload_doc(
                profile,
                cloud::SETTINGS_KEY,
                &local_value,
                Some(0),
            )?;
        }
    }

    Ok(progress_result)
}

/// Paints the Home artwork as a subtle 3D card following the cursor: a
/// perspective warp (yaw/pitch), opposite parallax shift, slight overscan and
/// soft directional lighting toward the cursor.
fn paint_home_backdrop(
    p: &egui::Painter,
    tex: &egui::TextureHandle,
    full: Rect,
    parallax: Vec2,
    alpha: u8,
) {
    use eframe::egui::epaint::{Mesh, Vertex};
    if alpha == 0 {
        return;
    }
    let px = parallax.x.clamp(-1.0, 1.0);
    let py = parallax.y.clamp(-1.0, 1.0);
    let strength = px.abs().max(py.abs()).clamp(0.0, 1.0);
    let overscan = 1.0 + 0.11 * strength;
    let yaw = px.to_radians() * 4.0;
    let pitch = -py.to_radians() * 3.0;
    let (sin_y, cos_y) = yaw.sin_cos();
    let (sin_x, cos_x) = pitch.sin_cos();
    let center = full.center();
    let half_w = full.width() * 0.5 * overscan;
    let half_h = full.height() * 0.5 * overscan;
    let dist = 1900.0_f32;
    let shift = vec2(-px * 13.0, -py * 8.0);
    let cols = 18u32;
    let rows = 11u32;
    let mut mesh = Mesh::default();
    mesh.texture_id = tex.id();
    for row in 0..=rows {
        let v = row as f32 / rows as f32;
        for col in 0..=cols {
            let u = col as f32 / cols as f32;
            let x = (u - 0.5) * 2.0 * half_w;
            let y = (v - 0.5) * 2.0 * half_h;
            let x1 = x * cos_y;
            let z1 = -x * sin_y;
            let y2 = y * cos_x - z1 * sin_x;
            let z2 = y * sin_x + z1 * cos_x;
            let f = dist / (dist + z2);
            let pos = Pos2::new(
                center.x + shift.x + x1 * f,
                center.y + shift.y + y2 * f,
            );
            let light_dir = (u - 0.5) * 2.0 * px + (v - 0.5) * 2.0 * py;
            let shade = (250.0 + 7.0 * light_dir).clamp(230.0, 255.0) as u8;
            mesh.vertices.push(Vertex {
                pos,
                uv: Pos2::new(u, v),
                color: Color32::from_rgba_unmultiplied(shade, shade, shade, alpha),
            });
        }
    }
    let stride = cols + 1;
    for row in 0..rows {
        for col in 0..cols {
            let i = row * stride + col;
            let a = i as u32;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            mesh.indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Downloads and decodes an avatar photo (JPEG/PNG) with the system curl.exe.
fn fetch_avatar_image(url: &str) -> Result<AvatarImage, String> {
    let out = crate::game_update::hidden_command("curl.exe")
        .args([
            "-sS",
            "-L",
            "--fail",
            "--max-time",
            "20",
            "-A",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) TheButcherLauncher/1.11",
            url,
        ])
        .output()
        .map_err(|e| format!("curl.exe недоступен: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("Не удалось загрузить аватар.".to_owned());
    }
    let image = image::load_from_memory(&out.stdout)
        .map_err(|e| format!("Формат аватара не поддерживается: {e}"))?;
    let image = if image.width() > 512 || image.height() > 512 {
        image.thumbnail(512, 512)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(AvatarImage {
        width: width as usize,
        height: height as usize,
        rgba: rgba.into_raw(),
    })
}
