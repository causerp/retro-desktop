//! The per-tab render loop and hit-testing.

use crate::theme::ThemePalette;
use crate::widgets::button::{activate_focused_on_keyboard, focus_on_pointer_down, lock_arrows};
use egui_lucide::Lucide;
use retro_frontend::session::SessionView;
use std::sync::Arc;

const TAB_CLOSE_ICON: f32 = 10.0;
const TAB_CLOSE_STROKE: f32 = 4.0;

pub(super) struct TabRenderOutput {
    pub(super) pending_switch: Option<u64>,
    pub(super) pending_close: Option<u64>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_tabs(
    ui: &mut egui::Ui,
    sessions: &[Arc<SessionView>],
    active_id: u64,
    strip_rect: egui::Rect,
    per_tab: f32,
    spacing: f32,
    scroll_x: f32,
    _overflowing: bool,
    palette: ThemePalette,
) -> TabRenderOutput {
    let mut out = TabRenderOutput {
        pending_switch: None,
        pending_close: None,
    };

    let clip = strip_rect.intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(clip);

    for (idx, session) in sessions.iter().enumerate() {
        let tab_left = strip_rect.left() + idx as f32 * (per_tab + spacing) - scroll_x;
        let tab_rect = egui::Rect::from_min_size(
            egui::pos2(tab_left, strip_rect.top()),
            egui::vec2(per_tab, strip_rect.height()),
        );

        if tab_rect.right() <= strip_rect.left() || tab_rect.left() >= strip_rect.right() {
            continue;
        }

        let selected = session.id == active_id;
        let title = session.display_title();
        let crashed = session.shared_state.crashed.lock().unwrap().is_some();
        let display = if crashed {
            format!("! {}", title)
        } else {
            title
        };

        let visible_rect = tab_rect.intersect(strip_rect);

        // Tab switching is click-only. Inactive tab buttons in
        // particular must not enter the Tab focus cycle: they have no
        // visible focus ring and make focus appear to vanish.
        let tab_response = ui.interact(
            visible_rect,
            ui.scope_id().with(("tab", session.id)),
            egui::Sense::CLICK,
        );

        let fill = if selected {
            palette.button
        } else if tab_response.hovered() {
            palette.button_hover
        } else {
            palette.bg
        };
        painter.rect_filled(tab_rect, egui::CornerRadius::same(2), fill);
        if selected {
            painter.rect_stroke(
                tab_rect,
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.0, palette.separator),
                egui::StrokeKind::Inside,
            );
        }
        let tab_text_color = palette.readable_text(fill);

        let close_size = 16.0;
        let close_rect = egui::Rect::from_center_size(
            egui::pos2(
                tab_rect.right() - close_size * 0.5 - 3.0,
                tab_rect.center().y,
            ),
            egui::vec2(close_size, close_size),
        );

        let close_visible = close_rect.intersect(strip_rect);
        let close_sense = if selected {
            egui::Sense::click()
        } else {
            egui::Sense::CLICK
        };
        let close_resp = ui.interact(
            close_visible,
            ui.scope_id().with(("tab_close", session.id)),
            close_sense,
        );

        if selected {
            focus_on_pointer_down(ui, &close_resp);
            lock_arrows(ui, close_resp.id);
        }
        let close_key_activated = selected && activate_focused_on_keyboard(ui, &close_resp);

        let close_focused = close_resp.has_focus();
        let close_pressed = close_resp.is_pointer_button_down_on();

        let corner = egui::CornerRadius::same(2);
        let border_stroke =
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);

        let widgets = ui.style().visuals.widgets.clone();
        let close_visuals = if close_pressed {
            widgets.active
        } else if close_resp.hovered() || close_focused {
            widgets.hovered
        } else {
            widgets.inactive
        };

        let close_bg = close_visuals.weak_bg_fill;
        if close_pressed || close_resp.hovered() || close_focused {
            painter.rect_filled(close_rect, corner, close_bg);
        }
        painter.rect_stroke(close_rect, corner, border_stroke, egui::StrokeKind::Inside);

        if close_focused {
            painter.rect_stroke(
                close_rect.expand(2.0),
                corner,
                egui::Stroke::new(1.0, ui.visuals().selection.bg_fill),
                egui::StrokeKind::Inside,
            );
        }

        let close_text_color = palette.readable_text(close_bg);

        let icon_rect = egui::Rect::from_center_size(
            close_rect.center(),
            egui::vec2(TAB_CLOSE_ICON, TAB_CLOSE_ICON),
        );
        Lucide::X
            .size(TAB_CLOSE_ICON)
            .color(close_text_color)
            .stroke_width(TAB_CLOSE_STROKE)
            .image()
            .paint_at(ui, icon_rect);

        let text_left = tab_rect.left() + 6.0;
        let text_right = close_rect.left() - 4.0;
        let text_width = (text_right - text_left).max(10.0);

        let mut job = egui::text::LayoutJob::default();
        job.append(
            &display,
            0.0,
            egui::text::TextFormat {
                font_id: egui::FontId::proportional(13.0),
                color: tab_text_color,
                ..Default::default()
            },
        );
        job.wrap = egui::text::TextWrapping {
            max_width: text_width,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('\u{2026}'),
        };
        let galley = painter.layout_job(job);
        let galley_size = galley.size();
        painter.galley(
            egui::pos2(text_left, tab_rect.center().y - galley_size.y * 0.5),
            galley,
            tab_text_color,
        );

        if close_resp.clicked() || close_resp.middle_clicked() || close_key_activated {
            out.pending_close = Some(session.id);
        } else if tab_response.clicked() {
            if !selected {
                out.pending_switch = Some(session.id);
            }
        } else if tab_response.middle_clicked() {
            out.pending_close = Some(session.id);
        }
    }

    out
}
