//! Checkbox wrapper. Empty-text checkboxes painted by the wrapper so
//! the visible box sits at the caller's chosen offset from the widget
//! rect's right edge. Both paths install a focus-lock filter so
//! arrows don't move focus off a focused checkbox.

use crate::widgets::button::{activate_focused_on_keyboard, focus_on_pointer_down, lock_arrows};
use crate::widgets::common::assert_leaf_context;
use egui::Ui;

pub struct Checkbox<'a> {
    checked: &'a mut bool,
    text: egui::WidgetText,
    inset_right: f32,
}

impl<'a> Checkbox<'a> {
    pub fn new(checked: &'a mut bool, text: impl Into<egui::WidgetText>) -> Self {
        Self {
            checked,
            text: text.into(),
            inset_right: 0.0,
        }
    }

    pub fn inset_right(mut self, px: f32) -> Self {
        self.inset_right = px;
        self
    }
}

impl egui::Widget for Checkbox<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        assert_leaf_context(ui);
        let text: egui::WidgetText = self.text;
        if text.text().is_empty() {
            return paint_checkbox_box(ui, self.checked, self.inset_right);
        }

        let resp = ui.add(egui::Checkbox::new(self.checked, text));

        // Win32-style focus: focus follows pointer-down, not successful
        // click release. If the user presses on the checkbox and releases
        // outside, egui will not emit `clicked()`, but focus still moves.
        focus_on_pointer_down(ui, &resp);

        lock_arrows(ui, resp.id);
        resp
    }
}

fn paint_checkbox_box(ui: &mut Ui, checked: &mut bool, inset_right: f32) -> egui::Response {
    let side = ui.spacing().interact_size.y;
    let icon_w = ui.spacing().icon_width;
    let (rect, mut response) =
        ui.allocate_exact_size(egui::vec2(icon_w, side), egui::Sense::click());

    // Focus follows primary pointer-down. The click/toggle behavior is
    // still owned by egui, so releasing outside does not toggle.
    focus_on_pointer_down(ui, &response);

    let keyboard_activated = activate_focused_on_keyboard(ui, &response);
    if response.clicked() || keyboard_activated {
        *checked = !*checked;
        response.mark_changed();
    }

    let widgets = ui.style().visuals.widgets.clone();
    let visuals = if !ui.is_enabled() {
        widgets.noninteractive
    } else if response.is_pointer_button_down_on() {
        widgets.active
    } else if response.hovered() {
        widgets.hovered
    } else {
        widgets.inactive
    };

    let box_rect = egui::Rect::from_min_size(
        egui::pos2(
            rect.right() - icon_w - inset_right,
            rect.center().y - icon_w * 0.5,
        ),
        egui::vec2(icon_w, icon_w),
    );

    ui.painter().rect(
        box_rect,
        visuals.corner_radius,
        visuals.bg_fill,
        visuals.bg_stroke,
        egui::StrokeKind::Inside,
    );

    if *checked {
        let stroke = egui::Stroke::new(2.0, visuals.fg_stroke.color);
        let p1 = egui::pos2(box_rect.left() + icon_w * 0.22, box_rect.center().y);
        let p2 = egui::pos2(
            box_rect.left() + icon_w * 0.42,
            box_rect.bottom() - icon_w * 0.25,
        );
        let p3 = egui::pos2(
            box_rect.right() - icon_w * 0.20,
            box_rect.top() + icon_w * 0.28,
        );
        ui.painter().line_segment([p1, p2], stroke);
        ui.painter().line_segment([p2, p3], stroke);
    }

    if response.has_focus() {
        ui.painter().rect_stroke(
            box_rect.expand(2.0),
            visuals.corner_radius,
            egui::Stroke::new(1.0, ui.visuals().selection.bg_fill),
            egui::StrokeKind::Inside,
        );
    }

    lock_arrows(ui, response.id);
    response
}

pub fn checkbox(
    ui: &mut Ui,
    checked: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    ui.add(Checkbox::new(checked, text))
}
