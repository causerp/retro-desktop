//! Per-frame input dispatch for the running-game viewport: grab state,
//! keyboard capture, joypad polling, mouse translation, edge warp.
//!
//! Returns early when a menu/popup is open (uses both the
//! start-of-frame snapshot and the live `Popup::is_any_open` — the
//! snapshot catches "menu closed this frame, keypress must not leak"),
//! when the profile dialog is open, or when a binding capture is
//! active. See §11.20–24.

use super::keyboard::{capture_keyboard_to_session, flush_down_keys};
use super::{current_gamepad_buttons, gamepad_button_bit};
use crate::AppUi;
use egui::Key;
use retro_frontend::input::helpers;
use retro_frontend::session::SessionView;
use retro_frontend::types::AppState;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const WARP_THRESHOLD: f32 = 30.0;
const WARP_MARGIN: f32 = 60.0;
const SPIKE_FILTER: f32 = 200.0;
const WARP_MIN_W: f32 = 400.0;
const WARP_MIN_H: f32 = 300.0;

impl AppUi {
    pub(crate) fn handle_input(&mut self, ctx: &egui::Context) {
        if crate::settings::binding_list::is_capturing() {
            return;
        }
        // Profile dialog and open menus own the keyboard (§11.41).
        if self.profile_dialog.is_some() {
            return;
        }
        if self.menu_was_open_at_frame_start || egui::Popup::is_any_open(ctx) {
            return;
        }

        let active = self.active_session();
        let Some(session) = active else { return };
        let app_state = *session.app_state.lock().unwrap();
        if !matches!(app_state, AppState::RunningGame) {
            return;
        }

        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if self.mouse_grabbed && !focused {
            let auto_pause = self.config.emulation.pause_on_focus_loss;
            self.release_grab(ctx, &session, &auto_pause);
            return;
        }

        let ctrl_alt_held = ctx.input(|i| i.modifiers.ctrl && i.modifiers.alt);
        let ctrl_alt_rising = ctrl_alt_held && !self.was_ctrl_alt_held;
        self.was_ctrl_alt_held = ctrl_alt_held;
        if ctrl_alt_rising {
            if self.mouse_grabbed {
                self.release_grab(ctx, &session, &false);
            } else if session.shared_state.needs_mouse.load(Ordering::Relaxed) {
                self.grab_mouse(ctx, &session);
            }
            return;
        }

        if self.handle_osd_input(ctx, &session) {
            return;
        }
        if self.save_context.is_some() {
            return;
        }

        // Enter may close the OSD on this frame. Keep swallowing it until
        // the physical key is released so it cannot leak into the game as
        // Start/console input.
        if self.osd_enter_latched {
            if ctx.input(|i| i.key_down(egui::Key::Enter)) {
                return;
            }
            self.osd_enter_latched = false;
        }

        let keyboard_grabbed = self.mouse_grabbed && session.keyboard_passthrough();

        if keyboard_grabbed {
            capture_keyboard_to_session(ctx, &session);
        }

        if !keyboard_grabbed
            && self.config.shortcuts.enabled
            && self.shortcut_pressed(ctx, "shortcut_reset_game")
        {
            self.action_reset(&session);
        }
        let Some(console) = self.resolve_runtime_console(Some(&session)) else {
            return;
        };
        let cfg = self.config.input.consoles.get(console.key);
        let players = console.players.min(app_config::MAX_PLAYERS);

        let mut masks = [0u32; 4];
        for port in 0..players {
            let pad_buttons = current_gamepad_buttons(port);
            let Some((base, overrides)) =
                helpers::effective_pad_for_game_and_player(console, cfg, port)
            else {
                continue;
            };
            let mut mask: u32 = 0;
            if !keyboard_grabbed {
                ctx.input(|i| {
                    for btn in base.buttons {
                        let mapping = overrides.and_then(|o| o.get(btn.id));
                        let key_pressed = match mapping {
                            Some(kb) => kb
                                .keys
                                .iter()
                                .any(|k| Key::from_name(k).is_some_and(|key| i.key_down(key))),
                            None => {
                                port == 0
                                    && btn.keys.iter().any(|k| {
                                        Key::from_name(k).is_some_and(|key| i.key_down(key))
                                    })
                            }
                        };
                        let pad_pressed = match mapping {
                            Some(kb) => kb.buttons.iter().any(|name| {
                                gamepad_button_bit(name)
                                    .is_some_and(|bit| pad_buttons & (1 << bit) != 0)
                            }),
                            None => btn.buttons.iter().any(|name| {
                                gamepad_button_bit(name)
                                    .is_some_and(|bit| pad_buttons & (1 << bit) != 0)
                            }),
                        };
                        if key_pressed || pad_pressed {
                            mask |= 1u32 << btn.libretro;
                        }
                    }
                });
            }
            masks[port as usize] = mask;
        }

        let prev: [u32; 4] =
            std::array::from_fn(|i| session.shared_state.joypad_ports[i].load(Ordering::Relaxed));
        if masks != prev {
            for (i, mask) in masks.iter().enumerate() {
                session.shared_state.joypad_ports[i].store(*mask, Ordering::Relaxed);
            }
            let _ = session.input_wake.send(());
        }

        if self.mouse_grabbed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));

            let curr = ctx.input(|i| i.pointer.hover_pos());

            if let (Some(curr), Some(prev)) = (curr, self.grab_last_pos) {
                let raw = curr - prev;
                let delta = if raw.length() > SPIKE_FILTER {
                    egui::Vec2::ZERO
                } else {
                    raw
                };
                if delta.x != 0.0 || delta.y != 0.0 {
                    session
                        .shared_state
                        .mouse_dx
                        .fetch_add(delta.x as i32, Ordering::Relaxed);
                    session
                        .shared_state
                        .mouse_dy
                        .fetch_add(delta.y as i32, Ordering::Relaxed);
                }
                self.grab_last_pos = Some(curr);

                // Warp near the confined edge; spike filter hides the
                // teleport (§11.21).
                let bounds = self.last_game_rect.unwrap_or_else(|| ctx.content_rect());
                if bounds.width() >= WARP_MIN_W && bounds.height() >= WARP_MIN_H {
                    let warp_target = if curr.x - bounds.left() < WARP_THRESHOLD {
                        Some(egui::pos2(bounds.right() - WARP_MARGIN, curr.y))
                    } else if bounds.right() - curr.x < WARP_THRESHOLD {
                        Some(egui::pos2(bounds.left() + WARP_MARGIN, curr.y))
                    } else if curr.y - bounds.top() < WARP_THRESHOLD {
                        Some(egui::pos2(curr.x, bounds.bottom() - WARP_MARGIN))
                    } else if bounds.bottom() - curr.y < WARP_THRESHOLD {
                        Some(egui::pos2(curr.x, bounds.top() + WARP_MARGIN))
                    } else {
                        None
                    };
                    if let Some(target) = warp_target {
                        ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(target));
                        self.grab_last_pos = Some(target);
                    }
                }
            } else if curr.is_some() {
                self.grab_last_pos = curr;
            }

            let buttons = ctx.input(|i| {
                let mut b: u8 = 0;
                if i.pointer.primary_down() {
                    b |= 0x01;
                }
                if i.pointer.secondary_down() {
                    b |= 0x02;
                }
                if i.pointer.middle_down() {
                    b |= 0x04;
                }
                b
            });
            session
                .shared_state
                .mouse_buttons
                .store(buttons, Ordering::Relaxed);
        } else {
            self.grab_last_pos = None;
        }
    }

    pub(crate) fn grab_mouse(&mut self, ctx: &egui::Context, session: &Arc<SessionView>) {
        self.mouse_grabbed = true;
        self.cursor_hidden = false;
        self.cursor_idle_since = None;
        self.grab_last_pos = ctx.input(|i| i.pointer.hover_pos());
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(
            egui::viewport::CursorGrab::Confined,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
        session.shared_state.paused.store(false, Ordering::SeqCst);
    }

    pub(crate) fn release_grab(
        &mut self,
        ctx: &egui::Context,
        session: &Arc<SessionView>,
        auto_pause: &bool,
    ) {
        self.mouse_grabbed = false;
        self.cursor_hidden = false;
        self.cursor_idle_since = None;
        self.grab_last_pos = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(
            egui::viewport::CursorGrab::None,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
        session.shared_state.mouse_dx.store(0, Ordering::Relaxed);
        session.shared_state.mouse_dy.store(0, Ordering::Relaxed);
        session
            .shared_state
            .mouse_buttons
            .store(0, Ordering::Relaxed);

        // Flush on every release path so a key held at Alt+Tab does
        // not stay stuck (§11.24).
        if session.keyboard_passthrough() {
            flush_down_keys(session);
        }

        if *auto_pause {
            session.shared_state.paused.store(true, Ordering::SeqCst);
        }
    }
}

impl AppUi {
    /// Logical d-pad mask used by OSD navigation: the active console's
    /// keyboard bindings plus any connected physical gamepad.
    pub(crate) fn osd_dpad_mask(&mut self, ctx: &egui::Context, session: &Arc<SessionView>) -> u32 {
        let mut mask = 0u32;
        if let Some(console) = self.resolve_runtime_console(Some(session)) {
            let cfg = self.config.input.consoles.get(console.key);
            let pad_buttons = current_gamepad_buttons(0);
            if let Some((base, overrides)) =
                helpers::effective_pad_for_game_and_player(console, cfg, 0)
            {
                ctx.input(|i| {
                    for btn in base.buttons {
                        if !(4..=7).contains(&btn.libretro) {
                            continue;
                        }
                        let mapping = overrides.and_then(|o| o.get(btn.id));
                        let key_pressed = match mapping {
                            Some(kb) => kb
                                .keys
                                .iter()
                                .any(|k| Key::from_name(k).is_some_and(|key| i.key_down(key))),
                            None => btn
                                .keys
                                .iter()
                                .any(|k| Key::from_name(k).is_some_and(|key| i.key_down(key))),
                        };
                        let pad_pressed = match mapping {
                            Some(kb) => kb.buttons.iter().any(|name| {
                                gamepad_button_bit(name)
                                    .is_some_and(|bit| pad_buttons & (1 << bit) != 0)
                            }),
                            None => btn.buttons.iter().any(|name| {
                                gamepad_button_bit(name)
                                    .is_some_and(|bit| pad_buttons & (1 << bit) != 0)
                            }),
                        };
                        if key_pressed || pad_pressed {
                            mask |= 1u32 << btn.libretro;
                        }
                    }
                });
            }
        }
        mask & 0xF0
    }
}
