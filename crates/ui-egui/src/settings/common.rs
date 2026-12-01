//! Shared helpers for the settings window (row shims, headings, combo
//! width). Row shims delegate to `widgets::*.

use crate::settings::info::OptionMeta;
use crate::widgets::Label;
use egui::Ui;

pub(crate) use crate::widgets::common::highlight_job;

pub(crate) const COMBO_WIDTH: f32 = 260.0;

pub(crate) fn settings_row_meta<F: FnOnce(&mut Ui)>(
    ui: &mut Ui,
    meta: &OptionMeta,
    search: &str,
    new_hover: &mut Option<OptionMeta>,
    widget: F,
) {
    let resp = crate::widgets::labeled_row::LabeledRow::new(&meta.label)
        .search(search)
        .show(ui, widget);
    if resp.contains_pointer() && !meta.description.is_empty() {
        *new_hover = Some(meta.clone());
    }
}

pub(crate) fn settings_checkbox_row(
    ui: &mut Ui,
    meta: &OptionMeta,
    search: &str,
    new_hover: &mut Option<OptionMeta>,
    enabled: bool,
    value: &mut bool,
) -> egui::Response {
    let resp = crate::widgets::checkbox_row::CheckboxRow::new(&meta.label, value)
        .search(search)
        .enabled(enabled)
        .show(ui);
    if resp.contains_pointer() && !meta.description.is_empty() {
        *new_hover = Some(meta.clone());
    }
    resp
}

pub(crate) fn settings_heading(ui: &mut Ui, text: &str, search: &str) {
    let matches = search.is_empty() || text.to_lowercase().contains(&search.to_lowercase());
    ui.scope(|ui| {
        if !matches {
            ui.set_opacity(0.35);
        }
        let text_color = ui.visuals().text_color();
        let mut job = highlight_job(
            text,
            search,
            text_color,
            ui.visuals().selection.bg_fill,
            ui.visuals().selection.stroke.color,
        );
        let style = ui.style().clone();
        let heading_font = style
            .text_styles
            .get(&egui::TextStyle::Heading)
            .cloned()
            .unwrap_or_else(|| egui::FontId::proportional(20.0));
        for section in &mut job.sections {
            section.format.font_id = heading_font.clone();
        }
        ui.add(Label::new(job));
    });
}

pub(crate) fn settings_heading_padded(
    ui: &mut Ui,
    text: &str,
    search: &str,
    label_x: f32,
    spacing: f32,
) {
    if label_x <= 0.0 {
        settings_heading(ui, text, search);
        return;
    }
    let conflict_w = (label_x - spacing).max(0.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = spacing;
        ui.add_space(conflict_w);
        settings_heading(ui, text, search);
    });
}
