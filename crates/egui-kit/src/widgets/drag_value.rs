//! `DragValue` wrapper. Forwards to `egui::DragValue` today. Win32
//! target: Up/Down step the value, Enter commits, Esc reverts (§16).

use egui::Ui;

pub struct DragValue<'a> {
    inner: egui::DragValue<'a>,
}

impl<'a> DragValue<'a> {
    pub fn new<Num: egui::emath::Numeric>(value: &'a mut Num) -> Self {
        Self {
            inner: egui::DragValue::new(value),
        }
    }

    pub fn range<N: egui::emath::Numeric>(mut self, range: std::ops::RangeInclusive<N>) -> Self {
        self.inner = self.inner.range(range);
        self
    }

    pub fn speed(mut self, speed: f64) -> Self {
        self.inner = self.inner.speed(speed);
        self
    }

    pub fn suffix(mut self, suffix: impl Into<egui::WidgetText>) -> Self {
        self.inner = self.inner.suffix(suffix);
        self
    }
}

impl egui::Widget for DragValue<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        ui.add(self.inner)
    }
}
