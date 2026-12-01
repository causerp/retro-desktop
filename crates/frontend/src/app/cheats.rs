//! Cheat resolution helpers. Exact matching only.
//!
//! No fallback and no guessing:
//! - RDB name comes from the exact matched `GameEntry.rdb_name`.
//! - Game name comes from the exact matched `GameEntry.name`.
//! - Game names are normalized before lookup so RetroArch-style
//!   filename artifacts like `&` -> `_` match without fuzzy fallback.

use crate::library::LibraryCache;
use app_config::cheats::overrides as cheat_overrides;
use app_config::{
    load_game_cheats, load_or_scan, scan as scan_cheats, CheatIndex, CheatOverrides, CheatSource,
};
use retro_core::ipc::CheatCode;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct CheatEntry {
    pub index: u32,
    pub desc: String,
    pub code: String,
    pub enabled: bool,
    pub default_enabled: bool,
}

#[derive(Debug, Clone)]
pub struct CheatSet {
    pub console_key: String,
    pub rdb_name: String,
    pub game_name: String,
    pub source: CheatSource,
    pub entries: Vec<CheatEntry>,
    pub overrides: CheatOverrides,
}

fn base_dir(config_path: &Path) -> &Path {
    config_path.parent().unwrap_or_else(|| Path::new("."))
}

fn cheat_search_dirs(config_path: &Path) -> Vec<std::path::PathBuf> {
    let base = base_dir(config_path);
    let mut dirs = vec![base.join("cheats")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("cheats"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("assets").join("generated").join("cheats"));
        dirs.push(cwd.join("assets").join("cheats"));
    }
    dirs.sort();
    dirs.dedup();
    dirs
}

fn merge_index(into: &mut CheatIndex, from: CheatIndex) {
    for (name, console) in from.consoles {
        let target = into.consoles.entry(name).or_default();
        target.folder_files.extend(console.folder_files);
        target.archive_files.extend(console.archive_files);
        if target.archive.is_none() {
            target.archive = console.archive;
        }
    }
}

fn index_cache_path(config_path: &Path) -> std::path::PathBuf {
    base_dir(config_path)
        .join("library")
        .join("cache")
        .join("cheats.json")
}

pub fn load_index(config_path: &Path) -> CheatIndex {
    let dirs = cheat_search_dirs(config_path);
    let mut merged = CheatIndex::default();
    for (i, dir) in dirs.iter().enumerate() {
        let index = if i == 0 {
            load_or_scan(dir, &index_cache_path(config_path))
        } else {
            scan_cheats(dir)
        };
        merge_index(&mut merged, index);
    }
    merged
}

pub fn load_set(
    config_path: &Path,
    index: &CheatIndex,
    console_key: &str,
    rdb_name: &str,
    game_name: &str,
    rom_path: Option<&Path>,
    standalone_stem: Option<&str>,
) -> Option<CheatSet> {
    if rdb_name.is_empty() || game_name.is_empty() {
        return None;
    }

    let loaded = cheat_search_dirs(config_path)
        .iter()
        .find_map(|dir| load_game_cheats(dir, index, rdb_name, game_name))?;
    let overrides = match standalone_stem {
        Some(stem) => {
            cheat_overrides::load_standalone(base_dir(config_path), stem).unwrap_or_default()
        }
        None => match rom_path {
            Some(rom) => {
                cheat_overrides::load(base_dir(config_path), rom, console_key).unwrap_or_default()
            }
            None => CheatOverrides::default(),
        },
    };

    let entries = loaded
        .cheats
        .into_iter()
        .map(|cheat| {
            let enabled = overrides.enabled_for(cheat.index, &cheat.code, cheat.enabled);
            CheatEntry {
                index: cheat.index as u32,
                desc: cheat.desc,
                code: cheat.code,
                enabled,
                default_enabled: cheat.enabled,
            }
        })
        .collect();

    Some(CheatSet {
        console_key: console_key.to_string(),
        rdb_name: rdb_name.to_string(),
        game_name: game_name.to_string(),
        source: loaded.source,
        entries,
        overrides,
    })
}

pub fn for_library_entry(config_path: &Path, entry: &app_config::ScanEntry) -> Option<CheatSet> {
    let metadata = entry.metadata.as_ref()?;
    if metadata.rdb_name.is_empty() {
        return None;
    }

    let primary_name = if metadata.name.is_empty() {
        entry.name.clone()
    } else {
        metadata.name.clone()
    };
    let index = load_index(config_path);

    // Exact aliases only. RDB names sometimes drop a region suffix that
    // is still present in the filename, so try the archive member or
    // ROM file stem after the RDB name. No fuzzy matching.
    let mut names = vec![primary_name];
    if let Some(stem) = entry_file_stem(&entry.path) {
        if !names.iter().any(|name| name == &stem) {
            names.push(stem);
        }
    }

    for game_name in &names {
        if let Some(set) = load_set(
            config_path,
            &index,
            &entry.console,
            &metadata.rdb_name,
            game_name,
            Some(&entry.path),
            None,
        ) {
            return Some(set);
        }
    }
    None
}

fn entry_file_stem(path: &Path) -> Option<String> {
    let text = path.to_string_lossy();
    let member = text
        .rsplit_once('|')
        .map_or(text.as_ref(), |(_, member)| member);
    Path::new(member)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::to_string)
}

pub fn for_library_path(
    config_path: &Path,
    library_cache: &LibraryCache,
    path: &Path,
) -> Option<CheatSet> {
    for entries in library_cache.per_console.values() {
        if let Some(entry) = entries.iter().find(|entry| entry.path == path) {
            return for_library_entry(config_path, entry);
        }
    }
    None
}

/// Exact archive-entry lookup for ROM picker multi-file loads.
pub fn for_library_archive_primary(
    config_path: &Path,
    library_cache: &LibraryCache,
    archive_path: &Path,
    primary_entry: &str,
) -> Option<CheatSet> {
    let pseudo = format!("{}|{}", archive_path.display(), primary_entry);
    for_library_path(config_path, library_cache, Path::new(&pseudo))
}

/// Only enabled cheats are sent on game load.
///
/// A fresh core starts clean after `retro_cheat_reset`; registering
/// disabled cheat entries can cause cores with fragile cheat backends
/// to misbehave. Live toggles still send explicit enable/disable events.
pub fn payload(set: &CheatSet) -> Vec<CheatCode> {
    set.entries
        .iter()
        .filter(|cheat| cheat.enabled)
        .map(|cheat| CheatCode {
            index: cheat.index,
            enabled: true,
            code: cheat.code.clone(),
        })
        .collect()
}

pub fn save_overrides(
    config_path: &Path,
    console_key: &str,
    rom_path: Option<&Path>,
    standalone_stem: Option<&str>,
    overrides: &CheatOverrides,
) -> std::io::Result<()> {
    if let Some(stem) = standalone_stem {
        cheat_overrides::save_standalone(base_dir(config_path), stem, overrides)
    } else if let Some(rom) = rom_path {
        cheat_overrides::save(base_dir(config_path), rom, console_key, overrides)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_config::{GameEntry, ScanEntry};
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "retro-cheat-app-test-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn library_entry_falls_back_to_archive_member_stem() {
        let dir = temp_dir("alias");
        let console = dir.join("cheats").join("Sega - Mega Drive - Genesis");
        std::fs::create_dir_all(&console).unwrap();
        std::fs::write(
            console.join("Sonic _ Knuckles (World).cht"),
            b"cheats = 1\ncheat0_desc = \"Lives\"\ncheat0_code = \"AAAA\"\n",
        )
        .unwrap();

        let entry = ScanEntry {
            path: PathBuf::from("/tmp/library.7z|Sonic & Knuckles (World).md"),
            console: "genesis".into(),
            name: "Sonic & Knuckles".into(),
            crc32: 0,
            size: 0,
            mtime: 0,
            metadata: Some(GameEntry {
                name: "Sonic & Knuckles".into(),
                rdb_name: "Sega - Mega Drive - Genesis".into(),
                ..GameEntry::default()
            }),
            standalone: false,
        };

        let set = for_library_entry(&dir.join("config.json"), &entry).expect("cheat set");
        assert_eq!(set.entries.len(), 1);
        assert_eq!(set.game_name, "Sonic & Knuckles (World)");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
