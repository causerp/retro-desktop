//! AppUi struct and constructor. Sibling modules hold the library scan
//! methods, console/override resolution, core option resolution,
//! core enable/disable, and menu/navigation helpers.

mod console;
mod core_management;
mod library;
mod resume;

use crate::gameplay::{FrameTex, PendingAmbiguousRom, PendingRomDialog};
use crate::settings::tabs::input::ProfileDialog;
use crate::tab_bar::TabBarState;
use crate::theme::{Theme, ThemePalette};
use app_config::{AppConfig, Translations};
pub use retro_frontend::app::cheats;
use retro_frontend::app::cheats::CheatSet;
use retro_frontend::library::LibraryCache;
use retro_frontend::session::{SessionApi, SessionView, TabViewState};
use retro_frontend::settings::CoreOptionsNav;
use retro_frontend::types::SettingsTab;
use retro_frontend::CoreCacheEntry;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HamburgerPage {
    Main,
    Emulation,
    View,
    Help,
}

#[derive(Default, Clone, Copy)]
pub(crate) struct OsdKeyboardCapture {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub enter: bool,
    pub esc: bool,
}

pub(crate) struct PendingAddFolder {
    pub console_key: String,
    pub path_text: String,
    pub browse_archive: bool,
    pub browse_rx: Option<mpsc::Receiver<Option<PathBuf>>>,
    pub error: Option<String>,
}

impl PendingAddFolder {
    pub fn new() -> Self {
        Self {
            console_key: String::new(),
            path_text: String::new(),
            browse_archive: false,
            browse_rx: None,
            error: None,
        }
    }
}

impl Default for PendingAddFolder {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) type FrameTexSlot = (Arc<SessionView>, Option<FrameTex>);
pub(crate) type FrameTexMap = Mutex<HashMap<u64, FrameTexSlot>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastMsg {
    StateSaved,
    StateLoaded,
    ScreenshotSaved,
    SaveFailed,
    LoadFailed,
}

pub(crate) struct OsdToast {
    pub msg: ToastMsg,
    pub created: std::time::Instant,
}

pub(crate) struct PendingOsdToast {
    pub id: u64,
    pub base_version: u64,
    pub load: bool,
}

pub struct AppUi {
    pub config: AppConfig,
    pub config_path: PathBuf,
    pub(crate) base_dir: PathBuf,
    pub(crate) portable: bool,
    pub(crate) system_dir: PathBuf,
    pub(crate) states_dir: PathBuf,
    pub translations: Translations,
    pub hovered_text: String,
    pub(crate) theme_palette: ThemePalette,
    pub(crate) theme_cache: Option<(String, Option<String>, bool)>,
    pub(crate) osd_palette: ThemePalette,
    pub(crate) game_shader: Option<crate::gameplay::shader::GameShader>,
    pub sessions: Arc<Mutex<Vec<Arc<SessionView>>>>,
    pub active: Arc<AtomicU64>,
    pub api: SessionApi,
    pub is_fullscreen: bool,
    pub was_running: bool,
    pub mouse_grabbed: bool,
    pub(crate) cursor_hidden: bool,
    pub(crate) cursor_idle_since: Option<std::time::Instant>,
    pub(crate) was_ctrl_alt_held: bool,
    pub(crate) grab_last_pos: Option<egui::Pos2>,
    pub last_active_id: u64,
    pub show_settings: bool,
    pub current_tab: SettingsTab,
    pub settings_search: String,
    pub(crate) settings_hover_info: Option<crate::settings::info::OptionMeta>,
    pub(crate) last_central_rect: Option<egui::Rect>,
    pub show_about: bool,
    pub show_keyboard_shortcuts: bool,
    pub show_logs: bool,
    pub log_min_level: log::Level,
    pub log_filter_text: String,
    pub log_auto_scroll: bool,
    pub log_cache: Vec<retro_frontend::LogEntry>,
    pub log_cache_version: u64,
    pub(crate) frame_texes: FrameTexMap,
    pub(crate) tab_bar_state: TabBarState,
    pub(crate) rom_dialog: Option<PendingRomDialog>,
    pub(crate) pending_ambiguous_rom: Option<PendingAmbiguousRom>,
    pub(crate) osd_keys: OsdKeyboardCapture,
    pub(crate) osd_tab: bool,
    pub(crate) osd_shift_tab: bool,
    pub(crate) osd_pad_mask: u32,
    pub(crate) save_thumbs: crate::osd::grid::ThumbCache,
    pub(crate) disk_menu_request_at: Option<std::time::Instant>,
    pub(crate) disk_menu_open: bool,
    pub(crate) save_context: Option<crate::osd::SaveContext>,
    pub(crate) group_context: Option<crate::osd::GroupContext>,
    pub(crate) group_create: Option<crate::osd::GroupCreateContext>,
    /// Set by OSD child windows that currently own a text input.
    pub(crate) osd_text_input_active: bool,
    pub(crate) osd_last_click: Option<(usize, std::time::Instant)>,
    pub(crate) osd_enter_latched: bool,
    /// Vertical scroll offset for the save-state grid.
    pub(crate) grid_scroll: f32,
    /// Transient warning shown after a quick-load from a different core.
    pub(crate) load_warning: Option<(String, std::time::Instant)>,
    pub(crate) seen_load_result_version: u64,
    /// Set when the user has already confirmed a core-mismatch load in
    /// the OSD, so the post-load banner is not shown again.
    pub(crate) suppress_load_warning: bool,
    pub(crate) last_game_rect: Option<egui::Rect>,
    pub(crate) first_menu_focus_id: Option<egui::Id>,
    pub(crate) menu_focus_ids: Vec<egui::Id>,
    pub(crate) tab_view_state: TabViewState,
    pub(crate) profile_dialog: Option<ProfileDialog>,
    pub(crate) library_cache: LibraryCache,
    pub(crate) library_db: Arc<app_config::LibraryDb>,
    pub(crate) library_scan_rx: Option<mpsc::Receiver<app_config::ScanProgress>>,
    pub(crate) library_scan_source: Option<(String, PathBuf)>,
    pub(crate) pending_add_folder: Option<PendingAddFolder>,

    pub(crate) cheats_window_open: bool,
    pub(crate) cheats_search: String,
    pub(crate) cheats_enabled_only: bool,
    pub(crate) cheats_selected: Option<usize>,
    pub(crate) active_cheats: Option<CheatSet>,

    pub(crate) cheats_window_was_open: bool,
    pub(crate) settings_window_was_open: bool,
    pub(crate) shortcuts_window_was_open: bool,
    pub(crate) logs_window_was_open: bool,
    pub(crate) about_window_was_open: bool,

    pub available_cores: Vec<(String, PathBuf)>,
    pub core_options_cache: Arc<Mutex<HashMap<String, CoreCacheEntry>>>,
    pub core_scan_trigger: mpsc::Sender<String>,
    pub(crate) core_options_nav: CoreOptionsNav,

    pub(crate) pending_enable: HashSet<String>,

    pub(crate) hamburger_page: HamburgerPage,
    pub(crate) hamburger_highlight: Option<usize>,

    pub(crate) menu_was_open_at_frame_start: bool,

    pub(crate) last_rewind_held: bool,
    pub(crate) last_ff_held: bool,

    pub(crate) main_window_maximized_applied: bool,
    pub(crate) resume_autosave_at: Option<std::time::Instant>,
    pub(crate) osd_toasts: Vec<OsdToast>,
    pub(crate) pending_osd_toast: Option<PendingOsdToast>,
    pub(crate) settings_self: Option<std::sync::Weak<Mutex<AppUi>>>,
    pub(crate) bios_report: Option<app_config::bios::BiosReport>,
    pub(crate) bios_scan_rx: Option<std::sync::mpsc::Receiver<app_config::bios::BiosReport>>,
    pub(crate) bios_last_scan: Option<std::time::Instant>,
    pub(crate) bios_fingerprint: Option<u64>,
    pub(crate) last_window_focused: bool,
    pub(crate) last_resume_paused: bool,
    pub(crate) resume_gamepad_armed: bool,
}

impl AppUi {
    pub fn new(runtime: retro_frontend::Runtime) -> Self {
        let retro_frontend::Runtime {
            config,
            translations,
            views: sessions,
            active,
            api,
            config_path,
            paths,
            library_db,
            system_dir,
            states_dir,
            available_cores,
            core_options_cache,
            core_scan_trigger,
            ..
        } = runtime;
        let main_theme = Theme::from_config(&config.global.theme).unwrap_or(Theme::Fusion);
        let theme_palette = main_theme.palette(false);
        let osd_palette = config
            .global
            .osd_theme
            .as_deref()
            .filter(|s| !s.is_empty())
            .and_then(Theme::from_config)
            .unwrap_or(main_theme)
            .palette(false);

        let mut app = Self {
            config,
            config_path,
            base_dir: paths.base_dir.clone(),
            portable: paths.portable,
            system_dir,
            states_dir,
            translations,
            hovered_text: String::new(),
            theme_palette,
            theme_cache: None,
            osd_palette,
            game_shader: None,
            sessions,
            active,
            api,
            is_fullscreen: false,
            was_running: false,
            mouse_grabbed: false,
            cursor_hidden: false,
            cursor_idle_since: None,
            was_ctrl_alt_held: false,
            grab_last_pos: None,
            last_active_id: 0,
            show_settings: false,
            current_tab: SettingsTab::Interface,
            settings_search: String::new(),
            settings_hover_info: None,
            last_central_rect: None,
            show_about: false,
            show_keyboard_shortcuts: false,
            show_logs: false,
            log_min_level: log::Level::Debug,
            log_filter_text: String::new(),
            log_auto_scroll: true,
            log_cache: Vec::new(),
            log_cache_version: u64::MAX,
            frame_texes: Mutex::new(HashMap::new()),
            tab_bar_state: TabBarState::new(),
            rom_dialog: None,
            pending_ambiguous_rom: None,
            osd_keys: OsdKeyboardCapture::default(),
            osd_tab: false,
            osd_shift_tab: false,
            osd_pad_mask: 0,
            save_thumbs: crate::osd::grid::ThumbCache::default(),
            disk_menu_request_at: None,
            disk_menu_open: false,
            save_context: None,
            group_context: None,
            group_create: None,
            osd_text_input_active: false,
            osd_last_click: None,
            osd_enter_latched: false,
            grid_scroll: 0.0,
            load_warning: None,
            seen_load_result_version: 0,
            suppress_load_warning: false,
            last_game_rect: None,
            first_menu_focus_id: None,
            menu_focus_ids: Vec::new(),
            tab_view_state: TabViewState::new(),
            profile_dialog: None,
            library_cache: LibraryCache::new(),
            library_db,
            library_scan_rx: None,
            library_scan_source: None,
            pending_add_folder: None,
            cheats_window_open: false,
            cheats_search: String::new(),
            cheats_enabled_only: false,
            cheats_selected: None,
            active_cheats: None,
            cheats_window_was_open: false,
            settings_window_was_open: false,
            shortcuts_window_was_open: false,
            logs_window_was_open: false,
            about_window_was_open: false,
            available_cores,
            core_options_cache,
            core_scan_trigger,
            core_options_nav: CoreOptionsNav::new(),
            pending_enable: HashSet::new(),
            hamburger_page: HamburgerPage::Main,
            hamburger_highlight: None,
            menu_was_open_at_frame_start: false,
            last_rewind_held: false,
            last_ff_held: false,
            main_window_maximized_applied: false,
            resume_autosave_at: None,
            osd_toasts: Vec::new(),
            pending_osd_toast: None,
            settings_self: None,
            bios_report: None,
            bios_scan_rx: None,
            bios_last_scan: None,
            bios_fingerprint: None,
            last_window_focused: true,
            last_resume_paused: false,
            resume_gamepad_armed: true,
        };
        app.start_bios_scan();
        app
    }

    pub(crate) fn push_osd_toast(&mut self, msg: ToastMsg) {
        if !self.config.ui.osd_notifications {
            return;
        }
        self.osd_toasts.push(OsdToast {
            msg,
            created: std::time::Instant::now(),
        });
        if self.osd_toasts.len() > 3 {
            self.osd_toasts.remove(0);
        }
    }

    pub(crate) fn begin_osd_result(&mut self, id: u64, load: bool) {
        if let Ok(sessions) = self.sessions.lock() {
            if let Some(view) = sessions.iter().find(|v| v.id == id) {
                self.pending_osd_toast = Some(PendingOsdToast {
                    id,
                    base_version: view.shared_state.result_version.load(Ordering::SeqCst),
                    load,
                });
            }
        }
    }

    pub(crate) fn poll_osd_toasts(&mut self) {
        self.osd_toasts
            .retain(|t| t.created.elapsed() < std::time::Duration::from_secs(2));
        let Some(pending) = self.pending_osd_toast.as_ref() else {
            return;
        };
        let id = pending.id;
        let load = pending.load;
        let Some(view) = self
            .sessions
            .lock()
            .ok()
            .and_then(|s| s.iter().find(|v| v.id == id).cloned())
        else {
            self.pending_osd_toast = None;
            return;
        };
        let version = view.shared_state.result_version.load(Ordering::SeqCst);
        if version == pending.base_version {
            return;
        }
        self.pending_osd_toast = None;
        let result = if load {
            view.shared_state.last_load_state.lock().unwrap().clone()
        } else {
            view.shared_state.last_save_state.lock().unwrap().clone()
        };
        let ok = result.as_ref().is_some_and(|r| r.ok);
        let msg = match (load, ok) {
            (false, true) => ToastMsg::StateSaved,
            (true, true) => ToastMsg::StateLoaded,
            (false, false) => ToastMsg::SaveFailed,
            (true, false) => ToastMsg::LoadFailed,
        };
        self.push_osd_toast(msg);
    }

    pub(crate) fn start_bios_scan(&mut self) {
        if self.bios_scan_rx.is_some() {
            return;
        }
        let fingerprint = app_config::bios::system_fingerprint(&self.system_dir);
        if self.bios_fingerprint == Some(fingerprint) {
            self.bios_last_scan = Some(std::time::Instant::now());
            return;
        }
        self.bios_last_scan = Some(std::time::Instant::now());
        let system = self.system_dir.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let report = app_config::bios::scan_system(&system, &system.join("bios-cache.json"));
            let _ = tx.send(report);
        });
        self.bios_scan_rx = Some(rx);
    }

    pub(crate) fn poll_bios_scan(&mut self) {
        let Some(rx) = self.bios_scan_rx.as_ref() else {
            return;
        };
        if let Ok(report) = rx.try_recv() {
            self.bios_report = Some(report);
            self.bios_fingerprint = Some(app_config::bios::system_fingerprint(&self.system_dir));
            self.bios_scan_rx = None;
        }
    }

    pub(crate) fn display_path(&self, path: &std::path::Path) -> String {
        if self.portable {
            if let Ok(rel) = path.strip_prefix(&self.base_dir) {
                return rel.display().to_string();
            }
        }
        path.display().to_string()
    }

    pub(crate) fn display_path_str(&self, path: &str) -> String {
        if self.portable {
            if let Ok(rel) = std::path::Path::new(path).strip_prefix(&self.base_dir) {
                return rel.display().to_string();
            }
        }
        path.to_string()
    }

    pub(crate) fn save_config(&self) {
        self.config.save(&self.config_path);
    }

    /// Switch the tab to gameplay immediately, before the worker command
    /// has been processed. The central panel then shows the themed
    /// "loading" OSD instead of leaving the library visible while the
    /// game's audio has already started.
    pub(crate) fn mark_game_loading(&self, session: &Arc<SessionView>, path: &std::path::Path) {
        *session.title.lock().unwrap() = app_config::display_name(path);
        *session.app_state.lock().unwrap() = retro_frontend::types::AppState::RunningGame;
    }

    pub(crate) fn active_session(&self) -> Option<Arc<SessionView>> {
        let id = self.active.load(Ordering::Relaxed);
        self.sessions
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.id == id)
            .cloned()
    }

    /// True while any ROM-open modal is up (file picker or
    /// ambiguous-extension chooser). Gates global shortcuts and
    /// per-frame input so the user cannot fire another Open ROM
    /// or start mashing keys at a game while a modal owns the
    /// keyboard.
    pub(crate) fn is_rom_modal_active(&self) -> bool {
        self.rom_dialog.is_some() || self.pending_ambiguous_rom.is_some()
    }

    pub(crate) fn prune_session_caches(&mut self) {
        let live: HashSet<u64> = self.sessions.lock().unwrap().iter().map(|s| s.id).collect();
        self.tab_view_state.retain(&live);
        self.frame_texes
            .lock()
            .unwrap()
            .retain(|id, _| live.contains(id));
        if let Some(p) = &self.pending_ambiguous_rom {
            if !live.contains(&p.session_id) {
                log::info!(
                    "Dropping ambiguous ROM prompt: session {} was closed",
                    p.session_id
                );
                self.pending_ambiguous_rom = None;
            }
        }
    }

    pub(crate) fn is_core_enabled(&self, stem: &str) -> bool {
        self.config.core_management.is_enabled(stem)
    }

    pub(crate) fn core_display_name(&self, stem: &str) -> String {
        if let Some(info) = app_config::CoreInfo::lookup(stem) {
            return info.display_name.to_string();
        }
        let cache = self.core_options_cache.lock().unwrap();
        if let Some(CoreCacheEntry::Ok(out)) = cache.get(stem) {
            if !out.library_name.is_empty() {
                return out.library_name.clone();
            }
        }
        stem.to_string()
    }

    pub(crate) fn refresh_standalone_entries(&mut self) {
        let mut entries: Vec<app_config::ScanEntry> = self
            .available_cores
            .iter()
            .filter_map(|(stem, _)| {
                let info = app_config::CoreInfo::lookup(stem)?;
                if !info.standalone {
                    return None;
                }
                if !self.is_core_enabled(stem) {
                    return None;
                }
                Some(app_config::ScanEntry {
                    path: PathBuf::from(format!("__standalone__/{}", stem)),
                    console: stem.clone(),
                    name: info.display_name.to_string(),
                    crc32: 0,
                    size: 0,
                    mtime: 0,
                    metadata: None,
                    standalone: true,
                })
            })
            .collect();
        entries.sort_by_key(|a| a.name.to_lowercase());
        self.library_cache.standalone = entries;
    }
}
