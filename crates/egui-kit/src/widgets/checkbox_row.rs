//! Checkbox row: label + checkbox, whole row clickable, single tab
//! stop on the checkbox. Win32 alignment (docs/agents/16-widgets.md).

use crate::widgets::checkbox::Checkbox;
use crate::widgets::common::highlight_job;
use egui::Ui;

pub struct CheckboxRow<'a> {
    label: &'a str,
    value: &'a mut bool,
    search: &'a str,
    enabled: bool,
}

impl<'a> CheckboxRow<'a> {
    pub fn new(label: &'a str, value: &'a mut bool) -> Self {
        Self {
            label,
            value,
            search: "",
            enabled: true,
        }
    }

    pub fn search(mut self, search: &'a str) -> Self {
        self.search = search;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> egui::Response {
        let CheckboxRow {
            label,
            value,
            search,
            enabled,
        } = self;
        let matches = search.is_empty() || label.to_lowercase().contains(&search.to_lowercase());
        ui.scope(|ui| {
            if !matches || !enabled {
                ui.set_opacity(0.35);
            }
            if !enabled {
                ui.disable();
            }

            let text_color = ui.visuals().text_color();
            let mut cb_resp_opt: Option<egui::Response> = None;
            let row_resp = ui
                .horizontal(|ui| {
                    ui.add(
                        egui::Label::new(highlight_job(
                            label,
                            search,
                            text_color,
                            ui.visuals().selection.bg_fill,
                            ui.visuals().selection.stroke.color,
                        ))
                        .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // 2 px inset matches the combobox's own right
                        // margin so the box lines up with combos in
                        // rows above.
                        let resp = ui.add(Checkbox::new(value, "").inset_right(2.0));
                        cb_resp_opt = Some(resp);
                    });
                })
                .response;

            if enabled {
                if let Some(cb_resp) = cb_resp_opt.as_ref() {
                    if cb_resp.clicked() {
                        cb_resp.request_focus();
                    }
                    let clickable_rect = egui::Rect::from_min_max(
                        row_resp.rect.min,
                        egui::pos2(cb_resp.rect.left(), row_resp.rect.bottom()),
                    );
                    let overlay_id = ui.scope_id().with(("checkbox_row", label));
                    let overlay = ui.interact(clickable_rect, overlay_id, egui::Sense::hover());
                    if overlay.contains_pointer() && ui.input(|i| i.pointer.any_click()) {
                        *value = !*value;
                        cb_resp.request_focus();
                    }

                    if cb_resp.has_focus() {
                        let focus_stroke = egui::Stroke::new(1.0, ui.visuals().selection.bg_fill);
                        ui.painter().rect_stroke(
                            row_resp.rect,
                            egui::CornerRadius::same(2),
                            focus_stroke,
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }

            row_resp
        })
        .inner
    }
}

pub fn checkbox_row(ui: &mut Ui, label: &str, value: &mut bool) -> egui::Response {
    CheckboxRow::new(label, value).show(ui)
}
