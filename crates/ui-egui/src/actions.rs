//! Shared user-action handlers called by the menu, toolbar, and OSD.

use crate::app::ToastMsg;
use crate::AppUi;
use retro_frontend::session::SessionView;
use retro_frontend::types::AppState;
use std::sync::atomic::Ordering;
use std::sync::Arc;

impl AppUi {
    pub(crate) fn action_open_rom(&mut self, ctx: &egui::Context, id: u64) {
        self.begin_open_rom(ctx, id);
    }

    pub(crate) fn action_load_standalone(&self, id: u64, core_stem: String) {
        self.api.load_standalone(id, core_stem);
    }

    pub(crate) fn action_close_rom(&mut self, id: u64) {
        // Closing the game must clear its OSD state as well as hiding it.
        // This covers menu/toolbar/shortcut and the OSD's own Close Game
        // page.
        if let Ok(sessions) = self.sessions.lock() {
            if let Some(view) = sessions.iter().find(|view| view.id == id) {
                view.osd_open.store(false, Ordering::SeqCst);
                view.shared_state.paused.store(false, Ordering::SeqCst);
                view.shared_state.user_paused.store(false, Ordering::SeqCst);
                view.shared_state
                    .resume_paused
                    .store(false, Ordering::SeqCst);
                view.shared_state
                    .focus_paused
                    .store(false, Ordering::SeqCst);
                view.shared_state.resume_mute.store(false, Ordering::SeqCst);
                *view.pending_resume.lock().unwrap() = None;
                *view.resume_state.lock().unwrap() = None;
                view.resume_applied.store(true, Ordering::SeqCst);
                *view.osd.lock().unwrap() = retro_frontend::types::OsdState::new();
            }
        }
        self.save_context = None;
        self.group_context = None;
        self.group_create = None;
        self.osd_last_click = None;
        self.osd_enter_latched = false;
        self.grid_scroll = 0.0;
        self.api.close_rom(id);
    }

    pub(crate) fn action_set_paused(&mut self, id: u64, paused: bool) {
        if let Ok(sessions) = self.sessions.lock() {
            if let Some(view) = sessions.iter().find(|view| view.id == id) {
                view.shared_state.paused.store(paused, Ordering::SeqCst);
                view.shared_state
                    .user_paused
                    .store(paused, Ordering::SeqCst);
                view.shared_state
                    .resume_paused
                    .store(paused, Ordering::SeqCst);
                if paused {
                    view.shared_state
                        .focus_paused
                        .store(false, Ordering::SeqCst);
                }
            }
        }
        self.last_resume_paused = paused;
        if paused {
            self.resume_gamepad_armed = Self::current_gamepad_mask() == 0;
        }
        self.api.set_paused(id, paused);
    }

    pub(crate) fn action_set_paused_internal(&self, id: u64, paused: bool) {
        self.api.set_paused_internal(id, paused);
    }

    pub(crate) fn action_set_rewind(&self, id: u64, active: bool) {
        self.api.set_rewind(id, active);
    }

    pub(crate) fn action_set_rewind_frames(&self, id: u64, frames: u32) {
        self.api.set_rewind_frames(id, frames);
    }

    pub(crate) fn action_set_rewind_granularity(&self, id: u64, granularity: u32) {
        self.api.set_rewind_granularity(id, granularity);
    }

    pub(crate) fn action_set_save_limit(&self, id: u64, limit: u32) {
        self.api.set_save_limit(id, limit);
    }

    pub(crate) fn action_set_fast_forward(&self, id: u64, enabled: bool) {
        self.api.set_fast_forward(id, enabled);
    }

    pub(crate) fn action_set_fast_forward_ratio(&self, id: u64, ratio: f32) {
        self.api.set_fast_forward_ratio(id, ratio);
    }

    pub(crate) fn action_set_speed(&self, id: u64, multiplier: f32) {
        self.api.set_speed(id, multiplier);
    }

    pub(crate) fn action_set_audio_latency(&mut self, latency: &str) {
        retro_frontend::actions::audio::set_audio_latency(
            &mut self.config,
            &self.config_path,
            latency,
        );
    }

    pub(crate) fn action_set_audio_effects_muted(&mut self, id: u64, muted: bool) {
        retro_frontend::actions::audio::set_audio_effects_muted(
            &mut self.config,
            &self.config_path,
            &self.api,
            id,
            muted,
        );
    }

    pub(crate) fn action_set_ff_pitch_preserved(&mut self, id: u64, preserved: bool) {
        retro_frontend::actions::audio::set_ff_pitch_preserved(
            &mut self.config,
            &self.config_path,
            &self.api,
            id,
            preserved,
        );
    }

    pub(crate) fn action_set_hq_resampler(&mut self, id: u64, enabled: bool) {
        retro_frontend::actions::audio::set_hq_resampler(
            &mut self.config,
            &self.config_path,
            &self.api,
            id,
            enabled,
        );
    }

    pub(crate) fn action_set_language(&mut self, tag: String) {
        self.api.set_language(tag);

        // Core option labels/descriptions are generated when the core is
        // initialized. Refresh idle workers so they pick up the new
        // language; never touch a worker that is running a game.
        let sessions: Vec<_> = self.sessions.lock().unwrap().clone();
        for session in sessions {
            let running = matches!(*session.app_state.lock().unwrap(), AppState::RunningGame);
            // Only refresh workers that have never loaded content. A
            // tab with a game - even paused or hidden - must not be
            // respawned: that would drop its pause state and resume it.
            if !running && !session.has_active_game() {
                self.api.restart(session.id, Vec::new());
            }
        }
    }

    pub(crate) fn action_reset(&self, session: &Arc<SessionView>) {
        // Reset is an explicit resume action: leaving the worker paused
        // would delay the reset until the user unpauses manually.
        session.osd_open.store(false, Ordering::SeqCst);
        session.shared_state.paused.store(false, Ordering::SeqCst);
        if session.id != 0 {
            self.api.set_paused(session.id, false);
        }
        session.request_reset();
    }

    pub(crate) fn action_toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.is_fullscreen = !self.is_fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.is_fullscreen));
        self.config.window.gameplay_fullscreen = self.is_fullscreen;
    }

    pub(crate) fn action_open_settings(&mut self) {
        self.show_settings = true;
    }

    pub(crate) fn action_show_about(&mut self) {
        self.show_about = true;
    }

    pub(crate) fn action_show_shortcuts(&mut self) {
        self.show_keyboard_shortcuts = true;
    }

    pub(crate) fn action_quit(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub(crate) fn set_tab_bar_enabled(&mut self, enabled: bool) {
        if enabled == self.config.tab_bar.enabled {
            return;
        }
        if !enabled {
            let active_id = self.active.load(Ordering::Relaxed);
            let others: Vec<u64> = self
                .sessions
                .lock()
                .unwrap()
                .iter()
                .filter(|s| s.id != active_id && s.id != 0)
                .map(|s| s.id)
                .collect();
            if !others.is_empty() {
                log::warn!(
                    "set_tab_bar_enabled(false): closing {} background tab(s)",
                    others.len()
                );
                for id in others {
                    self.api.close(id);
                }
            }
        }
        self.config.tab_bar.enabled = enabled;
        self.save_config();
    }

    pub(crate) fn set_menu_bar_enabled(&mut self, enabled: bool) {
        if enabled == self.config.menu_bar.enabled {
            return;
        }
        self.config.menu_bar.enabled = enabled;
        self.save_config();
    }

    pub(crate) fn action_save_screenshot(&mut self, id: u64) {
        self.api.save_screenshot(id);
        self.push_osd_toast(ToastMsg::ScreenshotSaved);
    }

    pub(crate) fn action_save_state(&mut self, id: u64) {
        self.begin_osd_result(id, false);
        self.api.save_state(id);
    }

    pub(crate) fn action_load_state(&mut self, id: u64) {
        self.action_set_paused(id, false);
        self.begin_osd_result(id, true);
        self.api.load_state(id);
    }

    pub(crate) fn resolve_core_options(
        &self,
        session: &Arc<SessionView>,
        rom_path: &std::path::Path,
        console_hint: Option<&str>,
    ) -> Vec<(String, String)> {
        retro_frontend::actions::options::resolve_core_options(
            &self.config,
            &self.config_path,
            session,
            rom_path,
            console_hint,
        )
    }

    pub(crate) fn cycle_tab(&self, direction: i32) {
        let sessions = self.sessions.lock().unwrap();
        retro_frontend::actions::navigation::cycle_tab(
            &sessions,
            self.active.load(Ordering::Relaxed),
            &self.api,
            direction,
        );
    }
}
