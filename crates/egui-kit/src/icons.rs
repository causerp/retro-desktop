//! Embedded SVG icons, colored from the active theme palette.

use egui::Color32;
use egui_lucide::Lucide;
use std::cell::Cell;

pub const STROKE: f32 = 1.75;

thread_local! {
    static ICON_COLOR: Cell<Color32> = const { Cell::new(Color32::WHITE) };
}

pub fn set_icon_color(color: Color32) {
    ICON_COLOR.with(|c| c.set(color));
}

fn current_icon_color() -> Color32 {
    ICON_COLOR.with(|c| c.get())
}

pub fn button_icon_stroke(glyph: Lucide, size: f32, stroke: f32) -> egui::Image<'static> {
    glyph
        .size(size)
        .color(current_icon_color())
        .stroke_width(stroke)
        .image()
}

pub fn button_icon(glyph: Lucide, size: f32) -> egui::Image<'static> {
    button_icon_stroke(glyph, size, STROKE)
}
