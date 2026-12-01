//! Library settings tab: folders table, add-folder modal, database
//! status, scan controls.

mod add_row;
mod database;
mod folders;
mod scan;

use crate::app::PendingAddFolder;
use crate::icons;
use crate::settings::common::settings_heading;
use crate::settings::info::OptionMeta;
use crate::widgets::{label, separator, Button};
use crate::AppUi;
use egui::Ui;
use egui_lucide::Lucide;
use std::path::PathBuf;

const ADD_FOLDER_ICON_PX: f32 = 14.0;

impl AppUi {
    pub(crate) fn render_settings_tab_library(
        &mut self,
        ui: &mut Ui,
        search: &str,
        _new_hover: &mut Option<OptionMeta>,
    ) {
        let ctx = ui.ctx().clone();

        let t_heading = self.translations.get_ui("library").to_string();
        settings_heading(ui, t_heading.as_str(), search);

        let t_section = self
            .translations
            .get_ui("library_folders_section")
            .to_string();
        let t_add = self.translations.get_ui("library_add_folder").to_string();
        let t_add_archive = self.translations.get_ui("library_add_archive").to_string();
        let t_rescan_all = self.translations.get_ui("library_rescan_all").to_string();
        let t_empty = self
            .translations
            .get_ui("library_empty_no_folders")
            .to_string();
        let t_empty_hint = self
            .translations
            .get_ui("library_empty_no_folders_hint_settings")
            .to_string();

        label(
            ui,
            egui::RichText::new(t_section.as_str()).font(crate::theme::bold(14.0)),
        );
        ui.add_space(4.0);

        let any_enabled_console =
            app_config::ConsoleDb::iter().any(|c| self.console_has_enabled_core(c.key));
        let modal_open = self.pending_add_folder.is_some();
        let button_enabled = any_enabled_console && !modal_open;

        ui.horizontal(|ui| {
            let mut resp = ui.add_enabled(
                button_enabled,
                Button::image_and_text(icons::button_icon(Lucide::Plus, ADD_FOLDER_ICON_PX), t_add),
            );
            if !any_enabled_console {
                resp = resp.on_disabled_hover_text(
                    "No console has an enabled core; enable one in Core Management first",
                );
            }
            if resp.clicked() {
                self.pending_add_folder = Some(PendingAddFolder::new());
            }
            if ui
                .add_enabled(
                    button_enabled,
                    Button::image_and_text(
                        icons::button_icon(Lucide::Plus, ADD_FOLDER_ICON_PX),
                        t_add_archive,
                    ),
                )
                .clicked()
            {
                let mut row = PendingAddFolder::new();
                row.browse_archive = true;
                self.pending_add_folder = Some(row);
            }
            let scanning = self.library_scan_rx.is_some();
            if ui
                .add_enabled(
                    !scanning && !self.config.library.is_empty(),
                    Button::new(t_rescan_all.as_str()),
                )
                .clicked()
            {
                self.start_library_scan();
            }
            if scanning {
                crate::widgets::spinner(ui);
                label(ui, self.translations.get_ui("library_scan_in_progress"));
            }
        });
        ui.add_space(4.0);
        self.render_cache_status(ui);
        ui.add_space(4.0);

        let mut consoles_sorted: Vec<String> = self
            .config
            .library
            .folders
            .keys()
            .filter(|key| app_config::ConsoleDb::lookup(key).is_some())
            .cloned()
            .collect();
        consoles_sorted.sort_by(|a, b| {
            let da = app_config::ConsoleDb::lookup(a)
                .map(|c| c.display_name)
                .unwrap_or(a.as_str());
            let db = app_config::ConsoleDb::lookup(b)
                .map(|c| c.display_name)
                .unwrap_or(b.as_str());
            da.cmp(db)
        });
        let mut row_specs: Vec<(String, PathBuf, usize, usize)> = Vec::new();
        for console_key in &consoles_sorted {
            if let Some(folders) = self.config.library.folders.get(console_key) {
                let total = folders.len();
                for (idx, folder) in folders.iter().enumerate() {
                    row_specs.push((console_key.clone(), folder.clone(), idx, total));
                }
            }
        }

        if !row_specs.is_empty() {
            self.render_folders_table(ui, &row_specs);
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                label(ui, egui::RichText::new(t_empty.as_str()).weak());
                ui.add_space(4.0);
                label(
                    ui,
                    egui::RichText::new(t_empty_hint.as_str()).weak().small(),
                );
            });
        }

        ui.add_space(8.0);
        separator(ui);

        self.render_database_section(ui);

        self.render_add_folder_modal(&ctx);
    }
}
