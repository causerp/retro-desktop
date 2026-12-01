//! Session/tab persistence and auto-resume.

use crate::AppUi;
use retro_frontend::session::resume::SessionResume;
use retro_frontend::types::AppState;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

impl AppUi {
    /// Build and persist the current tab list. When `save_states` is
    /// set, running tabs also get a hidden resume-state save.
    pub(crate) fn save_session_resume(&self, save_states: bool, force: bool) -> Vec<PathBuf> {
        let sessions = self.sessions.lock().unwrap().clone();
        let active_id = self.active.load(Ordering::Relaxed);
        let resume_dir = self.states_dir.join("resume");
        let mut saved_paths = Vec::new();
        let mut tabs = Vec::with_capacity(sessions.len());
        let mut active = 0usize;

        for (index, view) in sessions.iter().enumerate() {
            if view.id == active_id {
                active = index;
            }
            let path = resume_dir.join(format!("tab-{index}.rdstate"));
            let has_game = view.last_rom.lock().unwrap().is_some()
                || view.last_standalone_stem.lock().unwrap().is_some();
            *view.resume_state.lock().unwrap() = has_game.then(|| path.clone());

            if save_states && has_game {
                let running = matches!(*view.app_state.lock().unwrap(), AppState::RunningGame)
                    && view.shared_state.running.load(Ordering::SeqCst);
                let frame = view.shared_state.frame_counter.load(Ordering::SeqCst);
                let already_saved =
                    view.resume_saved_frame.load(Ordering::SeqCst) == frame && path.exists();
                if running && (force || !already_saved) {
                    let _ = std::fs::remove_file(&path);
                    self.api.save_resume_state(view.id, path.clone());
                    view.resume_saved_frame.store(frame, Ordering::SeqCst);
                    saved_paths.push(path);
                }
            }

            tabs.push(SessionResume::capture(index, view));
        }

        SessionResume { active, tabs }.save(
            self.config_path
                .parent()
                .unwrap_or_else(|| std::path::Path::new(".")),
        );
        saved_paths
    }

    pub(crate) fn autosave_resume(&mut self) {
        let secs = self.config.emulation.resume_autosave_secs;
        if secs == 0 {
            return;
        }
        let secs = secs.max(60);
        let now = std::time::Instant::now();
        if self
            .resume_autosave_at
            .is_some_and(|at| now.duration_since(at) < Duration::from_secs(u64::from(secs)))
        {
            return;
        }
        self.resume_autosave_at = Some(now);
        self.save_session_resume(true, false);
    }

    /// Lazy-load the active tab's previous game, then apply its resume
    /// state with the game paused. Other tabs stay idle until focused.
    pub(crate) fn maybe_restore_resume_tabs(&mut self, ctx: &egui::Context) {
        let Some(view) = self.active_session() else {
            return;
        };
        let state = *view.app_state.lock().unwrap();
        if state == AppState::Library {
            let rom = view.last_rom.lock().unwrap().clone();
            let standalone = view.last_standalone_stem.lock().unwrap().clone();
            let resume = view.resume_state.lock().unwrap().clone();
            if rom.is_none() && standalone.is_none() {
                return;
            }
            if view.resume_applied.load(Ordering::SeqCst) {
                return;
            }
            if let Some(resume) = resume {
                self.resume_gamepad_armed = Self::current_gamepad_mask() == 0;
                self.last_resume_paused = true;
                view.shared_state.resume_mute.store(true, Ordering::SeqCst);
                *view.pending_resume.lock().unwrap() = Some(resume);
            }
            view.resume_applied.store(true, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            if let Some(rom) = rom {
                let options = view.last_core_options.lock().unwrap().clone();
                let console = view.last_load_console.lock().unwrap().clone();
                let multi = view.last_multi_extract.lock().unwrap().clone();
                let cheats = view.last_cheats.lock().unwrap().clone();
                self.mark_game_loading(&view, &rom);
                self.api
                    .load_rom(view.id, rom, options, console, multi, cheats);
                ctx.request_repaint();
            } else if let Some(stem) = standalone {
                self.api.load_standalone(view.id, stem);
            }
            return;
        }

        if state == AppState::RunningGame && view.game_loaded.load(Ordering::SeqCst) {
            if let Some(resume) = view.pending_resume.lock().unwrap().take() {
                // Reflect the paused state before the worker replies so
                // the menu/button and overlay are correct immediately.
                view.shared_state.paused.store(true, Ordering::SeqCst);
                view.shared_state.user_paused.store(true, Ordering::SeqCst);
                view.shared_state
                    .resume_paused
                    .store(true, Ordering::SeqCst);
                self.api.load_resume_state(view.id, resume);
            }
        }
    }
}

impl AppUi {
    pub(crate) fn current_gamepad_mask() -> u32 {
        (0..4).fold(0, |mask, port| {
            mask | crate::input::current_gamepad_joypad(port)
        })
    }

    /// Pause a running game when the main window loses focus (Alt-Tab).
    pub(crate) fn maybe_pause_on_focus_loss(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if self.last_window_focused && !focused && self.config.emulation.pause_on_focus_loss {
            if let Some(view) = self.active_session() {
                let running = matches!(*view.app_state.lock().unwrap(), AppState::RunningGame)
                    && view.shared_state.running.load(Ordering::SeqCst);
                if running && !view.shared_state.resume_paused.load(Ordering::SeqCst) {
                    self.api.set_paused(view.id, true);
                    self.resume_gamepad_armed = Self::current_gamepad_mask() == 0;
                    self.last_resume_paused = true;
                    view.shared_state.focus_paused.store(true, Ordering::SeqCst);
                    view.shared_state
                        .resume_paused
                        .store(true, Ordering::SeqCst);
                }
            }
        }
        self.last_window_focused = focused;
    }

    /// Resume an auto-paused tab when the user switches back to it.
    /// Focus-loss pauses are deliberately excluded; those require a key.
    pub(crate) fn maybe_auto_resume_tab_switch(&mut self) {
        if !self.config.emulation.auto_resume_on_tab_switch {
            return;
        }
        let Some(view) = self.active_session() else {
            return;
        };
        if !matches!(*view.app_state.lock().unwrap(), AppState::RunningGame)
            || !view.shared_state.running.load(Ordering::SeqCst)
            || view.osd_open.load(Ordering::SeqCst)
            || view.shared_state.focus_paused.load(Ordering::SeqCst)
            || !view.shared_state.resume_paused.load(Ordering::SeqCst)
        {
            return;
        }
        // Clear the UI-side resume flag immediately. The worker command is
        // asynchronous, and leaving it set keeps the "press a key" prompt
        // visible for the frame(s) after the game starts.
        view.shared_state
            .resume_paused
            .store(false, Ordering::SeqCst);
        view.shared_state.paused.store(false, Ordering::SeqCst);
        self.last_resume_paused = false;
        self.api.set_paused(view.id, false);
    }

    /// A newly pressed gamepad button resumes an auto-paused game.
    pub(crate) fn maybe_gamepad_resume(&mut self, ctx: &egui::Context) {
        let mask = Self::current_gamepad_mask();
        let Some(view) = self.active_session() else {
            self.last_resume_paused = false;
            self.resume_gamepad_armed = true;
            return;
        };
        let resume_paused = view.shared_state.resume_paused.load(Ordering::SeqCst);
        if view.osd_open.load(Ordering::SeqCst) {
            self.last_resume_paused = false;
            self.resume_gamepad_armed = mask == 0;
            return;
        }
        if resume_paused
            && !view.osd_open.load(Ordering::SeqCst)
            && !self.space_is_shortcut_bound()
            && ctx.input(|i| i.key_pressed(egui::Key::Space))
        {
            ctx.input_mut(|i| {
                let _ = i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
            });
            self.api.set_paused(view.id, false);
            self.last_resume_paused = false;
            self.resume_gamepad_armed = false;
            return;
        }
        if resume_paused {
            if let Some(console) = self.resolve_runtime_console(Some(&view)) {
                let cfg = self.config.input.consoles.get(console.key);
                if let Some((base, overrides)) =
                    retro_frontend::input::helpers::effective_pad_for_game_and_player(
                        console, cfg, 0,
                    )
                {
                    let mut mapped: Vec<egui::Key> = Vec::new();
                    for button in base.buttons {
                        let keys = overrides
                            .and_then(|o| o.get(button.id))
                            .map(|binding| binding.keys.clone())
                            .unwrap_or_else(|| {
                                button.keys.iter().map(|k| (*k).to_string()).collect()
                            });
                        for key in keys {
                            if let Some(key) = egui::Key::from_name(&key) {
                                mapped.push(key);
                            }
                        }
                    }
                    let pressed = ctx.input(|i| {
                        i.events.iter().any(|event| {
                            matches!(
                                event,
                                egui::Event::Key {
                                    key,
                                    pressed: true,
                                    repeat: false,
                                    ..
                                } if mapped.contains(key)
                            )
                        })
                    });
                    if pressed && self.resume_gamepad_armed {
                        self.api.set_paused(view.id, false);
                        self.resume_gamepad_armed = false;
                        self.last_resume_paused = false;
                        return;
                    }
                }
            }
        }
        if !resume_paused {
            self.last_resume_paused = false;
            self.resume_gamepad_armed = mask == 0;
            return;
        }
        if !self.last_resume_paused {
            // Require a fresh press after the pause begins, but arm
            // immediately when no button is held.
            self.resume_gamepad_armed = mask == 0;
            self.last_resume_paused = true;
            return;
        }
        if mask == 0 {
            self.resume_gamepad_armed = true;
        } else if self.resume_gamepad_armed {
            self.api.set_paused(view.id, false);
            self.resume_gamepad_armed = false;
        }
        self.last_resume_paused = true;
    }

    /// Draw the paused overlay over the game viewport, using the same
    /// translucent theme surface as the OSD.
    pub(crate) fn render_resume_prompt(
        &self,
        ctx: &egui::Context,
        view: &retro_frontend::session::SessionView,
    ) {
        if !matches!(*view.app_state.lock().unwrap(), AppState::RunningGame)
            || !view.shared_state.running.load(Ordering::SeqCst)
            || !view.shared_state.resume_paused.load(Ordering::SeqCst)
            || view.osd_open.load(Ordering::SeqCst)
        {
            return;
        }
        let game_rect = self
            .last_game_rect
            .or(self.last_central_rect)
            .unwrap_or_else(|| ctx.content_rect());
        let text = self.translations.get_ui("resume_prompt").to_string();
        crate::osd::render_message(ctx, game_rect, &text, &self.osd_palette);
    }
}
