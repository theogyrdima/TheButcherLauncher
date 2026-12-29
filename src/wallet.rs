//! MiStrike wallet + TheButcherStudios MiBucks activity ledger.
//!
//! The game writes its MiBucks balance to `mistrike_wallet.json` in the
//! launcher root folder (`C:\Program Files\TheButcherLauncher` or the active
//! data root) whenever coins, the selected skin or unlocked skins change. The
//! launcher reads that file (and falls back to the MiStrike registry save) to
//! show the balance and attaches `coins` / `skin` / `unlocked_mask` to the
//! `mistrike` cloud document saved in the authorized TheButcherID account.
//!
//! Activity across TheButcherStudios services is recorded in
//! `mibucks_ledger.json`:
//!   * GRAM Tracker — Block Blast minigame rewards (`gram-tracker-games` doc);
//!   * TheButcherID — profile card shop purchases;
//!   * MiStrike — in-game rewards, skins and other balance changes.

use crate::firebase;
use crate::settings;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const WALLET_FILE: &str = "mistrike_wallet.json";
pub const LEDGER_FILE: &str = "mibucks_ledger.json";
pub const LEDGER_VERSION: u32 = 2;
const MAX_LEDGER_ENTRIES: usize = 200;

pub const SERVICE_GRAM: &str = "GRAM Tracker";
pub const SERVICE_ID: &str = "TheButcherID";
pub const SERVICE_MISTRIKE: &str = "MiStrike";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WalletInfo {
    #[serde(default)]
    pub coins: i64,
    #[serde(default)]
    pub skin: i64,
    #[serde(default)]
    pub unlocked_mask: i64,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub launcher_pid: i64,
    #[serde(default)]
    pub updated_at: i64,
    /// True when the snapshot came from the game's wallet file.
    #[serde(skip)]
    pub from_game: bool,
}

pub fn wallet_file() -> PathBuf {
    settings::settings_dir().join(WALLET_FILE)
}

fn hidden_command(program: &str) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = std::process::Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new(program)
    }
}

fn parse_reg_i64(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        i64::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<i64>().ok()
    }
}

fn parse_reg_output(text: &str, prefix: &str) -> Option<i64> {
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with(prefix) {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let _name = parts.next();
        let _kind = parts.next();
        if let Some(value) = parts.next().and_then(parse_reg_i64) {
            return Some(value);
        }
    }
    None
}

/// Reads a DWORD value whose name starts with `prefix` from the MiStrike
/// registry key (`HKCU\Software\MiStrike\MiStrike`), e.g. `MiStrikeCoins_`.
pub fn registry_value(prefix: &str) -> Option<i64> {
    let out = hidden_command("reg.exe")
        .args(["query", &firebase::registry_key()])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_reg_output(&text, prefix)
}

/// Registry fallback used when the game has not written the wallet file yet
/// (or after a cloud progress download replaced the registry contents).
pub fn from_registry() -> Option<WalletInfo> {
    let coins = registry_value("MiStrikeCoins_")?;
    Some(WalletInfo {
        coins: coins.max(0),
        skin: registry_value("MiStrikeSkin_").unwrap_or(0),
        unlocked_mask: registry_value("MiStrikeUnlockedSkins_").unwrap_or(0),
        account_id: String::new(),
        username: String::new(),
        launcher_pid: 0,
        updated_at: 0,
        from_game: false,
    })
}

/// Reads the wallet file written by the game (no registry fallback).
pub fn read_file() -> Option<WalletInfo> {
    let text = fs::read_to_string(wallet_file()).ok()?;
    let mut info: WalletInfo = serde_json::from_str(&text).ok()?;
    info.from_game = true;
    info.coins = info.coins.max(0);
    Some(info)
}

/// Reads the wallet snapshot: the game's file first, registry fallback second.
pub fn read_wallet() -> Option<WalletInfo> {
    if let Some(info) = read_file() {
        return Some(info);
    }
    from_registry()
}

/// Reads the wallet for a specific TheButcherID account. The game's file is
/// only trusted when it belongs to that account (or records no account id);
/// otherwise the per-Windows-user registry value is used.
pub fn wallet_for_account(account_id: &str) -> Option<WalletInfo> {
    let info = read_wallet()?;
    if info.from_game
        && !info.account_id.is_empty()
        && !account_id.is_empty()
        && info.account_id != account_id
    {
        return from_registry();
    }
    Some(info)
}

/// Drops the cached wallet file (used after importing newer cloud progress so
/// the fresh registry balance is picked up).
pub fn invalidate_file() {
    let _ = fs::remove_file(wallet_file());
}

/// Formats MiBucks with thin grouping spaces: 1500 -> "1 500".
pub fn format_coins(coins: i64) -> String {
    let digits = coins.max(0).to_string();
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(*b as char);
    }
    out
}

fn plural_ru<'a>(n: i64, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    let n = n.abs();
    let (n10, n100) = (n % 10, n % 100);
    if n10 == 1 && n100 != 11 {
        one
    } else if (2..=4).contains(&n10) && !(12..=14).contains(&n100) {
        few
    } else {
        many
    }
}

fn count_label(n: i64, one: &str, few: &str, many: &str) -> String {
    format!("{} {}", format_coins(n), plural_ru(n, one, few, many))
}

// ---------------------------------------------------------------------------
// MiBucks activity ledger
// ---------------------------------------------------------------------------

/// Category of a MiBucks operation shown in the MiBucks section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Accrual,
    Debit,
    Other,
}

/// Where a balance snapshot came from (decides how a change is labelled).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalletSource {
    /// Local `mistrike_wallet.json` written by the game.
    Game,
    /// Cloud progress finished by the GRAM Tracker Block Blast minigame.
    CloudGram { at: i64 },
    /// Cloud progress changed by the TheButcherID profile card shop.
    CloudShop { card: String, at: i64 },
    /// Cloud progress uploaded by the launcher / MiStrike itself.
    CloudMistrike { at: i64 },
    /// Cloud progress changed by an unknown client.
    CloudOther { updated_by: String, at: i64 },
    /// Registry-only fallback (baseline update, no generated operation).
    Registry,
}

/// One line in the MiBucks activity list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub id: u64,
    #[serde(default)]
    pub event_id: String,
    pub kind: EntryKind,
    #[serde(default)]
    pub service: String,
    pub title: String,
    pub detail: String,
    /// Signed change: positive for accruals, negative for debits.
    pub amount: i64,
    #[serde(default)]
    pub balance_after: i64,
    /// Unix timestamp in seconds.
    pub at: i64,
}

/// Ledger state for one MiBucks account (keyed by TheButcherID or `local`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BankAccount {
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub initialized: bool,
    #[serde(default)]
    pub coins: i64,
    #[serde(default)]
    pub skin: i64,
    #[serde(default)]
    pub unlocked_mask: i64,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub entries: Vec<LedgerEntry>,
}

impl BankAccount {
    /// Adds an event unless its `event_id` is already present. Returns true
    /// when the list changed.
    fn add_event(&mut self, mut ev: LedgerEntry) -> bool {
        if !ev.event_id.is_empty() && self.entries.iter().any(|e| e.event_id == ev.event_id) {
            return false;
        }
        self.next_id = self.next_id.wrapping_add(1);
        ev.id = self.next_id;
        self.entries.push(ev);
        self.entries
            .sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
        if self.entries.len() > MAX_LEDGER_ENTRIES {
            self.entries.truncate(MAX_LEDGER_ENTRIES);
        }
        true
    }
}

/// Persistent MiBucks activity ledger (`mibucks_ledger.json` in the root).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BankLedger {
    #[serde(default = "ledger_version")]
    pub version: u32,
    #[serde(default)]
    pub accounts: BTreeMap<String, BankAccount>,
}

fn ledger_version() -> u32 {
    LEDGER_VERSION
}

impl Default for BankLedger {
    fn default() -> Self {
        Self {
            version: LEDGER_VERSION,
            accounts: BTreeMap::new(),
        }
    }
}

pub fn ledger_file() -> PathBuf {
    settings::settings_dir().join(LEDGER_FILE)
}

/// Key of the wallet owner in the ledger (`account_id` or `local`).
pub fn account_key(wallet: &WalletInfo) -> String {
    let id = wallet.effective_account();
    if id.is_empty() {
        "local".to_owned()
    } else {
        id.to_owned()
    }
}

impl BankLedger {
    pub fn load() -> Self {
        let mut ledger: BankLedger = fs::read_to_string(ledger_file())
            .ok()
            .and_then(|raw| serde_json::from_str::<BankLedger>(&raw).ok())
            .unwrap_or_default();
        if ledger.version < LEDGER_VERSION {
            // Version 1 entries were synthetic bank-style rows (opening
            // balance, generic changes); drop them and keep only the baseline.
            for account in ledger.accounts.values_mut() {
                account.entries.retain(|e| !e.event_id.is_empty());
            }
            ledger.version = LEDGER_VERSION;
        }
        ledger
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = settings::settings_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let path = ledger_file();
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
        if fs::rename(&tmp, &path).is_err() {
            let _ = fs::remove_file(&tmp);
            fs::write(&path, json.as_bytes()).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn account_for(&self, wallet: &WalletInfo) -> Option<&BankAccount> {
        self.accounts.get(&account_key(wallet))
    }

    /// Reconciles the ledger with a fresh wallet snapshot. Returns true when
    /// the account state or its entries changed and should be saved.
    pub fn apply_wallet(&mut self, wallet: &WalletInfo, now: i64, source: WalletSource) -> bool {
        self.version = LEDGER_VERSION;
        let key = account_key(wallet);
        let new_coins = wallet.coins.max(0);
        let wallet_ts = if wallet.updated_at > 0 {
            wallet.updated_at
        } else {
            now
        };
        let source_ts = match &source {
            WalletSource::CloudGram { at }
            | WalletSource::CloudShop { at, .. }
            | WalletSource::CloudMistrike { at }
            | WalletSource::CloudOther { at, .. } => *at,
            _ => 0,
        };
        let at = if source_ts > 0 { source_ts } else { wallet_ts };

        let account = self.accounts.entry(key.clone()).or_default();
        if !account.initialized || account.account_id.is_empty() {
            account.account_id = key;
            account.initialized = true;
            account.coins = new_coins;
            account.skin = wallet.skin;
            account.unlocked_mask = wallet.unlocked_mask;
            return true;
        }

        let delta = new_coins - account.coins;
        let mut changed = false;

        match &source {
            // Baseline-only sources: no synthetic operation is generated.
            WalletSource::CloudGram { .. } | WalletSource::Registry => {}
            WalletSource::Game | WalletSource::CloudMistrike { .. } => {
                let cloud = matches!(source, WalletSource::CloudMistrike { .. });
                let prefix = if cloud { "miStrike-cloud" } else { "miStrike" };
                let new_bits = wallet.unlocked_mask & !account.unlocked_mask;
                let unlocked_names = skin_names_from_bits(new_bits);
                if delta != 0 {
                    let (kind, title, detail) = if delta > 0 {
                        (
                            EntryKind::Accrual,
                            "Награда в MiStrike".to_owned(),
                            "Игровой прогресс".to_owned(),
                        )
                    } else if !unlocked_names.is_empty() {
                        if unlocked_names.len() == 1 {
                            (
                                EntryKind::Debit,
                                format!("Покупка скина «{}» в MiStrike", unlocked_names[0]),
                                format!("Скин «{}»", unlocked_names[0]),
                            )
                        } else {
                            (
                                EntryKind::Debit,
                                "Покупка скинов в MiStrike".to_owned(),
                                format!("Скины {}", skin_title_list(&unlocked_names)),
                            )
                        }
                    } else if wallet.skin != account.skin {
                        let name = mistrike_skin_name(wallet.skin.max(0));
                        (
                            EntryKind::Debit,
                            format!("Покупка скина «{name}» в MiStrike"),
                            format!("Скин «{name}»"),
                        )
                    } else {
                        (
                            EntryKind::Debit,
                            "Траты в MiStrike".to_owned(),
                            "Игровой прогресс".to_owned(),
                        )
                    };
                    let ev = LedgerEntry {
                        id: 0,
                        event_id: format!("{prefix}:{at}:{delta}:{new_coins}:{}", account.next_id + 1),
                        kind,
                        service: SERVICE_MISTRIKE.to_owned(),
                        title,
                        detail,
                        amount: delta,
                        balance_after: new_coins,
                        at,
                    };
                    if account.add_event(ev) {
                        changed = true;
                    }
                } else if wallet.skin != account.skin || wallet.unlocked_mask != account.unlocked_mask {
                    let (title, detail) = if !unlocked_names.is_empty() {
                        (
                            "Открыты скины в MiStrike".to_owned(),
                            format!("Скины {}", skin_title_list(&unlocked_names)),
                        )
                    } else {
                        (
                            "Смена скина в MiStrike".to_owned(),
                            format!("Скин «{}»", mistrike_skin_name(wallet.skin.max(0))),
                        )
                    };
                    let ev = LedgerEntry {
                        id: 0,
                        event_id: format!(
                            "{prefix}-other:{at}:{}:{}",
                            wallet.skin, wallet.unlocked_mask
                        ),
                        kind: EntryKind::Other,
                        service: SERVICE_MISTRIKE.to_owned(),
                        title,
                        detail,
                        amount: 0,
                        balance_after: new_coins,
                        at,
                    };
                    if account.add_event(ev) {
                        changed = true;
                    }
                }
            }
            WalletSource::CloudShop { card, .. } => {
                if delta != 0 {
                    let (kind, title, detail) = if delta < 0 {
                        (
                            EntryKind::Debit,
                            purchase_card_title(card, delta),
                            "Магазин карточек".to_owned(),
                        )
                    } else {
                        (
                            EntryKind::Other,
                            "Синхронизация с TheButcherID".to_owned(),
                            "Баланс обновлён из аккаунта".to_owned(),
                        )
                    };
                    let ev = LedgerEntry {
                        id: 0,
                        event_id: format!("shop:{at}:{delta}:{card}"),
                        kind,
                        service: SERVICE_ID.to_owned(),
                        title,
                        detail,
                        amount: delta,
                        balance_after: new_coins,
                        at,
                    };
                    if account.add_event(ev) {
                        changed = true;
                    }
                }
            }
            WalletSource::CloudOther { updated_by, .. } => {
                if delta != 0 {
                    let by = updated_by.trim();
                    let detail = if by.is_empty() {
                        "Синхронизация с TheButcherID".to_owned()
                    } else {
                        format!("Синхронизация · {by}")
                    };
                    let ev = LedgerEntry {
                        id: 0,
                        event_id: format!("cloud:{at}:{delta}:{by}"),
                        kind: EntryKind::Other,
                        service: SERVICE_ID.to_owned(),
                        title: "Обновление баланса".to_owned(),
                        detail,
                        amount: delta,
                        balance_after: new_coins,
                        at,
                    };
                    if account.add_event(ev) {
                        changed = true;
                    }
                }
            }
        }

        if account.coins != new_coins
            || account.skin != wallet.skin
            || account.unlocked_mask != wallet.unlocked_mask
        {
            account.coins = new_coins;
            account.skin = wallet.skin;
            account.unlocked_mask = wallet.unlocked_mask;
            changed = true;
        }
        changed
    }

    /// Merges external service events (e.g. GRAM Tracker Block Blast rewards)
    /// into the account ledger, deduplicating by `event_id`.
    pub fn merge_events(
        &mut self,
        account_id: &str,
        wallet: Option<&WalletInfo>,
        events: Vec<LedgerEntry>,
    ) -> bool {
        self.version = LEDGER_VERSION;
        let key = account_id.trim();
        if key.is_empty() {
            return false;
        }
        let account = self.accounts.entry(key.to_owned()).or_default();
        if !account.initialized || account.account_id.is_empty() {
            account.account_id = key.to_owned();
            account.initialized = true;
            if let Some(w) = wallet {
                account.coins = w.coins.max(0);
                account.skin = w.skin;
                account.unlocked_mask = w.unlocked_mask;
            }
        }
        let mut changed = false;
        for ev in events {
            // Authoritative TheButcherID shop history replaces a fallback
            // ledger entry detected earlier from a cloud balance delta.
            if ev.event_id.starts_with("shop-activity:") && ev.kind == EntryKind::Debit {
                let before = account.entries.len();
                account.entries.retain(|e| {
                    !(e.event_id.starts_with("shop:")
                        && !e.event_id.starts_with("shop-activity:")
                        && e.kind == ev.kind
                        && e.service == ev.service
                        && e.amount == ev.amount
                        && (e.at - ev.at).abs() <= 300)
                });
                if account.entries.len() != before {
                    changed = true;
                }
            }
            if account.add_event(ev) {
                changed = true;
            }
        }
        changed
    }
}

/// Human-readable name of a TheButcherID profile card style.
pub fn card_name(id: &str) -> Option<&'static str> {
    match id.trim().to_ascii_lowercase().as_str() {
        "classic" => Some("Классика"),
        "frost" => Some("Мороз"),
        "midnight" => Some("Полночь"),
        "mint" => Some("Мята"),
        "sakura" => Some("Сакура"),
        "gold" => Some("Золото"),
        _ => None,
    }
}

fn purchase_card_title(card: &str, delta: i64) -> String {
    if let Some(name) = card_name(card) {
        return format!("Покупка карточки «{name}»");
    }
    match delta.abs() {
        150 => "Покупка карточки «Мороз»".to_owned(),
        250 => "Покупка карточки «Сакура»".to_owned(),
        400 => "Покупка карточки «Золото»".to_owned(),
        _ => "Покупка карточки".to_owned(),
    }
}

fn extract_quoted(text: &str) -> Option<&str> {
    let start = text.find('«')? + '«'.len_utf8();
    let rest = &text[start..];
    let end = rest.find('»')?;
    let name = rest[..end].trim();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn parse_spent_mibucks(detail: &str) -> Option<i64> {
    let idx = detail.find("Списано")?;
    let rest = detail[idx + "Списано".len()..].trim();
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ' ')
        .filter(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<i64>().ok()
    }
}

fn parse_iso_unix(value: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|dt| dt.timestamp())
}

/// Parses the `shop_activity` list returned by TheButcherID (`/api/client/me`)
/// into ledger events: real card purchases become debits and profile card
/// changes become "other" entries. Used to restore historical operations.
pub fn parse_thebutcher_shop_events(account: &Value) -> Vec<LedgerEntry> {
    let mut out = Vec::new();
    let Some(items) = account.get("shop_activity").and_then(Value::as_array) else {
        return out;
    };
    for item in items {
        let title = item.get("title").and_then(Value::as_str).unwrap_or("").trim();
        if title.is_empty() {
            continue;
        }
        let detail = item
            .get("detail")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let id = item.get("id").and_then(Value::as_str).unwrap_or("").trim();
        let created = item
            .get("created_at")
            .or_else(|| item.get("createdAt"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let Some(at) = parse_iso_unix(created) else {
            continue;
        };
        let event_id = if id.is_empty() {
            format!("shop-activity:{at}:{title}")
        } else {
            format!("shop-activity:{id}")
        };
        if title.starts_with("Куплена карточка") {
            let Some(price) = parse_spent_mibucks(detail).filter(|price| *price > 0) else {
                continue;
            };
            let title_out = match extract_quoted(title) {
                Some(name) => format!("Покупка карточки «{name}»"),
                None => "Покупка карточки".to_owned(),
            };
            out.push(LedgerEntry {
                id: 0,
                event_id,
                kind: EntryKind::Debit,
                service: SERVICE_ID.to_owned(),
                title: title_out,
                detail: "Магазин карточек".to_owned(),
                amount: -price,
                balance_after: 0,
                at,
            });
        } else if title.starts_with("Карточка профиля") {
            let detail_out = match extract_quoted(detail) {
                Some(name) => format!("Магазин карточек · Активна карточка «{name}»"),
                None => "Магазин карточек".to_owned(),
            };
            out.push(LedgerEntry {
                id: 0,
                event_id,
                kind: EntryKind::Other,
                service: SERVICE_ID.to_owned(),
                title: "Смена карточки профиля".to_owned(),
                detail: detail_out,
                amount: 0,
                balance_after: 0,
                at,
            });
        }
    }
    out
}

/// MiStrike skin names in index order (ShooterContent.SkinNames).
pub const MISTRIKE_SKIN_NAMES: [&str; 16] = [
    "БЕЗУМНАЯ",
    "ДОБРАЯ",
    "КОРОТКОВОЛОСАЯ",
    "КЕПОЧКА",
    "СПЯЩАЯ",
    "МИЛА",
    "2D-МИТА",
    "ТЁМНАЯ",
    "ЧИБИ",
    "ЯДРО",
    "ЖУТКАЯ",
    "МАЛЫШКА",
    "МАНЕКЕН",
    "НАСТОЯЩАЯ",
    "ИГРОК",
    "ФАММ СОУЛ",
];

/// MiStrike skin prices in MiBucks (ShooterContent.SkinPrices).
pub const MISTRIKE_SKIN_PRICES: [i64; 16] = [
    100, 150, 250, 400, 600, 200, 300, 450, 500, 650, 700, 750, 800, 900, 0, 1500,
];

/// Display name of a MiStrike skin index.
pub fn mistrike_skin_name(index: i64) -> String {
    if (0..16).contains(&index) {
        MISTRIKE_SKIN_NAMES[index as usize].to_owned()
    } else {
        format!("№{}", index.max(0))
    }
}

fn skin_names_from_bits(mask: i64) -> Vec<String> {
    let mut out = Vec::new();
    for (index, name) in MISTRIKE_SKIN_NAMES.iter().enumerate() {
        if (mask & (1 << index)) != 0 && MISTRIKE_SKIN_PRICES[index] > 0 {
            out.push((*name).to_owned());
        }
    }
    out
}

fn skin_title_list(names: &[String]) -> String {
    names
        .iter()
        .map(|name| format!("«{name}»"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Classifies a cloud `mistrike` document update by its `updated_by` value.
pub fn classify_cloud_update(updated_by: &str, profile_card: &str, at: i64) -> WalletSource {
    let by = updated_by.trim();
    let lower = by.to_lowercase();
    if lower.contains("gram tracker") {
        WalletSource::CloudGram { at }
    } else if lower.contains("магазин") || lower.contains("thebutcherid") {
        WalletSource::CloudShop {
            card: profile_card.trim().to_owned(),
            at,
        }
    } else if lower.is_empty() || lower.contains("thebutcherlauncher") {
        WalletSource::CloudMistrike { at }
    } else {
        WalletSource::CloudOther {
            updated_by: by.to_owned(),
            at,
        }
    }
}

/// Parses GRAM Tracker Block Blast rewards from the `gram-tracker-games` cloud
/// document into ledger events.
pub fn parse_gram_blockblast_events(value: &Value) -> Vec<LedgerEntry> {
    let mut out = Vec::new();
    let Some(recent) = value
        .get("games")
        .and_then(|g| g.get("blockblast"))
        .and_then(|b| b.get("recent"))
        .and_then(Value::as_array)
    else {
        return out;
    };
    for item in recent {
        if !item
            .get("credited")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            continue;
        }
        let reward = item.get("reward").and_then(Value::as_i64).unwrap_or(0);
        if reward <= 0 {
            continue;
        }
        let id = item.get("id").and_then(Value::as_str).unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        let score = item.get("score").and_then(Value::as_i64).unwrap_or(0).max(0);
        let lines = item.get("lines").and_then(Value::as_i64).unwrap_or(0).max(0);
        let raw_at = item.get("at").and_then(Value::as_i64).unwrap_or(0);
        let at = if raw_at > 10_000_000_000 {
            raw_at / 1000
        } else {
            raw_at
        };
        let detail = format!(
            "{} · {}",
            count_label(score, "очко", "очка", "очков"),
            count_label(lines, "линия", "линии", "линий")
        );
        out.push(LedgerEntry {
            id: 0,
            event_id: format!("blockblast:{id}"),
            kind: EntryKind::Accrual,
            service: SERVICE_GRAM.to_owned(),
            title: "Награда за мини-игру Block Blast".to_owned(),
            detail,
            amount: reward,
            balance_after: 0,
            at,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Preview data (screenshots / UI preview)
// ---------------------------------------------------------------------------

/// Deterministic sample wallet used for screenshots/UI preview
/// (`THE_BUTCHER_BANK_PREVIEW=1`).
pub fn preview_wallet(now: i64) -> WalletInfo {
    WalletInfo {
        coins: 2450,
        skin: 14,
        unlocked_mask: 16384,
        account_id: "tb_7c44ed958a43".to_owned(),
        username: "theogyrdima".to_owned(),
        launcher_pid: 0,
        updated_at: now,
        from_game: true,
    }
}

/// Sample MiBucks activity for screenshots/UI preview.
pub fn preview_ledger(now: i64) -> BankLedger {
    let wallet = preview_wallet(now);
    let key = account_key(&wallet);
    let day = 86_400i64;
    let mut account = BankAccount {
        account_id: key.clone(),
        initialized: true,
        coins: 2450,
        skin: 14,
        unlocked_mask: 16384,
        next_id: 0,
        entries: Vec::new(),
    };
    let mut push = |kind, service: &str, title: &str, detail: &str, amount, at, event_id: &str| {
        account.add_event(LedgerEntry {
            id: 0,
            event_id: event_id.to_owned(),
            kind,
            service: service.to_owned(),
            title: title.to_owned(),
            detail: detail.to_owned(),
            amount,
            balance_after: 0,
            at,
        });
    };
    push(
        EntryKind::Accrual,
        SERVICE_GRAM,
        "Награда за мини-игру Block Blast",
        "3 663 очка · 38 линий",
        73,
        now - 3_600,
        "preview:blockblast:1",
    );
    push(
        EntryKind::Accrual,
        SERVICE_GRAM,
        "Награда за мини-игру Block Blast",
        "478 очков · 5 линий",
        9,
        now - 7_200,
        "preview:blockblast:2",
    );
    push(
        EntryKind::Debit,
        SERVICE_ID,
        "Покупка карточки «Золото»",
        "Магазин карточек",
        -400,
        now - day,
        "preview:shop:1",
    );
    push(
        EntryKind::Accrual,
        SERVICE_GRAM,
        "Награда за мини-игру Block Blast",
        "1 240 очков · 15 линий",
        12,
        now - 2 * day,
        "preview:blockblast:3",
    );
    push(
        EntryKind::Debit,
        SERVICE_ID,
        "Покупка карточки «Мороз»",
        "Магазин карточек",
        -150,
        now - 3 * day,
        "preview:shop:2",
    );
    push(
        EntryKind::Accrual,
        SERVICE_MISTRIKE,
        "Награда в MiStrike",
        "Игровой прогресс",
        250,
        now - 600,
        "preview:mistrike:reward",
    );
    push(
        EntryKind::Debit,
        SERVICE_MISTRIKE,
        "Покупка скина «ДОБРАЯ» в MiStrike",
        "Скин «ДОБРАЯ»",
        -150,
        now - 1_800,
        "preview:mistrike:skin",
    );
    push(
        EntryKind::Other,
        SERVICE_MISTRIKE,
        "Смена скина в MiStrike",
        "Скин «ИГРОК»",
        0,
        now - 6 * day,
        "preview:skin:1",
    );
    let mut ledger = BankLedger::default();
    ledger.accounts.insert(key, account);
    ledger
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_registry_numbers() {
        assert_eq!(parse_reg_i64("0x5dc"), Some(1500));
        assert_eq!(parse_reg_i64("1500"), Some(1500));
        assert_eq!(parse_reg_i64("0x0"), Some(0));
        assert_eq!(parse_reg_i64("oops"), None);
    }

    #[test]
    fn parses_reg_output_by_value_name() {
        let sample = "\r\nHKEY_CURRENT_USER\\Software\\MiStrike\\MiStrike\r\n    MiSideSnowfallCoins_h4221817216    REG_DWORD    0xb8\r\n    MiStrikeCoins_h538022251    REG_DWORD    0x000000b8\r\n    MiStrikeSkin_h2098132748    REG_DWORD    0xe\r\n";
        assert_eq!(parse_reg_output(sample, "MiStrikeCoins_"), Some(184));
        assert_eq!(parse_reg_output(sample, "MiStrikeSkin_"), Some(14));
        assert_eq!(parse_reg_output(sample, "MiStrikeUnlockedSkins_"), None);
    }

    #[test]
    fn formats_coins_with_grouping() {
        assert_eq!(format_coins(0), "0");
        assert_eq!(format_coins(999), "999");
        assert_eq!(format_coins(1500), "1 500");
        assert_eq!(format_coins(1234567), "1 234 567");
    }

    #[test]
    fn wallet_info_roundtrip() {
        let info = WalletInfo {
            coins: 1500,
            skin: 15,
            unlocked_mask: 49152,
            account_id: "tb_7c44ed958a43".to_owned(),
            username: "theogyrdima".to_owned(),
            launcher_pid: 4242,
            updated_at: 1_798_500_000,
            from_game: true,
        };
        let json = serde_json::to_string(&info).unwrap();
        let parsed: WalletInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.coins, 1500);
        assert_eq!(parsed.skin, 15);
        assert_eq!(parsed.effective_account(), "tb_7c44ed958a43");
        assert!(!parsed.from_game);
    }

    #[test]
    fn ledger_has_no_synthetic_opening_entry() {
        let mut ledger = BankLedger::default();
        let wallet = WalletInfo {
            coins: 100,
            skin: 1,
            account_id: "tb_test".to_owned(),
            ..Default::default()
        };
        assert!(ledger.apply_wallet(&wallet, 1_000, WalletSource::Game));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.coins, 100);
        assert!(acc.entries.is_empty());
        // Repeating the same snapshot does nothing.
        assert!(!ledger.apply_wallet(&wallet, 1_010, WalletSource::Game));
    }

    #[test]
    fn ledger_labels_mistrike_and_other_events() {
        let mut ledger = BankLedger::default();
        let mut wallet = WalletInfo {
            coins: 100,
            skin: 1,
            unlocked_mask: 0,
            account_id: "tb_test".to_owned(),
            updated_at: 1_000,
            ..Default::default()
        };
        assert!(ledger.apply_wallet(&wallet, 1_000, WalletSource::Game));

        wallet.coins = 250;
        wallet.updated_at = 1_100;
        assert!(ledger.apply_wallet(&wallet, 1_100, WalletSource::Game));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries.len(), 1);
        assert_eq!(acc.entries[0].kind, EntryKind::Accrual);
        assert_eq!(acc.entries[0].service, SERVICE_MISTRIKE);
        assert_eq!(acc.entries[0].title, "Награда в MiStrike");
        assert_eq!(acc.entries[0].amount, 150);

        wallet.coins = 200;
        wallet.skin = 1;
        wallet.unlocked_mask = 1 << 1;
        wallet.updated_at = 1_200;
        assert!(ledger.apply_wallet(&wallet, 1_200, WalletSource::Game));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries[0].kind, EntryKind::Debit);
        assert_eq!(acc.entries[0].service, SERVICE_MISTRIKE);
        assert_eq!(acc.entries[0].title, "Покупка скина «ДОБРАЯ» в MiStrike");
        assert_eq!(acc.entries[0].detail, "Скин «ДОБРАЯ»");
        assert_eq!(acc.entries[0].amount, -50);

        // Same balance, only the selected skin changed -> Other entry.
        wallet.skin = 3;
        wallet.updated_at = 1_300;
        assert!(ledger.apply_wallet(&wallet, 1_300, WalletSource::Game));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries[0].kind, EntryKind::Other);
        assert_eq!(acc.entries[0].title, "Смена скина в MiStrike");
        assert_eq!(acc.entries[0].detail, "Скин «КЕПОЧКА»");
        assert_eq!(acc.entries[0].amount, 0);

        // No changes -> no new entry.
        assert!(!ledger.apply_wallet(&wallet, 1_400, WalletSource::Game));
    }

    #[test]
    fn ledger_labels_thebutcherid_shop_purchase() {
        let mut ledger = BankLedger::default();
        let mut wallet = WalletInfo {
            coins: 500,
            skin: 14,
            account_id: "tb_test".to_owned(),
            updated_at: 1_000,
            ..Default::default()
        };
        assert!(ledger.apply_wallet(&wallet, 1_000, WalletSource::Game));

        wallet.coins = 100;
        wallet.updated_at = 1_500;
        let source = classify_cloud_update("TheButcherID · Магазин", "gold", 1_500);
        assert_eq!(
            source,
            WalletSource::CloudShop {
                card: "gold".to_owned(),
                at: 1_500
            }
        );
        assert!(ledger.apply_wallet(&wallet, 1_500, source));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries[0].kind, EntryKind::Debit);
        assert_eq!(acc.entries[0].service, SERVICE_ID);
        assert_eq!(acc.entries[0].title, "Покупка карточки «Золото»");
        assert_eq!(acc.entries[0].detail, "Магазин карточек");
        assert_eq!(acc.entries[0].amount, -400);
    }

    #[test]
    fn ledger_merges_gram_events_once() {
        let value: Value = serde_json::from_str(
            r#"{"version":1,"games":{"blockblast":{"recent":[
                {"id":"g4337f918b3509c269886","score":3663,"lines":38,"reward":73,"credited":true,"at":1798568893566},
                {"id":"g7d8fcbed2f4eddfa10be","score":478,"lines":5,"reward":9,"credited":true,"at":1798568062627},
                {"id":"pending","score":900,"lines":9,"reward":9,"credited":false,"at":1798568062627},
                {"id":"zero","score":50,"lines":0,"reward":0,"credited":true,"at":1798568062627}
            ]}}}"#,
        )
        .unwrap();
        let events = parse_gram_blockblast_events(&value);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].service, SERVICE_GRAM);
        assert_eq!(events[0].kind, EntryKind::Accrual);
        assert_eq!(events[0].title, "Награда за мини-игру Block Blast");
        assert_eq!(events[0].detail, "3 663 очка · 38 линий");
        assert_eq!(events[0].amount, 73);
        assert_eq!(events[0].at, 1_798_568_893);
        assert_eq!(events[1].detail, "478 очков · 5 линий");

        let mut ledger = BankLedger::default();
        let wallet = preview_wallet(1_800_000_000);
        assert!(ledger.merge_events("tb_7c44ed958a43", Some(&wallet), events.clone()));
        assert!(!ledger.merge_events("tb_7c44ed958a43", Some(&wallet), events));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries.len(), 2);
        assert_eq!(acc.entries[0].amount, 73);
    }

    #[test]
    fn ledger_classifies_cloud_sources() {
        assert!(matches!(
            classify_cloud_update("GRAM Tracker · Block Blast", "", 10),
            WalletSource::CloudGram { at: 10 }
        ));
        assert!(matches!(
            classify_cloud_update("TheButcherLauncher", "", 10),
            WalletSource::CloudMistrike { at: 10 }
        ));
        assert!(matches!(
            classify_cloud_update("Some Other App", "", 10),
            WalletSource::CloudOther { at: 10, .. }
        ));
        assert_eq!(card_name("gold"), Some("Золото"));
        assert_eq!(card_name("unknown"), None);
    }

    #[test]
    fn ledger_drops_v1_bank_entries() {
        let json = r#"{"version":1,"accounts":{"tb_test":{"account_id":"tb_test","initialized":true,"coins":111,"skin":14,"unlocked_mask":16384,"next_id":1,"entries":[{"id":1,"kind":"other","title":"Открытие счёта","detail":"Входящий остаток MiBucks","amount":111,"balance_after":111,"at":100}]}}}"#;
        let mut ledger: BankLedger = serde_json::from_str(json).unwrap();
        if ledger.version < LEDGER_VERSION {
            for account in ledger.accounts.values_mut() {
                account.entries.retain(|e| !e.event_id.is_empty());
            }
            ledger.version = LEDGER_VERSION;
        }
        let acc = ledger.accounts.get("tb_test").unwrap();
        assert!(acc.entries.is_empty());
        assert_eq!(acc.coins, 111);
    }

    #[test]
    fn parses_recovered_thebutcherid_shop_activity() {
        let account: Value = serde_json::from_str(
            r#"{
              "shop_activity": [
                {"id":"ev_purchase","title":"Куплена карточка «Золото»","detail":"Списано 400 MiBucks из сохранения MiStrike. Карточка применена.","created_at":"2026-12-29T15:15:08.542Z"},
                {"id":"ev_equip","title":"Карточка профиля изменена","detail":"Активна карточка «Золото».","created_at":"2026-12-29T17:41:00.951Z"},
                {"id":"ev_bad","title":"Куплена карточка «Мороз»","detail":"Списано 0 MiBucks","created_at":"2026-12-29T17:41:00.951Z"}
              ]
            }"#,
        )
        .unwrap();
        let events = parse_thebutcher_shop_events(&account);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, EntryKind::Debit);
        assert_eq!(events[0].service, SERVICE_ID);
        assert_eq!(events[0].title, "Покупка карточки «Золото»");
        assert_eq!(events[0].detail, "Магазин карточек");
        assert_eq!(events[0].amount, -400);
        assert_eq!(events[0].event_id, "shop-activity:ev_purchase");
        assert!(events[0].at > 1_798_500_000);
        assert_eq!(events[1].kind, EntryKind::Other);
        assert_eq!(events[1].title, "Смена карточки профиля");
        assert_eq!(
            events[1].detail,
            "Магазин карточек · Активна карточка «Золото»"
        );
        assert_eq!(events[1].amount, 0);
    }

    #[test]
    fn shop_activity_replaces_cloud_delta_fallback_entry() {
        let mut ledger = BankLedger::default();
        let mut wallet = WalletInfo {
            coins: 500,
            account_id: "tb_test".to_owned(),
            updated_at: 1_798_557_000,
            ..Default::default()
        };
        assert!(ledger.apply_wallet(&wallet, 1_798_557_000, WalletSource::Game));
        wallet.coins = 100;
        let source = classify_cloud_update("TheButcherID · Магазин", "gold", 1_798_557_293);
        assert!(ledger.apply_wallet(&wallet, 1_798_557_293, source));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries.len(), 1);
        assert!(acc.entries[0].event_id.starts_with("shop:"));

        let account: Value = serde_json::from_str(
            r#"{"shop_activity":[{"id":"ev_purchase","title":"Куплена карточка «Золото»","detail":"Списано 400 MiBucks из сохранения MiStrike. Карточка применена.","created_at":"2026-12-29T15:14:53Z"}]}"#,
        )
        .unwrap();
        let events = parse_thebutcher_shop_events(&account);
        assert!(ledger.merge_events("tb_test", Some(&wallet), events));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries.len(), 1);
        assert_eq!(acc.entries[0].event_id, "shop-activity:ev_purchase");
        assert_eq!(acc.entries[0].amount, -400);
    }

    #[test]
    fn ledger_serializes_roundtrip() {
        let ledger = preview_ledger(1_800_000_000);
        let json = serde_json::to_string(&ledger).unwrap();
        let parsed: BankLedger = serde_json::from_str(&json).unwrap();
        let wallet = preview_wallet(1_800_000_000);
        let acc = parsed.account_for(&wallet).unwrap();
        assert_eq!(acc.coins, 2450);
        assert_eq!(acc.entries.len(), 8);
        assert_eq!(acc.entries[0].service, SERVICE_MISTRIKE);
        assert_eq!(acc.entries[0].title, "Награда в MiStrike");
        assert_eq!(acc.entries[1].title, "Покупка скина «ДОБРАЯ» в MiStrike");
        assert_eq!(acc.entries[4].title, "Покупка карточки «Золото»");
        assert!(acc
            .entries
            .iter()
            .any(|e| e.title == "Награда в MiStrike" && e.amount == 250));
        assert!(acc
            .entries
            .iter()
            .any(|e| e.title == "Покупка скина «ДОБРАЯ» в MiStrike" && e.amount == -150));
    }
}

impl WalletInfo {
    /// Account id recorded in the wallet snapshot (empty when unknown).
    pub fn effective_account(&self) -> &str {
        self.account_id.trim()
    }
}
