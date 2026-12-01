//! OS-window wrappers for Logs, Cheats, and Settings palettes.
//! Geometry (size, position) is applied only on the frame the window
//! opens to avoid the resize-shake loop — same root cause as §11.15.
//! See the "OS windows" section of §5.6 for the full taxonomy.

use crate::AppUi;
use app_config::WindowGeometry;

/// Minimum usable window dimension. Sub-100px rects are discarded
/// (winit can report `Rect::NOTHING` before placement; §5.6).
const MIN_USABLE_DIM: f32 = 100.0;

#[derive(Clone, Copy)]
pub(crate) enum ChildWindow {
    Logs,
    Cheats,
    About,
    Shortcuts,
}

impl AppUi {
    /// Center a `window_size` window on the monitor containing the
    /// parent (main) window. Must be called with the **parent** `ctx`
    /// (before `show_viewport_immediate`) — the child `ctx` reports
    /// the child's rect. Returns `None` when no positive rect is
    /// available; callers then omit `with_position` and let the OS
    /// place the window (Wayland).
    pub(crate) fn centered_position(
        ctx: &egui::Context,
        window_size: egui::Vec2,
    ) -> Option<egui::Pos2> {
        let parent = ctx.input(|i| i.viewport().outer_rect).or_else(|| {
            let sr = ctx.content_rect();
            if sr.width() > 0.0 && sr.height() > 0.0 {
                Some(sr)
            } else {
                None
            }
        });
        let Some(parent) = parent else {
            log::warn!(
                "centered_position: no parent rect available; letting the OS place the window"
            );
            return None;
        };
        let c = parent.center();
        let pos = egui::pos2(c.x - window_size.x / 2.0, c.y - window_size.y / 2.0);
        log::debug!(
            "centered_position: parent={:?} window_size={:?} -> {:?}",
            parent,
            window_size,
            pos
        );
        Some(pos)
    }

    /// Resolve a child-window position: use the saved value unless it
    /// is `[0.0, 0.0]` (winit can report that before compositor
    /// placement); fall back to centering on the parent.
    pub(crate) fn resolve_window_position(
        ctx: &egui::Context,
        saved: Option<[f32; 2]>,
        window_size: egui::Vec2,
    ) -> Option<egui::Pos2> {
        match saved {
            Some([x, y]) if x != 0.0 || y != 0.0 => Some(egui::pos2(x, y)),
            _ => Self::centered_position(ctx, window_size),
        }
    }

    /// Resolve a child-window size: use the saved value unless it is
    /// below `MIN_USABLE_DIM` in either axis; otherwise the default.
    pub(crate) fn resolve_window_size(saved: Option<[f32; 2]>, default: egui::Vec2) -> egui::Vec2 {
        match saved {
            Some([w, h]) if w >= MIN_USABLE_DIM && h >= MIN_USABLE_DIM => egui::vec2(w, h),
            _ => default,
        }
    }

    /// Persist a child viewport's size and position. Call every frame
    /// except the open frame (module doc). `None` rects preserve prior
    /// values. Never fall back to the panel rect — it omits the chrome
    /// height, so the window shrinks on each open/close. `maximized` is
    /// always `Some(false)`; child viewports are never maximized.
    pub(crate) fn capture_child_window_geometry(ctx: &egui::Context, geom: &mut WindowGeometry) {
        let (inner, outer) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.inner_rect, vp.outer_rect)
        });

        if let Some(r) = inner {
            let w = r.width();
            let h = r.height();
            if w >= MIN_USABLE_DIM && h >= MIN_USABLE_DIM {
                geom.size = Some([w, h]);
            }
        }
        if let Some(r) = outer {
            let x = r.min.x;
            let y = r.min.y;
            if x != 0.0 || y != 0.0 {
                geom.position = Some([x, y]);
            }
        }
        geom.maximized = Some(false);
    }

    pub(crate) fn close_child_viewport(ui: &egui::Ui) {
        // Hide first so the window disappears immediately even if the
        // platform defers the actual close while the parent is minimized.
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        // Wake the minimized parent so eframe can retire the viewport in
        // this pass instead of waiting for the next OS event.
        ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub(crate) fn show_child_viewport(
        &mut self,
        ctx: &egui::Context,
        viewport_id: egui::ViewportId,
        builder: egui::ViewportBuilder,
        just_opened: bool,
        window: ChildWindow,
    ) {
        let Some(weak) = self.settings_self.clone() else {
            log::warn!("child viewport: no AppUi handle");
            return;
        };
        if ctx.embed_viewports() {
            ctx.show_viewport_immediate(viewport_id, builder, |ui, _class| {
                self.render_child_viewport(window, ui, just_opened);
            });
            return;
        }
        ctx.show_viewport_deferred(viewport_id, builder, move |ui, _class| {
            let Some(arc) = weak.upgrade() else { return };
            let mut app = arc.lock().unwrap();
            app.render_child_viewport(window, ui, just_opened);
        });
    }

    fn render_child_viewport(&mut self, window: ChildWindow, ui: &mut egui::Ui, just_opened: bool) {
        match window {
            ChildWindow::Logs => self.render_logs_viewport(ui, just_opened),
            ChildWindow::Cheats => self.render_cheats_viewport(ui),
            ChildWindow::About => self.render_about_viewport(ui),
            ChildWindow::Shortcuts => self.render_shortcuts_viewport(ui, just_opened),
        }
    }

    fn render_logs_viewport(&mut self, ui: &mut egui::Ui, just_opened: bool) {
        if !self.show_logs {
            Self::close_child_viewport(ui);
            return;
        }
        let ctx = ui.ctx().clone();
        self.sync_zoom(&ctx);
        if self.rom_dialog.is_none() {
            self.handle_global_shortcuts(&ctx);
        }
        egui::CentralPanel::default()
            .frame(crate::theme::panel_frame_no_right(&ctx))
            .show(ui, |ui| {
                self.render_logs_window(ui);
            });
        let closing = ctx.input(|i| i.viewport().close_requested());
        if !just_opened || closing {
            Self::capture_child_window_geometry(&ctx, &mut self.config.ui.logs_window);
        }
        if closing {
            log::info!(
                "logs window close: saved size={:?} position={:?}",
                self.config.ui.logs_window.size,
                self.config.ui.logs_window.position,
            );
            self.save_config();
            self.show_logs = false;
            self.logs_window_was_open = false;
            Self::close_child_viewport(ui);
        }
    }

    fn render_cheats_viewport(&mut self, ui: &mut egui::Ui) {
        if !self.cheats_window_open {
            Self::close_child_viewport(ui);
            return;
        }
        let ctx = ui.ctx().clone();
        self.sync_zoom(&ctx);
        if self.rom_dialog.is_none() {
            self.handle_global_shortcuts(&ctx);
        }
        egui::CentralPanel::default()
            .frame(crate::theme::panel_frame_no_right(&ctx))
            .show(ui, |ui| {
                self.render_cheats_window_ui(ui);
            });
        if !self.cheats_window_open || ctx.input(|i| i.viewport().close_requested()) {
            self.cheats_window_open = false;
            self.cheats_window_was_open = false;
            Self::close_child_viewport(ui);
        }
    }

    pub(crate) fn render_logs_window_wrapper(&mut self, ctx: &egui::Context) {
        if !self.show_logs {
            if self.logs_window_was_open {
                self.logs_window_was_open = false;
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("logs_viewport"),
                    egui::ViewportCommand::Visible(false),
                );
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("logs_viewport"),
                    egui::ViewportCommand::Close,
                );
            }
            return;
        }
        let just_opened = !self.logs_window_was_open;
        self.logs_window_was_open = true;

        let size_vec =
            Self::resolve_window_size(self.config.ui.logs_window.size, egui::vec2(1000.0, 500.0));
        let position_vec = if just_opened {
            Self::resolve_window_position(ctx, self.config.ui.logs_window.position, size_vec)
        } else {
            None
        };

        let viewport_id = egui::ViewportId::from_hash_of("logs_viewport");
        let mut builder = egui::ViewportBuilder::default()
            .with_title(self.translations.get_ui("logs_title"))
            .with_min_inner_size([600.0, 300.0])
            .with_resizable(true)
            .with_icon(crate::app_icon());
        // Only on the frame the window opens. Applying every frame
        // causes the resize-shake loop documented at the top of this
        // file.
        if just_opened {
            builder = builder.with_inner_size(size_vec);
            if let Some(p) = position_vec {
                builder = builder.with_position(p);
            }
        }

        self.show_child_viewport(ctx, viewport_id, builder, just_opened, ChildWindow::Logs);
    }

    pub(crate) fn render_cheats_window_wrapper(&mut self, ctx: &egui::Context) {
        if !self.cheats_window_open {
            if self.cheats_window_was_open {
                self.cheats_window_was_open = false;
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("cheats_viewport"),
                    egui::ViewportCommand::Visible(false),
                );
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("cheats_viewport"),
                    egui::ViewportCommand::Close,
                );
            }
            return;
        }

        let just_opened = !self.cheats_window_was_open;
        self.cheats_window_was_open = true;

        let title = {
            let game = self
                .active_session()
                .map(|s| s.title.lock().unwrap().clone())
                .unwrap_or_default();
            if game.is_empty() {
                self.translations.get_ui("cheats").to_string()
            } else {
                self.translations
                    .format_ui("cheats_title", &[("game", game.as_str())])
            }
        };

        let viewport_id = egui::ViewportId::from_hash_of("cheats_viewport");
        let mut builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_min_inner_size([420.0, 320.0])
            .with_resizable(true)
            .with_icon(crate::app_icon());
        if just_opened {
            builder = builder.with_inner_size([700.0, 520.0]);
            let center = Self::centered_position(ctx, egui::vec2(700.0, 520.0));
            if let Some(p) = center {
                builder = builder.with_position(p);
            }
        }

        self.show_child_viewport(ctx, viewport_id, builder, just_opened, ChildWindow::Cheats);
    }

    pub(crate) fn render_settings_window_wrapper(&mut self, ctx: &egui::Context) {
        let viewport_id = Self::settings_viewport_id();
        if !self.show_settings {
            if self.settings_window_was_open {
                self.settings_window_was_open = false;
                ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Visible(false));
                ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Close);
            }
            return;
        }
        let Some(weak) = self.settings_self.clone() else {
            log::warn!("settings viewport: no AppUi handle");
            return;
        };
        // The settings window is a separate viewport. A confined game
        // cursor would steal its clicks; release it as soon as settings
        // are open, including after minimize/restore.
        if self.mouse_grabbed {
            if let Some(session) = self.active_session() {
                self.release_grab(ctx, &session, &false);
            } else {
                self.mouse_grabbed = false;
                self.cursor_hidden = false;
                self.cursor_idle_since = None;
                self.grab_last_pos = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(
                    egui::viewport::CursorGrab::None,
                ));
                ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
            }
        }
        let just_opened = !self.settings_window_was_open;
        self.settings_window_was_open = true;
        let size_vec = Self::resolve_window_size(
            self.config.ui.settings_window.size,
            egui::vec2(800.0, 600.0),
        );
        let position_vec = if just_opened {
            Self::resolve_window_position(ctx, self.config.ui.settings_window.position, size_vec)
        } else {
            None
        };
        let mut builder = egui::ViewportBuilder::default()
            .with_title(self.translations.get_ui("settings"))
            .with_min_inner_size([720.0, 480.0])
            .with_resizable(true)
            .with_icon(crate::app_icon());
        if just_opened {
            builder = builder.with_inner_size(size_vec);
            if let Some(p) = position_vec {
                builder = builder.with_position(p);
            }
        }
        if ctx.embed_viewports() {
            // Embedded backends invoke deferred callbacks synchronously;
            // locking AppUi there would deadlock. Render inline instead.
            ctx.show_viewport_immediate(viewport_id, builder, |ui, _class| {
                self.render_settings_viewport(ui, just_opened);
            });
            return;
        }
        ctx.show_viewport_deferred(viewport_id, builder, move |ui, _class| {
            let Some(arc) = weak.upgrade() else { return };
            let mut app = arc.lock().unwrap();
            app.render_settings_viewport(ui, just_opened);
        });
    }

    fn settings_viewport_id() -> egui::ViewportId {
        egui::ViewportId::from_hash_of("settings_viewport")
    }

    fn render_settings_viewport(&mut self, ui: &mut egui::Ui, just_opened: bool) {
        let ctx = ui.ctx().clone();
        self.poll_bios_scan();
        if self.bios_scan_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.sync_zoom(&ctx);
        if self.rom_dialog.is_none() {
            self.handle_global_shortcuts(&ctx);
        }
        // Symmetric outer frame: zero on the left so the nav panel
        // starts flush against the window edge; zero on the right so
        // the scrollbar (if any) sits flush; top and bottom keep the
        // central-panel default. Combined with the content pane's own
        // symmetric margins (see `settings/mod.rs::CONTENT_*_PAD`),
        // the visible padding is 12 px on every edge.
        let mut settings_frame = crate::theme::panel_frame_no_right(&ctx);
        settings_frame.inner_margin.left = 0;
        egui::CentralPanel::default()
            .frame(settings_frame)
            .show(ui, |ui| {
                self.render_settings_content(ui);
            });
        let closing = ctx.input(|i| i.viewport().close_requested());
        if !just_opened || closing {
            Self::capture_child_window_geometry(&ctx, &mut self.config.ui.settings_window);
        }
        if closing {
            log::info!(
                "settings window close: saved size={:?} position={:?}",
                self.config.ui.settings_window.size,
                self.config.ui.settings_window.position,
            );
            self.save_config();
            self.show_settings = false;
            self.settings_window_was_open = false;
            self.settings_search.clear();
            self.profile_dialog = None;
            crate::settings::binding_list::cancel_active_capture();
            Self::close_child_viewport(ui);
        }
    }
}
