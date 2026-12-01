//! Label wrapper. Forwards to `egui::Label` today. Win32 target: no
//! tab stop, no focus interaction (§16).

use crate::widgets::common::assert_leaf_context;
use egui::{Sense, TextWrapMode, Ui};

pub struct Label<'a> {
    text: egui::WidgetText,
    wrap: bool,
    wrap_mode: Option<TextWrapMode>,
    truncate: bool,
    selectable: Option<bool>,
    sense: Option<Sense>,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl<'a> Label<'a> {
    pub fn new(text: impl Into<egui::WidgetText>) -> Self {
        Self {
            text: text.into(),
            wrap: false,
            wrap_mode: None,
            truncate: false,
            selectable: None,
            sense: None,
            _marker: std::marker::PhantomData,
        }
    }

    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    pub fn wrap_mode(mut self, mode: TextWrapMode) -> Self {
        self.wrap_mode = Some(mode);
        self
    }

    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }

    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = Some(selectable);
        self
    }

    pub fn sense(mut self, sense: Sense) -> Self {
        self.sense = Some(sense);
        self
    }
}

impl egui::Widget for Label<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        assert_leaf_context(ui);
        let mut inner = egui::Label::new(self.text);
        if self.wrap {
            inner = inner.wrap();
        }
        if let Some(w) = self.wrap_mode {
            inner = inner.wrap_mode(w);
        }
        if self.truncate {
            inner = inner.truncate();
        }
        if let Some(s) = self.selectable {
            inner = inner.selectable(s);
        }
        if let Some(s) = self.sense {
            inner = inner.sense(s);
        }
        ui.add(inner)
    }
}

pub fn label(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(Label::new(text))
}
