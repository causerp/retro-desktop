//! Filter/search bar above the library table. Renders into an inner
//! `Frame` with right padding so the panel itself stays flush-right.

use crate::widgets::{select_combo, ComboItem, TextEdit};
use crate::AppUi;
use egui::{Margin, Ui};
use retro_frontend::library::LibraryFilter;

const CONTENT_RIGHT_PAD: i8 = 6;

pub(super) struct ToolbarResult {
    pub(super) search_has_focus: bool,
    pub(super) search_id: egui::Id,
}

fn filter_label(filter: &LibraryFilter, t_all: &str, standalone: &[(String, String)]) -> String {
    match filter {
        LibraryFilter::All => t_all.to_string(),
        LibraryFilter::Standalone(stem) => standalone
            .iter()
            .find(|(s, _)| s == stem)
            .map(|(_, d)| d.clone())
            .unwrap_or_else(|| stem.clone()),
        LibraryFilter::Console(key) => app_config::ConsoleDb::lookup(key)
            .map(|c| c.display_name.to_string())
            .unwrap_or_else(|| key.clone()),
    }
}

fn filter_to_key(filter: &LibraryFilter) -> String {
    match filter {
        LibraryFilter::All => String::new(),
        LibraryFilter::Standalone(s) => format!("standalone:{}", s),
        LibraryFilter::Console(k) => format!("console:{}", k),
    }
}

fn key_to_filter(key: &str) -> LibraryFilter {
    if key.is_empty() {
        LibraryFilter::All
    } else if let Some(rest) = key.strip_prefix("standalone:") {
        LibraryFilter::Standalone(rest.to_string())
    } else if let Some(rest) = key.strip_prefix("console:") {
        LibraryFilter::Console(rest.to_string())
    } else {
        LibraryFilter::All
    }
}

impl AppUi {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_library_toolbar(
        &mut self,
        ui: &mut Ui,
        filter: &mut LibraryFilter,
        search: &mut String,
        standalone_names: &[(String, String)],
    ) -> ToolbarResult {
        let t_all = self.translations.get_ui("library_console_all").to_string();
        let t_search_hint = self
            .translations
            .get_ui("library_search_placeholder")
            .to_string();

        let mut result = ToolbarResult {
            search_has_focus: false,
            search_id: ui.scope_id().with("library_search"),
        };

        let current_key = filter_to_key(filter);
        let _ = filter_label(filter, &t_all, standalone_names);

        let console_options = self.enabled_consoles_sorted();
        let mut items: Vec<ComboItem> =
            Vec::with_capacity(1 + standalone_names.len() + console_options.len());
        items.push(ComboItem::item("", t_all.as_str()));
        for (stem, display) in standalone_names {
            items.push(ComboItem::item(
                format!("standalone:{}", stem),
                display.as_str(),
            ));
        }
        for c in &console_options {
            if !self.config.library.folders.contains_key(c.key) {
                continue;
            }
            items.push(ComboItem::item(
                format!("console:{}", c.key),
                c.display_name,
            ));
        }

        egui::Frame::default()
            .inner_margin(Margin {
                left: 6,
                right: CONTENT_RIGHT_PAD,
                top: 0,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(v) = select_combo(
                        ui,
                        "library_filter",
                        &current_key,
                        &items,
                        180.0,
                        220.0,
                        false,
                    ) {
                        *filter = key_to_filter(&v);
                    }
                    let search_resp = ui.add(
                        TextEdit::singleline(search)
                            .hint_text(&t_search_hint)
                            .desired_width(220.0),
                    );
                    result.search_has_focus = search_resp.has_focus();
                    result.search_id = search_resp.id;
                });
            });

        result
    }
}
