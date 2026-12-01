//! Per-cell rendering for the Core Management table.

use super::{CoreRow, CoreStatus};
use crate::settings::common::highlight_job;
use crate::settings::info::OptionMeta;
use crate::theme::warning_color;
use crate::widgets::{checkbox, label, spinner, Checkbox, Label};
use egui::Ui;
use egui_extras::TableRow;

pub(super) fn render_core_row(
    row: &mut TableRow<'_, '_>,
    entry: &CoreRow,
    search: &str,
    new_hover: &mut Option<OptionMeta>,
    pending_toggle: &mut Option<String>,
) {
    // Checkbox
    row.col(|ui| {
        // Center the checkbox in its fixed 36px column and leave room
        // for the focus/selection ring at the left edge.
        ui.add_space(8.0);
        let resp = render_checkbox(ui, entry, pending_toggle);
        if resp.contains_pointer() {
            *new_hover = Some(entry.meta());
        }
    });

    // Name
    row.col(|ui| {
        let color = if entry.missing {
            ui.visuals().weak_text_color()
        } else {
            ui.visuals().text_color()
        };
        let job = highlight_job(
            &entry.display_name,
            search,
            color,
            ui.visuals().selection.bg_fill,
            ui.visuals().selection.stroke.color,
        );
        let resp = ui.add(Label::new(job).truncate());
        if resp.contains_pointer() {
            *new_hover = Some(entry.meta());
        }
    });

    // Systems
    row.col(|ui| {
        let color = if entry.systems == "-" {
            ui.visuals().weak_text_color()
        } else {
            ui.visuals().text_color()
        };
        let resp = ui.add(Label::new(egui::RichText::new(&entry.systems).color(color)).truncate());
        if resp.contains_pointer() {
            *new_hover = Some(entry.meta());
        }
    });

    // Status
    row.col(|ui| {
        let (text, color) = status_label(entry, ui);
        let resp = if text.is_empty() {
            label(ui, "")
        } else {
            label(ui, egui::RichText::new(text).color(color))
        };
        if resp.contains_pointer() {
            *new_hover = Some(entry.meta());
        }
    });
}

fn render_checkbox(
    ui: &mut Ui,
    entry: &CoreRow,
    pending_toggle: &mut Option<String>,
) -> egui::Response {
    match entry.status() {
        CoreStatus::Missing => {
            let mut checked = entry.enabled;
            ui.add_enabled(false, Checkbox::new(&mut checked, ""))
        }
        CoreStatus::Testing => {
            let mut checked = true;
            let resp = ui.add_enabled(false, Checkbox::new(&mut checked, ""));
            spinner(ui);
            resp
        }
        CoreStatus::Failed => {
            let mut checked = false;
            let resp = checkbox(ui, &mut checked, "");
            if resp.clicked() {
                *pending_toggle = Some(entry.stem.clone());
            }
            resp
        }
        CoreStatus::Normal => {
            let mut checked = entry.enabled;
            let resp = checkbox(ui, &mut checked, "");
            if resp.clicked() {
                *pending_toggle = Some(entry.stem.clone());
            }
            resp
        }
    }
}

fn status_label(entry: &CoreRow, ui: &Ui) -> (String, egui::Color32) {
    let weak = ui.visuals().weak_text_color();
    match entry.status() {
        CoreStatus::Missing => ("missing".to_string(), weak),
        CoreStatus::Testing => ("testing…".to_string(), weak),
        CoreStatus::Failed => {
            let warn = warning_color(ui.visuals().panel_fill, ui.visuals().extreme_bg_color);
            ("failed ⚠".to_string(), warn)
        }
        CoreStatus::Normal => (String::new(), ui.visuals().text_color()),
    }
}
