//! Console / player / profile picker group.

use crate::settings::common::{settings_row_meta, COMBO_WIDTH};
use crate::settings::info::OptionMeta;
use crate::widgets::{button, label, select_combo, Button, ComboItem};
use crate::AppUi;
use app_config::{Console, ConsoleDb};
use egui::Ui;
use retro_frontend::input::helpers;
use retro_frontend::settings::profile_dialog::{
    dialog_for_copy, dialog_for_delete, dialog_for_new, dialog_for_rename, read_state,
    ProfileDialog,
};

impl AppUi {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_pickers(
        &mut self,
        ui: &mut Ui,
        console: &Console,
        session_id: u64,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) -> bool {
        let t_console_label = self
            .translations
            .get_settings("input_console_label")
            .to_string();
        let t_player_label = self
            .translations
            .get_settings("input_player_label")
            .to_string();
        let t_profile_label = self
            .translations
            .get_settings("input_profile_label")
            .to_string();
        let t_new_button = self
            .translations
            .get_settings("input_profile_new_button")
            .to_string();
        let t_copy_button = self
            .translations
            .get_settings("input_profile_copy_button")
            .to_string();
        let t_rename_button = self
            .translations
            .get_settings("input_profile_rename_button")
            .to_string();
        let t_delete_button = self
            .translations
            .get_settings("input_profile_delete_button")
            .to_string();

        let state = read_state(console, self.config.input.consoles.get(console.key));

        let base_text = {
            let base_display = helpers::current_profile_display(
                console,
                self.config.input.consoles.get(console.key),
            );
            self.translations
                .format_settings("input_base_pad_inherited", &[("profile", &base_display)])
        };

        let mut console_options: Vec<&'static Console> = ConsoleDb::iter()
            .filter(|c| c.key == console.key || self.console_has_enabled_core(c.key))
            .collect();
        console_options.sort_by_key(|c| c.display_name.to_lowercase());

        let mut new_console_key: Option<String> = None;
        let mut console_changed = false;
        let mut picked_player: Option<u8> = None;
        let mut picked_profile: Option<String> = None;
        let mut set_pending_dialog: Option<ProfileDialog> = None;

        ui.group(|ui| {
            let meta_console = OptionMeta {
                label: t_console_label.clone(),
                description: self
                    .translations
                    .get_info("console_selector_desc")
                    .to_string(),
                default: String::new(),
            };
            settings_row_meta(ui, &meta_console, search, new_hover, |ui| {
                let items: Vec<ComboItem> = console_options
                    .iter()
                    .map(|c| ComboItem::item(c.key, c.display_name))
                    .collect();
                if let Some(v) = select_combo(
                    ui,
                    "input_console",
                    console.key,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    false,
                ) {
                    new_console_key = Some(v);
                }
            });

            if let Some(k) = new_console_key.take() {
                if k.as_str() != console.key {
                    self.tab_view_state.input_tab_console.insert(session_id, k);
                    console_changed = true;
                    return;
                }
            }

            if console.players > 1 {
                let cur = self
                    .tab_view_state
                    .input_tab_player
                    .get(&session_id)
                    .copied()
                    .unwrap_or(0)
                    .min(console.players.saturating_sub(1));
                let player_labels: Vec<String> = (0..console.players)
                    .map(|p| {
                        self.translations
                            .format_settings("input_player_option", &[("n", &(p + 1).to_string())])
                    })
                    .collect();
                let meta_player = OptionMeta {
                    label: t_player_label.clone(),
                    description: self
                        .translations
                        .get_info("player_selector_desc")
                        .to_string(),
                    default: player_labels.first().cloned().unwrap_or_default(),
                };
                settings_row_meta(ui, &meta_player, search, new_hover, |ui| {
                    let items: Vec<ComboItem> = (0..console.players)
                        .map(|p| ComboItem::item(p.to_string(), player_labels[p as usize].clone()))
                        .collect();
                    if let Some(v) = select_combo(
                        ui,
                        "input_player",
                        &cur.to_string(),
                        &items,
                        COMBO_WIDTH,
                        COMBO_WIDTH,
                        false,
                    ) {
                        if let Ok(p) = v.parse::<u8>() {
                            picked_player = Some(p);
                        }
                    }
                });
                if let Some(p) = picked_player {
                    self.tab_view_state.input_tab_player.insert(session_id, p);
                }
            }

            let current_player = self
                .tab_view_state
                .input_tab_player
                .get(&session_id)
                .copied()
                .unwrap_or(0)
                .min(console.players.saturating_sub(1));
            let is_p1 = current_player == 0;

            if !is_p1 {
                self.profile_dialog = None;
            }

            if is_p1 {
                let meta_profile = OptionMeta {
                    label: t_profile_label.clone(),
                    description: self
                        .translations
                        .get_info("profile_selector_desc")
                        .to_string(),
                    default: String::new(),
                };

                settings_row_meta(ui, &meta_profile, search, new_hover, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let mut profile_items: Vec<ComboItem> = Vec::new();
                        for pad in console.pads {
                            let label = if state.is_default && pad.key == state.active_key {
                                format!("{} (default)", pad.display_name)
                            } else {
                                pad.display_name.to_string()
                            };
                            profile_items.push(ComboItem::item(pad.key, label));
                        }
                        if !state.user_pads.is_empty() {
                            profile_items.push(ComboItem::Separator);
                            for name in &state.user_pads {
                                profile_items.push(ComboItem::item(name.as_str(), name.as_str()));
                            }
                        }
                        if let Some(v) = select_combo(
                            ui,
                            "input_profile",
                            &state.active_key,
                            &profile_items,
                            COMBO_WIDTH,
                            COMBO_WIDTH,
                            false,
                        ) {
                            picked_profile = Some(v);
                        }

                        if button(ui, &t_new_button).clicked() {
                            set_pending_dialog = Some(dialog_for_new());
                        }
                        if button(ui, &t_copy_button).clicked() {
                            let suggested = helpers::suggested_copy_name(
                                console,
                                self.config.input.consoles.get(console.key),
                            );
                            set_pending_dialog = Some(dialog_for_copy(suggested));
                        }
                        if ui
                            .add_enabled(state.current_is_user, Button::new(&t_rename_button))
                            .clicked()
                        {
                            set_pending_dialog = Some(dialog_for_rename(state.active_key.clone()));
                        }
                        if ui
                            .add_enabled(state.current_is_user, Button::new(&t_delete_button))
                            .clicked()
                        {
                            set_pending_dialog = Some(dialog_for_delete(state.active_key.clone()));
                        }
                    });
                });
            } else {
                label(ui, egui::RichText::new(&base_text).weak());
            }
        });

        if console_changed {
            return true;
        }

        if let Some(k) = picked_profile {
            self.config
                .input
                .consoles
                .entry(console.key.to_string())
                .or_default()
                .active_pad = Some(k);
        }
        if let Some(d) = set_pending_dialog {
            self.profile_dialog = Some(d);
        }

        false
    }
}
