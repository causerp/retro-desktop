//! BIOS/firmware status for the system directory.

use crate::settings::common::settings_heading;
use crate::settings::info::OptionMeta;
use crate::widgets::selectable_table::{
    ColumnKind, ColumnSpec, SelectableTable, DEFAULT_CELL_PAD_LEFT, DEFAULT_HEADER_HEIGHT,
    DEFAULT_ROW_HEIGHT,
};
use crate::widgets::{button, label};
use crate::AppUi;
use egui::Ui;

struct BiosRow {
    path: String,
    required: bool,
    required_label: String,
    status: String,
    source: String,
    description: String,
}

impl AppUi {
    pub(crate) fn render_settings_tab_bios(
        &mut self,
        ui: &mut Ui,
        search: &str,
        _new_hover: &mut Option<OptionMeta>,
    ) {
        if self.bios_scan_rx.is_none()
            && self
                .bios_last_scan
                .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1))
        {
            self.start_bios_scan();
        }
        let t_heading = self.translations.get_ui("bios").to_string();
        let t_status = self.translations.get_ui("bios_status").to_string();
        let t_missing = self.translations.get_ui("bios_missing").to_string();
        let t_installed = self.translations.get_ui("bios_installed").to_string();
        let t_found = self.translations.get_ui("bios_found").to_string();
        let t_scanning = self.translations.get_ui("bios_scanning").to_string();
        let t_col_path = self.translations.get_ui("bios_col_path").to_string();
        let t_col_required = self.translations.get_ui("bios_col_required").to_string();
        let t_open = self.translations.get_ui("bios_open_folder").to_string();
        let t_hint = self.translations.get_ui("bios_hint").to_string();

        settings_heading(ui, t_heading.as_str(), search);
        label(ui, egui::RichText::new(&t_hint).weak());
        ui.add_space(8.0);
        if button(ui, t_open.as_str()).clicked() {
            open_folder(&self.system_dir);
        }
        if self.bios_scan_rx.is_some() {
            label(ui, t_scanning.as_str());
        }

        ui.add_space(8.0);
        label(
            ui,
            egui::RichText::new(&t_status).font(crate::theme::bold(14.0)),
        );
        let Some(report) = self.bios_report.as_ref() else {
            return;
        };
        let mut rows: Vec<BiosRow> = report
            .entries
            .iter()
            .map(|e| BiosRow {
                path: e.path.clone(),
                required: e.required,
                required_label: if e.required {
                    "Yes".to_string()
                } else {
                    "No".to_string()
                },
                status: if e.installed {
                    t_installed.clone()
                } else if e.found {
                    t_found.clone()
                } else {
                    t_missing.clone()
                },
                source: e
                    .source
                    .as_deref()
                    .map(|s| self.display_path_str(s))
                    .unwrap_or_else(|| "-".to_string()),
                description: e.description.clone(),
            })
            .collect();
        rows.sort_by(|a, b| {
            b.required
                .cmp(&a.required)
                .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
        });
        let q = search.to_lowercase();
        if !q.is_empty() {
            rows.retain(|r| {
                r.path.to_lowercase().contains(&q)
                    || r.description.to_lowercase().contains(&q)
                    || r.source.to_lowercase().contains(&q)
            });
        }
        let visible: Vec<&BiosRow> = rows.iter().collect();
        let columns = [
            ColumnSpec {
                label: t_col_path.clone(),
                kind: ColumnKind::Flexible { min_width: 140.0 },
            },
            ColumnSpec {
                label: t_col_required.clone(),
                kind: ColumnKind::Fixed(80.0),
            },
            ColumnSpec {
                label: "Status".to_string(),
                kind: ColumnKind::Fixed(90.0),
            },
            ColumnSpec {
                label: "Source".to_string(),
                kind: ColumnKind::Flexible { min_width: 160.0 },
            },
            ColumnSpec {
                label: "Description".to_string(),
                kind: ColumnKind::Flexible { min_width: 180.0 },
            },
        ];
        SelectableTable {
            columns: &columns,
            rows: &visible,
            selected_index: None,
            sort: None,
            palette: self.theme_palette,
            row_height: DEFAULT_ROW_HEIGHT,
            header_height: DEFAULT_HEADER_HEIGHT,
            cell_pad_left: DEFAULT_CELL_PAD_LEFT,
            keyboard_blocked: true,
            keyboard_skip_home_end: false,
            activate_on_space: false,
            tab_focus_target: None,
            tab_next_target: None,
            column_menu: None,
            render_row: |row, entry, _selected| {
                row.col(|ui| {
                    ui.add(egui::Label::new(&entry.path).truncate());
                });
                row.col(|ui| {
                    label(ui, &entry.required_label);
                });
                row.col(|ui| {
                    label(ui, &entry.status);
                });
                row.col(|ui| {
                    ui.add(egui::Label::new(&entry.source).truncate());
                });
                row.col(|ui| {
                    ui.add(egui::Label::new(&entry.description).truncate());
                });
            },
        }
        .show(ui);
    }
}

fn open_folder(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}
