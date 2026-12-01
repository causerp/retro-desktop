//! The rebind capture overlay. Handles both shortcut capture (single
//! combo, modifiers allowed) and pad-append capture (single key or
//! gamepad button, modifiers rejected).

use super::{format_keys, pending_slot, CaptureTarget, PendingCombo};
use crate::widgets::Button;
use app_config::{KeyCombo, Translations};
use egui::{Key, Modifiers};
use gilrs::Button as GilrsButton;
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub(super) enum CaptureResult {
    Waiting,
    KeyCaptured(KeyCombo),
    ButtonCaptured(String),
    Cancelled,
}

const CAPTURE_TIMEOUT: Duration = Duration::from_secs(5);

fn combo_from_egui(key: Key, modifiers: Modifiers) -> KeyCombo {
    KeyCombo {
        key: key.name().to_string(),
        ctrl: modifiers.command || modifiers.ctrl,
        shift: modifiers.shift,
        alt: modifiers.alt,
    }
}

fn is_modifier_name(name: &str) -> bool {
    matches!(
        name,
        "Ctrl" | "Shift" | "Alt" | "MacCmd" | "Command" | "Super" | "Win" | "Meta"
    )
}

#[allow(deprecated)]
pub(super) fn render_capture_overlay(
    ctx: &egui::Context,
    target: CaptureTarget,
    row_label: &str,
    current_keys: &[KeyCombo],
    gamepad_rx: Option<&mpsc::Receiver<GilrsButton>>,
    t: &Translations,
) -> CaptureResult {
    let escape_alone = ctx.input(|i| {
        i.modifiers == Modifiers::default()
            && i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    }
                )
            })
    });
    if escape_alone {
        *pending_slot().lock().unwrap() = None;
        return CaptureResult::Cancelled;
    }

    let accept_buttons = target.accepts_buttons();
    let shortcut = target.is_shortcut();

    let mut result = CaptureResult::Waiting;

    let mut new_combo: Option<KeyCombo> = None;
    ctx.input(|i| {
        for event in &i.events {
            if let egui::Event::Key {
                key,
                modifiers,
                pressed: true,
                ..
            } = event
            {
                if is_modifier_name(key.name()) {
                    continue;
                }
                let combo = combo_from_egui(*key, *modifiers);
                if !shortcut && (combo.ctrl || combo.shift || combo.alt) {
                    continue;
                }
                new_combo = Some(combo);
            }
        }
    });
    if let Some(combo) = new_combo {
        *pending_slot().lock().unwrap() = Some(PendingCombo {
            combo,
            started_at: Instant::now(),
        });
    }

    let pending = pending_slot().lock().unwrap().clone();
    if let Some(p) = &pending {
        if p.started_at.elapsed() > CAPTURE_TIMEOUT {
            *pending_slot().lock().unwrap() = None;
            return CaptureResult::Cancelled;
        }
        let all_released =
            ctx.input(|i| i.keys_down.is_empty() && i.modifiers == Modifiers::default());
        if all_released {
            *pending_slot().lock().unwrap() = None;
            result = CaptureResult::KeyCaptured(p.combo.clone());
        }
    }

    if accept_buttons && matches!(result, CaptureResult::Waiting) {
        if let Some(rx) = gamepad_rx {
            match rx.try_recv() {
                Ok(b) => {
                    result = CaptureResult::ButtonCaptured(
                        crate::input::gilrs_button_name(b).to_string(),
                    );
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    result = CaptureResult::Cancelled;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    ctx.request_repaint_after(Duration::from_millis(16));

    let display = match &pending {
        Some(p) => format_keys(std::slice::from_ref(&p.combo)),
        None => {
            if shortcut {
                format_keys(current_keys)
            } else {
                t.get_settings("input_capture_none").to_string()
            }
        }
    };

    let title = match target {
        CaptureTarget::Shortcut { .. } => {
            t.format_settings("input_capture_rebind_title", &[("label", row_label)])
        }
        CaptureTarget::PadAppend { .. } => {
            t.format_settings("input_capture_add_title", &[("label", row_label)])
        }
    };

    let prompt = match target {
        CaptureTarget::Shortcut { .. } => {
            if pending.is_some() {
                t.get_settings("input_capture_release_keys")
            } else {
                t.get_settings("input_capture_press_combo")
            }
        }
        CaptureTarget::PadAppend { .. } => {
            if pending.is_some() {
                t.get_settings("input_capture_release_key")
            } else {
                t.get_settings("input_capture_press_key")
            }
        }
    };

    let hint = match target {
        CaptureTarget::Shortcut { .. } => t.get_settings("input_capture_shortcut_hint"),
        CaptureTarget::PadAppend { .. } => t.get_settings("input_capture_pad_hint"),
    };

    let style = ctx.style_of(ctx.theme());
    let heading_font = style
        .text_styles
        .get(&egui::TextStyle::Heading)
        .cloned()
        .unwrap_or_else(|| egui::FontId::proportional(18.0));
    let body_font = style
        .text_styles
        .get(&egui::TextStyle::Body)
        .cloned()
        .unwrap_or_else(|| egui::FontId::proportional(14.0));
    drop(style);

    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new("binding_capture_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            let _ = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
            ui.painter().rect_filled(
                screen,
                egui::CornerRadius::same(0),
                egui::Color32::from_black_alpha(160),
            );

            let panel_size = egui::vec2(560.0, 220.0);
            let panel_rect = egui::Rect::from_center_size(screen.center(), panel_size);

            ui.painter()
                .rect_filled(panel_rect, 4, ui.visuals().panel_fill);
            ui.painter().rect_stroke(
                panel_rect,
                4,
                egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                egui::StrokeKind::Inside,
            );

            ui.painter().text(
                egui::pos2(panel_rect.center().x, panel_rect.top() + 24.0),
                egui::Align2::CENTER_CENTER,
                title,
                heading_font.clone(),
                ui.visuals().text_color(),
            );
            ui.painter().text(
                egui::pos2(panel_rect.center().x, panel_rect.top() + 62.0),
                egui::Align2::CENTER_CENTER,
                prompt,
                body_font.clone(),
                ui.visuals().weak_text_color(),
            );
            ui.painter().text(
                egui::pos2(panel_rect.center().x, panel_rect.top() + 88.0),
                egui::Align2::CENTER_CENTER,
                t.format_settings("input_capture_pending", &[("combo", &display)]),
                body_font.clone(),
                ui.visuals().text_color(),
            );
            ui.painter().text(
                egui::pos2(panel_rect.center().x, panel_rect.top() + 116.0),
                egui::Align2::CENTER_CENTER,
                hint,
                body_font,
                ui.visuals().weak_text_color(),
            );

            let button_y = panel_rect.bottom() - 44.0;
            let cancel_rect = egui::Rect::from_min_size(
                egui::pos2(panel_rect.center().x - 40.0, button_y),
                egui::vec2(80.0, 28.0),
            );
            if ui
                .put(cancel_rect, Button::new(t.get_ui("cancel")))
                .clicked()
            {
                *pending_slot().lock().unwrap() = None;
                result = CaptureResult::Cancelled;
            }
        });

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_from_egui_plain() {
        let c = combo_from_egui(Key::F11, Modifiers::default());
        assert_eq!(c.key, "F11");
        assert!(!c.ctrl && !c.shift && !c.alt);
    }

    #[test]
    fn combo_from_egui_ctrl() {
        let m = Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::default()
        };
        let c = combo_from_egui(Key::T, m);
        assert_eq!(c.key, "T");
        assert!(c.ctrl);
    }

    #[test]
    fn is_modifier_name_recognizes_common() {
        assert!(is_modifier_name("Ctrl"));
        assert!(is_modifier_name("Shift"));
        assert!(is_modifier_name("Alt"));
        assert!(is_modifier_name("Command"));
        assert!(!is_modifier_name("N"));
        assert!(!is_modifier_name("F11"));
        assert!(!is_modifier_name("Escape"));
    }
}
