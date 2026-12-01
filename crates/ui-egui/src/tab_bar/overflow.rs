//! Pure functions for tab bar scrolling interactions.

use super::TabBarState;
use super::SCROLL_MARGIN;

pub(super) fn handle_wheel(
    state: &mut TabBarState,
    ctx: &egui::Context,
    strip_rect: egui::Rect,
    stride: f32,
    max_scroll: f32,
    enabled: bool,
) {
    if !enabled {
        state.wheel_accum = 0.0;
        return;
    }

    let hovering = ctx
        .pointer_hover_pos()
        .is_some_and(|pos| strip_rect.contains(pos));
    if !hovering {
        state.wheel_accum = 0.0;
        return;
    }

    let mut accum_dx = 0.0;
    ctx.input(|i| {
        for e in &i.raw.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = e {
                let dy_px = match unit {
                    egui::MouseWheelUnit::Line => delta.y * stride,
                    egui::MouseWheelUnit::Point => delta.y,
                    egui::MouseWheelUnit::Page => delta.y * stride * 10.0,
                };
                accum_dx += delta.x - dy_px;
            }
        }
    });
    state.wheel_accum += accum_dx;

    if stride > 0.0 && state.wheel_accum.abs() >= stride * 0.5 {
        let n = (state.wheel_accum / stride).round() as i32;
        if n != 0 {
            state.scroll_x = (state.scroll_x + n as f32 * stride).clamp(0.0, max_scroll);
            state.wheel_accum -= n as f32 * stride;
        }
    }
}

pub(super) fn ensure_active_visible(
    state: &mut TabBarState,
    active_id: u64,
    active_idx: Option<usize>,
    per_tab: f32,
    spacing: f32,
    strip_w: f32,
    max_scroll: f32,
) {
    let previous_id = state.last_active_id;
    let previous_idx = state.last_active_idx;

    state.last_active_id = active_id;
    state.last_active_idx = active_idx;

    if active_id == 0 || previous_id == active_id {
        return;
    }

    let Some(idx) = active_idx else {
        return;
    };

    let tab_left = idx as f32 * (per_tab + spacing);
    let tab_right = tab_left + per_tab;

    let visible_left = state.scroll_x;
    let visible_right = visible_left + strip_w;
    let right_anchor = (strip_w - SCROLL_MARGIN).max(0.0);

    let forward = previous_idx.is_some_and(|prev| idx > prev);
    let backward = previous_idx.is_some_and(|prev| idx < prev);

    if forward {
        // Ctrl+Tab style: active tab's right edge snaps near the + side.
        state.scroll_x = tab_right - right_anchor;
    } else if backward {
        // Ctrl+Alt+Tab style: active tab's left edge snaps near the
        // left scroll-arrow side.
        state.scroll_x = tab_left - SCROLL_MARGIN;
    } else if tab_right > visible_right - SCROLL_MARGIN {
        state.scroll_x = tab_right - right_anchor;
    } else if tab_left < visible_left + SCROLL_MARGIN {
        state.scroll_x = tab_left - SCROLL_MARGIN;
    }

    state.scroll_x = state.scroll_x.clamp(0.0, max_scroll);
}
