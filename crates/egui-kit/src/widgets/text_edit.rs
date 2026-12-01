//! `TextEdit` wrapper. Forwards to `egui::TextEdit`. Installs a
//! focus-lock filter so arrows are consumed by the text field for
//! cursor movement instead of moving focus to another widget.

use crate::widgets::button::lock_arrows;
use egui::Ui;

pub struct TextEdit<'t> {
    inner: egui::TextEdit<'t>,
}

impl<'t> TextEdit<'t> {
    pub fn singleline(text: &'t mut dyn egui::TextBuffer) -> Self {
        Self {
            inner: egui::TextEdit::singleline(text).align(egui::Align2::LEFT_CENTER),
        }
    }

    pub fn multiline(text: &'t mut dyn egui::TextBuffer) -> Self {
        Self {
            inner: egui::TextEdit::multiline(text).align(egui::Align2::LEFT_CENTER),
        }
    }

    pub fn hint_text(mut self, hint: impl Into<egui::WidgetText>) -> Self {
        self.inner = self.inner.hint_text(hint);
        self
    }

    pub fn desired_width(mut self, width: f32) -> Self {
        self.inner = self.inner.desired_width(width);
        self
    }

    pub fn frame(mut self, frame: egui::Frame) -> Self {
        self.inner = self.inner.frame(frame);
        self
    }

    pub fn margin(mut self, margin: egui::Margin) -> Self {
        self.inner = self.inner.margin(margin);
        self
    }

    pub fn align(mut self, align2: egui::Align2) -> Self {
        self.inner = self.inner.align(align2);
        self
    }
}

impl egui::Widget for TextEdit<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let response = ui.add(self.inner);
        lock_arrows(ui, response.id);
        response
    }
}

pub fn text_edit_enter_committed(ui: &Ui, resp: &egui::Response) -> bool {
    if !ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.any()) {
        return false;
    }
    ui.ctx()
        .memory(|m| m.has_focus(resp.id) || m.had_focus_last_frame(resp.id))
}
