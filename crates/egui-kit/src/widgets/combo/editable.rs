//! Numeric/string field with an optional preset popup.

use super::frame::{combo_arrow_response, combo_metrics, paint_combo_arrow, paint_combo_frame};
use super::popup::{show_combo_popup, ComboItem};
use super::DEFAULT_MAX_ITEMS;
use egui::{Response, TextEdit, Ui};

pub const EDITABLE_COMBO_WIDTH: f32 = 100.0;

#[allow(clippy::too_many_arguments)]
pub fn editable_combo<T>(
    ui: &mut Ui,
    id_salt: &str,
    value: &mut T,
    presets: &[T],
    suffix: &str,
    width: f32,
    popup_min_width: f32,
    format: impl Fn(&T) -> String,
    parse: impl Fn(&str) -> Option<T>,
    clamp: impl Fn(T) -> T,
    auto_commit: bool,
) -> Response
where
    T: Clone + PartialEq,
{
    let buf_id = ui.make_persistent_id(("editable_combo_buf", id_salt));
    let last_id = ui.make_persistent_id(("editable_combo_last", id_salt));

    let current_formatted = format(value);
    let last_synced: String = ui
        .data(|d| d.get_temp::<String>(last_id))
        .unwrap_or_else(|| current_formatted.clone());
    let external_change = last_synced != current_formatted;

    let mut buf: String = if external_change {
        current_formatted.clone()
    } else {
        ui.data(|d| d.get_temp::<String>(buf_id))
            .unwrap_or_else(|| current_formatted.clone())
    };

    let metrics = combo_metrics(ui);
    let (rect, rect_resp) =
        ui.allocate_exact_size(egui::vec2(width, metrics.height), egui::Sense::hover());
    let frame = paint_combo_frame(ui, rect, rect_resp.contains_pointer(), &metrics);

    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(frame.text_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let text_resp = text_ui.add_sized(
        frame.text_rect.size(),
        TextEdit::singleline(&mut buf)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::same(0))
            .align(egui::Align2::LEFT_CENTER),
    );

    let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let lost_focus = text_resp.lost_focus();

    if lost_focus && enter_pressed {
        if let Some(parsed) = parse(&buf) {
            *value = clamp(parsed);
        }
        buf = format(value);
        text_resp.request_focus();
    } else if lost_focus && !enter_pressed {
        buf = format(value);
    }

    let arrow_resp = combo_arrow_response(ui, &frame, &metrics, id_salt);
    paint_combo_arrow(ui, &frame, &metrics);

    if arrow_resp.clicked() {
        text_resp.request_focus();
    }

    let items: Vec<ComboItem> = presets
        .iter()
        .map(|p| ComboItem::item(format(p), format!("{}{}", format(p), suffix)))
        .collect();
    let current_value_str = format(value);
    let popup = show_combo_popup(
        ui,
        &arrow_resp,
        id_salt,
        &items,
        &current_value_str,
        width,
        popup_min_width,
        auto_commit,
        DEFAULT_MAX_ITEMS,
        false,
        None,
    );
    if let Some(committed_str) = popup.committed {
        if let Some(parsed) = parse(&committed_str) {
            *value = clamp(parsed);
            buf = format(value);
        }
    }
    if popup.should_refocus {
        text_resp.request_focus();
    }

    let new_last_synced = format(value);
    ui.data_mut(|d| {
        d.insert_temp(buf_id, buf);
        d.insert_temp(last_id, new_last_synced);
    });

    text_resp.union(arrow_resp)
}

pub fn string_combo(
    ui: &mut Ui,
    id_salt: &str,
    value: &mut String,
    presets: &[(&str, &str)],
    width: f32,
    auto_commit: bool,
) -> Response {
    let buf_id = ui.make_persistent_id(("string_combo_buf", id_salt));

    let mut buf: String = ui
        .data(|d| d.get_temp::<String>(buf_id))
        .unwrap_or_else(|| value.clone());

    let metrics = combo_metrics(ui);
    let (rect, rect_resp) =
        ui.allocate_exact_size(egui::vec2(width, metrics.height), egui::Sense::hover());
    let frame = paint_combo_frame(ui, rect, rect_resp.contains_pointer(), &metrics);

    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(frame.text_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let text_resp = text_ui.add_sized(
        frame.text_rect.size(),
        TextEdit::singleline(&mut buf)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::same(0))
            .align(egui::Align2::LEFT_CENTER),
    );

    if text_resp.changed() {
        *value = buf.clone();
    }
    if !text_resp.has_focus() && buf != *value {
        buf = value.clone();
    }

    let arrow_resp = combo_arrow_response(ui, &frame, &metrics, id_salt);
    paint_combo_arrow(ui, &frame, &metrics);

    if arrow_resp.clicked() {
        text_resp.request_focus();
    }

    let items: Vec<ComboItem> = presets
        .iter()
        .map(|(label, template)| ComboItem::item(*template, *label))
        .collect();
    let popup = show_combo_popup(
        ui,
        &arrow_resp,
        id_salt,
        &items,
        value.as_str(),
        width,
        width,
        auto_commit,
        DEFAULT_MAX_ITEMS,
        false,
        None,
    );
    if let Some(committed_str) = popup.committed {
        *value = committed_str.clone();
        buf = committed_str;
    }
    if popup.should_refocus {
        text_resp.request_focus();
    }

    ui.data_mut(|d| d.insert_temp(buf_id, buf));
    text_resp.union(arrow_resp)
}
