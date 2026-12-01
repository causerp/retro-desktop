//! Keyboard navigation: ArrowUp/Down, Home/End, PageUp/Down, Enter.
//! Skipped whenever any widget holds focus, so arrows meant for a
//! focused text field or button don't move the table selection.

use super::TableAction;
use egui::Ui;

#[allow(clippy::too_many_arguments)]
pub(super) fn compute_keyboard_action(
    ui: &Ui,
    row_count: usize,
    current_selection: Option<usize>,
    blocked: bool,
    skip_home_end: bool,
    activate_on_space: bool,
    row_height: f32,
    header_height: f32,
) -> (TableAction, Option<usize>) {
    if blocked || row_count == 0 {
        return (TableAction::None, None);
    }

    // Something in the UI owns the keyboard. The table does not steal
    // arrow keys from a focused text field, combobox, button, or
    // checkbox.
    // The library table is the primary keyboard surface. It deliberately
    // does not stop working when a toolbar widget happens to own focus;
    // text-entry/search focus is passed in through `blocked` instead.
    let (up, down, home, end, pgup, pgdn, enter, space) = ui.ctx().input(|i| {
        (
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Home),
            i.key_pressed(egui::Key::End),
            i.key_pressed(egui::Key::PageUp),
            i.key_pressed(egui::Key::PageDown),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Space),
        )
    });

    let approx_avail_h = ui.available_height().max(0.0);
    let approx_body_h = (approx_avail_h - header_height - 4.0).max(row_height);
    let page_step = ((approx_body_h / row_height).floor() as usize).max(1);

    let mut next_idx: Option<usize> = None;
    let mut activate = false;

    if down {
        next_idx = match current_selection {
            Some(i) if i + 1 < row_count => Some(i + 1),
            Some(_) => None,
            None => Some(0),
        };
    } else if up {
        next_idx = match current_selection {
            Some(i) if i > 0 => Some(i - 1),
            Some(_) => None,
            None => Some(row_count - 1),
        };
    } else if !skip_home_end {
        if home {
            next_idx = Some(0);
        } else if end {
            next_idx = Some(row_count - 1);
        } else if pgdn {
            next_idx = match current_selection {
                Some(i) => Some((i + page_step).min(row_count - 1)),
                None => Some(0),
            };
        } else if pgup {
            next_idx = match current_selection {
                Some(i) => Some(i.saturating_sub(page_step)),
                None => Some(row_count - 1),
            };
        } else if (enter || (activate_on_space && space)) && current_selection.is_some() {
            activate = true;
        }
    }

    if activate {
        if let Some(i) = current_selection {
            return (TableAction::Activate(i), None);
        }
    }
    if let Some(idx) = next_idx {
        return (TableAction::Select(idx), Some(idx));
    }
    (TableAction::None, None)
}
