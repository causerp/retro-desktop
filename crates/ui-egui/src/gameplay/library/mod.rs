//! Library view: filter/search, configure/scan buttons, column-toggle
//! table. Hosts the hamburger button when `HamburgerHost::ContentBar`.

mod columns;
mod table;
mod toolbar;

use crate::widgets::selectable_table::TableAction;
use crate::widgets::{button, checkbox, label, separator, Checkbox};
use crate::AppUi;
use egui::RichText;
use retro_frontend::library::{LibraryColumn, SortColumn, ALL_LIBRARY_COLUMNS};
use retro_frontend::session::SessionView;
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use columns::{column_spec, sort_to_visible_index, visible_index_to_sort_column};
use table::render_table;

impl AppUi {
    fn sanitize_library_filter(&self, filter: &mut retro_frontend::library::LibraryFilter) {
        match filter {
            retro_frontend::library::LibraryFilter::All => {}
            retro_frontend::library::LibraryFilter::Console(key) => {
                let in_config = self.config.library.folders.contains_key(key);
                if !in_config || !self.console_has_enabled_core(key) {
                    *filter = retro_frontend::library::LibraryFilter::All;
                }
            }
            retro_frontend::library::LibraryFilter::Standalone(stem) => {
                let present = self
                    .library_cache
                    .standalone
                    .iter()
                    .any(|e| e.console == *stem);
                if !present {
                    *filter = retro_frontend::library::LibraryFilter::All;
                }
            }
        }
    }

    pub(super) fn render_library(&mut self, ui: &mut egui::Ui, session: &Arc<SessionView>) {
        let session_id = session.id;
        let scanning = self.library_scan_rx.is_some();
        let has_folders = !self.config.library.is_empty();
        let has_standalone = !self.library_cache.standalone.is_empty();
        let standalone_names = self.library_cache.standalone_names();

        let (
            mut filter,
            mut search,
            highlighted_path,
            sort_column,
            sort_ascending,
            visible_columns_initial,
        ) = {
            let lib = session.library.lock().unwrap();
            (
                lib.filter.clone(),
                lib.search.clone(),
                lib.highlighted_path.clone(),
                lib.sort_column,
                lib.sort_ascending,
                lib.visible_columns.clone(),
            )
        };

        self.sanitize_library_filter(&mut filter);

        let visible_columns_shared: RefCell<HashSet<LibraryColumn>> =
            RefCell::new(visible_columns_initial);

        let visible: Vec<LibraryColumn> = ALL_LIBRARY_COLUMNS
            .iter()
            .copied()
            .filter(|c| *c == LibraryColumn::Name || visible_columns_shared.borrow().contains(c))
            .collect();

        let mut pending_load: Option<(PathBuf, String, Vec<retro_frontend::CheatCode>)> = None;
        let mut pending_standalone: Option<String> = None;
        let mut pending_highlight: Option<(PathBuf, String)> = None;
        let mut pending_sort: Option<(SortColumn, bool)> = None;

        let palette = self.theme_palette;
        let mut search_has_focus = false;
        let mut search_id = None;

        let menu_open = self.menu_was_open_at_frame_start || egui::Popup::is_any_open(ui.ctx());

        let t_menu_title = self
            .translations
            .get_ui("library_column_menu_title")
            .to_string();
        let t_menu_reset = self.translations.get_ui("library_column_reset").to_string();
        let t_name_hint = self
            .translations
            .get_ui("library_column_name_always_visible")
            .to_string();
        let column_menu_labels: Vec<(LibraryColumn, String)> = ALL_LIBRARY_COLUMNS
            .iter()
            .map(|c| (*c, self.translations.get_ui(c.label_key()).to_string()))
            .collect();

        let mut lib_frame = crate::theme::panel_frame_no_right(ui.ctx());
        lib_frame.inner_margin.left = 0;
        // The library filter bar sits slightly tighter than the panel default.
        lib_frame.inner_margin.top -= 2;
        lib_frame.inner_margin.bottom -= 2;
        let panel = egui::CentralPanel::default()
            .frame(lib_frame)
            .show(ui, |ui| {
                self.last_central_rect = Some(ui.available_rect_before_wrap());

                let toolbar_result =
                    self.render_library_toolbar(ui, &mut filter, &mut search, &standalone_names);
                search_has_focus = toolbar_result.search_has_focus;
                search_id = Some(toolbar_result.search_id);

                separator(ui);

                let rows = retro_frontend::library::build_filtered_rows(
                    &self.library_cache,
                    &filter,
                    &search,
                    sort_column,
                    sort_ascending,
                );

                // Keep the remembered selection even when a temporary
                // empty/partial scan or a filter change means it is not
                // in the current row set. Clearing it here loses the
                // selected ROM across a restart if the library tab was
                // briefly rendered before its catalog was ready.
                if rows.is_empty() {
                    self.render_library_empty(ui, has_folders || has_standalone, scanning);
                } else {
                    let columns: Vec<_> = visible
                        .iter()
                        .map(|col| {
                            let label_text = column_menu_labels
                                .iter()
                                .find(|(c, _)| c == col)
                                .map(|(_, l)| l.clone())
                                .unwrap_or_default();
                            column_spec(*col, label_text)
                        })
                        .collect();

                    let selected_index = highlighted_path
                        .as_ref()
                        .and_then(|p| rows.iter().position(|r| &r.path == p));
                    if let Some(idx) = selected_index {
                        let name = rows[idx].name.clone();
                        let mut lib = session.library.lock().unwrap();
                        if lib.highlighted_name.as_deref() != Some(name.as_str()) {
                            lib.highlighted_name = Some(name);
                        }
                    }

                    let sort_visible = sort_to_visible_index(sort_column, &visible)
                        .map(|idx| (idx, sort_ascending));

                    let column_menu = |ui: &mut egui::Ui| {
                        label(ui, &t_menu_title);
                        separator(ui);
                        for (col, column_label) in &column_menu_labels {
                            if col.is_toggleable() {
                                let mut is_vis = visible_columns_shared.borrow().contains(col);
                                if checkbox(ui, &mut is_vis, column_label).changed() {
                                    if is_vis {
                                        visible_columns_shared.borrow_mut().insert(*col);
                                    } else {
                                        visible_columns_shared.borrow_mut().remove(col);
                                    }
                                }
                            } else {
                                let mut checked = true;
                                ui.add_enabled(false, Checkbox::new(&mut checked, column_label))
                                    .on_disabled_hover_text(&t_name_hint);
                            }
                        }
                        separator(ui);
                        if button(ui, &t_menu_reset).clicked() {
                            *visible_columns_shared.borrow_mut() =
                                retro_frontend::library::default_visible_columns();
                            ui.close();
                        }
                    };

                    let action = render_table(
                        ui,
                        &columns,
                        &visible,
                        &rows,
                        selected_index,
                        sort_visible,
                        palette,
                        self.rom_dialog.is_some() || menu_open || search_has_focus,
                        search_has_focus,
                        if search_has_focus { &search } else { "" },
                        search_id,
                        self.first_menu_focus_id,
                        &column_menu,
                    );

                    match action {
                        TableAction::None => {}
                        TableAction::Select(idx) => {
                            let entry = rows[idx];
                            pending_highlight = Some((entry.path.clone(), entry.name.clone()));
                        }
                        TableAction::Activate(idx) => {
                            let entry = rows[idx];
                            if entry.standalone {
                                pending_standalone = Some(entry.console.clone());
                            } else {
                                let cheats =
                                    crate::app::cheats::for_library_entry(&self.config_path, entry)
                                        .map(|set| crate::app::cheats::payload(&set))
                                        .unwrap_or_default();
                                pending_load =
                                    Some((entry.path.clone(), entry.console.clone(), cheats));
                            }
                        }
                        TableAction::Sort { column, ascending } => {
                            if let Some(sc) = visible_index_to_sort_column(column, &visible) {
                                pending_sort = Some((sc, ascending));
                            }
                        }
                    }
                }
            });

        self.render_context_menu(panel.response);

        {
            let mut lib = session.library.lock().unwrap();
            if lib.filter != filter {
                lib.filter = filter.clone();
            }
            if lib.search != search {
                lib.search = search;
            }
            if let Some((col, asc)) = pending_sort {
                lib.sort_column = col;
                lib.sort_ascending = asc;
            }
            if let Some((path, name)) = pending_highlight {
                lib.highlighted_path = Some(path);
                lib.highlighted_name = Some(name);
            } else if highlighted_path.is_none() && lib.highlighted_path.is_some() {
                lib.highlighted_path = None;
                lib.highlighted_name = None;
            }
            lib.visible_columns = visible_columns_shared.borrow().clone();
        }

        if let Some((path, console, cheats)) = pending_load {
            let core_options = self.resolve_core_options(session, &path, Some(console.as_str()));
            self.mark_game_loading(session, &path);
            self.api
                .load_rom(session_id, path, core_options, Some(console), None, cheats);
            ui.ctx().request_repaint();
        }
        if let Some(stem) = pending_standalone {
            self.action_load_standalone(session_id, stem);
        }
    }

    fn render_library_empty(&self, ui: &mut egui::Ui, has_any_source: bool, scanning: bool) {
        let t_no_folders = self
            .translations
            .get_ui("library_empty_no_folders")
            .to_string();
        let t_no_folders_hint = self
            .translations
            .get_ui("library_empty_no_folders_hint")
            .to_string();
        let t_scanning = self
            .translations
            .get_ui("library_empty_scanning")
            .to_string();
        let t_no_games = self
            .translations
            .get_ui("library_empty_no_games")
            .to_string();

        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            if !has_any_source {
                label(ui, RichText::new(&t_no_folders).size(16.0));
                ui.add_space(6.0);
                label(ui, RichText::new(&t_no_folders_hint).weak());
            } else if scanning {
                label(ui, RichText::new(&t_scanning).size(16.0));
            } else {
                label(ui, RichText::new(&t_no_games).size(16.0));
            }
        });
    }
}
