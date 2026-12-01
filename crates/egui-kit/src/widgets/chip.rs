//! Removable chip: label + x box. Width floors at two characters +
//! spacing + close box so short and two-character labels render at the
//! same width.

use crate::widgets::button::{
    activate_focused_on_keyboard, focus_on_pointer_down, lock_arrows, paint_focus_box,
    ActivatedResponse,
};
use egui::Ui;
use egui_lucide::Lucide;

const CHIP_HEIGHT: f32 = 24.0;
const MARGIN_TOP: f32 = 2.0;
const MARGIN_BOTTOM: f32 = 2.0;
const MARGIN_LEFT: f32 = 8.0;
const MARGIN_RIGHT: f32 = 4.0;
const CLOSE_SIZE: f32 = 16.0;
const CHIP_ITEM_SPACING: f32 = 4.0;
const LABEL_FONT_SIZE: f32 = 14.0;
const CLOSE_ICON_SIZE: f32 = 10.0;
const CLOSE_STROKE: f32 = 4.0;

pub fn render_chip(ui: &mut Ui, text: &str) -> ActivatedResponse {
    let font = egui::FontId::monospace(LABEL_FONT_SIZE);
    let two_ch = ui
        .painter()
        .layout_no_wrap("AB".to_string(), font.clone(), egui::Color32::WHITE)
        .size()
        .x;
    let actual = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE)
        .size()
        .x;
    let label_w = two_ch.max(actual);

    let content_w = label_w + CHIP_ITEM_SPACING + CLOSE_SIZE;
    let content_h = CHIP_HEIGHT - MARGIN_TOP - MARGIN_BOTTOM;

    egui::Frame::default()
        .fill(ui.visuals().widgets.inactive.weak_bg_fill)
        .stroke(egui::Stroke::new(
            1.0,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .inner_margin(egui::Margin {
            left: MARGIN_LEFT as i8,
            right: MARGIN_RIGHT as i8,
            top: MARGIN_TOP as i8,
            bottom: MARGIN_BOTTOM as i8,
        })
        .corner_radius(3)
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(content_w, content_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let (label_rect, _) = ui
                        .allocate_exact_size(egui::vec2(label_w, CLOSE_SIZE), egui::Sense::hover());
                    ui.painter().text(
                        egui::pos2(label_rect.left(), label_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        text,
                        font,
                        ui.visuals().widgets.inactive.fg_stroke.color,
                    );

                    ui.add_space(CHIP_ITEM_SPACING);

                    let (close_rect, close_resp) = ui.allocate_exact_size(
                        egui::vec2(CLOSE_SIZE, CLOSE_SIZE),
                        egui::Sense::click(),
                    );

                    // Win32-style focus: focus follows pointer-down.
                    // Releasing outside does not activate, but focus stays.
                    focus_on_pointer_down(ui, &close_resp);
                    lock_arrows(ui, close_resp.id);
                    let keyboard_activated = activate_focused_on_keyboard(ui, &close_resp);

                    let focused = close_resp.has_focus();
                    let pressed = close_resp.is_pointer_button_down_on();
                    let hovered = close_resp.hovered();

                    let widgets = ui.style().visuals.widgets.clone();
                    let visuals = if pressed {
                        &widgets.active
                    } else if hovered {
                        &widgets.hovered
                    } else {
                        &widgets.inactive
                    };

                    let corner = egui::CornerRadius::same(2);
                    let border_stroke =
                        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);

                    let close_bg = if pressed {
                        widgets.active.weak_bg_fill
                    } else if hovered {
                        widgets.hovered.weak_bg_fill
                    } else {
                        widgets.inactive.weak_bg_fill
                    };

                    if pressed || hovered {
                        ui.painter().rect_filled(close_rect, corner, close_bg);
                    }

                    ui.painter().rect_stroke(
                        close_rect,
                        corner,
                        border_stroke,
                        egui::StrokeKind::Inside,
                    );

                    if focused {
                        paint_focus_box(ui, close_rect, corner);
                    }

                    let icon_rect = egui::Rect::from_center_size(
                        close_rect.center(),
                        egui::vec2(CLOSE_ICON_SIZE, CLOSE_ICON_SIZE),
                    );
                    Lucide::X
                        .size(CLOSE_ICON_SIZE)
                        .color(visuals.fg_stroke.color)
                        .stroke_width(CLOSE_STROKE)
                        .image()
                        .paint_at(ui, icon_rect);

                    let close_resp = close_resp.on_hover_text("Remove this binding");
                    ActivatedResponse::new(close_resp, keyboard_activated)
                },
            )
            .inner
        })
        .inner
}
