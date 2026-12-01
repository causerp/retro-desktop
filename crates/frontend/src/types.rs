// File: crates/frontend/src/types.rs

//! Small state types shared across session-adjacent modules.

use crate::library::{default_visible_columns, LibraryColumn, LibraryFilter};
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    Library,
    RunningGame,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum SettingsTab {
    Interface,
    Emulation,
    Input,
    Video,
    Audio,
    Shortcuts,
    CoreOptions,
    CoreManagement,
    Library,
    Bios,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsdPage {
    Main,
    LoadState,
    SaveState,
    CloseGame,
}

/// A load that needs explicit confirmation because the save was written
/// by a different core.
#[derive(Debug, Clone)]
pub struct OsdConfirm {
    pub file: String,
    pub message: String,
}

pub struct OsdState {
    pub page: OsdPage,
    pub focus: usize,
    pub confirm: Option<OsdConfirm>,
    /// Set when the current Load/Save page has requested its card list.
    pub list_requested: bool,
    /// Last `SharedState.result_version` observed by the Save page.
    pub seen_result_version: u64,
    /// True after the top save action until the result arrives.
    pub awaiting_save_result: bool,
}

impl OsdState {
    pub fn new() -> Self {
        Self {
            page: OsdPage::Main,
            focus: 0,
            confirm: None,
            list_requested: false,
            seen_result_version: 0,
            awaiting_save_result: false,
        }
    }
}

/// Latest disk list for the active core.
#[derive(Debug, Clone, Default)]
pub enum DiskListState {
    #[default]
    Loading,
    Ready {
        images: Vec<retro_core::DiskImage>,
        current: u32,
    },
    Error(String),
}

/// Loaded save cards for the OSD grid.
#[derive(Debug, Clone, Default)]
pub enum SaveListState {
    #[default]
    Loading,
    Ready(Vec<retro_core::SaveCard>),
    Error(String),
}

impl OsdPage {
    pub fn is_save_grid(self) -> bool {
        matches!(self, OsdPage::LoadState | OsdPage::SaveState)
    }
}

impl Default for OsdState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct LibraryState {
    pub filter: LibraryFilter,
    pub search: String,
    pub highlighted_path: Option<PathBuf>,
    pub highlighted_name: Option<String>,
    pub sort_column: crate::library::SortColumn,
    pub sort_ascending: bool,
    pub visible_columns: HashSet<LibraryColumn>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            filter: LibraryFilter::All,
            search: String::new(),
            highlighted_path: None,
            highlighted_name: None,
            sort_column: crate::library::SortColumn::Name,
            sort_ascending: true,
            visible_columns: default_visible_columns(),
        }
    }
}

impl LibraryState {
    pub fn is_column_visible(&self, col: LibraryColumn) -> bool {
        col == LibraryColumn::Name || self.visible_columns.contains(&col)
    }

    pub fn set_column_visible(&mut self, col: LibraryColumn, visible: bool) {
        if !col.is_toggleable() {
            return;
        }
        if visible {
            self.visible_columns.insert(col);
        } else {
            self.visible_columns.remove(&col);
        }
    }

    pub fn toggle_column(&mut self, col: LibraryColumn) {
        if !col.is_toggleable() {
            return;
        }
        let now = !self.visible_columns.contains(&col);
        self.set_column_visible(col, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_library_state_hides_only_new_columns() {
        let lib = LibraryState::default();
        assert!(lib.is_column_visible(LibraryColumn::Name));
        assert!(lib.is_column_visible(LibraryColumn::System));
        assert!(lib.is_column_visible(LibraryColumn::Year));
        assert!(lib.is_column_visible(LibraryColumn::Publisher));
        assert!(!lib.is_column_visible(LibraryColumn::Developer));
        assert!(!lib.is_column_visible(LibraryColumn::Region));
        assert!(!lib.is_column_visible(LibraryColumn::Genre));
        assert!(!lib.is_column_visible(LibraryColumn::Serial));
        assert!(!lib.is_column_visible(LibraryColumn::Size));
        assert!(!lib.is_column_visible(LibraryColumn::Crc32));
        assert!(!lib.is_column_visible(LibraryColumn::Path));
    }

    #[test]
    fn name_is_always_visible_even_if_absent_from_set() {
        let mut lib = LibraryState::default();
        lib.visible_columns.remove(&LibraryColumn::Name);
        assert!(lib.is_column_visible(LibraryColumn::Name));
    }

    #[test]
    fn cannot_hide_name() {
        let mut lib = LibraryState::default();
        lib.set_column_visible(LibraryColumn::Name, false);
        assert!(lib.is_column_visible(LibraryColumn::Name));
        assert!(lib.visible_columns.contains(&LibraryColumn::Name));
    }

    #[test]
    fn can_toggle_developer() {
        let mut lib = LibraryState::default();
        assert!(!lib.is_column_visible(LibraryColumn::Developer));
        lib.toggle_column(LibraryColumn::Developer);
        assert!(lib.is_column_visible(LibraryColumn::Developer));
        lib.toggle_column(LibraryColumn::Developer);
        assert!(!lib.is_column_visible(LibraryColumn::Developer));
    }

    #[test]
    fn set_column_visible_idempotent() {
        let mut lib = LibraryState::default();
        lib.set_column_visible(LibraryColumn::Year, true);
        lib.set_column_visible(LibraryColumn::Year, true);
        assert!(lib.is_column_visible(LibraryColumn::Year));
        lib.set_column_visible(LibraryColumn::Year, false);
        lib.set_column_visible(LibraryColumn::Year, false);
        assert!(!lib.is_column_visible(LibraryColumn::Year));
    }

    #[test]
    fn clone_preserves_visible_columns() {
        let mut lib = LibraryState::default();
        lib.set_column_visible(LibraryColumn::Genre, true);
        let cloned = lib.clone();
        assert!(cloned.is_column_visible(LibraryColumn::Genre));
    }

    #[test]
    fn default_filter_is_all() {
        let lib = LibraryState::default();
        assert_eq!(lib.filter, LibraryFilter::All);
    }
}
