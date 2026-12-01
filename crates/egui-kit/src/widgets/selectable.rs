//! `selectable_label` + `selectable_value` wrappers. Both install a
//! focus-lock filter so arrows don't move focus off a focused item.

use crate::widgets::button::{focus_on_pointer_down, lock_arrows};
use crate::widgets::common::assert_leaf_context;
use egui::Ui;

pub fn selectable_label(
    ui: &mut Ui,
    checked: bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    assert_leaf_context(ui);

    let resp = ui.selectable_label(checked, text);

    // Win32-style focus: focus follows pointer-down, not successful
    // click release. Releasing outside still leaves focus on the item.
    focus_on_pointer_down(ui, &resp);

    lock_arrows(ui, resp.id);
    resp
}

pub fn selectable_value<Value: PartialEq>(
    ui: &mut Ui,
    current_value: &mut Value,
    selected_value: Value,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    assert_leaf_context(ui);

    let resp = ui.selectable_value(current_value, selected_value, text);

    // Win32-style focus: focus follows pointer-down, not successful
    // click release. Releasing outside still leaves focus on the item.
    focus_on_pointer_down(ui, &resp);

    lock_arrows(ui, resp.id);
    resp
}
