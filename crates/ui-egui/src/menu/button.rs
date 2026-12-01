//! Visual helpers shared by `render_menu_item` and
//! `render_hamburger_button`.

use crate::icons;
use crate::widgets::Button;
use egui_lucide::Lucide;

pub(super) fn menu_button(icon: Lucide, label: &str, shortcut: Option<&str>) -> Button<'static> {
    let btn = Button::image_and_text(icons::button_icon(icon, 16.0), label.to_owned());
    match shortcut {
        Some(s) if !s.is_empty() => btn.shortcut_text(s.to_owned()),
        _ => btn,
    }
}

pub(super) fn toggle_icon(on: bool) -> Lucide {
    if on {
        Lucide::Check
    } else {
        Lucide::Square
    }
}

pub(super) fn header_with_back(ui: &mut egui::Ui, title: &str) -> bool {
    let text_color = ui.visuals().text_color();
    ui.add(Button::image_and_text(
        icons::button_icon(Lucide::ArrowLeft, 16.0),
        egui::RichText::new(title).color(text_color),
    ))
    .clicked()
}
