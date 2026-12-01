//! Central gameplay rendering: the Library view and the running-game
//! viewport, plus the display-rect math that both share via the status
//! bar.

mod display;
mod gpu_texture;
mod library;
mod rom_picker;
mod running;
pub(crate) mod shader;

pub(crate) use gpu_texture::FrameTex;
pub(crate) use rom_picker::{PendingAmbiguousRom, PendingRomDialog};

use crate::widgets::label;
use crate::AppUi;
use eframe::egui_wgpu::RenderState;
use egui::Ui;
use retro_frontend::session::SessionView;
use retro_frontend::types::AppState;
use std::sync::Arc;

impl AppUi {
    pub(crate) fn render_central(
        &mut self,
        ui: &mut Ui,
        session: Option<&Arc<SessionView>>,
        render_state: Option<&RenderState>,
    ) {
        // No cores installed: nothing to spawn, no way to emulate.
        // Show the fix instead of dying at startup. This check runs
        // before the "no tabs open" branch so the message is the one
        // that actually explains the app's current state — "no tabs
        // open" would be misleading here, because opening a tab is
        // not possible until a core is present.
        if self.available_cores.is_empty() {
            let t_msg = self.translations.get_ui("no_cores_installed").to_string();
            let t_hint = self.translations.get_ui("no_cores_hint").to_string();
            egui::CentralPanel::default().show(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.vertical(|ui| {
                        ui.add_space(40.0);
                        label(ui, egui::RichText::new(t_msg).size(16.0));
                        ui.add_space(6.0);
                        label(ui, egui::RichText::new(t_hint).weak());
                    });
                });
            });
            return;
        }

        let Some(session) = session else {
            let t_no_tabs = self.translations.get_ui("no_tabs_open").to_string();
            egui::CentralPanel::default().show(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    label(ui, t_no_tabs);
                });
            });
            return;
        };

        // Debug: RETRO_HW_TEST_PATTERN forces RunningGame so the
        // worker test pattern actually paints. Read once per frame;
        // not affected by user action (Close ROM flips back next
        // frame — exit the app to end). No effect when unset.
        if std::env::var(app_config::env_vars::RETRO_HW_TEST_PATTERN)
            .ok()
            .as_deref()
            == Some("1")
        {
            let switched = {
                let mut st = session.app_state.lock().unwrap();
                if matches!(*st, AppState::Library) {
                    *st = AppState::RunningGame;
                    true
                } else {
                    false
                }
            };
            if switched {
                *session.title.lock().unwrap() = "HW Test Pattern".to_string();
            }
        }

        let app_state = *session.app_state.lock().unwrap();
        match app_state {
            AppState::Library => {
                self.frame_texes.lock().unwrap().remove(&session.id);
                self.render_library(ui, session);
            }
            AppState::RunningGame => {
                let session_id = session.id;
                let current_arc = session.clone();
                let mut tex = {
                    let mut m = self.frame_texes.lock().unwrap();
                    match m.remove(&session_id) {
                        Some((arc, t)) if Arc::ptr_eq(&arc, &current_arc) => t,
                        _ => None,
                    }
                };
                self.render_gameplay(ui, session, render_state, &mut tex);
                self.frame_texes
                    .lock()
                    .unwrap()
                    .insert(session_id, (current_arc, tex));
            }
        }
    }
}
