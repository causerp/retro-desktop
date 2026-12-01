//! Per-console folder paths. Cache is per-console (one file for all
//! folders). §11.68.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct LibrarySettings {
    /// Console key (`genesis`, `snes`, ...) -> list of folders to scan.
    ///
    /// Sparse: a console with no entry, or with an empty vec, has no
    /// folders and is skipped by the scanner. Entries with empty vecs
    /// are tolerated on read but pruned on write (see
    /// `remove_folder`), so the on-disk shape converges to "only
    /// consoles with at least one folder".
    #[serde(default)]
    pub folders: HashMap<String, Vec<PathBuf>>,
}

impl LibrarySettings {
    /// Folders configured for `console_key`, filtered to exclude empty
    /// vectors. Returns `None` when the console has no folders (either
    /// no entry at all, or an empty list). Callers that want to iterate
    /// every configured folder use this to skip the "present but
    /// empty" shape.
    pub fn folders_for(&self, console_key: &str) -> Option<&[PathBuf]> {
        self.folders
            .get(console_key)
            .map(|v| v.as_slice())
            .filter(|v| !v.is_empty())
    }

    /// True when no console has any folder. Used by `start_library_scan`
    /// and the Library settings UI's empty state.
    pub fn is_empty(&self) -> bool {
        self.folders.values().all(|v| v.is_empty())
    }

    /// Iterate the keys of consoles that have at least one folder.
    /// Order is unspecified (`HashMap` iteration). Callers that need
    /// a stable order sort the results themselves.
    pub fn configured_consoles(&self) -> impl Iterator<Item = &str> {
        self.folders
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .filter(|(k, _)| crate::ConsoleDb::lookup(k).is_some())
            .map(|(k, _)| k.as_str())
    }

    /// Add a folder for `console_key`. Returns `false` if the folder
    /// was already present (idempotent). Preserves insertion order.
    pub fn add_folder(&mut self, console_key: &str, path: PathBuf) -> bool {
        let entry = self.folders.entry(console_key.to_string()).or_default();
        if entry.iter().any(|p| p == &path) {
            return false;
        }
        entry.push(path);
        true
    }

    /// Remove a folder for `console_key`. If it was the last folder
    /// for that console, the console's entry is removed entirely so
    /// the serialized shape stays sparse.
    ///
    /// No-op if the console has no entry or the folder is not present.
    pub fn remove_folder(&mut self, console_key: &str, path: &Path) {
        let Some(entry) = self.folders.get_mut(console_key) else {
            return;
        };
        entry.retain(|p| p != path);
        if entry.is_empty() {
            self.folders.remove(console_key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_empty() {
        let l = LibrarySettings::default();
        assert!(l.is_empty());
        assert!(l.folders_for("genesis").is_none());
        assert_eq!(l.configured_consoles().count(), 0);
    }

    #[test]
    fn new_shape_roundtrip() {
        let mut l = LibrarySettings::default();
        l.folders.insert(
            "genesis".to_string(),
            vec![
                PathBuf::from("/roms/genesis"),
                PathBuf::from("/mnt/emu/genesis-jp"),
            ],
        );
        l.folders
            .insert("snes".to_string(), vec![PathBuf::from("/roms/snes")]);

        let s = serde_json::to_string(&l).unwrap();
        let back: LibrarySettings = serde_json::from_str(&s).unwrap();

        assert_eq!(back.folders.len(), 2);
        assert_eq!(
            back.folders_for("genesis").unwrap(),
            &[
                PathBuf::from("/roms/genesis"),
                PathBuf::from("/mnt/emu/genesis-jp")
            ]
        );
        assert_eq!(
            back.folders_for("snes").unwrap(),
            &[PathBuf::from("/roms/snes")]
        );
    }

    #[test]
    fn empty_vec_counts_as_no_folders() {
        let json = r#"{ "folders": { "genesis": [] } }"#;
        let l: LibrarySettings = serde_json::from_str(json).unwrap();
        assert!(l.is_empty());
        assert!(l.folders_for("genesis").is_none());
        assert_eq!(l.configured_consoles().count(), 0);
    }

    #[test]
    fn configured_consoles_skips_empty_vecs() {
        let mut l = LibrarySettings::default();
        l.folders
            .insert("genesis".into(), vec![PathBuf::from("/roms/genesis")]);
        l.folders.insert("snes".into(), vec![]);
        l.folders
            .insert("nes".into(), vec![PathBuf::from("/roms/nes")]);

        let configured: Vec<&str> = l.configured_consoles().collect();
        assert_eq!(configured.len(), 2);
        assert!(configured.contains(&"genesis"));
        assert!(configured.contains(&"nes"));
        assert!(!configured.contains(&"snes"));
    }

    #[test]
    fn add_folder_is_idempotent() {
        let mut l = LibrarySettings::default();
        assert!(l.add_folder("genesis", PathBuf::from("/roms/genesis")));
        assert!(!l.add_folder("genesis", PathBuf::from("/roms/genesis")));
        assert_eq!(l.folders_for("genesis").unwrap().len(), 1);
    }

    #[test]
    fn add_folder_appends_multiple() {
        let mut l = LibrarySettings::default();
        l.add_folder("genesis", PathBuf::from("/roms/a"));
        l.add_folder("genesis", PathBuf::from("/roms/b"));
        l.add_folder("genesis", PathBuf::from("/roms/c"));
        assert_eq!(
            l.folders_for("genesis").unwrap(),
            &[
                PathBuf::from("/roms/a"),
                PathBuf::from("/roms/b"),
                PathBuf::from("/roms/c"),
            ]
        );
    }

    #[test]
    fn remove_folder_removes_console_when_last() {
        let mut l = LibrarySettings::default();
        l.add_folder("genesis", PathBuf::from("/roms/genesis"));
        l.remove_folder("genesis", Path::new("/roms/genesis"));
        assert!(!l.folders.contains_key("genesis"));
        assert!(l.is_empty());
    }

    #[test]
    fn remove_folder_keeps_console_when_others_remain() {
        let mut l = LibrarySettings::default();
        l.add_folder("genesis", PathBuf::from("/roms/a"));
        l.add_folder("genesis", PathBuf::from("/roms/b"));
        l.remove_folder("genesis", Path::new("/roms/a"));
        assert_eq!(
            l.folders_for("genesis").unwrap(),
            &[PathBuf::from("/roms/b")]
        );
    }

    #[test]
    fn remove_folder_on_missing_console_is_noop() {
        let mut l = LibrarySettings::default();
        l.remove_folder("genesis", Path::new("/roms/genesis"));
        assert!(l.is_empty());
    }

    #[test]
    fn remove_folder_on_missing_path_is_noop() {
        let mut l = LibrarySettings::default();
        l.add_folder("genesis", PathBuf::from("/roms/a"));
        l.remove_folder("genesis", Path::new("/roms/b"));
        assert_eq!(
            l.folders_for("genesis").unwrap(),
            &[PathBuf::from("/roms/a")]
        );
    }
}
