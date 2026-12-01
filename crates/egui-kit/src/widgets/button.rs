//! Button wrapper. Forwards to `egui::Button`. Installs a focus-lock
//! filter so arrow keys never move focus off a focused button.

use crate::widgets::common::assert_leaf_context;
use egui::Ui;
use std::ops::Deref;

const FOCUS_BOX_INSET: f32 = 2.0;

pub struct Button<'a> {
    text: egui::WidgetText,
    image: Option<egui::Image<'a>>,
    selected: bool,
    min_size: egui::Vec2,
    frame: bool,
    shortcut_text: Option<egui::WidgetText>,
}

impl<'a> Button<'a> {
    pub fn new(text: impl Into<egui::WidgetText>) -> Self {
        Self {
            text: text.into(),
            image: None,
            selected: false,
            min_size: egui::Vec2::ZERO,
            frame: true,
            shortcut_text: None,
        }
    }

    pub fn image_and_text(image: egui::Image<'a>, text: impl Into<egui::WidgetText>) -> Self {
        Self {
            text: text.into(),
            image: Some(image),
            selected: false,
            min_size: egui::Vec2::ZERO,
            frame: true,
            shortcut_text: None,
        }
    }

    pub fn image(image: egui::Image<'a>) -> Self {
        Self {
            text: egui::WidgetText::default(),
            image: Some(image),
            selected: false,
            min_size: egui::Vec2::ZERO,
            frame: true,
            shortcut_text: None,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn min_size(mut self, size: egui::Vec2) -> Self {
        self.min_size = size;
        self
    }

    pub fn small(self) -> Self {
        self
    }

    pub fn frame(mut self, frame: bool) -> Self {
        self.frame = frame;
        self
    }

    pub fn shortcut_text(mut self, text: impl Into<egui::WidgetText>) -> Self {
        self.shortcut_text = Some(text.into());
        self
    }
}

impl egui::Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        assert_leaf_context(ui);
        let min_h = ui.spacing().interact_size.y;
        let effective_min = egui::vec2(self.min_size.x, min_h.max(self.min_size.y));
        let plain_text = self.image.is_none() && self.shortcut_text.is_none();
        let plain_label = if plain_text {
            self.text.text().to_owned()
        } else {
            String::new()
        };

        let mut inner = if let Some(img) = self.image {
            if self.text.text().is_empty() {
                egui::Button::image(img)
            } else {
                egui::Button::image_and_text(img, self.text)
            }
        } else {
            egui::Button::new(self.text)
        };
        inner = inner
            .selected(self.selected)
            .min_size(effective_min)
            .frame(self.frame);
        if let Some(st) = self.shortcut_text {
            inner = inner.shortcut_text(st);
        }

        // This egui version has no `widgets.focused` style. A focused
        // built-in button is painted using the `hovered` visuals. When
        // focus is keyboard-driven and the pointer is not hovering,
        // temporarily make hovered visuals equal inactive visuals so
        // focus does not tint the whole button background.
        //
        // We avoid `Button::id`/`id_salt` because this egui version
        // does not expose those methods.
        // egui paints a focused button with the `hovered` visuals even
        // when the pointer is elsewhere. For plain text buttons we can
        // predict the rect before painting and only suppress that fill
        // when the pointer is truly outside the button. Image/shortcut
        // buttons fall back to the pointer-in-window check.
        let pointer_on_button = if plain_text {
            let width = button_min_width(ui, plain_label.as_str()).max(effective_min.x);
            let rect = egui::Rect::from_min_size(
                ui.next_widget_position(),
                egui::vec2(width, effective_min.y),
            );
            ui.rect_contains_pointer(rect)
        } else {
            ui.ctx().pointer_hover_pos().is_some()
        };
        let focused = ui.memory(|m| m.focused().is_some());
        let pointer_down = ui.input(|i| i.pointer.primary_down());
        let suppress_hover_fill = focused && !pointer_on_button;
        let suppress_active_fill = focused && !pointer_down;

        let old_widgets = if suppress_hover_fill || suppress_active_fill {
            let widgets = ui.visuals().widgets.clone();
            let inactive = widgets.inactive;
            if suppress_hover_fill {
                ui.visuals_mut().widgets.hovered = inactive;
            }
            // A focused widget uses the `active` visuals in egui 0.37.
            // Suppress that fill too; the focus box is painted below.
            if suppress_active_fill {
                ui.visuals_mut().widgets.active = inactive;
            }
            Some(widgets)
        } else {
            None
        };

        let response = ui.add(inner);

        if let Some(widgets) = old_widgets {
            ui.visuals_mut().widgets.hovered = widgets.hovered;
            ui.visuals_mut().widgets.active = widgets.active;
        }

        // Win32-style focus: focus follows pointer-down, not successful
        // click release. If the user presses on the button and releases
        // outside, egui will not emit `clicked()`, but focus still moves.
        focus_on_pointer_down(ui, &response);

        lock_arrows(ui, response.id);

        if response.enabled() && response.has_focus() {
            let corner = ui.visuals().widgets.inactive.corner_radius;
            paint_focus_box(ui, response.rect, corner);
        }

        response
    }
}

/// Move keyboard focus to `resp` when the primary pointer button is
/// pressed on it. Release behavior is left to egui.
pub fn focus_on_pointer_down(ui: &egui::Ui, resp: &egui::Response) {
    let primary_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary));
    if primary_down && resp.is_pointer_button_down_on() {
        resp.request_focus();
    }
}

/// Paint a focus rectangle slightly inside the widget rect.
///
/// This matches the Win32-ish focus boxes used by the custom controls:
/// the outline is not drawn outside the button, but inside it with a
/// small margin.
pub fn paint_focus_box(ui: &egui::Ui, rect: egui::Rect, corner_radius: egui::CornerRadius) {
    let focus_rect = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + FOCUS_BOX_INSET, rect.min.y + FOCUS_BOX_INSET),
        egui::pos2(rect.max.x - FOCUS_BOX_INSET, rect.max.y - FOCUS_BOX_INSET),
    );

    if focus_rect.width() <= 0.0 || focus_rect.height() <= 0.0 {
        return;
    }

    ui.painter().rect_stroke(
        focus_rect,
        corner_radius,
        egui::Stroke::new(1.0, ui.visuals().selection.bg_fill),
        egui::StrokeKind::Inside,
    );
}

/// Response wrapper for custom-painted controls.
///
/// egui does not allow setting `Response::clicked()` from outside, so
/// custom widgets return this wrapper when they want Enter/Space to
/// count as activation.
pub struct ActivatedResponse {
    response: egui::Response,
    activated: bool,
}

#[allow(dead_code)]
impl ActivatedResponse {
    pub fn new(response: egui::Response, activated: bool) -> Self {
        Self {
            response,
            activated,
        }
    }

    pub fn clicked(&self) -> bool {
        self.response.clicked() || self.activated
    }

    pub fn changed(&self) -> bool {
        self.response.changed() || self.activated
    }

    pub fn activated(&self) -> bool {
        self.activated
    }

    pub fn response(&self) -> &egui::Response {
        &self.response
    }

    pub fn on_hover_text(mut self, text: impl Into<egui::WidgetText>) -> Self {
        self.response = self.response.on_hover_text(text);
        self
    }

    pub fn on_disabled_hover_text(mut self, text: impl Into<egui::WidgetText>) -> Self {
        self.response = self.response.on_disabled_hover_text(text);
        self
    }
}

impl Deref for ActivatedResponse {
    type Target = egui::Response;

    fn deref(&self) -> &Self::Target {
        &self.response
    }
}

/// Return true when Enter/Space activates a focused custom control.
///
/// This is intentionally only for custom-painted controls. Built-in egui
/// buttons/checkboxes handle keyboard activation themselves.
pub fn activate_focused_on_keyboard(ui: &egui::Ui, response: &egui::Response) -> bool {
    if !response.enabled() || !response.has_focus() {
        return false;
    }

    let (enter, space) = ui.input(|i| {
        let no_mods = i.modifiers == egui::Modifiers::NONE;
        (
            no_mods && i.key_pressed(egui::Key::Enter),
            no_mods && i.key_pressed(egui::Key::Space),
        )
    });

    if !enter && !space {
        return false;
    }

    ui.input_mut(|i| {
        if enter {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        }
        if space {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
        }
    });

    true
}

/// Arrow keys are for the widget, not for moving focus.
pub fn lock_arrows(ui: &mut Ui, id: egui::Id) {
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
    });
}

pub fn button(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(Button::new(text))
}

pub fn small_button(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(Button::new(text))
}

pub fn button_min_width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_w = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, egui::Color32::WHITE)
        .size()
        .x;
    let btn_padding = ui.spacing().button_padding.x * 2.0;
    let min_w = ui.spacing().interact_size.x;
    (text_w + btn_padding).max(min_w)
}

pub fn right_aligned_button_row(ui: &mut Ui, labels: &[&str]) -> Option<usize> {
    if labels.is_empty() {
        return None;
    }

    let widths: Vec<f32> = labels.iter().map(|s| button_min_width(ui, s)).collect();
    let spacing = ui.spacing().item_spacing.x;
    let total_w: f32 =
        widths.iter().sum::<f32>() + spacing * (labels.len().saturating_sub(1) as f32);
    let spacer = (ui.available_width() - total_w).max(0.0);

    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.add_space(spacer);
        for (i, label) in labels.iter().enumerate() {
            if button(ui, *label).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

pub fn right_aligned_group<R>(
    ui: &mut Ui,
    content_w: f32,
    add_widgets: impl FnOnce(&mut Ui) -> R,
) -> R {
    let avail = ui.available_width();
    let leading = (avail - content_w).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(leading);
        add_widgets(ui)
    })
    .inner
}
