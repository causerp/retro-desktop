//! Shared geometry and painting for every combo-style widget in the
//! app. All three must be pixel-identical so callers can swap between
//! them without a visual change; only what sits inside `text_rect` and
//! how a pick is committed differ.

use egui::{Sense, Shape, Stroke, StrokeKind, Ui};

/// `Popup::menu` frame overhead (menu_margin + border, per side) that
/// separates the requested outer popup width from the usable inner
/// width.
pub const POPUP_FRAME_OVERHEAD: f32 = 14.0;

pub struct ComboMetrics {
    pub height: f32,
    pub button_padding_x: f32,
    pub icon_width: f32,
    pub icon_width_inner: f32,
}

pub fn combo_metrics(ui: &Ui) -> ComboMetrics {
    let s = ui.spacing();
    ComboMetrics {
        height: s.interact_size.y,
        button_padding_x: s.button_padding.x,
        icon_width: s.icon_width,
        icon_width_inner: s.icon_width_inner,
    }
}

#[derive(Clone, Copy)]
pub struct ComboFrame {
    pub rect: egui::Rect,
    pub content_rect: egui::Rect,
    pub text_rect: egui::Rect,
    pub icon_center: egui::Pos2,
    pub fg_color: egui::Color32,
}

pub fn paint_combo_frame(
    ui: &Ui,
    rect: egui::Rect,
    hovered: bool,
    metrics: &ComboMetrics,
) -> ComboFrame {
    let v = if hovered {
        &ui.visuals().widgets.hovered
    } else {
        &ui.visuals().widgets.inactive
    };
    ui.painter().rect(
        rect,
        v.corner_radius,
        v.weak_bg_fill,
        v.bg_stroke,
        StrokeKind::Inside,
    );
    let content_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + metrics.button_padding_x, rect.top()),
        egui::pos2(rect.right() - metrics.button_padding_x, rect.bottom()),
    );
    let text_rect = egui::Rect::from_min_max(
        content_rect.min,
        egui::pos2(
            content_rect.right() - metrics.icon_width,
            content_rect.bottom(),
        ),
    );
    let icon_center = egui::pos2(
        content_rect.right() - metrics.icon_width / 2.0,
        content_rect.center().y,
    );
    ComboFrame {
        rect,
        content_rect,
        text_rect,
        icon_center,
        fg_color: v.fg_stroke.color,
    }
}

pub fn paint_combo_arrow(ui: &Ui, frame: &ComboFrame, metrics: &ComboMetrics) {
    let cx = frame.icon_center.x;
    let cy = frame.icon_center.y;
    let w = metrics.icon_width_inner;
    ui.painter().add(Shape::convex_polygon(
        vec![
            egui::pos2(cx - w * 0.6, cy - w * 0.3),
            egui::pos2(cx + w * 0.6, cy - w * 0.3),
            egui::pos2(cx, cy + w * 0.5),
        ],
        frame.fg_color,
        Stroke::NONE,
    ));
}

pub fn combo_arrow_response(
    ui: &mut Ui,
    frame: &ComboFrame,
    metrics: &ComboMetrics,
    id_salt: &str,
) -> egui::Response {
    let arrow_hit_rect = egui::Rect::from_min_max(
        egui::pos2(
            frame.content_rect.right() - metrics.icon_width,
            frame.rect.top(),
        ),
        frame.rect.max,
    );
    ui.interact(
        arrow_hit_rect,
        ui.scope_id().with(("arrow", id_salt)),
        Sense::click(),
    )
}
