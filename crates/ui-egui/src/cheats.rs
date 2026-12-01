//! Cheats window UI: searchable RetroArch-style cheat list for the
//! active game.
//!
//! This is rendered inside the standalone cheats viewport created in
//! `windows.rs`. Original `.cht` files are never modified.

use crate::widgets::selectable_table::{
    ColumnKind, ColumnSpec, SelectableTable, TableAction, DEFAULT_CELL_PAD_LEFT,
    DEFAULT_HEADER_HEIGHT, DEFAULT_ROW_HEIGHT,
};
use crate::widgets::{button, checkbox, label, Label, TextEdit};
use crate::AppUi;
use retro_frontend::app::cheats;
use retro_frontend::types::AppState;
use retro_frontend::CheatCode;
use std::cell::RefCell;

#[derive(Debug, Clone)]
enum CheatAction {
    Toggle { index: usize, enabled: bool },
    SetAll(bool),
    Reset,
}

impl AppUi {
    pub(crate) fn open_cheats(&mut self) {
        let Some(session) = self.active_session() else {
            return;
        };
        if !matches!(*session.app_state.lock().unwrap(), AppState::RunningGame) {
            return;
        }

        let rom = session.last_rom.lock().unwrap().clone();
        self.active_cheats = rom.as_ref().and_then(|path| {
            cheats::for_library_path(&self.config_path, &self.library_cache, path)
        });

        self.cheats_search.clear();
        self.cheats_enabled_only = false;
        self.cheats_selected = None;
        self.cheats_window_open = true;
    }

    pub(crate) fn render_cheats_window_ui(&mut self, ui: &mut egui::Ui) {
        if !self.cheats_window_open {
            self.active_cheats = None;
            return;
        }

        let Some(session) = self.active_session() else {
            self.cheats_window_open = false;
            self.active_cheats = None;
            return;
        };

        let running = matches!(*session.app_state.lock().unwrap(), AppState::RunningGame);
        if !running {
            self.cheats_window_open = false;
            self.active_cheats = None;
            return;
        }

        let session_id = session.id;
        let rom_path = session.last_rom.lock().unwrap().clone();
        let standalone_stem = session.last_standalone_stem.lock().unwrap().clone();

        let t_search = self
            .translations
            .get_ui("cheats_search_placeholder")
            .to_string();
        let t_enabled_only = self.translations.get_ui("cheats_enabled_only").to_string();
        let t_clear_filter = self.translations.get_ui("cheats_clear_filter").to_string();
        let t_enable_all = self.translations.get_ui("cheats_enable_all").to_string();
        let t_disable_all = self.translations.get_ui("cheats_disable_all").to_string();
        let t_reset = self.translations.get_ui("cheats_reset").to_string();
        let t_no_file = self.translations.get_ui("cheats_no_file").to_string();
        let t_no_matches = self.translations.get_ui("cheats_no_matches").to_string();

        let cfg_path = self.config_path.clone();
        let api = self.api.clone();

        let mut action: Option<CheatAction> = None;
        let mut search_id = None;
        let mut search_has_focus = false;

        if self.active_cheats.is_none() {
            label(ui, &t_no_file);
            return;
        }

        ui.horizontal(|ui| {
            let search_resp = ui.add(
                TextEdit::singleline(&mut self.cheats_search)
                    .hint_text(&t_search)
                    .desired_width(260.0),
            );
            search_id = Some(search_resp.id);
            search_has_focus = search_resp.has_focus();
            checkbox(ui, &mut self.cheats_enabled_only, &t_enabled_only);
            if button(ui, &t_clear_filter).clicked() {
                self.cheats_search.clear();
                self.cheats_enabled_only = false;
            }
        });

        ui.horizontal(|ui| {
            if button(ui, &t_enable_all).clicked() {
                action = Some(CheatAction::SetAll(true));
            }
            if button(ui, &t_disable_all).clicked() {
                action = Some(CheatAction::SetAll(false));
            }
            if button(ui, &t_reset).clicked() {
                action = Some(CheatAction::Reset);
            }
        });

        ui.separator();

        let query = self.cheats_search.to_lowercase();
        let enabled_only = self.cheats_enabled_only;
        let row_indices: Vec<usize> = self
            .active_cheats
            .as_ref()
            .map(|set| {
                set.entries
                    .iter()
                    .enumerate()
                    .filter(|(_, cheat)| {
                        if enabled_only && !cheat.enabled {
                            return false;
                        }
                        query.is_empty()
                            || cheat.desc.to_lowercase().contains(&query)
                            || cheat.code.to_lowercase().contains(&query)
                    })
                    .map(|(idx, _)| idx)
                    .collect()
            })
            .unwrap_or_default();

        if row_indices.is_empty() {
            label(ui, &t_no_matches);
            return;
        }

        let count_text = self.translations.format_ui(
            "cheats_count",
            &[
                ("n", &row_indices.len().to_string()),
                (
                    "enabled",
                    &self
                        .active_cheats
                        .as_ref()
                        .map(|set| set.entries.iter().filter(|c| c.enabled).count())
                        .unwrap_or(0)
                        .to_string(),
                ),
            ],
        );
        label(ui, count_text);

        let labels = [
            self.translations.get_ui("cheats_col_cheat").to_string(),
            self.translations.get_ui("cheats_col_code").to_string(),
        ];
        let columns = [
            ColumnSpec {
                label: String::new(),
                kind: ColumnKind::Fixed(24.0),
            },
            ColumnSpec {
                label: labels[0].clone(),
                kind: ColumnKind::Flexible { min_width: 240.0 },
            },
            ColumnSpec {
                label: labels[1].clone(),
                kind: ColumnKind::Fixed(150.0),
            },
        ];
        let highlight_query = if search_has_focus {
            self.cheats_search.clone()
        } else {
            String::new()
        };
        let snapshot: Vec<(bool, String, String)> = self
            .active_cheats
            .as_ref()
            .map(|set| {
                set.entries
                    .iter()
                    .map(|cheat| (cheat.enabled, cheat.desc.clone(), cheat.code.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let mut pending_toggle: Option<(usize, bool)> = None;
        let selected = self
            .cheats_selected
            .filter(|index| *index < row_indices.len());
        let clicked = RefCell::new(None::<(usize, bool)>);
        let palette = self.theme_palette;
        let cell_text = palette.readable_text(palette.row_bg);
        let table_action = egui::Frame::default()
            .fill(palette.row_bg)
            .inner_margin(egui::Margin::ZERO)
            .show(ui, |ui| {
                SelectableTable {
                    columns: &columns,
                    rows: &row_indices,
                    selected_index: selected,
                    sort: None,
                    palette,
                    row_height: DEFAULT_ROW_HEIGHT,
                    header_height: DEFAULT_HEADER_HEIGHT,
                    cell_pad_left: DEFAULT_CELL_PAD_LEFT,
                    keyboard_blocked: search_has_focus,
                    keyboard_skip_home_end: false,
                    activate_on_space: true,
                    tab_focus_target: search_id,
                    tab_next_target: None,
                    column_menu: None,
                    render_row: |row, entry_index, selected| {
                        let (enabled, desc, code) = &snapshot[*entry_index];
                        let cell_text = if selected {
                            palette.readable_text(palette.selection_bg)
                        } else {
                            cell_text
                        };
                        row.col(|ui| {
                            let cell = ui.max_rect();
                            let check_rect = egui::Rect::from_center_size(
                                cell.center(),
                                egui::vec2(cell.width(), ui.spacing().interact_size.y),
                            );
                            let mut check_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(check_rect)
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            );
                            let mut value = *enabled;
                            if checkbox(&mut check_ui, &mut value, "").changed() {
                                *clicked.borrow_mut() = Some((*entry_index, value));
                            }
                        });
                        row.col(|ui| {
                            let mut job = crate::widgets::common::highlight_job(
                                desc,
                                &highlight_query,
                                cell_text,
                                ui.visuals().selection.bg_fill,
                                ui.visuals().selection.stroke.color,
                            );
                            for section in &mut job.sections {
                                section.format.font_id = egui::FontId::proportional(14.0);
                            }
                            ui.add(
                                Label::new(job)
                                    .selectable(false)
                                    .sense(egui::Sense::hover()),
                            );
                        });
                        row.col(|ui| {
                            let mut job = crate::widgets::common::highlight_job(
                                code,
                                &highlight_query,
                                cell_text,
                                ui.visuals().selection.bg_fill,
                                ui.visuals().selection.stroke.color,
                            );
                            for section in &mut job.sections {
                                section.format.font_id = egui::FontId::monospace(14.0);
                            }
                            ui.add(
                                Label::new(job)
                                    .truncate()
                                    .selectable(false)
                                    .sense(egui::Sense::hover()),
                            );
                        });
                    },
                }
                .show(ui)
            })
            .inner;

        match table_action {
            TableAction::Select(index) => self.cheats_selected = Some(index),
            TableAction::Activate(index) => {
                if let Some(entry_index) = row_indices.get(index) {
                    if let Some((enabled, _, _)) = snapshot.get(*entry_index) {
                        pending_toggle = Some((*entry_index, !enabled));
                    }
                }
            }
            TableAction::Sort { .. } | TableAction::None => {}
        }
        if let Some(toggle) = clicked.into_inner() {
            pending_toggle = Some(toggle);
        }
        if let Some((index, enabled)) = pending_toggle {
            action = Some(CheatAction::Toggle { index, enabled });
        }

        if let Some(action) = action {
            let mut changed: Vec<CheatCode> = Vec::new();

            if let Some(set) = self.active_cheats.as_mut() {
                match action {
                    CheatAction::Toggle { index, enabled } => {
                        if let Some(cheat) = set.entries.get_mut(index) {
                            cheat.enabled = enabled;
                            set.overrides
                                .set_enabled(cheat.index as usize, &cheat.code, enabled);
                        }
                    }
                    CheatAction::SetAll(enabled) => {
                        for cheat in &mut set.entries {
                            cheat.enabled = enabled;
                            set.overrides
                                .set_enabled(cheat.index as usize, &cheat.code, enabled);
                        }
                    }
                    CheatAction::Reset => {
                        for cheat in &mut set.entries {
                            cheat.enabled = cheat.default_enabled;
                            set.overrides.clear_cheat(cheat.index as usize, &cheat.code);
                        }
                    }
                }

                changed.clear();
                changed.extend(
                    set.entries
                        .iter()
                        .filter(|cheat| cheat.enabled)
                        .map(|cheat| CheatCode {
                            index: cheat.index,
                            enabled: true,
                            code: cheat.code.clone(),
                        }),
                );
                api.reset_cheats(session_id);

                if let Err(e) = cheats::save_overrides(
                    &cfg_path,
                    &set.console_key,
                    rom_path.as_deref(),
                    standalone_stem.as_deref(),
                    &set.overrides,
                ) {
                    log::warn!("failed to save cheat overrides: {}", e);
                }
            }

            for cheat in changed {
                api.set_cheat(session_id, cheat);
            }
        }
    }
}
