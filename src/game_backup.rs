//! Background backup of the game folder and integrity restore.
//!
//! On startup the launcher keeps an up-to-date copy of the game files in
//! `%APPDATA%\TheButcherLauncher\game_backup` (manifest + file copies).
//! "Восстановление" compares the current game files against that manifest
//! (size + FNV-1a hash) and copies back every deleted or modified file.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    path: String,
    size: u64,
    hash: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Manifest {
    game_dir: String,
    files: Vec<Entry>,
}

pub struct RestoreReport {
    pub restored: usize,
}

fn backup_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("THE_BUTCHER_BACKUP_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    crate::settings::settings_dir().join("game_backup")
}

fn hash_file(path: &Path) -> std::io::Result<u64> {
    let mut f = fs::File::open(path)?;
    let mut buf = [0u8; 64 * 1024];
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    Ok(hash)
}

fn collect_files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let ft = entry.file_type()?;
            if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                out.push(path);
            }
        }
    }
    Ok(out)
}

fn load_manifest(path: &Path) -> Option<Manifest> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Creates (or repairs) the backup copy of `game_dir` on a background thread.
/// `force` rebuilds the backup even if an older one for the same folder exists
/// (used after the game was updated to a new version).
pub fn ensure_backup_async(game_dir: PathBuf, force: bool) -> Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let root = backup_root();
            let files_dir = root.join("files");
            let manifest_path = root.join("manifest.json");

            // Existing backup for the same game folder with all stored files present?
            if let Some(m) = load_manifest(&manifest_path).filter(|_| !force) {
                if Path::new(&m.game_dir) == game_dir && !m.files.is_empty() {
                    let all_present = m.files.iter().all(|e| files_dir.join(&e.path).is_file());
                    if all_present {
                        // Same file count as the live folder means the baseline is still
                        // valid; hash comparisons happen on restore, not here.
                        if let Ok(current) = collect_files(&game_dir) {
                            if current.len() == m.files.len() {
                                return Ok(());
                            }
                        } else {
                            // The game folder itself is gone: keep the backup so that
                            // "Восстановление" can bring every file back.
                            return Ok(());
                        }
                    }
                }
            }

            if !game_dir.is_dir() {
                return Err("папка с игрой не найдена".to_owned());
            }

            let _ = fs::remove_dir_all(&files_dir);
            let _ = fs::remove_file(&manifest_path);
            fs::create_dir_all(&files_dir).map_err(|e| e.to_string())?;

            let files = collect_files(&game_dir).map_err(|e| e.to_string())?;
            let mut entries = Vec::with_capacity(files.len());
            for src in files {
                let rel = src.strip_prefix(&game_dir).map_err(|e| e.to_string())?;
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                let dst = files_dir.join(rel);
                if let Some(parent) = dst.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.display()))?;
                let size = fs::metadata(&src).map_err(|e| e.to_string())?.len();
                let hash = hash_file(&dst).map_err(|e| e.to_string())?;
                entries.push(Entry {
                    path: rel_str,
                    size,
                    hash,
                });
            }

            let manifest = Manifest {
                game_dir: game_dir.display().to_string(),
                files: entries,
            };
            let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
            let tmp = root.join("manifest.json.tmp");
            fs::write(&tmp, &json).map_err(|e| e.to_string())?;
            if fs::rename(&tmp, &manifest_path).is_err() {
                let _ = fs::remove_file(&tmp);
                fs::write(&manifest_path, json).map_err(|e| e.to_string())?;
            }
            Ok(())
        })();
        let _ = tx.send(result);
    });
    rx
}

/// Restores deleted or modified files of `game_dir` from the backup copy.
pub fn restore_async(game_dir: PathBuf) -> Receiver<Result<RestoreReport, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = (|| -> Result<RestoreReport, String> {
            let root = backup_root();
            let files_dir = root.join("files");
            let manifest = load_manifest(&root.join("manifest.json"))
                .ok_or_else(|| "Резервная копия ещё не готова — попробуйте чуть позже".to_owned())?;
            if Path::new(&manifest.game_dir) != game_dir {
                return Err("Резервная копия относится к другой папке игры".to_owned());
            }
            let mut restored = 0usize;
            for e in &manifest.files {
                let src = files_dir.join(&e.path);
                if !src.is_file() {
                    return Err(format!("В резервной копии отсутствует файл {}", e.path));
                }
                let dst = game_dir.join(&e.path);
                let mut needs_restore = true;
                if let Ok(meta) = fs::metadata(&dst) {
                    if meta.is_file() && meta.len() == e.size {
                        if let Ok(h) = hash_file(&dst) {
                            needs_restore = h != e.hash;
                        }
                    }
                }
                if needs_restore {
                    if let Some(parent) = dst.parent() {
                        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
                    }
                    fs::copy(&src, &dst).map_err(|err| format!("{}: {err}", e.path))?;
                    restored += 1;
                }
            }
            Ok(RestoreReport { restored })
        })();
        let _ = tx.send(result);
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("butcher_backup_test_{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn backup_and_restore_roundtrip() {
        let root = temp_root("roundtrip");
        let game = root.join("game");
        let backup = root.join("backup");
        fs::create_dir_all(game.join("data")).unwrap();
        fs::write(game.join("a.txt"), b"ALPHA").unwrap();
        fs::write(game.join("data/b.dat"), b"BRAVO-BRAVO").unwrap();
        std::env::set_var("THE_BUTCHER_BACKUP_DIR", &backup);

        ensure_backup_async(game.clone(), false).recv().unwrap().unwrap();
        assert!(backup.join("manifest.json").is_file());

        // Second run with an intact folder is a quick no-op.
        ensure_backup_async(game.clone(), false).recv().unwrap().unwrap();

        // Modify content (same size as well), delete a file.
        fs::write(game.join("a.txt"), b"BRAVO").unwrap();
        fs::write(game.join("data/b.dat"), b"XXXXX-XXXXX").unwrap();
        fs::remove_file(game.join("a.txt")).unwrap();
        fs::write(game.join("a.txt"), b"ALPHA").unwrap(); // restored manually, then...
        fs::write(game.join("a.txt"), b"ALPHX").unwrap(); // ...modified with same size
        fs::remove_file(game.join("data/b.dat")).unwrap();

        let report = restore_async(game.clone()).recv().unwrap().unwrap();
        assert_eq!(report.restored, 2);
        assert_eq!(fs::read(game.join("a.txt")).unwrap(), b"ALPHA");
        assert_eq!(fs::read(game.join("data/b.dat")).unwrap(), b"BRAVO-BRAVO");

        // Nothing to restore afterwards.
        let report = restore_async(game.clone()).recv().unwrap().unwrap();
        assert_eq!(report.restored, 0);

        // Whole folder deleted -> restore brings every file back.
        fs::remove_dir_all(&game).unwrap();
        let report = restore_async(game.clone()).recv().unwrap().unwrap();
        assert_eq!(report.restored, 2);
        assert_eq!(fs::read(game.join("a.txt")).unwrap(), b"ALPHA");
        assert_eq!(fs::read(game.join("data/b.dat")).unwrap(), b"BRAVO-BRAVO");

        std::env::remove_var("THE_BUTCHER_BACKUP_DIR");
        let _ = fs::remove_dir_all(&root);
    }
}
