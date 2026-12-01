//! (console, folder) table with per-console Rescan and Remove actions.

use crate::widgets::{button, label, Button, Label};
use crate::AppUi;
use egui::Ui;
use std::path::PathBuf;

impl AppUi {
    pub(super) fn render_folders_table(
        &mut self,
        ui: &mut Ui,
        row_specs: &[(String, PathBuf, usize, usize)],
    ) {
        let t_col_console = self.translations.get_ui("library_col_console").to_string();
        let t_col_folder = self.translations.get_ui("library_col_folder").to_string();
        let t_col_games = self.translations.get_ui("library_col_games").to_string();
        let t_col_actions = self.translations.get_ui("library_col_actions").to_string();
        let t_rescan = self.translations.get_ui("library_rescan_one").to_string();
        let t_remove = self.translations.get_ui("library_remove").to_string();
        let t_missing = self
            .translations
            .get_ui("library_folder_missing_tooltip")
            .to_string();
        let t_scanning_suffix = self
            .translations
            .get_ui("library_scanning_suffix")
            .to_string();

        let palette = self.theme_palette;
        let warning = palette.warning_color();
        let scanning = self.library_scan_rx.is_some();

        let mut pending_remove: Option<(String, PathBuf)> = None;
        let mut pending_rescan: Option<(String, PathBuf)> = None;

        let grid_spacing = 12.0;
        let (console_w, games_w, actions_w, path_w) = {
            let body_font = egui::TextStyle::Body.resolve(ui.style());
            let header_font = crate::theme::bold(12.0);
            let measure = |text: &str, font: &egui::FontId| {
                ui.painter()
                    .layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            };

            let console_w = row_specs
                .iter()
                .filter_map(|(k, _, _, _)| app_config::ConsoleDb::lookup(k).map(|c| c.display_name))
                .chain(std::iter::once(t_col_console.as_str()))
                .map(|s| measure(s, &body_font))
                .fold(0.0f32, f32::max)
                + 8.0;

            let games_w = {
                let mut w = measure(&t_col_games, &header_font);
                for (key, entries) in &self.library_cache.per_console {
                    if self.library_cache.consoles_scanned.contains(key) && !scanning {
                        let text = format!("{} games", entries.len());
                        w = w.max(measure(&text, &body_font));
                    }
                }
                w.max(measure(&t_scanning_suffix, &body_font)) + 8.0
            };

            let btn_pad_x = ui.spacing().button_padding.x * 2.0;
            let item_gap = ui.spacing().item_spacing.x;
            let actions_w = measure(&t_rescan, &body_font)
                + measure(&t_remove, &body_font)
                + btn_pad_x * 2.0
                + item_gap
                + 8.0;

            let avail = ui.available_width();
            let avail = if avail.is_finite() { avail } else { 800.0 };
            let path_w = (avail - console_w - games_w - actions_w - grid_spacing * 3.0).max(180.0);

            (console_w, games_w, actions_w, path_w)
        };

        let row_h = ui.spacing().interact_size.y;
        let header_h = 18.0;

        egui::Grid::new("library_folders_grid")
            .num_columns(4)
            .spacing([grid_spacing, 4.0])
            .striped(true)
            .show(ui, |ui| {
                let header = |text: &str| {
                    egui::RichText::new(text)
                        .font(crate::theme::bold(12.0))
                        .color(palette.text)
                };
                ui.allocate_ui_with_layout(
                    egui::vec2(console_w, header_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        label(ui, header(&t_col_console));
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(path_w, header_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        label(ui, header(&t_col_folder));
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(games_w, header_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        label(ui, header(&t_col_games));
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(actions_w, header_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        label(ui, header(&t_col_actions));
                    },
                );
                ui.end_row();

                for (console_key, folder, idx_within_console, _total) in row_specs {
                    let is_first = *idx_within_console == 0;
                    let display_name = app_config::ConsoleDb::lookup(console_key)
                        .map(|c| c.display_name)
                        .unwrap_or(console_key.as_str());

                    ui.allocate_ui_with_layout(
                        egui::vec2(console_w, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            if is_first {
                                label(ui, display_name);
                            }
                        },
                    );

                    ui.allocate_ui_with_layout(
                        egui::vec2(path_w, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let archive =
                                folder.is_file()
                                    && folder.extension().and_then(|e| e.to_str()).is_some_and(
                                        |e| matches!(e.to_ascii_lowercase().as_str(), "zip" | "7z"),
                                    );
                            if !folder.is_dir() && !archive {
                                label(ui, egui::RichText::new("\u{26a0}").color(warning))
                                    .on_hover_text(&t_missing);
                            }
                            let path_str = self.display_path(folder);
                            ui.add(
                                Label::new(egui::RichText::new(&path_str).monospace().small())
                                    .truncate(),
                            )
                            .on_hover_text(&path_str);
                        },
                    );

                    ui.allocate_ui_with_layout(
                        egui::vec2(games_w, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let scanned = self.library_cache.consoles_scanned.contains(console_key);
                            let row_scanning = scanning
                                && self
                                    .library_scan_source
                                    .as_ref()
                                    .is_some_and(|(c, p)| c == console_key && p == folder);
                            if scanned && row_scanning {
                                label(ui, egui::RichText::new(&t_scanning_suffix).weak());
                            } else if scanned {
                                let prefix = format!("{}|", folder.display());
                                let count = self
                                    .library_cache
                                    .per_console
                                    .get(console_key)
                                    .map(|v| {
                                        v.iter()
                                            .filter(|e| {
                                                e.path.starts_with(folder)
                                                    || e.path.to_string_lossy().starts_with(&prefix)
                                            })
                                            .count()
                                    })
                                    .unwrap_or(0);
                                label(ui, format!("{} games", count));
                            }
                        },
                    );

                    ui.allocate_ui_with_layout(
                        egui::vec2(actions_w, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            if ui.add_enabled(!scanning, Button::new(&t_rescan)).clicked() {
                                pending_rescan = Some((console_key.clone(), folder.clone()));
                            }
                            if button(ui, &t_remove).clicked() {
                                pending_remove = Some((console_key.clone(), folder.clone()));
                            }
                        },
                    );
                    ui.end_row();
                }
            });

        if let Some((console_key, folder)) = pending_remove {
            self.config.library.remove_folder(&console_key, &folder);
            self.save_config();
            self.library_cache.clear_console(&console_key);
        }
        if let Some((console_key, folder)) = pending_rescan {
            self.rescan_source(&console_key, &folder);
        }
    }
}
