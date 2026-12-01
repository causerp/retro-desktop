//! Interactive widget wrappers.
//!
//! Builder methods return `Self`; the gallery and app chain them at
//! the call site, so the return value is always consumed.

#![allow(clippy::return_self_not_must_use)]
#![allow(dead_code, unused_imports)]

pub mod button;
pub mod checkbox;
pub mod checkbox_row;
pub mod chip;
pub mod combo;
pub mod common;
pub mod drag_value;
pub mod label;
pub mod labeled_row;
pub mod radio;
pub mod selectable;
pub mod selectable_table;
pub mod separator;
pub mod slider;
pub mod spinner;
pub mod text_edit;

pub use button::{
    button, button_min_width, right_aligned_button_row, right_aligned_group, small_button, Button,
};
pub use checkbox::{checkbox, Checkbox};
pub use checkbox_row::{checkbox_row, CheckboxRow};
pub use chip::render_chip;
pub use combo::{
    editable_combo, select_combo, string_combo, ComboBox, ComboItem, DEFAULT_MAX_ITEMS,
    EDITABLE_COMBO_WIDTH,
};
pub use drag_value::DragValue;
pub use label::{label, Label};
pub use labeled_row::{labeled_row, LabeledRow};
pub use radio::radio_value;
pub use selectable::{selectable_label, selectable_value};
pub use separator::separator;
pub use slider::Slider;
pub use spinner::spinner;
pub use text_edit::{text_edit_enter_committed, TextEdit};
