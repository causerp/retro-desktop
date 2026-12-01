//! Quick cheat index. Scans names only. Does not parse `.cht` files.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const CACHE_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheatIndex {
    pub version: u32,
    /// Cheap fingerprint of the cheats directory structure. Used to
    /// invalidate the name-only cache when a cheat is added or removed.
    pub fingerprint: u64,
    pub consoles: BTreeMap<String, CheatConsole>,
}

impl Default for CheatIndex {
    fn default() -> Self {
        Self {
            version: CACHE_VERSION,
            fingerprint: 0,
            consoles: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheatConsole {
    /// Normalized cheat name -> actual `.cht` stem.
    pub folder_files: BTreeMap<String, String>,
    pub archive: Option<String>,
    /// Normalized cheat name -> actual archive member stem.
    pub archive_files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheatSource {
    Folder(PathBuf),
    Archive { path: PathBuf, entry: String },
}

/// RetroArch cheat database files often replace characters that are
/// awkward in filenames. This is not fuzzy matching: both sides are
/// normalized before exact comparison.
pub fn cheat_name_key(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '&' | '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect()
}

pub fn load_or_scan(cheats_dir: &Path, cache_path: &Path) -> CheatIndex {
    let fingerprint = cheats_fingerprint(cheats_dir);
    if let Ok(text) = std::fs::read_to_string(cache_path) {
        if let Ok(index) = serde_json::from_str::<CheatIndex>(&text) {
            if index.version == CACHE_VERSION && index.fingerprint == fingerprint {
                return index;
            }
        }
    }
    let index = scan_with_fingerprint(cheats_dir, fingerprint);
    let _ = write_cache(cache_path, &index);
    index
}

pub fn scan(cheats_dir: &Path) -> CheatIndex {
    let fingerprint = cheats_fingerprint(cheats_dir);
    scan_with_fingerprint(cheats_dir, fingerprint)
}

fn scan_with_fingerprint(cheats_dir: &Path, fingerprint: u64) -> CheatIndex {
    let mut consoles: BTreeMap<String, CheatConsole> = BTreeMap::new();

    let Ok(entries) = std::fs::read_dir(cheats_dir) else {
        return CheatIndex::default();
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };

        if path.is_dir() {
            let mut files = BTreeMap::new();
            if let Ok(children) = std::fs::read_dir(&path) {
                for child in children.flatten() {
                    let child_path = child.path();
                    if !child_path.is_file() {
                        continue;
                    }
                    if ext_lower(&child_path).as_deref() != Some("cht") {
                        continue;
                    }
                    let Some(stem) = child_path.file_stem().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    files.insert(cheat_name_key(stem), stem.to_string());
                }
            }
            consoles.entry(name.to_string()).or_default().folder_files = files;
            continue;
        }

        let Some(ext) = ext_lower(&path) else {
            continue;
        };
        if ext != "zip" && ext != "7z" {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(archive) = crate::library::Archive::open(&path) else {
            continue;
        };

        let mut files = BTreeMap::new();
        for member in archive.list() {
            let member_path = Path::new(&member);
            if ext_lower(member_path).as_deref() != Some("cht") {
                continue;
            }
            let Some(member_stem) = member_path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            files.insert(cheat_name_key(member_stem), member_stem.to_string());
        }

        let entry = consoles.entry(stem.to_string()).or_default();
        entry.archive = Some(name.to_string());
        entry.archive_files = files;
    }

    CheatIndex {
        version: CACHE_VERSION,
        fingerprint,
        consoles,
    }
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn modified_nanos(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}

fn cheats_fingerprint(cheats_dir: &Path) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let Ok(entries) = std::fs::read_dir(cheats_dir) else {
        return hash;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        hash_bytes(&mut hash, name.to_string_lossy().as_bytes());
        if let Ok(meta) = entry.metadata() {
            hash_u64(&mut hash, meta.len());
            hash_u64(&mut hash, modified_nanos(&meta));
        }
        if path.is_dir() {
            let Ok(children) = std::fs::read_dir(&path) else {
                continue;
            };
            let mut children: Vec<_> = children.flatten().collect();
            children.sort_by_key(std::fs::DirEntry::file_name);
            for child in children {
                hash_bytes(&mut hash, child.file_name().to_string_lossy().as_bytes());
                if let Ok(meta) = child.metadata() {
                    hash_u64(&mut hash, meta.len());
                    hash_u64(&mut hash, modified_nanos(&meta));
                }
            }
        }
    }
    hash
}

impl CheatIndex {
    pub fn has_game(&self, rdb_name: &str, game_name: &str) -> bool {
        let key = cheat_name_key(game_name);
        self.consoles.get(rdb_name).is_some_and(|console| {
            console.folder_files.contains_key(&key) || console.archive_files.contains_key(&key)
        })
    }

    pub fn source(
        &self,
        cheats_dir: &Path,
        rdb_name: &str,
        game_name: &str,
    ) -> Option<CheatSource> {
        let console = self.consoles.get(rdb_name)?;
        let key = cheat_name_key(game_name);

        if let Some(actual) = console.folder_files.get(&key) {
            return Some(CheatSource::Folder(
                cheats_dir.join(rdb_name).join(format!("{}.cht", actual)),
            ));
        }

        let archive_name = console.archive.as_ref()?;
        let actual = console.archive_files.get(&key)?;

        Some(CheatSource::Archive {
            path: cheats_dir.join(archive_name),
            entry: format!("{}.cht", actual),
        })
    }
}

fn ext_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
}

fn write_cache(path: &Path, index: &CheatIndex) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp_os = path.as_os_str().to_owned();
    tmp_os.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp_os);
    let text = serde_json::to_vec_pretty(index)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("retro-cheats-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cheat_name_key_normalizes_ampersand() {
        assert_eq!(
            cheat_name_key("Sonic & Knuckles (World)"),
            "Sonic _ Knuckles (World)"
        );
    }

    #[test]
    fn scans_folder_names_only() {
        let dir = temp_dir("folder");
        let folder = dir.join("Sega - Mega Drive - Genesis");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Sonic.cht"), b"not parsed").unwrap();

        let index = scan(&dir);
        assert!(index.has_game("Sega - Mega Drive - Genesis", "Sonic"));
        assert!(!index.has_game("Sega - Mega Drive - Genesis", "Mario"));
        assert!(!index.has_game("Nintendo - NES", "Sonic"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalized_folder_lookup_uses_actual_filename() {
        let dir = temp_dir("normalized-folder");
        let folder = dir.join("Sega - Mega Drive - Genesis");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Sonic _ Knuckles (World).cht"), b"not parsed").unwrap();

        let index = scan(&dir);
        assert!(index.has_game("Sega - Mega Drive - Genesis", "Sonic & Knuckles (World)"));

        let source = index
            .source(
                &dir,
                "Sega - Mega Drive - Genesis",
                "Sonic & Knuckles (World)",
            )
            .expect("source");
        assert_eq!(
            source,
            CheatSource::Folder(folder.join("Sonic _ Knuckles (World).cht"))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_ignores_oversizedcht() {
        let dir = temp_dir("oversize");
        let folder = dir.join("Nintendo - NES");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("Big.cht");
        std::fs::write(&path, vec![b'x'; super::super::cht::MAX_CHT_BYTES + 1]).unwrap();

        let index = scan(&dir);
        assert!(index.has_game("Nintendo - NES", "Big"));
        assert!(super::super::parse_cht(&std::fs::read(path).unwrap()).is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn cache_invalidates_when_cheat_added() {
        let dir = temp_dir("cache-invalidate");
        let cheats = dir.join("cheats");
        let console = cheats.join("Sega - Mega Drive - Genesis");
        std::fs::create_dir_all(&console).unwrap();
        let cache = dir.join("cache").join("cheats.json");

        let before = load_or_scan(&cheats, &cache);
        assert!(!before.has_game("Sega - Mega Drive - Genesis", "Sonic & Knuckles (World)"));

        std::fs::write(
            console.join("Sonic _ Knuckles (World).cht"),
            b"cheats = 0\n",
        )
        .unwrap();
        let after = load_or_scan(&cheats, &cache);
        assert!(after.has_game("Sega - Mega Drive - Genesis", "Sonic & Knuckles (World)"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
