//! `eframe::App` impl.

use crate::app::OsdKeyboardCapture;
use crate::AppUi;

use retro_frontend::types::AppState;
use std::sync::atomic::Ordering;

impl AppUi {
    fn active_core_message(&self) -> Option<String> {
        let session = self.active_session()?;
        let guard = session.shared_state.core_message.lock().ok()?;
        let m = guard.as_ref()?;
        if m.duration_ms > 0
            && m.received_at.elapsed() > std::time::Duration::from_millis(m.duration_ms as u64)
        {
            return None;
        }
        Some(m.text.clone())
    }
}

impl AppUi {
    fn maintain_fullscreen_cursor(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        let running = self.active_session().is_some_and(|session| {
            matches!(*session.app_state.lock().unwrap(), AppState::RunningGame)
        });
        let osd_open = self.save_context.is_some()
            || self.group_context.is_some()
            || self.group_create.is_some()
            || self
                .active_session()
                .is_some_and(|s| s.osd_open.load(Ordering::SeqCst));
        let overlay_open = osd_open
            || self.show_settings
            || self.show_logs
            || self.cheats_window_open
            || self.show_about
            || self.show_keyboard_shortcuts
            || self.is_rom_modal_active()
            || self.menu_was_open_at_frame_start
            || egui::Popup::is_any_open(ctx);
        let eligible =
            self.is_fullscreen && running && focused && !self.mouse_grabbed && !overlay_open;

        if !eligible {
            if self.cursor_hidden {
                ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
                self.cursor_hidden = false;
            }
            self.cursor_idle_since = None;
            return;
        }

        let active = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_down() || i.pointer.any_click()
        });
        let now = std::time::Instant::now();
        if active {
            if self.cursor_hidden {
                ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
                self.cursor_hidden = false;
            }
            self.cursor_idle_since = Some(now);
            return;
        }

        let idle_since = *self.cursor_idle_since.get_or_insert(now);
        if !self.cursor_hidden && now.duration_since(idle_since).as_secs_f32() >= 2.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
            self.cursor_hidden = true;
        }
    }
}

impl AppUi {
    fn render_osd_toasts(&self, ctx: &egui::Context) {
        if !self.config.ui.osd_notifications || self.osd_toasts.is_empty() {
            return;
        }
        let Some(rect) = self.last_game_rect else {
            return;
        };
        crate::osd::render_toasts(
            ctx,
            rect,
            &self.osd_toasts,
            &self.osd_palette,
            &self.translations,
        );
    }
}

impl eframe::App for AppUi {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.hovered_text.clear();
        self.osd_tab = false;
        self.osd_shift_tab = false;
        self.menu_was_open_at_frame_start = egui::Popup::is_any_open(ui.ctx());
        let ctx = ui.ctx().clone();
        self.maybe_pause_on_focus_loss(&ctx);
        self.maybe_gamepad_resume(&ctx);

        let game_running = self
            .active_session()
            .map(|s| matches!(*s.app_state.lock().unwrap(), AppState::RunningGame))
            .unwrap_or(false);
        let osd_active = self.save_context.is_some()
            || self.group_context.is_some()
            || self.group_create.is_some()
            || self
                .active_session()
                .map(|s| s.osd_open.load(Ordering::SeqCst))
                .unwrap_or(false);
        if game_running && !self.is_rom_modal_active() {
            // Plain Tab is OSD/gameplay-only. Ctrl+Tab remains the tab-bar
            // shortcut. Keep text-editor focus while editing a save card.
            let (tab, shift) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Tab)
                        && !i.modifiers.ctrl
                        && !i.modifiers.alt
                        && !i.modifiers.command,
                    i.modifiers.shift,
                )
            });
            self.osd_tab = tab && osd_active;
            self.osd_shift_tab = shift;
            ctx.input_mut(|i| {
                let _ = i.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
                let _ = i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
            });
            if osd_active {
                // Tab/arrow events were already seen by egui's focus
                // navigator in begin_pass. Cancel that direction so
                // underlying toolbar buttons never take focus.
                ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            if !self.osd_text_input_active {
                let main_focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
                if main_focused {
                    if let Some(id) = ctx.memory(|m| m.focused()) {
                        ctx.memory_mut(|m| m.surrender_focus(id));
                    }
                }
            }
        }

        let ui_content_rect_at_start = ui.available_rect_before_wrap();

        if !self.main_window_maximized_applied {
            if self.config.ui.main_window.maximized.unwrap_or(false) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            }
            self.main_window_maximized_applied = true;
        }

        self.prune_session_caches();
        let warning_session = self.active_session();
        self.poll_load_warning(warning_session.as_ref());

        self.apply_egui_options(&ctx);
        self.sync_zoom(&ctx);

        self.poll_rom_dialog(&ctx);
        self.poll_bios_scan();
        if self.bios_scan_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.poll_library_scan(&ctx);
        self.kick_library_scan_if_needed();
        self.refresh_standalone_entries();
        self.drain_pending_enable(&ctx);

        self.poll_osd_toasts();
        let active_id = self.active.load(Ordering::Relaxed);
        let switched_tab_this_frame = active_id != self.last_active_id;
        if switched_tab_this_frame {
            if self.mouse_grabbed {
                let prev_id = self.last_active_id;
                let prev = self
                    .sessions
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|s| s.id == prev_id)
                    .cloned();
                if let Some(s) = prev {
                    self.release_grab(&ctx, &s, &false);
                } else {
                    self.mouse_grabbed = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(
                        egui::viewport::CursorGrab::None,
                    ));
                    ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
                }
            }
            self.last_active_id = active_id;
            if let Some(id) = ctx.memory(|m| m.focused()) {
                if self.menu_focus_ids.contains(&id) {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
            }
            self.save_session_resume(true, false);
            self.maybe_auto_resume_tab_switch();
        }

        self.maybe_restore_resume_tabs(&ctx);
        self.autosave_resume();

        self.apply_theme(&ctx);
        crate::icons::set_icon_color(self.theme_palette.readable_text(self.theme_palette.panel));

        self.osd_keys = OsdKeyboardCapture::default();
        let osd_should_capture = self.save_context.is_none()
            && self.group_context.is_none()
            && self.group_create.is_none()
            && self
                .active_session()
                .map(|s| s.osd_open.load(Ordering::SeqCst))
                .unwrap_or(false);
        if osd_should_capture {
            let mut capture = OsdKeyboardCapture::default();
            ctx.input_mut(|i| {
                capture.up = i.key_pressed(egui::Key::ArrowUp);
                capture.down = i.key_pressed(egui::Key::ArrowDown);
                capture.left = i.key_pressed(egui::Key::ArrowLeft);
                capture.right = i.key_pressed(egui::Key::ArrowRight);
                capture.enter = i.key_pressed(egui::Key::Enter);
                capture.esc = i.key_pressed(egui::Key::Escape);
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key {
                            key: egui::Key::ArrowUp
                                | egui::Key::ArrowDown
                                | egui::Key::ArrowLeft
                                | egui::Key::ArrowRight
                                | egui::Key::Enter
                                | egui::Key::Escape,
                            pressed: true,
                            ..
                        }
                    )
                });
            });
            self.osd_keys = capture;
        }

        self.handle_gameplay_shortcuts(&ctx);

        if !self.is_rom_modal_active() {
            self.handle_global_shortcuts(&ctx);
        }

        if !self.is_fullscreen {
            if self.config.menu_bar.enabled {
                self.render_menu_bar(ui);
            }
            if self.config.tab_bar.enabled {
                self.render_tab_bar(ui);
            }

            if self.config.ui.toolbar_enabled {
                self.render_toolbar(ui);
            }

            if let Some(session) = self.active_session() {
                self.render_disk_picker(&ctx, &session);
            }
        }

        if !self.is_rom_modal_active() {
            self.handle_input(&ctx);
        }

        if !self.is_fullscreen && self.config.ui.status_bar_enabled {
            let keyboard_hint: bool = self.mouse_grabbed
                && self
                    .active_session()
                    .map(|s| s.keyboard_passthrough())
                    .unwrap_or(false);
            let core_msg = self.active_core_message();
            let status_text: String = if keyboard_hint {
                self.translations
                    .get_ui("gameplay_keyboard_captured")
                    .to_string()
            } else if !self.hovered_text.is_empty() {
                self.hovered_text.clone()
            } else if let Some(m) = core_msg {
                m
            } else if let Some(t) = self.gameplay_status_text() {
                t
            } else {
                self.library_status_text().unwrap_or_default()
            };
            egui::Panel::bottom("info_bar").show(ui, |ui| {
                ui.add_space(4.0);
                ui.add(egui::Label::new(status_text).truncate().selectable(false));
                ui.add_space(4.0);
            });
        }

        let active_now = self.active_session();
        let central_before = self.last_central_rect.map(|r| r.size());
        self.render_central(ui, active_now.as_ref(), frame.wgpu_render_state());
        self.render_osd_toasts(&ctx);
        // The status bar is laid out before the central panel, so a
        // maximize/resize would leave its size text one frame stale.
        // Repaint once when the central size actually changes.
        if self.config.ui.status_bar_enabled
            && central_before != self.last_central_rect.map(|r| r.size())
        {
            ctx.request_repaint();
        }
        if let Some(session) = active_now.as_ref() {
            self.render_resume_prompt(&ctx, session);
        }

        self.render_osd(&ctx, active_now.as_ref());
        self.handle_state_transition(&ctx, active_now.as_ref());

        self.render_crash_modal(&ctx, active_now.as_ref());
        self.render_logs_window_wrapper(&ctx);
        self.render_cheats_window_wrapper(&ctx);
        self.render_settings_window_wrapper(&ctx);
        self.render_about_modal(&ctx);
        self.render_shortcuts_modal(&ctx);
        self.render_ambiguous_rom_modal(&ctx);
        self.render_load_warning(ui);

        if self.rom_dialog.is_some() {
            self.render_modal_blocker(&ctx);
        }

        self.maintain_fullscreen_cursor(&ctx);

        if ctx.input(|i| i.viewport().close_requested()) {
            let (vp_inner, vp_outer, vp_maximized) = ctx.input(|i| {
                let vp = i.viewport();
                (vp.inner_rect, vp.outer_rect, vp.maximized)
            });
            log::info!(
                "close: vp.inner_rect={:?} vp.outer_rect={:?} vp.maximized={:?} ui_content_rect_at_start={:?}",
                vp_inner,
                vp_outer,
                vp_maximized,
                ui_content_rect_at_start,
            );

            let maximized = vp_maximized.unwrap_or(false);

            let size = vp_inner.map(|r| [r.width(), r.height()]).or_else(|| {
                let w = ui_content_rect_at_start.width();
                let h = ui_content_rect_at_start.height();
                if w > 100.0 && h > 100.0 {
                    Some([w, h])
                } else {
                    None
                }
            });

            let position = vp_outer.map(|r| [r.min.x, r.min.y]);

            if !maximized {
                if let Some(s) = size {
                    self.config.ui.main_window.size = Some(s);
                }
                if let Some(p) = position {
                    self.config.ui.main_window.position = Some(p);
                }
            }
            if let Some(m) = vp_maximized {
                self.config.ui.main_window.maximized = Some(m);
            }

            log::info!(
                "saving main_window: size={:?} position={:?} maximized={:?}",
                self.config.ui.main_window.size,
                self.config.ui.main_window.position,
                self.config.ui.main_window.maximized,
            );

            let resume_paths = self.save_session_resume(true, true);
            self.save_config();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            for path in resume_paths {
                while !path.exists() && std::time::Instant::now() < deadline {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
            let (done_tx, done_rx) = std::sync::mpsc::channel();
            self.api.shutdown_all(done_tx);
            let _ = done_rx.recv_timeout(std::time::Duration::from_secs(6));
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // While a game tab is active the viewport behind the video is
        // black. Using the theme chrome color here briefly shows a
        // blue/gray tint before the first paused frame is painted.
        let playing = self.active_session().is_some_and(|session| {
            matches!(*session.app_state.lock().unwrap(), AppState::RunningGame)
                && session.shared_state.running.load(Ordering::SeqCst)
        });
        if playing {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            self.theme_palette.bg.to_normalized_gamma_f32()
        }
    }
}
