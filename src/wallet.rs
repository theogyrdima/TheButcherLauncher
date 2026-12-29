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
use std::fs;
use std::path::PathBuf;

pub const WALLET_FILE: &str = "mistrike_wallet.json";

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
}

impl WalletInfo {
    /// Account id recorded in the wallet snapshot (empty when unknown).
    pub fn effective_account(&self) -> &str {
        self.account_id.trim()
    }
}
