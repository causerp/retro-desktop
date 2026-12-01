//! Chrome-like session restore data: open tabs, last game, and each
//! tab's library filter/selection. Persisted next to config.json.

use crate::library::{LibraryColumn, LibraryFilter, SortColumn};
use crate::types::LibraryState;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedCheat {
    pub index: u32,
    pub enabled: bool,
    pub code: String,
}

impl From<&retro_core::ipc::CheatCode> for PersistedCheat {
    fn from(c: &retro_core::ipc::CheatCode) -> Self {
        Self {
            index: c.index,
            enabled: c.enabled,
            code: c.code.clone(),
        }
    }
}

impl From<PersistedCheat> for retro_core::ipc::CheatCode {
    fn from(c: PersistedCheat) -> Self {
        Self {
            index: c.index,
            enabled: c.enabled,
            code: c.code,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedMultiExtract {
    pub primary: String,
    pub members: Vec<String>,
}

impl From<&retro_core::ipc::MultiExtract> for PersistedMultiExtract {
    fn from(m: &retro_core::ipc::MultiExtract) -> Self {
        Self {
            primary: m.primary.clone(),
            members: m.members.clone(),
        }
    }
}

impl From<PersistedMultiExtract> for retro_core::ipc::MultiExtract {
    fn from(m: PersistedMultiExtract) -> Self {
        Self {
            primary: m.primary,
            members: m.members,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedTab {
    pub title: String,
    pub rom: Option<PathBuf>,
    pub console: Option<String>,
    pub standalone: Option<String>,
    pub resume_state: Option<PathBuf>,
    #[serde(default)]
    pub multi_extract: Option<PersistedMultiExtract>,
    #[serde(default)]
    pub cheats: Vec<PersistedCheat>,
    pub library: PersistedLibrary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedLibrary {
    pub filter: LibraryFilter,
    pub search: String,
    pub highlighted_path: Option<PathBuf>,
    #[serde(default)]
    pub highlighted_name: Option<String>,
    pub sort_column: SortColumn,
    pub sort_ascending: bool,
    pub visible_columns: Vec<LibraryColumn>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionResume {
    pub active: usize,
    pub tabs: Vec<PersistedTab>,
}

impl SessionResume {
    pub fn path(base: &Path) -> PathBuf {
        base.join("session-resume.json")
    }

    pub fn load(base: &Path) -> Self {
        let path = Self::path(base);
        std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, base: &Path) {
        let path = Self::path(base);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::remove_file(&path);
                let _ = std::fs::rename(tmp, path);
            }
        }
    }

    pub fn capture(_id: usize, view: &crate::session::SessionView) -> PersistedTab {
        let lib = view.library.lock().unwrap().clone();
        let resume = view.resume_state.lock().unwrap().clone();
        PersistedTab {
            title: view.title.lock().unwrap().clone(),
            rom: view.last_rom.lock().unwrap().clone(),
            console: view.last_load_console.lock().unwrap().clone(),
            standalone: view.last_standalone_stem.lock().unwrap().clone(),
            resume_state: resume,
            multi_extract: view
                .last_multi_extract
                .lock()
                .unwrap()
                .as_ref()
                .map(PersistedMultiExtract::from),
            cheats: view
                .last_cheats
                .lock()
                .unwrap()
                .iter()
                .map(PersistedCheat::from)
                .collect(),
            library: PersistedLibrary {
                filter: lib.filter,
                search: lib.search,
                highlighted_path: lib.highlighted_path,
                highlighted_name: lib.highlighted_name,
                sort_column: lib.sort_column,
                sort_ascending: lib.sort_ascending,
                visible_columns: lib.visible_columns.into_iter().collect(),
            },
        }
    }
}

pub fn apply_library(view: &crate::session::SessionView, lib: PersistedLibrary) {
    let mut state = view.library.lock().unwrap();
    *state = LibraryState {
        filter: lib.filter,
        search: lib.search,
        highlighted_path: lib.highlighted_path,
        highlighted_name: lib.highlighted_name,
        sort_column: lib.sort_column,
        sort_ascending: lib.sort_ascending,
        visible_columns: lib.visible_columns.into_iter().collect(),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let name = format!(
            "retro-resume-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let state = SessionResume {
            active: 1,
            tabs: vec![
                PersistedTab {
                    title: "Library".into(),
                    rom: None,
                    console: None,
                    standalone: None,
                    resume_state: None,
                    multi_extract: None,
                    cheats: Vec::new(),
                    library: PersistedLibrary {
                        filter: LibraryFilter::All,
                        search: "sonic".into(),
                        highlighted_path: Some(PathBuf::from("/roms/sonic.md")),
                        highlighted_name: Some("Sonic".into()),
                        sort_column: SortColumn::Name,
                        sort_ascending: true,
                        visible_columns: vec![LibraryColumn::Name],
                    },
                },
                PersistedTab {
                    title: "Sonic".into(),
                    rom: Some(PathBuf::from("/roms/sonic.md")),
                    console: Some("genesis".into()),
                    standalone: None,
                    resume_state: Some(PathBuf::from("/states/resume/tab-1.rdstate")),
                    multi_extract: Some(PersistedMultiExtract {
                        primary: "game.cue".into(),
                        members: vec!["game.cue".into(), "game.bin".into()],
                    }),
                    cheats: vec![PersistedCheat {
                        index: 0,
                        enabled: true,
                        code: "FFFFFF:00".into(),
                    }],
                    library: PersistedLibrary {
                        filter: LibraryFilter::Console("genesis".into()),
                        search: String::new(),
                        highlighted_path: None,
                        highlighted_name: None,
                        sort_column: SortColumn::Name,
                        sort_ascending: true,
                        visible_columns: vec![LibraryColumn::Name, LibraryColumn::Path],
                    },
                },
            ],
        };
        state.save(&dir);
        let back = SessionResume::load(&dir);
        assert_eq!(back.active, 1);
        assert_eq!(back.tabs.len(), 2);
        assert_eq!(
            back.tabs[1].rom.as_deref(),
            Some(std::path::Path::new("/roms/sonic.md"))
        );
        assert_eq!(back.tabs[0].library.search, "sonic");
        assert_eq!(
            back.tabs[1].multi_extract.as_ref().unwrap().primary,
            "game.cue"
        );
        assert_eq!(back.tabs[1].cheats.len(), 1);
        assert_eq!(back.tabs[1].cheats[0].code, "FFFFFF:00");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
