//! `radio_value` wrapper. Installs a focus-lock filter so arrows don't
//! move focus off a focused radio.

use crate::widgets::button::{focus_on_pointer_down, lock_arrows};
use crate::widgets::common::assert_leaf_context;
use egui::Ui;

pub fn radio_value<Value: PartialEq>(
    ui: &mut Ui,
    current_value: &mut Value,
    alternative: Value,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    assert_leaf_context(ui);

    let resp = ui.radio_value(current_value, alternative, text);

    // Win32-style focus: focus follows pointer-down, not successful
    // click release. Releasing outside still leaves focus on the radio.
    focus_on_pointer_down(ui, &resp);

    lock_arrows(ui, resp.id);
    resp
}
