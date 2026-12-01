//! Per-console and multi-console database collections.

use super::entry::GameEntry;
use super::mapping::console_for_rdb_filename;
use super::rdb::parse_rdb;
use std::collections::HashMap;
use std::path::PathBuf;

/// A single console's database, keyed by ROM CRC32.
pub struct ConsoleDb {
    pub console_key: String,
    pub entries: HashMap<u32, GameEntry>,
}

impl ConsoleDb {
    pub fn lookup(&self, crc32: u32) -> Option<&GameEntry> {
        self.entries.get(&crc32)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// All console databases loaded from a search path, plus any warnings
/// encountered along the way.
#[derive(Default)]
pub struct LibraryDb {
    per_console: HashMap<String, ConsoleDb>,
    warnings: Vec<String>,
}

impl LibraryDb {
    /// Scan `dirs` in order. First-found RDB per console wins; later
    /// duplicates are skipped. `.rdb` files that do not map to a
    /// console, fail to parse, or cannot be read are collected as
    /// warnings rather than aborting the load.
    pub fn load_from_dirs(dirs: &[PathBuf]) -> Self {
        let mut per_console: HashMap<String, ConsoleDb> = HashMap::new();
        let mut warnings: Vec<String> = Vec::new();

        for dir in dirs {
            let entries = match std::fs::read_dir(dir) {
                Ok(e) => e,
                Err(_) => continue, // missing dir is silent
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("rdb") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let Some(console_key) = console_for_rdb_filename(stem) else {
                    warnings.push(format!(
                        "database {} does not map to a known console; skipped",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ));
                    continue;
                };
                if per_console.contains_key(console_key) {
                    continue; // higher-priority dir already provided this
                }

                let bytes = match std::fs::read(&path) {
                    Ok(b) => b,
                    Err(e) => {
                        warnings.push(format!("cannot read {}: {}", path.display(), e));
                        continue;
                    }
                };
                let rdb = match parse_rdb(&bytes) {
                    Ok(r) => r,
                    Err(e) => {
                        warnings.push(format!("parse error in {}: {}", path.display(), e));
                        continue;
                    }
                };

                let mut db_entries = HashMap::with_capacity(rdb.entries.len());
                for rdb_entry in rdb.entries {
                    let mut game = GameEntry::from_rdb(console_key, rdb_entry);
                    game.rdb_name = stem.to_string();
                    db_entries.insert(game.crc32, game);
                }
                log::info!(
                    "Loaded {} entries for {} from {}",
                    db_entries.len(),
                    console_key,
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
                per_console.insert(
                    console_key.to_string(),
                    ConsoleDb {
                        console_key: console_key.to_string(),
                        entries: db_entries,
                    },
                );
            }
        }

        Self {
            per_console,
            warnings,
        }
    }

    pub fn lookup(&self, console_key: &str, crc32: u32) -> Option<&GameEntry> {
        self.per_console.get(console_key)?.lookup(crc32)
    }

    pub fn console(&self, key: &str) -> Option<&ConsoleDb> {
        self.per_console.get(key)
    }

    pub fn consoles(&self) -> impl Iterator<Item = &ConsoleDb> {
        self.per_console.values()
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn console_count(&self) -> usize {
        self.per_console.len()
    }

    pub fn entry_count(&self, console_key: &str) -> usize {
        self.per_console
            .get(console_key)
            .map(ConsoleDb::len)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::cast_possible_wrap)]
    fn build_rdb(entries: &[(u32, &str)]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"RARCHDB\0");
        buf.extend_from_slice(&[0u8; 8]); // metadata_offset placeholder

        for (crc, name) in entries {
            let record = rmpv::Value::Map(vec![
                (
                    rmpv::Value::from("crc"),
                    rmpv::Value::Binary(crc.to_be_bytes().to_vec()),
                ),
                (rmpv::Value::from("name"), rmpv::Value::from(*name)),
            ]);
            rmpv::encode::write_value(&mut buf, &record).unwrap();
        }

        buf.push(0xc0); // nil sentinel

        let metadata_offset = buf.len() as u64;
        let metadata = rmpv::Value::Map(vec![(
            rmpv::Value::from("count"),
            rmpv::Value::from(entries.len() as i64),
        )]);
        rmpv::encode::write_value(&mut buf, &metadata).unwrap();

        buf[8..16].copy_from_slice(&metadata_offset.to_be_bytes());
        buf
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("retro-lib-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn loads_and_looks_up() {
        let dir = temp_dir("basic");
        std::fs::write(
            dir.join("Sega - Mega Drive - Genesis.rdb"),
            build_rdb(&[(0xAABBCCDD, "Sonic")]),
        )
        .unwrap();

        let lib = LibraryDb::load_from_dirs(std::slice::from_ref(&dir));
        assert_eq!(lib.console_count(), 1);
        assert_eq!(lib.entry_count("genesis"), 1);
        let hit = lib.lookup("genesis", 0xAABBCCDD).expect("hit");
        assert_eq!(hit.name, "Sonic");
        assert_eq!(hit.console, "genesis");
        assert!(lib.warnings().is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unmapped_file_is_warning() {
        let dir = temp_dir("unmapped");
        // Name that maps to no console in consoles.dev.json / consoles.release.json.
        std::fs::write(
            dir.join("Unknown - Fake System.rdb"),
            build_rdb(&[(1, "Fake Game")]),
        )
        .unwrap();

        let lib = LibraryDb::load_from_dirs(std::slice::from_ref(&dir));
        assert_eq!(lib.console_count(), 0);
        assert_eq!(lib.warnings().len(), 1);
        assert!(lib.warnings()[0].contains("Unknown - Fake System"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn first_dir_wins() {
        let high = temp_dir("high");
        let low = temp_dir("low");
        std::fs::write(high.join("Sega - Game Gear.rdb"), build_rdb(&[(1, "High")])).unwrap();
        std::fs::write(low.join("Sega - Game Gear.rdb"), build_rdb(&[(2, "Low")])).unwrap();

        let lib = LibraryDb::load_from_dirs(&[high.clone(), low.clone()]);
        assert_eq!(lib.entry_count("gamegear"), 1);
        assert!(lib.lookup("gamegear", 1).is_some());
        assert!(lib.lookup("gamegear", 2).is_none());

        let _ = std::fs::remove_dir_all(&high);
        let _ = std::fs::remove_dir_all(&low);
    }

    #[test]
    fn missing_dirs_are_silent() {
        let nonexistent: &[PathBuf] = &[PathBuf::from("/this/does/not/exist/at/all")];
        let lib = LibraryDb::load_from_dirs(nonexistent);
        assert_eq!(lib.console_count(), 0);
        assert!(lib.warnings().is_empty());
    }

    #[test]
    fn malformed_rdb_is_warning() {
        let dir = temp_dir("malformed");
        std::fs::write(dir.join("Sega - Game Gear.rdb"), b"not an rdb").unwrap();

        let lib = LibraryDb::load_from_dirs(std::slice::from_ref(&dir));
        assert_eq!(lib.console_count(), 0);
        assert_eq!(lib.warnings().len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
