//! Menu rendering. One item catalogue, two renderers. See §5.6 for
//! modal/palette taxonomy and §5.4 for shortcut gating.

mod button;
mod context;
mod disk_menu;
mod render_item;

use crate::widgets::{separator, Button};
use crate::AppUi;
use egui_lucide::Lucide;
use retro_frontend::session::SessionView;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use button::{header_with_back, menu_button};
use context::{MenuActions, MenuContext};

pub(crate) use retro_frontend::models::menu_items::{MenuGroup, MenuItem, ALL_GROUPS};

pub(crate) const ZOOM_MIN: f32 = 0.8;
pub(crate) const ZOOM_MAX: f32 = 4.0;
pub(crate) const ZOOM_STEP_PCT: i32 = 10;

pub(crate) fn zoom_step_up(cur: f32) -> f32 {
    let pct = (cur * 100.0).round() as i32;
    let next_pct = ((pct / ZOOM_STEP_PCT) + 1) * ZOOM_STEP_PCT;
    ((next_pct as f32) / 100.0).clamp(ZOOM_MIN, ZOOM_MAX)
}

pub(crate) fn zoom_step_down(cur: f32) -> f32 {
    let pct = (cur * 100.0).round() as i32;
    let next_pct = ((pct - 1) / ZOOM_STEP_PCT) * ZOOM_STEP_PCT;
    ((next_pct as f32) / 100.0).clamp(ZOOM_MIN, ZOOM_MAX)
}

impl AppUi {
    /// True when the menu item can be activated. Must exactly match the
    /// per-arm `add_enabled` state in `render_menu_item` — the arrow
    /// navigation only lands on enabled items, and `force_activate`
    /// fires whenever the highlighted item is activated by Enter.
    fn menu_item_enabled(&self, item: MenuItem, ctx: &MenuContext) -> bool {
        match item {
            MenuItem::OpenRom => ctx.can_open_rom,
            MenuItem::CloseRom
            | MenuItem::Pause
            | MenuItem::Reset
            | MenuItem::Cheats
            | MenuItem::SaveScreenshot => ctx.is_running,
            MenuItem::SaveState | MenuItem::LoadState => ctx.is_running,
            _ => true,
        }
    }

    pub(crate) fn render_menu_bar(&mut self, ui: &mut egui::Ui) {
        let active = self.active_session();
        let active_view = active.as_ref();
        let ctx = MenuContext::from_app(self, active_view);
        let mut actions = MenuActions::default();

        self.first_menu_focus_id = None;
        self.menu_focus_ids.clear();
        egui::Panel::top("menu_bar").show(ui, |ui| {
            egui::MenuBar::new()
                .config(
                    egui::containers::menu::MenuConfig::new()
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                )
                .ui(ui, |ui| {
                    for group in ALL_GROUPS {
                        let group_label = self.translations.get_ui(group.label_key()).to_string();
                        let (menu_resp, _) = egui::containers::menu::MenuButton::new(group_label)
                            .ui(ui, |ui| {
                                for item in group.items() {
                                    if matches!(*item, MenuItem::ZoomIn) {
                                        separator(ui);
                                    }
                                    // Menu bar items are Tab-navigable only;
                                    // no arrow handling yet.
                                    if self.render_menu_item(
                                        ui,
                                        *item,
                                        false,
                                        false,
                                        &ctx,
                                        &mut actions,
                                    ) {
                                        ui.close();
                                        break;
                                    }
                                    if matches!(*item, MenuItem::ZoomReset) {
                                        separator(ui);
                                    }
                                }
                            });
                        self.menu_focus_ids.push(menu_resp.id);
                        if self.first_menu_focus_id.is_none() {
                            self.first_menu_focus_id = Some(menu_resp.id);
                        }
                    }
                });
        });

        let active_id = self.active.load(Ordering::Relaxed);
        self.apply_menu_actions(ui.ctx(), active_id, active_view, actions);
    }

    /// Right-click context menu for the library/toolbar. The only
    /// entry is Settings, so the user can recover when every chrome
    /// element is hidden.
    pub(crate) fn render_context_menu(&mut self, response: egui::Response) {
        let label = self.translations.get_ui("settings").to_string();
        let _ = response.container_context_menu(|ui| {
            if ui
                .add(menu_button(Lucide::Settings, &label, None))
                .clicked()
            {
                self.action_open_settings();
                ui.close();
            }
        });
    }

    pub(crate) fn render_hamburger_button(&mut self, ui: &mut egui::Ui) {
        use crate::app::HamburgerPage;
        use crate::icons;
        use egui_lucide::Lucide;

        let active = self.active_session();
        let active_view = active.as_ref();
        let ctx = MenuContext::from_app(self, active_view);
        let mut actions = MenuActions::default();

        let button_size = egui::vec2(24.0, ui.spacing().interact_size.y);
        let resp = ui.add_sized(
            button_size,
            Button::image(icons::button_icon(Lucide::Menu, 18.0)),
        );

        if resp.clicked() {
            self.hamburger_page = HamburgerPage::Main;
            self.hamburger_highlight = None;
        }

        let mut close_popup = false;
        let mut page_after = self.hamburger_page;

        egui::Popup::menu(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(200.0);
                ui.set_max_width(320.0);

                // Arrow navigation set for the current page's action
                // items. Navigation buttons (Main page) and Back are
                // click-only; they don't participate in arrow cycling.
                let action_items: &[MenuItem] = match self.hamburger_page {
                    HamburgerPage::Main => MenuGroup::File.items(),
                    HamburgerPage::Emulation => MenuGroup::Emulation.items(),
                    HamburgerPage::View => MenuGroup::View.items(),
                    HamburgerPage::Help => MenuGroup::Help.items(),
                };
                let enabled_indices: Vec<usize> = action_items
                    .iter()
                    .enumerate()
                    .filter(|(_, mi)| self.menu_item_enabled(**mi, &ctx))
                    .map(|(i, _)| i)
                    .collect();

                let (new_hl, force_activate) =
                    handle_menu_arrows(ui, self.hamburger_highlight, &enabled_indices);
                self.hamburger_highlight = new_hl;

                match self.hamburger_page {
                    HamburgerPage::Main => {
                        for (idx, item) in MenuGroup::File.items().iter().enumerate() {
                            let is_hl = self.hamburger_highlight == Some(idx);
                            if self.render_menu_item(
                                ui,
                                *item,
                                is_hl,
                                force_activate,
                                &ctx,
                                &mut actions,
                            ) {
                                close_popup = true;
                                break;
                            }
                        }
                        if !close_popup {
                            ui.add_space(4.0);
                            separator(ui);
                            for (page, group) in [
                                (HamburgerPage::Emulation, MenuGroup::Emulation),
                                (HamburgerPage::View, MenuGroup::View),
                                (HamburgerPage::Help, MenuGroup::Help),
                            ] {
                                let group_label =
                                    self.translations.get_ui(group.label_key()).to_string();
                                if crate::widgets::button(ui, group_label).clicked() {
                                    page_after = page;
                                }
                            }
                        }
                    }
                    HamburgerPage::Emulation | HamburgerPage::View | HamburgerPage::Help => {
                        let group = match self.hamburger_page {
                            HamburgerPage::Emulation => MenuGroup::Emulation,
                            HamburgerPage::View => MenuGroup::View,
                            HamburgerPage::Help => MenuGroup::Help,
                            HamburgerPage::Main => unreachable!(),
                        };
                        let title = self.translations.get_ui(group.label_key()).to_string();
                        if header_with_back(ui, &title) {
                            page_after = HamburgerPage::Main;
                        }
                        separator(ui);
                        for (idx, item) in group.items().iter().enumerate() {
                            let is_hl = self.hamburger_highlight == Some(idx);
                            if matches!(*item, MenuItem::ZoomIn) {
                                separator(ui);
                            }
                            if self.render_menu_item(
                                ui,
                                *item,
                                is_hl,
                                force_activate,
                                &ctx,
                                &mut actions,
                            ) {
                                close_popup = true;
                                break;
                            }
                            if matches!(*item, MenuItem::ZoomReset) {
                                separator(ui);
                            }
                        }
                    }
                }

                if close_popup {
                    ui.close();
                }
            });

        if page_after != self.hamburger_page {
            self.hamburger_page = page_after;
            self.hamburger_highlight = None;
        }

        let active_id = self.active.load(Ordering::Relaxed);
        self.apply_menu_actions(ui.ctx(), active_id, active_view, actions);
    }

    fn apply_menu_actions(
        &mut self,
        ctx: &egui::Context,
        active_id: u64,
        active_view: Option<&Arc<SessionView>>,
        actions: MenuActions,
    ) {
        if actions.open_settings {
            self.action_open_settings();
        }
        if actions.open_rom && active_id != 0 {
            self.action_open_rom(ctx, active_id);
        }
        if actions.close_rom && active_id != 0 {
            self.action_close_rom(active_id);
        }
        if let Some(paused) = actions.toggle_pause {
            if active_id != 0 {
                self.action_set_paused(active_id, paused);
            }
        }
        if actions.reset {
            if let Some(s) = active_view {
                self.action_reset(s);
            }
        }
        if actions.open_cheats {
            self.open_cheats();
        }
        if actions.save_screenshot && active_id != 0 {
            self.api.save_screenshot(active_id);
        }
        if actions.save_state && active_id != 0 {
            self.api.save_state(active_id);
        }
        if actions.load_state && active_id != 0 {
            self.api.load_state(active_id);
        }
        if let Some(index) = actions.change_disk {
            if active_id != 0 {
                self.api.change_disk(active_id, index);
            }
        }
        if actions.show_disk_menu {
            self.disk_menu_open = true;
        }
        if actions.toggle_fullscreen {
            self.action_toggle_fullscreen(ctx);
        }
        if actions.zoom_in {
            self.config.ui.zoom_factor = zoom_step_up(self.config.ui.zoom_factor);
        }
        if actions.zoom_out {
            self.config.ui.zoom_factor = zoom_step_down(self.config.ui.zoom_factor);
        }
        if actions.zoom_reset {
            self.config.ui.zoom_factor = 1.0;
        }
        if actions.show_about {
            self.action_show_about();
        }
        if actions.show_shortcuts {
            self.action_show_shortcuts();
        }
        if actions.quit {
            self.action_quit(ctx);
        }
    }
}

/// Cycle `current` through `enabled` on ArrowUp/Down; return the new
/// highlight and whether Enter should force-activate the highlighted
/// item. Arrow and Enter presses are consumed so no other widget sees
/// them.
fn handle_menu_arrows(
    ui: &egui::Ui,
    current: Option<usize>,
    enabled: &[usize],
) -> (Option<usize>, bool) {
    if enabled.is_empty() {
        return (current, false);
    }

    let down = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
    let up = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));

    if down || up {
        ui.input_mut(|i| {
            if down {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
            }
            if up {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
            }
        });
    }

    let mut new_hl = current;
    if down {
        new_hl = Some(match current {
            Some(c) => match enabled.iter().position(|&x| x == c) {
                Some(pos) if pos + 1 < enabled.len() => enabled[pos + 1],
                _ => enabled[0],
            },
            None => enabled[0],
        });
    } else if up {
        new_hl = Some(match current {
            Some(c) => match enabled.iter().position(|&x| x == c) {
                Some(pos) if pos > 0 => enabled[pos - 1],
                _ => *enabled.last().unwrap(),
            },
            None => *enabled.last().unwrap(),
        });
    }

    let force = enter && new_hl.is_some();
    if force {
        ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        });
    }

    (new_hl, force)
}
