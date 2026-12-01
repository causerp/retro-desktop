//! Global and gameplay-only keyboard shortcuts.

use super::keyboard::{binding_pressed, is_keyboard_grabbed};
use crate::AppUi;
use app_config::KeyCombo;

use retro_frontend::types::AppState;
use std::sync::atomic::Ordering;

impl AppUi {
    fn current_binding(&self, label_key: &str) -> Option<KeyCombo> {
        retro_frontend::input::shortcuts::current_binding(&self.config, label_key)
    }

    pub(crate) fn shortcut_pressed(&self, ctx: &egui::Context, label_key: &str) -> bool {
        let Some(binding) = self.current_binding(label_key) else {
            return false;
        };
        ctx.input(|i| binding_pressed(i, &binding))
    }

    pub(crate) fn shortcut_held(&self, ctx: &egui::Context, label_key: &str) -> bool {
        let Some(binding) = self.current_binding(label_key) else {
            return false;
        };
        ctx.input(|i| {
            let Some(key) = egui::Key::from_name(&binding.key) else {
                return false;
            };
            if !i.key_down(key) {
                return false;
            }
            let m = &i.modifiers;
            let ctrl_held = m.command || m.ctrl;
            binding.ctrl == ctrl_held && binding.shift == m.shift && binding.alt == m.alt
        })
    }

    pub(crate) fn shortcut_combo(&self, label_key: &str) -> Option<String> {
        self.current_binding(label_key).map(|b| b.label())
    }

    /// Fires from any viewport (main, settings, logs, shortcuts, about).
    pub(crate) fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if crate::settings::binding_list::is_capturing() {
            return;
        }
        if self.profile_dialog.is_some() {
            return;
        }
        if self.menu_was_open_at_frame_start || egui::Popup::is_any_open(ctx) {
            return;
        }

        let active = self.active_session();
        if self.mouse_grabbed && is_keyboard_grabbed(active.as_ref()) {
            return;
        }
        drop(active);

        if self.shortcut_pressed(ctx, "shortcut_toggle_fullscreen") {
            self.action_toggle_fullscreen(ctx);
        }

        if self.config.shortcuts.egui_zoom_enabled {
            let (zoom_in, zoom_out, zoom_reset) = ctx.input(|i| {
                let cmd = i.modifiers.command || i.modifiers.ctrl;
                if !cmd {
                    return (false, false, false);
                }
                (
                    i.key_pressed(egui::Key::Equals) || i.key_pressed(egui::Key::Plus),
                    i.key_pressed(egui::Key::Minus),
                    i.key_pressed(egui::Key::Num0),
                )
            });
            if zoom_in {
                self.config.ui.zoom_factor = crate::menu::zoom_step_up(self.config.ui.zoom_factor);
            } else if zoom_out {
                self.config.ui.zoom_factor =
                    crate::menu::zoom_step_down(self.config.ui.zoom_factor);
            } else if zoom_reset {
                self.config.ui.zoom_factor = 1.0;
            }
        }

        let app_shortcuts = self.config.shortcuts.enabled;
        let tabs_enabled = self.config.tab_bar.enabled;

        let new_tab = self.current_binding("file_new_tab");
        let close_tab = self.current_binding("file_close_tab");
        let next_tab = self.current_binding("shortcut_next_tab");
        let prev_tab = self.current_binding("shortcut_prev_tab");
        let open_rom = if app_shortcuts {
            self.current_binding("toolbar_open_rom")
        } else {
            None
        };
        let show_logs = if app_shortcuts {
            self.current_binding("shortcut_show_logs")
        } else {
            None
        };
        let open_settings = if app_shortcuts {
            self.current_binding("settings")
        } else {
            None
        };

        let (
            new_tab_pressed,
            close_tab_pressed,
            next_tab_pressed,
            prev_tab_pressed,
            open_rom_pressed,
            show_logs_pressed,
            open_settings_pressed,
        ) = ctx.input(|i| {
            (
                new_tab.as_ref().is_some_and(|b| binding_pressed(i, b)),
                close_tab.as_ref().is_some_and(|b| binding_pressed(i, b)),
                next_tab.as_ref().is_some_and(|b| binding_pressed(i, b)),
                prev_tab.as_ref().is_some_and(|b| binding_pressed(i, b)),
                open_rom.as_ref().is_some_and(|b| binding_pressed(i, b)),
                show_logs.as_ref().is_some_and(|b| binding_pressed(i, b)),
                open_settings
                    .as_ref()
                    .is_some_and(|b| binding_pressed(i, b)),
            )
        });

        if new_tab_pressed && tabs_enabled {
            self.api.new_tab();
        }

        if close_tab_pressed {
            let active_id = self.active.load(Ordering::Relaxed);
            if active_id != 0 {
                if tabs_enabled {
                    self.api.close(active_id);
                } else if app_shortcuts {
                    if let Some(session) = self.active_session() {
                        let is_running =
                            matches!(*session.app_state.lock().unwrap(), AppState::RunningGame);
                        if is_running {
                            self.api.close_rom(active_id);
                        }
                    }
                }
            }
        }

        if tabs_enabled {
            if next_tab_pressed {
                self.cycle_tab(1);
            } else if prev_tab_pressed {
                self.cycle_tab(-1);
            }
        }
        if open_rom_pressed {
            let active_id = self.active.load(Ordering::Relaxed);
            if active_id != 0 {
                self.action_open_rom(ctx, active_id);
            }
        }
        if show_logs_pressed {
            self.show_logs = !self.show_logs;
        }
        if open_settings_pressed {
            self.action_open_settings();
        }
    }

    /// Fires from the main window only.
    pub(crate) fn handle_gameplay_shortcuts(&mut self, ctx: &egui::Context) {
        let main_focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        let active = self.active_session();
        let running = active
            .as_ref()
            .map(|s| matches!(*s.app_state.lock().unwrap(), AppState::RunningGame))
            .unwrap_or(false);

        let osd_active = self.save_context.is_some()
            || active
                .as_ref()
                .is_some_and(|s| s.osd_open.load(Ordering::SeqCst));
        let skip = !running
            || !main_focused
            || osd_active
            || self.is_rom_modal_active()
            || crate::settings::binding_list::is_capturing()
            || self.profile_dialog.is_some()
            || self.menu_was_open_at_frame_start
            || egui::Popup::is_any_open(ctx)
            || (self.mouse_grabbed && active.as_ref().is_some_and(|s| s.keyboard_passthrough()));

        if skip {
            self.release_held_gameplay_keys();
            return;
        }

        let Some(session) = active else {
            return;
        };

        if self.shortcut_pressed(ctx, "shortcut_quicksave") {
            self.action_save_state(session.id);
        }
        if self.shortcut_pressed(ctx, "shortcut_quickload") {
            self.action_load_state(session.id);
        }
        if self.shortcut_pressed(ctx, "shortcut_save_screenshot") {
            self.action_save_screenshot(session.id);
        }

        let rewind_held = self.shortcut_held(ctx, "shortcut_rewind");
        if rewind_held != self.last_rewind_held {
            self.last_rewind_held = rewind_held;
            self.action_set_rewind(session.id, rewind_held);
        }
        let ff_held = self.shortcut_held(ctx, "shortcut_fast_forward");
        if ff_held != self.last_ff_held {
            self.last_ff_held = ff_held;
            self.action_set_fast_forward(session.id, ff_held);
        }
    }

    fn release_held_gameplay_keys(&mut self) {
        if self.last_rewind_held {
            self.last_rewind_held = false;
            if let Some(s) = self.active_session() {
                self.action_set_rewind(s.id, false);
            }
        }
        if self.last_ff_held {
            self.last_ff_held = false;
            if let Some(s) = self.active_session() {
                self.action_set_fast_forward(s.id, false);
            }
        }
    }
}
