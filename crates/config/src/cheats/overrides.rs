//! User cheat state. Original `.cht` collections are never modified.

use crate::library::archive::ARCHIVE_SEPARATOR;
use crate::library::Archive;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const HASH_PREFIX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheatOverrides {
    /// ROM guard used to keep same-named games from sharing a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rom_hash: Option<String>,
    #[serde(default)]
    pub enabled: HashMap<String, bool>,
}

pub fn cheat_key(index: usize, code: &str) -> String {
    format!("{}|{}", index, code)
}

impl CheatOverrides {
    pub fn enabled_for(&self, index: usize, code: &str, default: bool) -> bool {
        self.enabled
            .get(&cheat_key(index, code))
            .copied()
            .unwrap_or(default)
    }

    pub fn set_enabled(&mut self, index: usize, code: &str, enabled: bool) {
        self.enabled.insert(cheat_key(index, code), enabled);
    }

    pub fn clear_cheat(&mut self, index: usize, code: &str) {
        self.enabled.remove(&cheat_key(index, code));
    }

    pub fn is_empty(&self) -> bool {
        self.enabled.is_empty()
    }
}

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn hash_from_prefix(data: &[u8]) -> String {
    let n = data.len().min(HASH_PREFIX_BYTES);
    format!("{:016x}-{:x}", fnv1a_64(&data[..n]), data.len())
}

fn hash_plain_rom(rom_path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(rom_path).ok()?;
    let mut buf = vec![0u8; HASH_PREFIX_BYTES];
    let n = file.read(&mut buf).ok()?;
    let size = file.metadata().ok()?.len();
    let hash = fnv1a_64(&buf[..n]);
    Some(format!("{:016x}-{:x}", hash, size))
}

fn hash_pseudo_rom(archive_path: &str, entry: &str) -> Option<String> {
    let archive = Archive::open(Path::new(archive_path))?;
    let bytes = archive.read(entry)?;
    Some(hash_from_prefix(&bytes))
}

fn rom_hash(rom_path: &Path) -> Option<String> {
    let raw = rom_path.to_string_lossy();
    if let Some((archive, entry)) = raw.split_once(ARCHIVE_SEPARATOR) {
        return hash_pseudo_rom(archive, entry);
    }
    hash_plain_rom(rom_path)
}

fn sanitized_name(rom_path: &Path) -> String {
    let raw = crate::library::display_name(rom_path);
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else {
            out.push(c);
        }
    }
    let trimmed = out.trim().trim_end_matches('.').trim();
    let name: String = if trimmed.is_empty() {
        "Untitled".to_string()
    } else {
        trimmed.chars().take(120).collect()
    };
    name
}

fn console_component(console: &str) -> String {
    let mut out = String::with_capacity(console.len());
    for c in console.chars() {
        if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else {
            out.push(c);
        }
    }
    let trimmed = out.trim().trim_end_matches('.').trim();
    if trimmed.is_empty() {
        "unknown".to_string()
    } else {
        trimmed.to_string()
    }
}

fn game_name(rom_path: &Path) -> String {
    format!("{}.cheats.json", sanitized_name(rom_path))
}

pub fn path_for(base_dir: &Path, rom_path: &Path, console: &str) -> Option<PathBuf> {
    Some(
        base_dir
            .join("games")
            .join(console_component(console))
            .join(game_name(rom_path)),
    )
}

pub fn path_for_standalone(base_dir: &Path, core_stem: &str) -> PathBuf {
    base_dir
        .join("games")
        .join(format!("standalone-{}.cheats.json", core_stem))
}

fn hash_matches(overrides: &CheatOverrides, current: Option<&str>) -> bool {
    overrides
        .rom_hash
        .as_deref()
        .is_none_or(|saved| current.is_none_or(|current| saved == current))
}

pub fn load(base_dir: &Path, rom_path: &Path, console: &str) -> Option<CheatOverrides> {
    let path = path_for(base_dir, rom_path, console)?;
    let text = std::fs::read_to_string(path).ok()?;
    let overrides = serde_json::from_str::<CheatOverrides>(&text).ok()?;
    let hash = rom_hash(rom_path);
    hash_matches(&overrides, hash.as_deref()).then_some(overrides)
}

pub fn load_standalone(base_dir: &Path, core_stem: &str) -> Option<CheatOverrides> {
    let path = path_for_standalone(base_dir, core_stem);
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save(
    base_dir: &Path,
    rom_path: &Path,
    console: &str,
    overrides: &CheatOverrides,
) -> std::io::Result<()> {
    let hash = rom_hash(rom_path)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "cannot hash ROM"))?;
    let path = path_for(base_dir, rom_path, console)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "cannot name ROM"))?;
    let mut data = overrides.clone();
    data.rom_hash = Some(hash);
    write_json(&path, &data)
}

pub fn save_standalone(
    base_dir: &Path,
    core_stem: &str,
    overrides: &CheatOverrides,
) -> std::io::Result<()> {
    write_json(&path_for_standalone(base_dir, core_stem), overrides)
}

pub fn delete(base_dir: &Path, rom_path: &Path, console: &str) -> std::io::Result<()> {
    let path = path_for(base_dir, rom_path, console)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "cannot name ROM"))?;
    remove_if_present(&path)
}

fn write_json(path: &Path, overrides: &CheatOverrides) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(overrides)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, text)
}

fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_stable() {
        assert_eq!(cheat_key(7, "AAAA-BBBB"), "7|AAAA-BBBB");
    }

    #[test]
    fn readable_name_path_and_hash_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "retro-cheat-overrides-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let rom = dir.join("Sonic & Knuckles (World).md");
        std::fs::write(&rom, b"rom bytes").unwrap();

        let path = path_for(&dir, &rom, "genesis").unwrap();
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            "Sonic & Knuckles (World).cheats.json"
        );
        assert_eq!(
            path.parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap(),
            "genesis"
        );

        let mut overrides = CheatOverrides::default();
        overrides.set_enabled(0, "AAAA", true);
        save(&dir, &rom, "genesis", &overrides).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("rom_hash"));
        assert!(load(&dir, &rom, "genesis")
            .unwrap()
            .enabled_for(0, "AAAA", false));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn override_wins_over_default() {
        let mut o = CheatOverrides::default();
        assert!(!o.enabled_for(1, "A", false));
        o.set_enabled(1, "A", true);
        assert!(o.enabled_for(1, "A", false));
        o.clear_cheat(1, "A");
        assert!(!o.enabled_for(1, "A", false));
    }
}
