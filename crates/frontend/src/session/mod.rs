//! Session infrastructure: per-tab UI-side state, worker handle, process
//! registry, and per-session threads. UI-agnostic; no egui.
//!
//! - [`SessionView`] - one tab's UI-side state, shared by every UI adapter.
//! - [`SessionApi`] - the public command surface used by UIs.
//! - `SessionCmd` - crate-private messages to the registry thread.
//! - [`PendingHwReady`] - one hardware-rendered frame ready for import.
//! - [`SessionRegistry`] - parent-side process supervisor.
//! - [`handle`] - worker process handle and pending-ROM types.
//! - [`tab_view_state`] - per-session settings-tab selection state.

pub mod api;
pub mod command;
pub mod handle;
pub mod registry;
pub mod resume;
pub mod tab_view_state;
pub mod threads;

pub use crate::types::{
    AppState, DiskListState, LibraryState, OsdPage, OsdState, SaveListState, SettingsTab,
};
pub use api::SessionApi;
pub(crate) use command::SessionCmd;
pub use handle::{PendingRomLoad, SessionHandle, WorkerHandle};
pub use registry::SessionRegistry;
pub use resume::{PersistedTab, SessionResume};
pub use tab_view_state::TabViewState;

use retro_core::ipc::{CheatCode, HwHandle, KeyboardEvent, MultiExtract};
use retro_core::SharedState;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct PendingHwReady {
    pub handle: HwHandle,
    pub size: [u32; 2],
    pub format: u32,
}

pub struct SessionView {
    pub id: u64,
    pub shared_state: Arc<SharedState>,
    pub title: Mutex<String>,
    pub app_state: Mutex<AppState>,
    pub library: Mutex<LibraryState>,
    pub last_rom: Mutex<Option<PathBuf>>,
    pub last_standalone_stem: Mutex<Option<String>>,
    /// Console key used for the most recent ROM load. Kept across
    /// core swaps so a restart reloads under the same console.
    pub last_load_console: Mutex<Option<String>>,
    /// Multi-file extraction plan for the most recent ROM load. `None`
    /// for single-file loads. Preserved across restarts so a reload
    /// reaches the worker's multi-file path again.
    pub last_multi_extract: Mutex<Option<MultiExtract>>,
    /// Cheats applied for the most recent ROM load. Preserved across
    /// restarts so a crash restart can replay the same cheat set.
    pub last_cheats: Mutex<Vec<CheatCode>>,
    pub input_wake: mpsc::Sender<()>,
    pub osd_open: AtomicBool,
    pub osd: Mutex<OsdState>,
    pub core_path: Mutex<PathBuf>,
    pub pending_keyboard: Mutex<Vec<KeyboardEvent>>,
    pub down_keys: Mutex<HashSet<u32>>,
    pub pending_hw: Mutex<Option<PendingHwReady>>,
    /// Latest cards for the OSD load/save grid.
    pub save_list: Mutex<SaveListState>,
    /// Group metadata, including empty groups.
    pub save_groups: Mutex<Vec<retro_core::SaveGroupInfo>>,
    pub disk_list: Mutex<DiskListState>,
    /// Auto-resume state path restored from the previous session.
    pub resume_state: Mutex<Option<PathBuf>>,
    pub resume_applied: AtomicBool,
    pub game_loaded: AtomicBool,
    /// Frame counter at which the last resume state write was requested.
    /// `u32::MAX` means no save has been requested for the current game.
    pub resume_saved_frame: AtomicU32,
    pub pending_resume: Mutex<Option<PathBuf>>,
    /// Core option values used for the latest ROM load.
    pub last_core_options: Mutex<Vec<(String, String)>>,
}

impl SessionView {
    pub fn new(
        id: u64,
        shared_state: Arc<SharedState>,
        input_wake: mpsc::Sender<()>,
        core_path: PathBuf,
    ) -> Self {
        Self {
            id,
            shared_state,
            title: Mutex::new("Library".to_string()),
            app_state: Mutex::new(AppState::Library),
            library: Mutex::new(LibraryState::default()),
            last_rom: Mutex::new(None),
            last_standalone_stem: Mutex::new(None),
            last_load_console: Mutex::new(None),
            last_multi_extract: Mutex::new(None),
            last_cheats: Mutex::new(Vec::new()),
            input_wake,
            osd_open: AtomicBool::new(false),
            osd: Mutex::new(OsdState::new()),
            core_path: Mutex::new(core_path),
            pending_keyboard: Mutex::new(Vec::new()),
            down_keys: Mutex::new(HashSet::new()),
            pending_hw: Mutex::new(None),
            save_list: Mutex::new(SaveListState::Loading),
            save_groups: Mutex::new(Vec::new()),
            disk_list: Mutex::new(DiskListState::Loading),
            resume_state: Mutex::new(None),
            resume_applied: AtomicBool::new(true),
            game_loaded: AtomicBool::new(false),
            resume_saved_frame: AtomicU32::new(u32::MAX),
            pending_resume: Mutex::new(None),
            last_core_options: Mutex::new(Vec::new()),
        }
    }

    pub fn has_active_game(&self) -> bool {
        self.last_rom.lock().unwrap().is_some()
            || self.last_standalone_stem.lock().unwrap().is_some()
    }

    pub fn core_systems(&self) -> Vec<String> {
        let path = self.core_path.lock().unwrap();
        app_config::CoreInfo::lookup_path(&path)
            .map(|info| info.systems.iter().map(|s| s.to_string()).collect())
            .unwrap_or_default()
    }

    pub fn keyboard_passthrough(&self) -> bool {
        let path = self.core_path.lock().unwrap();
        app_config::CoreInfo::lookup_path(&path)
            .map(|info| info.keyboard_passthrough)
            .unwrap_or(false)
    }

    pub fn is_crashed(&self) -> bool {
        self.shared_state.crashed.lock().unwrap().is_some()
    }

    pub fn display_title(&self) -> String {
        let state = *self.app_state.lock().unwrap();
        match state {
            AppState::RunningGame => self.title.lock().unwrap().clone(),
            AppState::Library => {
                let lib = self.library.lock().unwrap();
                if let Some(name) = &lib.highlighted_name {
                    name.clone()
                } else if let Some(path) = &lib.highlighted_path {
                    app_config::display_name(path)
                } else {
                    match &lib.filter {
                        crate::library::LibraryFilter::Console(key) => {
                            app_config::ConsoleDb::lookup(key)
                                .map(|c| c.display_name.to_string())
                                .unwrap_or_else(|| key.clone())
                        }
                        crate::library::LibraryFilter::Standalone(stem) => {
                            app_config::CoreInfo::lookup(stem)
                                .map(|i| i.display_name.to_string())
                                .unwrap_or_else(|| stem.clone())
                        }
                        crate::library::LibraryFilter::All => "Library".to_string(),
                    }
                }
            }
        }
    }

    /// Request a core reset through the forwarder thread.
    pub fn request_reset(&self) {
        self.shared_state
            .reset_requested
            .store(true, Ordering::SeqCst);
    }
}
