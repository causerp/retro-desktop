//! Generic selectable table with keyboard navigation, click-to-select,
//! double-click-to-activate, and header sorting. See §5.6.2 and §6.9.

mod columns;
mod ellipsize;
mod keyboard;

use crate::theme::ThemePalette;
use columns::compute_column_widths;
use egui::{FontId, Rect, Sense, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use keyboard::compute_keyboard_action;

pub use columns::{ColumnKind, ColumnSpec};
pub use ellipsize::{ellipsize, render_meta_cell, EllipsizeStyle};

pub const DEFAULT_ROW_HEIGHT: f32 = 22.0;
pub const DEFAULT_HEADER_HEIGHT: f32 = 20.0;
pub const DEFAULT_CELL_PAD_LEFT: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableAction {
    None,
    Select(usize),
    Activate(usize),
    Sort { column: usize, ascending: bool },
}

pub struct SelectableTable<'a, T, F>
where
    F: FnMut(&mut egui_extras::TableRow<'_, '_>, &T, bool),
{
    pub columns: &'a [ColumnSpec],
    pub rows: &'a [T],
    pub selected_index: Option<usize>,
    pub sort: Option<(usize, bool)>,
    pub palette: ThemePalette,
    pub row_height: f32,
    pub header_height: f32,
    pub cell_pad_left: f32,
    pub keyboard_blocked: bool,
    pub keyboard_skip_home_end: bool,
    /// Activate the selected row with Space in addition to Enter.
    pub activate_on_space: bool,
    /// Previous focus target (Shift+Tab) while the table owns focus.
    pub tab_focus_target: Option<egui::Id>,
    /// Next focus target (Tab) while the table owns focus.
    pub tab_next_target: Option<egui::Id>,
    /// Optional right-click menu on every header cell. Caller funnels
    /// pending changes through a `RefCell` and applies after `show`
    /// returns (§6.5).
    pub column_menu: Option<&'a dyn Fn(&mut egui::Ui)>,
    pub render_row: F,
}

impl<'a, T, F> SelectableTable<'a, T, F>
where
    F: FnMut(&mut egui_extras::TableRow<'_, '_>, &T, bool),
{
    pub fn show(self, ui: &mut Ui) -> TableAction {
        let SelectableTable {
            columns,
            rows,
            selected_index,
            sort,
            palette,
            row_height,
            header_height,
            cell_pad_left,
            keyboard_blocked,
            keyboard_skip_home_end,
            activate_on_space,
            tab_focus_target,
            tab_next_target,
            column_menu,
            mut render_row,
        } = self;

        if rows.is_empty() {
            return TableAction::None;
        }

        let table_focus_id = ui.scope_id().with("selectable_table_focus");
        // Capture ownership before `ui.interact` runs egui's focus
        // traversal for this frame.
        let table_had_focus = ui.memory(|m| m.has_focus(table_focus_id));
        let search_had_focus = tab_focus_target.is_some_and(|id| ui.memory(|m| m.has_focus(id)));
        let table_focus_rect = ui.available_rect_before_wrap();
        let table_focus_resp = ui.interact(table_focus_rect, table_focus_id, Sense::click());
        let last_selection_id = table_focus_id.with("last_selection");
        let last_selection: Option<usize> =
            ui.data(|d| d.get_temp(last_selection_id)).unwrap_or(None);
        if selected_index != last_selection {
            ui.data_mut(|d| d.insert_temp(last_selection_id, selected_index));
            // Focus the restored selection once, but do not grab focus
            // again after the user Tabs away from the table.
            if selected_index.is_some() && ui.memory(|m| m.focused()).is_none() {
                table_focus_resp.request_focus();
            }
        }
        if table_focus_resp.clicked() {
            table_focus_resp.request_focus();
        }
        // Vertical arrows belong to the list while it owns focus;
        // otherwise egui treats them as spatial focus navigation.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                table_focus_id,
                egui::EventFilter {
                    // Tab is handled explicitly below so egui does not
                    // clear/reassign focus a second time.
                    tab: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });

        if let Some(target) = tab_focus_target {
            let tab_pressed = ui.ctx().input(|i| i.key_pressed(egui::Key::Tab));
            let tab_forward = ui
                .ctx()
                .input(|i| i.key_pressed(egui::Key::Tab) && !i.modifiers.shift);
            if !table_had_focus && tab_forward && search_had_focus {
                // Tab from the filter field enters the list.
                table_focus_resp.request_focus();
                ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            if table_had_focus && tab_pressed {
                let shift = ui.ctx().input(|i| i.modifiers.shift);
                let target = if shift {
                    target
                } else {
                    tab_next_target.unwrap_or(target)
                };
                ui.memory_mut(|m| {
                    m.request_focus(target);
                    m.move_focus(egui::FocusDirection::None);
                });
            }
        }
        let widths = compute_column_widths(columns, ui.available_width());
        let full_width: f32 = widths.iter().sum();

        let header_bg = palette.button;
        let header_text = palette.readable_text(palette.button);

        let slack: f32 = 4.0;
        let avail_h = ui.available_height();
        let table_height = if avail_h.is_finite() && avail_h > 0.0 {
            (avail_h - header_height - slack).max(40.0)
        } else {
            400.0
        };

        // Paint the header background as one rect spanning `full_width
        // + 1` and `header_height + 8` tall — the extra 8 px covers the
        // gap between header and first row (§5.6.3).
        {
            let table_rect = ui.available_rect_before_wrap();
            let header_bg_rect = Rect::from_min_size(
                egui::pos2(table_rect.left(), table_rect.top()),
                egui::vec2(full_width + 1.0, header_height + 8.0),
            );
            ui.painter()
                .rect_filled(header_bg_rect, egui::CornerRadius::ZERO, header_bg);
        }

        let (keyboard_action, keyboard_scroll) = compute_keyboard_action(
            ui,
            rows.len(),
            selected_index,
            keyboard_blocked,
            keyboard_skip_home_end,
            activate_on_space,
            row_height,
            header_height,
        );

        if matches!(keyboard_action, TableAction::Select(_)) {
            // Once the user starts navigating the list, make the table
            // the focused control so Tab / Shift+Tab can leave it
            // through the normal egui focus order.
            table_focus_resp.request_focus();
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }

        let pending_sort: std::cell::Cell<Option<(usize, bool)>> = std::cell::Cell::new(None);

        let palette_copy = palette;
        let table_ctx = ui.ctx().clone();
        let mut body_action = TableAction::None;

        let mut table = TableBuilder::new(ui)
            .striped(true)
            .resizable(false)
            .animate_scrolling(false)
            .sense(Sense::CLICK)
            .auto_shrink([false, false])
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center));

        for w in &widths {
            table = table.column(Column::exact(*w));
        }
        table = table
            .min_scrolled_height(table_height)
            .max_scroll_height(table_height);

        if let Some(idx) = keyboard_scroll {
            table = table.scroll_to_row(idx, None);
        }

        table
            .header(header_height, |mut header| {
                let pending_sort_ref = &pending_sort;
                let sort_state = sort;
                let num_columns = columns.len();
                for (idx, col) in columns.iter().enumerate() {
                    let label = col.label.clone();
                    let is_last = idx + 1 == num_columns;
                    header.col(move |ui| {
                        let cell = ui.available_rect_before_wrap();
                        let resp = ui
                            .interact(cell, ui.scope_id().with(("sel_header", idx)), Sense::CLICK)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);

                        // Paint before `context_menu`: that method
                        // consumes `resp` in egui 0.37.
                        if resp.hovered() {
                            ui.painter().rect_filled(
                                cell,
                                egui::CornerRadius::ZERO,
                                palette_copy.button_hover,
                            );
                        }
                        if !is_last {
                            let sep_x = cell.right() - 0.5;
                            ui.painter().line_segment(
                                [
                                    egui::pos2(sep_x, cell.top()),
                                    egui::pos2(sep_x, cell.bottom() + 8.0),
                                ],
                                Stroke::new(1.0, palette_copy.separator),
                            );
                        }
                        let text_x = cell.left() + cell_pad_left;
                        let text_y = cell.center().y;
                        ui.painter().text(
                            egui::pos2(text_x, text_y),
                            egui::Align2::LEFT_CENTER,
                            &label,
                            FontId::proportional(14.0),
                            header_text,
                        );
                        if let Some((sort_col, asc)) = sort_state {
                            if sort_col == idx {
                                let arrow = if asc { "\u{25b2}" } else { "\u{25bc}" };
                                ui.painter().text(
                                    egui::pos2(cell.right() - cell_pad_left, text_y),
                                    egui::Align2::RIGHT_CENTER,
                                    arrow,
                                    FontId::proportional(10.0),
                                    header_text,
                                );
                            }
                        }
                        if resp.clicked() {
                            let new_asc = match sort_state {
                                Some((c, a)) if c == idx => !a,
                                _ => true,
                            };
                            pending_sort_ref.set(Some((idx, new_asc)));
                        }

                        // Must be the last use of `resp`.
                        if let Some(menu) = column_menu {
                            let _ = resp.context_menu(|ui| menu(ui));
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(row_height, rows.len(), |mut row| {
                    let idx = row.index();
                    let entry = &rows[idx];
                    let selected = selected_index == Some(idx);
                    row.set_selected(selected);
                    render_row(&mut row, entry, selected);
                    let row_resp = row.response();
                    // Select on the press point, not only on egui's
                    // post-release click. Child text/cells can otherwise
                    // swallow the click and make the first click feel
                    // laggy or lost.
                    let pressed_here = table_ctx.input(|i| {
                        i.pointer.primary_clicked()
                            && i.pointer
                                .interact_pos()
                                .is_some_and(|p| row_resp.rect.contains(p))
                    });
                    if row_resp.double_clicked() {
                        body_action = TableAction::Activate(idx);
                    } else if row_resp.clicked() || pressed_here {
                        table_ctx.memory_mut(|m| m.request_focus(table_focus_id));
                        body_action = TableAction::Select(idx);
                    }
                });
            });

        if let Some((col, asc)) = pending_sort.get() {
            return TableAction::Sort {
                column: col,
                ascending: asc,
            };
        }
        match keyboard_action {
            TableAction::None => {}
            other => return other,
        }
        body_action
    }
}
