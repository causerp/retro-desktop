//! `Slider` wrapper. Forwards to `egui::Slider` today. Win32 target:
//! Left/Right step the value, Enter commits, Esc reverts (§16).

use egui::Ui;

pub struct Slider<'a> {
    inner: egui::Slider<'a>,
}

impl<'a> Slider<'a> {
    pub fn new<Num: egui::emath::Numeric>(
        value: &'a mut Num,
        range: std::ops::RangeInclusive<Num>,
    ) -> Self {
        Self {
            inner: egui::Slider::new(value, range),
        }
    }

    pub fn text(mut self, text: impl Into<egui::WidgetText>) -> Self {
        self.inner = self.inner.text(text);
        self
    }
}

impl egui::Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        ui.add(self.inner)
    }
}
