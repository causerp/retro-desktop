//! Log viewer.

use crate::widgets::{
    button, checkbox, label, select_combo, separator, ComboItem, Label, TextEdit,
};
use crate::AppUi;
use egui::Ui;

const LOG_LEVEL_COMBO_W: f32 = 100.0;

impl AppUi {
    pub(crate) fn render_logs_window(&mut self, ui: &mut Ui) {
        ui.style_mut().interaction.selectable_labels = true;

        if let Some(s) = self.active_session() {
            let ver = s.shared_state.logs.version();
            if ver != self.log_cache_version {
                self.log_cache = s.shared_state.logs.snapshot();
                self.log_cache_version = ver;
            }
        }

        let filter = self.log_filter_text.to_lowercase();
        let min_level = self.log_min_level;
        let default_text_color = ui.visuals().text_color();

        let visible_entries: Vec<&retro_frontend::LogEntry> = self
            .log_cache
            .iter()
            .filter(|e| e.level <= min_level)
            .filter(|e| {
                filter.is_empty()
                    || e.message.to_lowercase().contains(&filter)
                    || e.target.to_lowercase().contains(&filter)
            })
            .collect();

        let visible_count = visible_entries.len();
        let all_count = self.log_cache.len();
        let visible_text = visible_entries
            .iter()
            .map(|e| e.formatted_line())
            .collect::<Vec<_>>()
            .join("\n");
        let all_text = self
            .log_cache
            .iter()
            .map(|e| e.formatted_line())
            .collect::<Vec<_>>()
            .join("\n");

        let row_data: Vec<(String, egui::Color32)> = visible_entries
            .iter()
            .map(|e| {
                let color = match e.level {
                    log::Level::Error => egui::Color32::from_rgb(255, 110, 110),
                    log::Level::Warn => egui::Color32::from_rgb(255, 200, 100),
                    log::Level::Info => default_text_color,
                    log::Level::Debug => egui::Color32::from_rgb(150, 150, 150),
                    log::Level::Trace => egui::Color32::from_rgb(110, 110, 110),
                };
                (e.formatted_line(), color)
            })
            .collect();
        drop(visible_entries);

        let t_level = self.translations.get_ui("logs_level").to_string();
        let t_filter = self.translations.get_ui("logs_filter").to_string();
        let t_clear = self.translations.get_ui("logs_clear").to_string();
        let t_save_to_disk = self.translations.get_ui("logs_save_to_disk").to_string();
        let t_auto_scroll = self.translations.get_ui("logs_auto_scroll").to_string();
        let t_row_tooltip = self.translations.get_ui("logs_row_tooltip").to_string();
        let t_copy_this = self.translations.get_ui("logs_copy_this").to_string();

        let n_visible = visible_count.to_string();
        let n_all = all_count.to_string();
        let n_entries = self.log_cache.len().to_string();
        let level_str = self.config.logging.level.clone();

        let t_copy_visible = self
            .translations
            .format_ui("logs_copy_visible", &[("n", n_visible.as_str())]);
        let t_copy_all = self
            .translations
            .format_ui("logs_copy_all", &[("n", n_all.as_str())]);
        let t_copy_visible_tooltip = self
            .translations
            .get_ui("logs_copy_visible_tooltip")
            .to_string();
        let t_copy_all_tooltip = self
            .translations
            .get_ui("logs_copy_all_tooltip")
            .to_string();
        let t_capture = self.translations.format_ui(
            "logs_capture",
            &[("n", n_entries.as_str()), ("level", level_str.as_str())],
        );
        let t_copy_visible_lines = self
            .translations
            .format_ui("logs_copy_visible_lines", &[("n", n_visible.as_str())]);
        let t_copy_all_lines = self
            .translations
            .format_ui("logs_copy_all_lines", &[("n", n_all.as_str())]);

        ui.horizontal(|ui| {
            label(ui, t_level.as_str());

            let level_items = [
                ComboItem::item("Error", "Error+"),
                ComboItem::item("Warn", "Warn+"),
                ComboItem::item("Info", "Info+"),
                ComboItem::item("Debug", "Debug+"),
                ComboItem::item("Trace", "Trace+"),
            ];
            let current_level = format!("{:?}", self.log_min_level);
            if let Some(v) = select_combo(
                ui,
                "log_level",
                &current_level,
                &level_items,
                LOG_LEVEL_COMBO_W,
                LOG_LEVEL_COMBO_W,
                false,
            ) {
                self.log_min_level = match v.as_str() {
                    "Error" => log::Level::Error,
                    "Warn" => log::Level::Warn,
                    "Debug" => log::Level::Debug,
                    "Trace" => log::Level::Trace,
                    _ => log::Level::Info,
                };
            }

            label(ui, t_filter.as_str());
            ui.add(TextEdit::singleline(&mut self.log_filter_text).desired_width(180.0));

            if button(ui, t_clear.as_str()).clicked() {
                if let Some(s) = self.active_session() {
                    s.shared_state.logs.clear();
                }
                self.log_cache.clear();
                self.log_cache_version = u64::MAX;
            }

            if button(ui, t_copy_visible.as_str())
                .on_hover_text(t_copy_visible_tooltip.as_str())
                .clicked()
            {
                ui.ctx().copy_text(visible_text.clone());
            }
            if button(ui, t_copy_all.as_str())
                .on_hover_text(t_copy_all_tooltip.as_str())
                .clicked()
            {
                ui.ctx().copy_text(all_text.clone());
            }

            let mut save = self.config.logging.save_to_disk;
            if checkbox(ui, &mut save, t_save_to_disk.as_str()).changed() {
                self.config.logging.save_to_disk = save;
                if let Some(s) = self.active_session() {
                    s.shared_state.logs.set_save_to_disk(save);
                }
                self.save_config();
            }

            checkbox(ui, &mut self.log_auto_scroll, t_auto_scroll.as_str());
            label(ui, t_capture.as_str());
        });

        separator(ui);

        let row_height = 16.0;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(self.log_auto_scroll)
            .show_rows(ui, row_height, row_data.len(), |ui, range| {
                for i in range {
                    let (line, color) = &row_data[i];

                    let row_response = ui
                        .add(
                            Label::new(
                                egui::RichText::new(line.as_str()).monospace().color(*color),
                            )
                            .selectable(true)
                            .sense(egui::Sense::click_and_drag()),
                        )
                        .on_hover_text(t_row_tooltip.as_str());

                    row_response.context_menu(|ui| {
                        if button(ui, t_copy_this.as_str()).clicked() {
                            ui.ctx().copy_text(line.clone());
                            ui.close();
                        }
                        separator(ui);
                        if button(ui, t_copy_visible_lines.as_str()).clicked() {
                            ui.ctx().copy_text(visible_text.clone());
                            ui.close();
                        }
                        if button(ui, t_copy_all_lines.as_str()).clicked() {
                            ui.ctx().copy_text(all_text.clone());
                            ui.close();
                        }
                    });
                }
            });
    }
}
