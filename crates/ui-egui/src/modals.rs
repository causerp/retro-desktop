//! Modal-style dialogs: About, Keyboard Shortcuts, crash modal. All
//! follow the resize-shake `just_opened` pattern (`windows.rs`).

use crate::widgets::{button, label, right_aligned_button_row, small_button, Label};
use crate::windows::ChildWindow;
use crate::AppUi;
use retro_frontend::input::shortcuts::{ShortcutGate, SHORTCUTS};
use retro_frontend::session::SessionView;
use std::sync::Arc;

const ABOUT_ICON_SIZE: u32 = 128;
const ABOUT_WINDOW_SIZE: egui::Vec2 = egui::vec2(640.0, 342.0);

impl AppUi {
    pub(crate) fn render_crash_modal(
        &self,
        ctx: &egui::Context,
        session: Option<&Arc<SessionView>>,
    ) {
        let Some(session) = session else { return };
        let crash_msg = session.shared_state.crashed.lock().unwrap().clone();
        if let Some(err) = crash_msg {
            let session_id = session.id;
            let title = self.translations.get_ui("crash_title");
            let message = self
                .translations
                .format_ui("crash_message", &[("msg", err.as_str())]);
            let restart_label = format!("\u{1f504} {}", self.translations.get_ui("crash_restart"));
            let close_label = self.translations.get_ui("close_game").to_string();
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    label(ui, message);
                    ui.add_space(8.0);
                    match right_aligned_button_row(
                        ui,
                        &[restart_label.as_str(), close_label.as_str()],
                    ) {
                        Some(0) => {
                            let rom = session.last_rom.lock().unwrap().clone();
                            let core_options = rom
                                .as_ref()
                                .map(|r| {
                                    self.resolve_core_options(
                                        session, r, /* console_hint */ None,
                                    )
                                })
                                .unwrap_or_default();
                            self.api.restart(session_id, core_options);
                        }
                        Some(1) => self.api.close_rom(session_id),
                        _ => {}
                    }
                });
        }
    }

    #[allow(unused_variables)]
    pub(crate) fn render_about_modal(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            if self.about_window_was_open {
                self.about_window_was_open = false;
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("about_viewport"),
                    egui::ViewportCommand::Visible(false),
                );
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("about_viewport"),
                    egui::ViewportCommand::Close,
                );
            }
            return;
        }

        let just_opened = !self.about_window_was_open;
        self.about_window_was_open = true;

        let about_title = self
            .translations
            .format_ui("about", &[("name", app_config::APP_NAME)]);
        let t_version = self
            .translations
            .format_ui("about_version", &[("version", app_config::APP_VERSION)]);
        let t_description = self.translations.get_ui("about_description").to_string();
        let t_license_label = self.translations.get_ui("about_license").to_string();
        let t_github_label = self.translations.get_ui("about_github").to_string();
        let t_built_with_label = self.translations.get_ui("about_built_with").to_string();
        let t_libretro_label = self.translations.get_ui("about_libretro").to_string();
        let t_copyright = self.translations.get_ui("about_copyright").to_string();
        let t_copy = self.translations.get_ui("copy").to_string();
        let t_close = self.translations.get_ui("close").to_string();

        let github_url = app_config::APP_GITHUB_URL;
        let about_icon = about_icon_texture(ctx);

        let about_position = if just_opened {
            Self::centered_position(ctx, ABOUT_WINDOW_SIZE)
        } else {
            None
        };

        let viewport_id = egui::ViewportId::from_hash_of("about_viewport");
        let mut builder = egui::ViewportBuilder::default()
            .with_title(about_title)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(crate::app_icon());

        if just_opened {
            builder = builder.with_inner_size(ABOUT_WINDOW_SIZE);

            if let Some(p) = about_position {
                builder = builder.with_position(p);
            }
        }

        self.show_child_viewport(ctx, viewport_id, builder, just_opened, ChildWindow::About);
    }

    #[allow(unused_variables)]
    pub(crate) fn render_shortcuts_modal(&mut self, ctx: &egui::Context) {
        if !self.show_keyboard_shortcuts {
            if self.shortcuts_window_was_open {
                self.shortcuts_window_was_open = false;
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("shortcuts_viewport"),
                    egui::ViewportCommand::Visible(false),
                );
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("shortcuts_viewport"),
                    egui::ViewportCommand::Close,
                );
            }
            return;
        }
        let just_opened = !self.shortcuts_window_was_open;
        self.shortcuts_window_was_open = true;

        let app_on = self.config.shortcuts.enabled;
        let zoom_on = self.config.shortcuts.egui_zoom_enabled;
        let quit_on = self.config.shortcuts.egui_quit_enabled;
        let osd_on = self.config.ui.osd_enabled;

        let t_title = self.translations.get_ui("keyboard_shortcuts").to_string();
        let t_always = self
            .translations
            .get_ui("shortcuts_always_active")
            .to_string();
        let t_osd = self.translations.get_ui("shortcuts_osd").to_string();
        let t_app = self.translations.get_ui("shortcuts_app").to_string();
        let t_zoom = self.translations.get_ui("shortcuts_zoom").to_string();
        let t_quit = self.translations.get_ui("shortcuts_quit").to_string();
        let t_essential = self.translations.get_ui("shortcuts_essential").to_string();
        let t_disabled = self
            .translations
            .get_ui("shortcuts_disabled_suffix")
            .to_string();
        let t_close = self.translations.get_ui("close").to_string();

        let size_vec = Self::resolve_window_size(
            self.config.ui.shortcuts_window.size,
            egui::vec2(600.0, 560.0),
        );
        let position_vec = if just_opened {
            Self::resolve_window_position(ctx, self.config.ui.shortcuts_window.position, size_vec)
        } else {
            None
        };

        let viewport_id = egui::ViewportId::from_hash_of("shortcuts_viewport");
        let mut builder = egui::ViewportBuilder::default()
            .with_title(t_title)
            .with_min_inner_size([520.0, 400.0])
            .with_resizable(true)
            .with_icon(crate::app_icon());
        if just_opened {
            builder = builder.with_inner_size(size_vec);
            if let Some(p) = position_vec {
                builder = builder.with_position(p);
            }
        }

        self.show_child_viewport(
            ctx,
            viewport_id,
            builder,
            just_opened,
            ChildWindow::Shortcuts,
        );
    }
}

impl AppUi {
    pub(crate) fn render_about_viewport(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let about_icon = about_icon_texture(&ctx);
        let t_version = self
            .translations
            .format_ui("about_version", &[("version", app_config::APP_VERSION)]);
        let t_description = self.translations.get_ui("about_description").to_string();
        let t_license_label = self.translations.get_ui("about_license").to_string();
        let t_github_label = self.translations.get_ui("about_github").to_string();
        let t_built_with_label = self.translations.get_ui("about_built_with").to_string();
        let t_libretro_label = self.translations.get_ui("about_libretro").to_string();
        let t_copyright = self.translations.get_ui("about_copyright").to_string();
        let t_copy = self.translations.get_ui("copy").to_string();
        let t_close = self.translations.get_ui("close").to_string();
        let github_url = app_config::APP_GITHUB_URL;

        self.sync_zoom(&ctx);

        if self.rom_dialog.is_none() {
            self.handle_global_shortcuts(&ctx);
        }

        egui::CentralPanel::default().show(ui, |ui| {
            let icon_points = ABOUT_ICON_SIZE as f32 / ui.ctx().pixels_per_point();

            ui.horizontal_top(|ui| {
                ui.image((about_icon.id(), egui::vec2(icon_points, icon_points)));
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_max_width(300.0);
                    label(ui, egui::RichText::new(app_config::APP_NAME).heading());
                    label(ui, t_version.as_str());
                    ui.add_space(6.0);
                    label(ui, t_description.as_str());
                });
            });

            ui.separator();

            egui::Grid::new("about_grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    let row = |ui: &mut egui::Ui, key: &str, value: &str| {
                        label(ui, key);
                        let resp = ui.add(Label::new(value).selectable(true));
                        resp.context_menu(|ui| {
                            if button(ui, t_copy.as_str()).clicked() {
                                ui.ctx().copy_text(value.to_string());
                                ui.close();
                            }
                        });
                    };

                    row(ui, t_license_label.as_str(), app_config::APP_LICENSE);
                    ui.end_row();

                    label(ui, t_github_label.as_str());
                    ui.horizontal(|ui| {
                        let resp = ui.add(Label::new(github_url).selectable(true));
                        resp.context_menu(|ui| {
                            if button(ui, t_copy.as_str()).clicked() {
                                ui.ctx().copy_text(github_url.to_string());
                                ui.close();
                            }
                        });
                        if small_button(ui, t_copy.as_str()).clicked() {
                            ui.ctx().copy_text(github_url.to_string());
                        }
                    });
                    ui.end_row();

                    row(
                        ui,
                        t_built_with_label.as_str(),
                        "egui 0.37 - eframe 0.37 - cpal 0.18",
                    );
                    ui.end_row();

                    row(ui, t_libretro_label.as_str(), "v1.22.2");
                    ui.end_row();
                });

            ui.add(Label::new(t_copyright.as_str()).selectable(true));
            ui.separator();

            // Close is rendered after the content so keyboard focus
            // reaches the copy affordance first.
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
                if button(ui, t_close.as_str()).clicked() {
                    self.show_about = false;
                }
            });
        });

        if !self.show_about || ctx.input(|i| i.viewport().close_requested()) {
            self.show_about = false;
            self.about_window_was_open = false;
            Self::close_child_viewport(ui);
        }
    }

    pub(crate) fn render_shortcuts_viewport(&mut self, ui: &mut egui::Ui, just_opened: bool) {
        let ctx = ui.ctx().clone();
        let app_on = self.config.shortcuts.enabled;
        let zoom_on = self.config.shortcuts.egui_zoom_enabled;
        let quit_on = self.config.shortcuts.egui_quit_enabled;
        let osd_on = self.config.ui.osd_enabled;
        let t_always = self
            .translations
            .get_ui("shortcuts_always_active")
            .to_string();
        let t_osd = self.translations.get_ui("shortcuts_osd").to_string();
        let t_app = self.translations.get_ui("shortcuts_app").to_string();
        let t_zoom = self.translations.get_ui("shortcuts_zoom").to_string();
        let t_quit = self.translations.get_ui("shortcuts_quit").to_string();
        let t_essential = self.translations.get_ui("shortcuts_essential").to_string();
        let t_disabled = self
            .translations
            .get_ui("shortcuts_disabled_suffix")
            .to_string();
        let t_close = self.translations.get_ui("close").to_string();

        self.sync_zoom(&ctx);
        if self.rom_dialog.is_none() {
            self.handle_global_shortcuts(&ctx);
        }

        // Read scrollbar width once, before `ctx` is mutably
        // borrowed by `CentralPanel::show(ctx, ...)`.
        let scrollbar_w = ui.style().spacing.scroll.bar_width;

        egui::CentralPanel::default()
            .frame(crate::theme::panel_frame_no_right(&ctx))
            .show(ui, |ui| {
                egui::Panel::bottom("shortcuts_buttons")
                    .show_separator_line(false)
                    .frame(egui::Frame::default().inner_margin(egui::Margin {
                        left: 0,
                        right: (8.0 + scrollbar_w) as i8,
                        top: 8,
                        bottom: 8,
                    }))
                    .show(ui, |ui| {
                        if right_aligned_button_row(ui, &[t_close.as_str()]) == Some(0) {
                            self.show_keyboard_shortcuts = false;
                        }
                    });

                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Frame::default()
                        .inner_margin(egui::Margin {
                            left: 0,
                            right: 8,
                            top: 0,
                            bottom: 0,
                        })
                        .show(ui, |ui| {
                            let groups: &[(ShortcutGate, &str, bool)] = &[
                                (ShortcutGate::Always, t_always.as_str(), true),
                                (ShortcutGate::Osd, t_osd.as_str(), osd_on),
                                (ShortcutGate::App, t_app.as_str(), app_on),
                                (ShortcutGate::EguiZoom, t_zoom.as_str(), zoom_on),
                                (ShortcutGate::EguiQuit, t_quit.as_str(), quit_on),
                                (ShortcutGate::Essential, t_essential.as_str(), true),
                            ];

                            for &(gate, title, on) in groups {
                                ui.add_space(6.0);
                                let heading = if on {
                                    title.to_string()
                                } else {
                                    format!("{} {}", title, t_disabled)
                                };
                                let mut heading_ui = egui::RichText::new(&heading).heading();
                                if !on {
                                    heading_ui = heading_ui.weak();
                                }
                                label(ui, heading_ui);
                                ui.separator();
                                egui::Grid::new(format!("shortcuts_grid_{:?}", gate))
                                    .num_columns(2)
                                    .spacing([12.0, 2.0])
                                    .show(ui, |ui| {
                                        for sc in SHORTCUTS.iter().filter(|s| s.gate == gate) {
                                            let mut combo =
                                                egui::RichText::new(sc.combo).monospace();
                                            let mut lbl = egui::RichText::new(
                                                self.translations.get_ui(sc.label_key),
                                            );
                                            if !on {
                                                combo = combo.weak();
                                                lbl = lbl.weak();
                                            }
                                            ui.add(Label::new(combo).selectable(true));
                                            ui.add(Label::new(lbl).selectable(true));
                                            ui.end_row();
                                        }
                                    });
                            }
                            ui.separator();
                        });
                });
            });
        let closing =
            !self.show_keyboard_shortcuts || ctx.input(|i| i.viewport().close_requested());
        if closing {
            self.show_keyboard_shortcuts = false;
            self.shortcuts_window_was_open = false;
            Self::close_child_viewport(ui);
        }
        if !just_opened || closing {
            Self::capture_child_window_geometry(&ctx, &mut self.config.ui.shortcuts_window);
        }
        if closing {
            log::info!(
                "shortcuts window close: saved size={:?} position={:?}",
                self.config.ui.shortcuts_window.size,
                self.config.ui.shortcuts_window.position,
            );
            self.save_config();
        }
    }
}
#[allow(deprecated)]
fn about_icon_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::new("about_app_icon_tex_128");
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return tex;
    }
    let data = crate::app_icon_at(ABOUT_ICON_SIZE);
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [data.width as usize, data.height as usize],
        &data.rgba,
    );
    let tex = ctx.load_texture("about_app_icon", image, egui::TextureOptions::NEAREST);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}
