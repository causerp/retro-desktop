//! Widget selection for one core-option row: free text (no values),
//! bool pair (checkbox), numeric (editable combo over the preset
//! list), enum (select_combo). Each branch returns `Some(new_value)`
//! when the user changed the value this frame, `None` otherwise.

use crate::widgets::{checkbox, editable_combo, select_combo, ComboItem, TextEdit};
use egui::Ui;
use retro_frontend::{CoreOption, CoreOptionValue};

pub(super) fn render(
    ui: &mut Ui,
    option: &CoreOption,
    current_value: &str,
    width: f32,
    popup_width: f32,
) -> Option<String> {
    if option.values.is_empty() {
        render_free_text(ui, &option.key, current_value, width)
    } else if is_bool_pair(&option.values) {
        render_bool(ui, &option.values, current_value)
    } else if let Some(bounds) = numeric_bounds(&option.values) {
        render_numeric(
            ui,
            &option.key,
            &option.values,
            current_value,
            &bounds,
            width,
            popup_width,
        )
    } else {
        render_enum(
            ui,
            &option.key,
            &option.values,
            current_value,
            width,
            popup_width,
        )
    }
}

pub(super) fn label_for_value(option: &CoreOption, value: &str) -> String {
    option
        .values
        .iter()
        .find(|v| v.value == value)
        .map(|v| v.label.clone())
        .unwrap_or_else(|| value.to_string())
}

fn render_free_text(ui: &mut Ui, key: &str, current_value: &str, width: f32) -> Option<String> {
    let buf_id = ui.make_persistent_id(("core_opt_buf", key));
    let mut buf = ui
        .data(|d| d.get_temp::<String>(buf_id))
        .unwrap_or_else(|| current_value.to_string());
    let response = ui.add(TextEdit::singleline(&mut buf).desired_width(width));
    let commit = response.lost_focus()
        || (response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
    let result = if commit && buf != current_value {
        Some(buf.clone())
    } else {
        None
    };
    ui.data_mut(|d| d.insert_temp(buf_id, buf));
    result
}

fn render_bool(ui: &mut Ui, values: &[CoreOptionValue], current_value: &str) -> Option<String> {
    let on_val = pick_on_value(values).to_string();
    let off_val = pick_off_value(values).to_string();
    let mut checked = current_value == on_val;
    if checkbox(ui, &mut checked, "").changed() {
        Some(if checked { on_val } else { off_val })
    } else {
        None
    }
}

fn render_numeric(
    ui: &mut Ui,
    key: &str,
    values: &[CoreOptionValue],
    current_value: &str,
    bounds: &NumericBounds,
    width: f32,
    popup_width: f32,
) -> Option<String> {
    let presets: Vec<String> = values.iter().map(|v| v.value.clone()).collect();
    let mut current = current_value.to_string();
    editable_combo(
        ui,
        &format!("core_opt_{}", key),
        &mut current,
        &presets,
        "",
        width,
        popup_width,
        |v: &String| -> String {
            values
                .iter()
                .find(|val| &val.value == v)
                .map(|val| val.label.clone())
                .unwrap_or_else(|| v.clone())
        },
        |s: &str| -> Option<String> {
            let trimmed = s.trim();
            match trimmed.parse::<f64>() {
                Ok(f) if f.is_finite() => Some(trimmed.to_string()),
                _ => None,
            }
        },
        |s: String| -> String {
            match s.parse::<f64>() {
                Ok(f) if f < bounds.min_f => bounds.min_s.clone(),
                Ok(f) if f > bounds.max_f => bounds.max_s.clone(),
                _ => s,
            }
        },
        false,
    );
    if current != current_value {
        Some(current)
    } else {
        None
    }
}

fn render_enum(
    ui: &mut Ui,
    key: &str,
    values: &[CoreOptionValue],
    current_value: &str,
    width: f32,
    popup_width: f32,
) -> Option<String> {
    let items: Vec<ComboItem> = values
        .iter()
        .map(|v| ComboItem::item(v.value.as_str(), v.label.as_str()))
        .collect();
    select_combo(
        ui,
        &format!("core_opt_{}", key),
        current_value,
        &items,
        width,
        popup_width,
        false,
    )
}

struct NumericBounds {
    min_f: f64,
    max_f: f64,
    min_s: String,
    max_s: String,
}

fn is_bool_pair(values: &[CoreOptionValue]) -> bool {
    if values.len() != 2 {
        return false;
    }
    let a = values[0].value.to_lowercase();
    let b = values[1].value.to_lowercase();
    matches!(
        (a.as_str(), b.as_str()),
        ("enabled", "disabled")
            | ("disabled", "enabled")
            | ("true", "false")
            | ("false", "true")
            | ("on", "off")
            | ("off", "on")
    )
}

fn pick_on_value(values: &[CoreOptionValue]) -> &str {
    for v in values {
        if matches!(v.value.to_lowercase().as_str(), "enabled" | "true" | "on") {
            return v.value.as_str();
        }
    }
    values[0].value.as_str()
}

fn pick_off_value(values: &[CoreOptionValue]) -> &str {
    for v in values {
        if matches!(
            v.value.to_lowercase().as_str(),
            "disabled" | "false" | "off"
        ) {
            return v.value.as_str();
        }
    }
    values[values.len() - 1].value.as_str()
}

fn numeric_bounds(values: &[CoreOptionValue]) -> Option<NumericBounds> {
    if values.is_empty() {
        return None;
    }
    let mut min_f = f64::INFINITY;
    let mut max_f = f64::NEG_INFINITY;
    let mut min_s = String::new();
    let mut max_s = String::new();
    for v in values {
        let Ok(f) = v.value.parse::<f64>() else {
            return None;
        };
        if !f.is_finite() {
            return None;
        }
        if f < min_f {
            min_f = f;
            min_s = v.value.clone();
        }
        if f > max_f {
            max_f = f;
            max_s = v.value.clone();
        }
    }
    Some(NumericBounds {
        min_f,
        max_f,
        min_s,
        max_s,
    })
}
