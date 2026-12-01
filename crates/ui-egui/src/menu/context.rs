//! `MenuContext` (snapshot of the current tab's state plus shortcut
//! gates) and `MenuActions` (deferred side effects collected from
//! item clicks). See §5.6 for the collect-then-apply rule.

use crate::AppUi;
use retro_frontend::session::SessionView;
use retro_frontend::types::AppState;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Snapshot of the current tab's state plus the shortcut gates.
/// Built once per menu render so `render_menu_item` does not re-lock
/// `SessionView` for every row.
pub(super) struct MenuContext {
    pub(super) is_running: bool,
    pub(super) is_paused: bool,
    pub(super) can_open_rom: bool,
    pub(super) app_shortcuts: bool,
    pub(super) zoom_shortcuts: bool,
}

impl MenuContext {
    pub(super) fn from_app(app: &AppUi, active: Option<&Arc<SessionView>>) -> Self {
        let is_running = active
            .map(|s| matches!(*s.app_state.lock().unwrap(), AppState::RunningGame))
            .unwrap_or(false);
        let is_paused = active
            .map(|s| s.shared_state.paused.load(Ordering::Relaxed))
            .unwrap_or(false);
        Self {
            is_running,
            is_paused,
            can_open_rom: !app.is_rom_modal_active(),
            app_shortcuts: app.config.shortcuts.enabled,
            zoom_shortcuts: app.config.shortcuts.egui_zoom_enabled,
        }
    }
}

/// Deferred side effects collected from menu item clicks.
#[derive(Default)]
pub(super) struct MenuActions {
    pub(super) open_rom: bool,
    pub(super) close_rom: bool,
    pub(super) toggle_pause: Option<bool>,
    pub(super) reset: bool,
    pub(super) open_cheats: bool,
    pub(super) save_screenshot: bool,
    pub(super) save_state: bool,
    pub(super) load_state: bool,
    pub(super) change_disk: Option<u32>,
    pub(super) show_disk_menu: bool,
    pub(super) open_settings: bool,
    pub(super) zoom_in: bool,
    pub(super) zoom_out: bool,
    pub(super) zoom_reset: bool,
    pub(super) toggle_fullscreen: bool,
    pub(super) show_about: bool,
    pub(super) show_shortcuts: bool,
    pub(super) quit: bool,
}
