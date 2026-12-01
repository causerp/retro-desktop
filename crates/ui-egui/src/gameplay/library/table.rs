//! `SelectableTable` instance for the library. The column-menu closure
//! is built by the caller and passed in by reference (it captures a
//! `RefCell` the caller needs to inspect after this function returns).

use super::columns::render_column_cell;
use crate::theme::ThemePalette;
use crate::widgets::selectable_table::{
    ColumnSpec, SelectableTable, TableAction, DEFAULT_CELL_PAD_LEFT, DEFAULT_HEADER_HEIGHT,
    DEFAULT_ROW_HEIGHT,
};
use app_config::ScanEntry;
use egui::{Margin, Ui};
use retro_frontend::library::LibraryColumn;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_table(
    ui: &mut Ui,
    columns: &[ColumnSpec],
    visible: &[LibraryColumn],
    rows: &[&ScanEntry],
    selected_index: Option<usize>,
    sort_visible: Option<(usize, bool)>,
    palette: ThemePalette,
    keyboard_blocked: bool,
    keyboard_skip_home_end: bool,
    search: &str,
    tab_focus_target: Option<egui::Id>,
    tab_next_target: Option<egui::Id>,
    column_menu: &dyn Fn(&mut egui::Ui),
) -> TableAction {
    let cell_text = palette.readable_text(palette.row_bg);

    egui::Frame::default()
        .fill(palette.row_bg)
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            SelectableTable {
                columns,
                rows,
                selected_index,
                sort: sort_visible,
                palette,
                row_height: DEFAULT_ROW_HEIGHT,
                header_height: DEFAULT_HEADER_HEIGHT,
                cell_pad_left: DEFAULT_CELL_PAD_LEFT,
                keyboard_blocked,
                keyboard_skip_home_end,
                activate_on_space: false,
                tab_focus_target,
                tab_next_target,
                column_menu: Some(column_menu),
                render_row: |row, entry, selected| {
                    for col in visible {
                        row.col(|ui| {
                            render_column_cell(
                                ui, *col, entry, palette, cell_text, search, selected,
                            );
                        });
                    }
                },
            }
            .show(ui)
        })
        .inner
}
