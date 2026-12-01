//! Labeled row: left label + right-aligned widget. Win32 alignment
//! (docs/agents/16-widgets.md).

use crate::widgets::common::highlight_job;
use egui::Ui;

pub struct LabeledRow<'a> {
    label: &'a str,
    search: &'a str,
}

impl<'a> LabeledRow<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { label, search: "" }
    }

    pub fn search(mut self, search: &'a str) -> Self {
        self.search = search;
        self
    }

    pub fn show<F: FnOnce(&mut Ui)>(self, ui: &mut Ui, widget: F) -> egui::Response {
        let LabeledRow { label, search } = self;
        let matches = search.is_empty() || label.to_lowercase().contains(&search.to_lowercase());
        ui.scope(|ui| {
            if !matches {
                ui.set_opacity(0.35);
            }
            let text_color = ui.visuals().text_color();
            ui.horizontal(|ui| {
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
                    widget(ui);
                });
            })
            .response
        })
        .inner
    }
}

pub fn labeled_row<F: FnOnce(&mut Ui)>(ui: &mut Ui, label: &str, widget: F) -> egui::Response {
    LabeledRow::new(label).show(ui, widget)
}
