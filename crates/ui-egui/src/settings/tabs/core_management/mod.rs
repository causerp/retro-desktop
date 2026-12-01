//! Core Management tab. One flat table listing every known core
//! (bundled from `cores.dev.json / cores.release.json` + discovered from `cores/` on disk),
//! sorted bundled-first then alphabetically.

mod rows;

use crate::settings::common::settings_heading;
use crate::settings::info::OptionMeta;
use crate::widgets::label;
use crate::widgets::selectable_table::{
    ColumnKind, ColumnSpec, SelectableTable, TableAction, DEFAULT_CELL_PAD_LEFT,
    DEFAULT_HEADER_HEIGHT, DEFAULT_ROW_HEIGHT,
};
use crate::AppUi;
use egui::Ui;
use retro_frontend::CoreCacheEntry;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub(crate) struct CoreRow {
    pub stem: String,
    pub display_name: String,
    pub systems: String,
    pub enabled: bool,
    pub bundled: bool,
    pub missing: bool,
    pub pending: bool,
    pub failed_reason: Option<String>,
    pub path: PathBuf,
    pub library_version: Option<String>,
    pub api_version: Option<u32>,
    pub supports_no_game: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoreStatus {
    Normal,
    Missing,
    Testing,
    Failed,
}

impl CoreRow {
    pub fn status(&self) -> CoreStatus {
        if self.missing {
            CoreStatus::Missing
        } else if self.pending {
            CoreStatus::Testing
        } else if self.failed_reason.is_some() {
            CoreStatus::Failed
        } else {
            CoreStatus::Normal
        }
    }

    pub fn meta(&self) -> OptionMeta {
        let mut description = String::new();
        match self.status() {
            CoreStatus::Missing => {
                description.push_str(&format!(
                    "Bundled core, not installed. Expected at {}.",
                    self.path.display()
                ));
            }
            CoreStatus::Testing => {
                description.push_str("Testing load…\n");
                description.push_str(&self.path.display().to_string());
            }
            CoreStatus::Failed => {
                description.push_str(&format!(
                    "Load test failed: {}\n",
                    self.failed_reason.as_deref().unwrap_or("unknown error")
                ));
                description.push_str(&self.path.display().to_string());
            }
            CoreStatus::Normal => {
                if let Some(v) = &self.library_version {
                    if !v.is_empty() {
                        description.push_str(&format!("Version: {}\n", v));
                    }
                }
                if let Some(api) = self.api_version {
                    description.push_str(&format!("libretro API: v{}\n", api));
                }
                if self.supports_no_game == Some(true) {
                    description.push_str("Supports standalone launch\n");
                }
                if !description.is_empty() {
                    description.push('\n');
                }
                description.push_str(if self.bundled {
                    "Bundled core.\n"
                } else {
                    "Discovered core.\n"
                });
                description.push_str(&self.path.display().to_string());
            }
        }

        OptionMeta {
            label: self.display_name.clone(),
            description,
            default: String::new(),
        }
    }
}

impl AppUi {
    pub(crate) fn render_settings_tab_core_management(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let t_heading = self.translations.get_ui("core_management").to_string();
        settings_heading(ui, t_heading.as_str(), search);

        let rows = self.build_core_rows();

        if rows.is_empty() {
            let msg = self.translations.get_ui("no_cores_installed").to_string();
            label(ui, msg);
            return;
        }

        let search_lower = search.to_lowercase();
        let visible_rows: Vec<&CoreRow> = if search.is_empty() {
            rows.iter().collect()
        } else {
            rows.iter()
                .filter(|r| {
                    r.display_name.to_lowercase().contains(&search_lower)
                        || r.systems.to_lowercase().contains(&search_lower)
                        || r.stem.to_lowercase().contains(&search_lower)
                })
                .collect()
        };

        if visible_rows.is_empty() {
            let msg = self
                .translations
                .format_settings("core_management_no_matches", &[("q", search)]);
            label(ui, egui::RichText::new(msg).weak());
            return;
        }

        let columns = [
            ColumnSpec {
                label: String::new(),
                kind: ColumnKind::Fixed(36.0),
            },
            ColumnSpec {
                label: self.translations.get_ui("library_col_name").to_string(),
                kind: ColumnKind::Flexible { min_width: 180.0 },
            },
            ColumnSpec {
                label: self.translations.get_ui("library_col_system").to_string(),
                kind: ColumnKind::Fixed(180.0),
            },
            ColumnSpec {
                label: self
                    .translations
                    .get_settings("core_management_column_status")
                    .to_string(),
                kind: ColumnKind::Fixed(100.0),
            },
        ];

        let palette = self.theme_palette;
        let mut pending_toggle: Option<String> = None;
        let mut hover_info: Option<OptionMeta> = None;

        let action = SelectableTable {
            columns: &columns,
            rows: &visible_rows,
            selected_index: None,
            sort: None,
            palette,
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
                rows::render_core_row(row, entry, search, &mut hover_info, &mut pending_toggle);
            },
        }
        .show(ui);

        if let TableAction::Select(idx) = action {
            if pending_toggle.is_none() {
                if let Some(entry) = visible_rows.get(idx) {
                    pending_toggle = Some(entry.stem.clone());
                }
            }
        }

        *new_hover = hover_info;

        if let Some(stem) = pending_toggle {
            self.toggle_core_enabled(&stem);
        }
    }

    fn build_core_rows(&self) -> Vec<CoreRow> {
        let mut rows: Vec<CoreRow> = Vec::new();

        for (stem, path) in &self.available_cores {
            let bundled = app_config::CoreInfo::lookup(stem).is_some();
            let display_name = self.core_display_name(stem);
            let systems = app_config::CoreInfo::lookup(stem)
                .map(|i| {
                    let s = i
                        .systems
                        .iter()
                        .filter_map(|s| app_config::ConsoleDb::lookup(s).map(|c| c.display_name))
                        .collect::<Vec<_>>()
                        .join(", ");
                    if s.is_empty() {
                        "-".to_string()
                    } else {
                        s
                    }
                })
                .unwrap_or_else(|| "-".to_string());
            let pending = self.pending_enable.contains(stem);
            let (failed_reason, library_version, api_version, supports_no_game) = {
                let cache = self.core_options_cache.lock().unwrap();
                match cache.get(stem) {
                    Some(CoreCacheEntry::Ok(out)) => (
                        None,
                        Some(out.library_version.clone()),
                        Some(out.api_version),
                        Some(out.supports_no_game),
                    ),
                    Some(CoreCacheEntry::Failed(e)) => (Some(e.clone()), None, None, None),
                    _ => (None, None, None, None),
                }
            };
            rows.push(CoreRow {
                stem: stem.clone(),
                display_name,
                systems,
                enabled: self.is_core_enabled(stem),
                bundled,
                missing: false,
                pending,
                failed_reason,
                path: path.clone(),
                library_version,
                api_version,
                supports_no_game,
            });
        }

        for (stem, info) in app_config::cores::iter() {
            if self.available_cores.iter().any(|(s, _)| s == stem) {
                continue;
            }
            let systems = info
                .systems
                .iter()
                .filter_map(|s| app_config::ConsoleDb::lookup(s).map(|c| c.display_name))
                .collect::<Vec<_>>()
                .join(", ");
            rows.push(CoreRow {
                stem: stem.to_string(),
                display_name: info.display_name.to_string(),
                systems: if systems.is_empty() {
                    "-".to_string()
                } else {
                    systems
                },
                enabled: self.is_core_enabled(stem),
                bundled: true,
                missing: true,
                pending: false,
                failed_reason: None,
                path: PathBuf::from(format!("{}.{}", stem, app_config::core_library_extension())),
                library_version: None,
                api_version: None,
                supports_no_game: None,
            });
        }

        rows.sort_by(|a, b| match (a.bundled, b.bundled) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a
                .display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase()),
        });

        rows
    }
}
