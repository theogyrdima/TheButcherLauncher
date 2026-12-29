//! MiStrike wallet bridge.
//!
//! The game writes its MiBucks balance to `mistrike_wallet.json` in the
//! launcher root folder (`C:\Program Files\TheButcherLauncher` or the active
//! data root) whenever coins, the selected skin or unlocked skins change. The
//! launcher reads that file to show the balance and attaches `coins` / `skin` /
//! `unlocked_mask` to the `mistrike` cloud document saved in the authorized
//! TheButcherID account.

use crate::firebase;
use crate::settings;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const WALLET_FILE: &str = "mistrike_wallet.json";
pub const LEDGER_FILE: &str = "mibucks_ledger.json";
pub const LEDGER_VERSION: u32 = 1;
const MAX_LEDGER_ENTRIES: usize = 200;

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

/// Reads a DWORD value whose name starts with `prefix` from the MiStrike
/// registry key (`HKCU\Software\MiStrike\MiStrike`), e.g. `MiStrikeCoins_`.
pub fn registry_value(prefix: &str) -> Option<i64> {
    let out = hidden_command("reg.exe")
        .args(["query", &firebase::registry_key(), "/f", prefix, "/d"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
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

// ---------------------------------------------------------------------------
// MiBucks bank ledger
// ---------------------------------------------------------------------------

/// Category of a MiBucks operation shown in the bank section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Accrual,
    Debit,
    Other,
}

/// Where the balance snapshot came from (decides how a change is labelled).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalletSource {
    Game,
    Cloud,
    Registry,
}

/// One line in the MiBucks statement.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub id: u64,
    pub kind: EntryKind,
    pub title: String,
    pub detail: String,
    /// Signed change: positive for accruals, negative for debits.
    pub amount: i64,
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
    fn push_entry(
        &mut self,
        kind: EntryKind,
        title: String,
        detail: String,
        amount: i64,
        balance_after: i64,
        at: i64,
    ) {
        self.next_id = self.next_id.wrapping_add(1);
        self.entries.insert(
            0,
            LedgerEntry {
                id: self.next_id,
                kind,
                title,
                detail,
                amount,
                balance_after,
                at,
            },
        );
        if self.entries.len() > MAX_LEDGER_ENTRIES {
            self.entries.truncate(MAX_LEDGER_ENTRIES);
        }
    }
}

/// Persistent ledger of MiBucks operations (mibucks_ledger.json in the root).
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
        fs::read_to_string(ledger_file())
            .ok()
            .and_then(|raw| serde_json::from_str::<BankLedger>(&raw).ok())
            .unwrap_or_default()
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
        let at = if wallet.updated_at > 0 {
            wallet.updated_at
        } else {
            now
        };
        let new_coins = wallet.coins.max(0);
        let account = self.accounts.entry(key.clone()).or_default();
        if !account.initialized || account.account_id.is_empty() {
            account.account_id = key;
            account.initialized = true;
            account.coins = new_coins;
            account.skin = wallet.skin;
            account.unlocked_mask = wallet.unlocked_mask;
            account.next_id = 0;
            account.entries.clear();
            account.push_entry(
                EntryKind::Other,
                "Открытие счёта".to_owned(),
                "Входящий остаток MiBucks".to_owned(),
                new_coins,
                new_coins,
                at,
            );
            return true;
        }

        let delta = new_coins - account.coins;
        let mut changed = false;
        if delta != 0 {
            let (kind, title, detail) = match source {
                WalletSource::Game if delta > 0 => (
                    EntryKind::Accrual,
                    "Начисление MiBucks".to_owned(),
                    "Награда за игру в MiStrike".to_owned(),
                ),
                WalletSource::Game => {
                    let detail = if wallet.skin != account.skin {
                        "Покупка скина в MiStrike".to_owned()
                    } else if wallet.unlocked_mask != account.unlocked_mask {
                        "Открытие скинов в MiStrike".to_owned()
                    } else {
                        "Траты в MiStrike".to_owned()
                    };
                    (
                        EntryKind::Debit,
                        "Списание MiBucks".to_owned(),
                        detail,
                    )
                }
                WalletSource::Cloud => (
                    EntryKind::Other,
                    "Синхронизация с TheButcherID".to_owned(),
                    "Баланс обновлён из аккаунта".to_owned(),
                ),
                WalletSource::Registry => (
                    EntryKind::Other,
                    "Обновление баланса".to_owned(),
                    "Данные из реестра MiStrike".to_owned(),
                ),
            };
            account.push_entry(kind, title, detail, delta, new_coins, at);
            changed = true;
        } else if wallet.skin != account.skin || wallet.unlocked_mask != account.unlocked_mask {
            if wallet.unlocked_mask != account.unlocked_mask {
                let count = (wallet.unlocked_mask.max(0) as u64).count_ones();
                let detail = if count > 0 {
                    format!("Доступно скинов: {count}")
                } else {
                    "Набор скинов изменён".to_owned()
                };
                account.push_entry(
                    EntryKind::Other,
                    "Открыты скины".to_owned(),
                    detail,
                    0,
                    new_coins,
                    at,
                );
            } else {
                account.push_entry(
                    EntryKind::Other,
                    "Смена скина".to_owned(),
                    format!("Выбран скин №{}", wallet.skin.max(0)),
                    0,
                    new_coins,
                    at,
                );
            }
            changed = true;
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
}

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

/// Sample statement for screenshots/UI preview.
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
    account.push_entry(
        EntryKind::Other,
        "Открытие счёта".to_owned(),
        "Входящий остаток MiBucks".to_owned(),
        2000,
        2000,
        now - 7 * day,
    );
    account.push_entry(
        EntryKind::Accrual,
        "Начисление MiBucks".to_owned(),
        "Награда за игру в MiStrike".to_owned(),
        600,
        2600,
        now - 6 * day,
    );
    account.push_entry(
        EntryKind::Debit,
        "Списание MiBucks".to_owned(),
        "Покупка скина в MiStrike".to_owned(),
        -500,
        2100,
        now - 5 * day,
    );
    account.push_entry(
        EntryKind::Accrual,
        "Начисление MiBucks".to_owned(),
        "Награда за игру в MiStrike".to_owned(),
        250,
        2350,
        now - 4 * day,
    );
    account.push_entry(
        EntryKind::Debit,
        "Списание MiBucks".to_owned(),
        "Покупка скина в MiStrike".to_owned(),
        -150,
        2200,
        now - 3 * day,
    );
    account.push_entry(
        EntryKind::Other,
        "Смена скина".to_owned(),
        "Выбран скин №14".to_owned(),
        0,
        2200,
        now - 2 * day,
    );
    account.push_entry(
        EntryKind::Debit,
        "Списание MiBucks".to_owned(),
        "Открытие скинов в MiStrike".to_owned(),
        -300,
        1900,
        now - day,
    );
    account.push_entry(
        EntryKind::Accrual,
        "Начисление MiBucks".to_owned(),
        "Награда за игру в MiStrike".to_owned(),
        550,
        2450,
        now - 3600,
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
    fn ledger_tracks_accruals_debits_and_other() {
        let mut ledger = BankLedger::default();
        let mut wallet = WalletInfo {
            coins: 100,
            skin: 1,
            unlocked_mask: 0,
            account_id: "tb_test".to_owned(),
            username: "tester".to_owned(),
            updated_at: 1_000,
            ..Default::default()
        };
        assert!(ledger.apply_wallet(&wallet, 1_000, WalletSource::Game));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries.len(), 1);
        assert_eq!(acc.entries[0].kind, EntryKind::Other);
        assert_eq!(acc.entries[0].amount, 100);

        wallet.coins = 250;
        wallet.updated_at = 1_100;
        assert!(ledger.apply_wallet(&wallet, 1_100, WalletSource::Game));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries.len(), 2);
        assert_eq!(acc.entries[0].kind, EntryKind::Accrual);
        assert_eq!(acc.entries[0].amount, 150);
        assert_eq!(acc.entries[0].balance_after, 250);

        wallet.coins = 200;
        wallet.skin = 2;
        wallet.updated_at = 1_200;
        assert!(ledger.apply_wallet(&wallet, 1_200, WalletSource::Game));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries[0].kind, EntryKind::Debit);
        assert_eq!(acc.entries[0].amount, -50);
        assert_eq!(acc.entries[0].detail, "Покупка скина в MiStrike");

        // Same balance, only the selected skin changed -> Other entry.
        wallet.skin = 3;
        wallet.updated_at = 1_300;
        assert!(ledger.apply_wallet(&wallet, 1_300, WalletSource::Game));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries[0].kind, EntryKind::Other);
        assert_eq!(acc.entries[0].title, "Смена скина");

        // No changes -> no new entry.
        assert!(!ledger.apply_wallet(&wallet, 1_400, WalletSource::Game));

        // Cloud sync change -> Other.
        wallet.coins = 300;
        wallet.updated_at = 1_500;
        assert!(ledger.apply_wallet(&wallet, 1_500, WalletSource::Cloud));
        let acc = ledger.account_for(&wallet).unwrap();
        assert_eq!(acc.entries[0].kind, EntryKind::Other);
        assert_eq!(acc.entries[0].amount, 100);

        // A different account gets its own ledger key.
        let other = WalletInfo {
            coins: 5,
            account_id: "tb_other".to_owned(),
            ..Default::default()
        };
        assert!(ledger.apply_wallet(&other, 2_000, WalletSource::Game));
        assert_eq!(ledger.accounts.len(), 2);
        assert_eq!(ledger.account_for(&other).unwrap().coins, 5);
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
        assert_eq!(acc.entries[0].title, "Начисление MiBucks");
        assert_eq!(acc.entries.last().unwrap().title, "Открытие счёта");
    }

}

impl WalletInfo {
    /// Account id recorded in the wallet snapshot (empty when unknown).
    pub fn effective_account(&self) -> &str {
        self.account_id.trim()
    }

}
