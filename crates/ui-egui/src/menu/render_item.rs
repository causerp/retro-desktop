//! `render_menu_item`: the single match that turns a `MenuItem` into
//! a widget. Returns `true` when the click should close the enclosing
//! submenu / popup. `is_highlighted` paints `.selected()` for the
//! arrow-key highlight; `force_activate` fires the action for the
//! highlighted item when Enter is pressed.

use super::button::{menu_button, toggle_icon};
use super::context::{MenuActions, MenuContext};
use crate::icons;
use crate::widgets::Button;
use crate::AppUi;
use egui_lucide::Lucide;
use retro_frontend::models::menu_items::MenuItem;

impl AppUi {
    pub(super) fn render_menu_item(
        &mut self,
        ui: &mut egui::Ui,
        item: MenuItem,
        is_highlighted: bool,
        force_activate: bool,
        ctx: &MenuContext,
        actions: &mut MenuActions,
    ) -> bool {
        let force = force_activate && is_highlighted;
        match item {
            MenuItem::OpenRom => {
                let label = self.translations.get_ui("file_open_rom").to_string();
                let hint = if ctx.app_shortcuts {
                    self.shortcut_combo("toolbar_open_rom")
                } else {
                    None
                };
                let resp = ui.add_enabled(
                    ctx.can_open_rom,
                    menu_button(Lucide::FolderOpen, &label, hint.as_deref())
                        .selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.open_rom = true;
                    return true;
                }
            }
            MenuItem::CloseRom => {
                let label = self.translations.get_ui("close_game").to_string();
                let resp = ui.add_enabled(
                    ctx.is_running,
                    menu_button(Lucide::X, &label, None).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.close_rom = true;
                    return true;
                }
            }
            MenuItem::Settings => {
                let label = self.translations.get_ui("file_settings").to_string();
                let hint = if ctx.app_shortcuts {
                    self.shortcut_combo("settings")
                } else {
                    None
                };
                let resp = ui.add(
                    menu_button(Lucide::Settings, &label, hint.as_deref()).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.open_settings = true;
                    return true;
                }
            }
            MenuItem::Quit => {
                let label = self.translations.get_ui("file_quit").to_string();
                let hint = if self.config.shortcuts.egui_quit_enabled {
                    Some(if cfg!(target_os = "macos") {
                        "Cmd+Q".to_string()
                    } else {
                        "Ctrl+Q".to_string()
                    })
                } else {
                    None
                };
                let resp = ui.add(
                    menu_button(Lucide::LogOut, &label, hint.as_deref()).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.quit = true;
                    return true;
                }
            }
            MenuItem::Pause => {
                let pause_label = self.translations.get_ui("emulation_pause").to_string();
                let resume_label = self.translations.get_ui("emulation_resume").to_string();
                let (label_text, icon) = if ctx.is_paused {
                    (resume_label.as_str(), Lucide::Play)
                } else {
                    (pause_label.as_str(), Lucide::Pause)
                };
                let resp = ui.add_enabled(
                    ctx.is_running,
                    Button::image_and_text(icons::button_icon(icon, 16.0), label_text)
                        .selected(ctx.is_paused || is_highlighted),
                );
                if resp.clicked() || force {
                    actions.toggle_pause = Some(!ctx.is_paused);
                    return true;
                }
            }
            MenuItem::Reset => {
                let label = self.translations.get_ui("emulation_reset").to_string();
                let hint = if ctx.app_shortcuts {
                    self.shortcut_combo("shortcut_reset_game")
                } else {
                    None
                };
                let resp = ui.add_enabled(
                    ctx.is_running,
                    menu_button(Lucide::RotateCcw, &label, hint.as_deref())
                        .selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.reset = true;
                    return true;
                }
            }
            MenuItem::ChangeDisk => {
                let label = self
                    .translations
                    .get_ui("emulation_change_disk")
                    .to_string();
                let resp = ui.add_enabled(
                    ctx.is_running,
                    menu_button(Lucide::Disc, &label, None).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.show_disk_menu = true;
                    return true;
                }
            }
            MenuItem::Cheats => {
                let label = self.translations.get_ui("cheats").to_string();
                let resp = ui.add_enabled(
                    ctx.is_running,
                    menu_button(Lucide::Bug, &label, None).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.open_cheats = true;
                    return true;
                }
            }
            MenuItem::SaveScreenshot => {
                let label = self
                    .translations
                    .get_ui("emulation_save_screenshot")
                    .to_string();
                let hint = if ctx.app_shortcuts {
                    self.shortcut_combo("shortcut_save_screenshot")
                } else {
                    None
                };
                let resp = ui.add_enabled(
                    ctx.is_running,
                    menu_button(Lucide::Camera, &label, hint.as_deref()).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.save_screenshot = true;
                    return true;
                }
            }
            MenuItem::SaveState => {
                let label = self.translations.get_ui("emulation_save_state").to_string();
                let hint = if ctx.app_shortcuts {
                    self.shortcut_combo("shortcut_quicksave")
                } else {
                    None
                };
                let resp = ui.add_enabled(
                    ctx.is_running,
                    menu_button(Lucide::Save, &label, hint.as_deref()).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.save_state = true;
                    return true;
                }
            }
            MenuItem::LoadState => {
                let label = self.translations.get_ui("emulation_load_state").to_string();
                let hint = if ctx.app_shortcuts {
                    self.shortcut_combo("shortcut_quickload")
                } else {
                    None
                };
                let resp = ui.add_enabled(
                    ctx.is_running,
                    menu_button(Lucide::Upload, &label, hint.as_deref()).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.load_state = true;
                    return true;
                }
            }
            MenuItem::Fullscreen => {
                let label = self.translations.get_ui("view_fullscreen").to_string();
                let hint = self.shortcut_combo("shortcut_toggle_fullscreen");
                let resp = ui.add(
                    menu_button(Lucide::Maximize, &label, hint.as_deref()).selected(is_highlighted),
                );
                if resp.clicked() || force {
                    actions.toggle_fullscreen = true;
                    return true;
                }
            }
            MenuItem::Toolbar => {
                let label = self.translations.get_ui("view_toolbar").to_string();
                let mut checked = self.config.ui.toolbar_enabled;
                let resp = ui
                    .add(menu_button(toggle_icon(checked), &label, None).selected(is_highlighted));
                if resp.clicked() || force {
                    checked = !checked;
                    self.config.ui.toolbar_enabled = checked;
                    self.save_config();
                }
            }
            MenuItem::MenuBar => {
                let label = self.translations.get_ui("view_menu_bar").to_string();
                let mut checked = self.config.menu_bar.enabled;
                let resp = ui
                    .add(menu_button(toggle_icon(checked), &label, None).selected(is_highlighted));
                if resp.clicked() || force {
                    checked = !checked;
                    self.set_menu_bar_enabled(checked);
                }
            }
            MenuItem::TabBar => {
                let label = self.translations.get_ui("view_tab_bar").to_string();
                let mut checked = self.config.tab_bar.enabled;
                let resp = ui
                    .add(menu_button(toggle_icon(checked), &label, None).selected(is_highlighted));
                if resp.clicked() || force {
                    checked = !checked;
                    self.set_tab_bar_enabled(checked);
                }
                resp.on_hover_text(
                    self.translations
                        .get_info("tab_bar_enables_multi_game")
                        .to_string(),
                );
            }
            MenuItem::StatusBar => {
                let label = self.translations.get_ui("view_status_bar").to_string();
                let mut checked = self.config.ui.status_bar_enabled;
                let resp = ui
                    .add(menu_button(toggle_icon(checked), &label, None).selected(is_highlighted));
                if resp.clicked() || force {
                    checked = !checked;
                    self.config.ui.status_bar_enabled = checked;
                    self.save_config();
                }
            }
            MenuItem::ZoomIn => {
                let label = self.translations.get_ui("view_zoom_in").to_string();
                let hint = if ctx.zoom_shortcuts {
                    Some("Ctrl+=")
                } else {
                    None
                };
                let resp =
                    ui.add(menu_button(Lucide::ZoomIn, &label, hint).selected(is_highlighted));
                if resp.clicked() || force {
                    actions.zoom_in = true;
                }
            }
            MenuItem::ZoomOut => {
                let label = self.translations.get_ui("view_zoom_out").to_string();
                let hint = if ctx.zoom_shortcuts {
                    Some("Ctrl+-")
                } else {
                    None
                };
                let resp =
                    ui.add(menu_button(Lucide::ZoomOut, &label, hint).selected(is_highlighted));
                if resp.clicked() || force {
                    actions.zoom_out = true;
                }
            }
            MenuItem::ZoomReset => {
                let label = self.translations.get_ui("view_zoom_reset").to_string();
                let hint = if ctx.zoom_shortcuts {
                    Some("Ctrl+0")
                } else {
                    None
                };
                let resp =
                    ui.add(menu_button(Lucide::RotateCcw, &label, hint).selected(is_highlighted));
                if resp.clicked() || force {
                    actions.zoom_reset = true;
                }
            }
            MenuItem::Logs => {
                let label = self.translations.get_ui("view_logs").to_string();
                let hint = if ctx.app_shortcuts {
                    self.shortcut_combo("shortcut_show_logs")
                } else {
                    None
                };
                let resp =
                    Button::image_and_text(icons::button_icon(Lucide::ScrollText, 16.0), label)
                        .selected(self.show_logs || is_highlighted);
                let resp = if let Some(h) = hint {
                    resp.shortcut_text(h)
                } else {
                    resp
                };
                if ui.add(resp).clicked() || force {
                    self.show_logs = !self.show_logs;
                    return true;
                }
            }
            MenuItem::KeyboardShortcuts => {
                let label = self
                    .translations
                    .get_ui("help_keyboard_shortcuts")
                    .to_string();
                let resp =
                    ui.add(menu_button(Lucide::Keyboard, &label, None).selected(is_highlighted));
                if resp.clicked() || force {
                    actions.show_shortcuts = true;
                    return true;
                }
            }
            MenuItem::About => {
                let label = self
                    .translations
                    .format_ui("about", &[("name", app_config::APP_NAME)]);
                let resp = ui.add(menu_button(Lucide::Info, &label, None).selected(is_highlighted));
                if resp.clicked() || force {
                    actions.show_about = true;
                    return true;
                }
            }
        }
        false
    }
}
