//! Frame lifecycle helpers: theme application and egui options.

use crate::theme::Theme;
use crate::AppUi;
use egui::Key;
use retro_frontend::session::SessionView;
use retro_frontend::types::AppState;
use std::sync::atomic::Ordering;
use std::sync::Arc;

impl AppUi {
    pub(crate) fn apply_theme(&mut self, ctx: &egui::Context) {
        let system_dark = matches!(ctx.input(|i| i.raw.system_theme), Some(egui::Theme::Dark));
        let key = (
            self.config.global.theme.clone(),
            self.config.global.osd_theme.clone(),
            system_dark,
        );
        if self.theme_cache.as_ref() == Some(&key) {
            return;
        }
        let theme = Theme::from_config(&self.config.global.theme).unwrap_or(Theme::Fusion);
        self.theme_palette = retro_egui_kit::theme::apply(ctx, theme, system_dark);
        let osd_theme = self
            .config
            .global
            .osd_theme
            .as_deref()
            .filter(|s| !s.is_empty())
            .and_then(Theme::from_config)
            .unwrap_or(theme);
        self.osd_palette = osd_theme.palette(system_dark);
        self.theme_cache = Some(key);
    }

    /// Show the quick-load warning when the worker reports a core
    /// mismatch on the latest load result.
    pub(crate) fn poll_load_warning(&mut self, session: Option<&Arc<SessionView>>) {
        let Some(session) = session else { return };
        let version = session
            .shared_state
            .load_result_version
            .load(Ordering::SeqCst);
        if version == self.seen_load_result_version {
            return;
        }
        self.seen_load_result_version = version;
        if self.suppress_load_warning {
            self.suppress_load_warning = false;
            return;
        }
        let warning = session
            .shared_state
            .last_load_state
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|result| result.warning.clone());
        if let Some(warning) = warning {
            self.load_warning = Some((warning, std::time::Instant::now()));
        }
    }

    #[allow(deprecated)]
    pub(crate) fn render_load_warning(&mut self, ui: &mut egui::Ui) {
        const SHOW_FOR: std::time::Duration = std::time::Duration::from_secs(8);
        let Some((message, shown_at)) = self.load_warning.clone() else {
            return;
        };
        if shown_at.elapsed() > SHOW_FOR {
            self.load_warning = None;
            return;
        }

        let fill = self.theme_palette.warning_color();
        let text = self.theme_palette.readable_text_over(fill);
        egui::Area::new(egui::Id::new("load_warning"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 64.0))
            .interactable(false)
            .show(ui.ctx(), |ui| {
                egui::Frame::default()
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, self.theme_palette.text))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(640.0);
                        crate::widgets::label(
                            ui,
                            egui::RichText::new(message).color(text).size(14.0),
                        );
                    });
            });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
    }

    pub(crate) fn apply_egui_options(&mut self, ctx: &egui::Context) {
        let quit_enabled = self.config.shortcuts.egui_quit_enabled;
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = false;
            o.quit_shortcuts = if quit_enabled {
                vec![egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    Key::Q,
                )]
            } else {
                Vec::new()
            };
        });
    }

    pub(crate) fn sync_zoom(&self, ctx: &egui::Context) {
        let target = self.config.ui.zoom_factor;
        if (ctx.zoom_factor() - target).abs() > 0.001 {
            ctx.set_zoom_factor(target);
        }
    }

    pub(crate) fn handle_state_transition(
        &mut self,
        ctx: &egui::Context,
        session: Option<&Arc<SessionView>>,
    ) {
        let is_running_now = session
            .map(|s| matches!(*s.app_state.lock().unwrap(), AppState::RunningGame))
            .unwrap_or(false);

        if !self.was_running && is_running_now && self.config.window.gameplay_fullscreen {
            self.is_fullscreen = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
        if self.was_running && !is_running_now && self.is_fullscreen {
            self.is_fullscreen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }

        if self.was_running && !is_running_now {
            if let Some(session) = session {
                if session.osd_open.load(Ordering::SeqCst) {
                    self.close_osd_and_unpause(session);
                }
            }
        }

        self.was_running = is_running_now;
    }
}
