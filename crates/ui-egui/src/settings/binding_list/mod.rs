//! Shared binding-list widget for the Shortcuts and Input tabs.

mod capture;
mod state;

use crate::icons;
use crate::settings::common::highlight_job;
use crate::settings::info::OptionMeta;
use crate::widgets::{chip, Button, Label};
use app_config::{KeyCombo, Translations};
use egui::Ui;
use egui_lucide::Lucide;

use capture::CaptureResult;
use retro_frontend::input::binding::types::{CaptureTarget, MAX_BINDINGS_PER_ROW};
use state::{capture_slot, pending_slot, CaptureState, PendingCombo};

pub(crate) use retro_frontend::input::binding::types::{BindingChange, BindingKind, BindingRow};
pub(crate) use state::{cancel_active_capture, is_capturing};

pub(crate) const RESET_W: f32 = 60.0;
pub(crate) const ROW_H: f32 = 26.0;
pub(crate) const ROW_CONFLICT_W: f32 = 20.0;
pub(crate) const ROW_SPACING: f32 = 4.0;
pub(crate) const ROW_LABEL_X: f32 = ROW_CONFLICT_W + ROW_SPACING;
const SHORTCUT_KEYS_W: f32 = 320.0;
const SPACING: f32 = 4.0;
const LABEL_PADDING: f32 = 12.0;
const LABEL_MIN_W: f32 = 120.0;
const ADD_BTN_W: f32 = ROW_H;
const ICON_PX: f32 = 16.0;

pub(super) fn format_keys(keys: &[KeyCombo]) -> String {
    if keys.is_empty() {
        "(none)".to_string()
    } else {
        keys.iter()
            .map(|k| k.label())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn format_binding_defaults(row: &BindingRow) -> String {
    let mut parts: Vec<String> = row.default_keys.iter().map(|k| k.label()).collect();
    parts.extend(row.default_buttons.iter().cloned());
    if parts.is_empty() {
        "(none)".to_string()
    } else {
        parts.join(", ")
    }
}

fn measure_label_column(ui: &Ui, rows: &[BindingRow]) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut widest: f32 = 0.0;
    for row in rows {
        let galley =
            ui.painter()
                .layout_no_wrap(row.label.clone(), font.clone(), egui::Color32::WHITE);
        widest = widest.max(galley.size().x);
    }
    (widest + LABEL_PADDING).max(LABEL_MIN_W)
}

#[allow(clippy::too_many_arguments)]
pub fn render_binding_list(
    ui: &mut Ui,
    kind: BindingKind,
    owner: u8,
    rows: &[BindingRow],
    search: &str,
    label_w_override: Option<f32>,
    t: &Translations,
    new_hover: &mut Option<OptionMeta>,
) -> Vec<BindingChange> {
    let had_capture = capture_slot().lock().unwrap().is_some();
    let mut changes = Vec::new();
    let is_pad = matches!(kind, BindingKind::Pad);
    let search_lower = search.to_lowercase();
    let t_reset = t.get_settings("input_reset_row");
    let reset_w = crate::widgets::button_min_width(ui, t_reset).max(RESET_W);
    let t_clear = t.get_settings("input_clear_shortcut");
    let t_add = t.get_settings("input_add_binding");
    let t_max = t.format_settings(
        "input_max_bindings",
        &[("n", &MAX_BINDINGS_PER_ROW.to_string())],
    );

    let label_w = label_w_override.unwrap_or_else(|| measure_label_column(ui, rows));
    let total_w = ui.available_width();
    let panel_w = if is_pad {
        (total_w - ROW_CONFLICT_W - label_w - reset_w - 3.0 * SPACING).max(120.0)
    } else {
        0.0
    };

    for (index, row) in rows.iter().enumerate() {
        let label_matches = search.is_empty() || row.label.to_lowercase().contains(&search_lower);
        let keys_match = search.is_empty()
            || row
                .keys
                .iter()
                .any(|k| k.label().to_lowercase().contains(&search_lower))
            || row
                .buttons
                .iter()
                .any(|b| b.to_lowercase().contains(&search_lower));
        let row_matches = label_matches || keys_match;

        let text_color = ui.visuals().text_color();
        let warning_color =
            crate::theme::warning_color(ui.visuals().panel_fill, ui.visuals().extreme_bg_color);

        ui.scope(|ui| {
            if !row_matches {
                ui.set_opacity(0.35);
            }

            let row_resp = ui
                .horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACING;

                    let conflict_rect = egui::Rect::from_min_size(
                        ui.cursor().min,
                        egui::vec2(ROW_CONFLICT_W, ROW_H),
                    );
                    ui.add_space(ROW_CONFLICT_W);
                    if let Some(conflict) = &row.conflict {
                        ui.painter().text(
                            conflict_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "!",
                            egui::FontId::proportional(18.0),
                            warning_color,
                        );
                        ui.interact(
                            conflict_rect,
                            ui.scope_id().with(("conflict_marker", index)),
                            egui::Sense::hover(),
                        )
                        .on_hover_text(conflict);
                    }

                    ui.allocate_ui_with_layout(
                        egui::vec2(label_w, ROW_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(label_w);
                            ui.add(
                                Label::new(highlight_job(
                                    &row.label,
                                    search,
                                    text_color,
                                    ui.visuals().selection.bg_fill,
                                    ui.visuals().selection.stroke.color,
                                ))
                                .selectable(false),
                            );
                        },
                    );

                    if is_pad {
                        ui.scope(|ui| {
                            ui.set_min_width(panel_w);
                            ui.set_max_width(panel_w);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);

                                for (ki, kc) in row.keys.iter().enumerate() {
                                    let close = chip::render_chip(ui, &kc.label());
                                    if close.clicked() {
                                        let mut new_keys = row.keys.clone();
                                        new_keys.remove(ki);
                                        changes.push(BindingChange::Changed {
                                            index,
                                            keys: Some(new_keys),
                                            buttons: None,
                                        });
                                    }
                                }

                                for (bi, bn) in row.buttons.iter().enumerate() {
                                    let close = chip::render_chip(ui, bn);
                                    if close.clicked() {
                                        let mut new_buttons = row.buttons.clone();
                                        new_buttons.remove(bi);
                                        changes.push(BindingChange::Changed {
                                            index,
                                            keys: None,
                                            buttons: Some(new_buttons),
                                        });
                                    }
                                }

                                let existing_total = row.keys.len() + row.buttons.len();
                                let at_limit = existing_total >= MAX_BINDINGS_PER_ROW;

                                let mut add_resp = ui.add_enabled(
                                    !at_limit,
                                    Button::image(icons::button_icon(Lucide::Plus, ICON_PX))
                                        .min_size(egui::vec2(ADD_BTN_W, ROW_H)),
                                );
                                if at_limit {
                                    add_resp = add_resp.on_disabled_hover_text(&t_max);
                                } else {
                                    add_resp = add_resp.on_hover_text(t_add);
                                }
                                if add_resp.clicked() {
                                    let rx = crate::input::begin_gamepad_capture();
                                    *capture_slot().lock().unwrap() = Some(CaptureState {
                                        target: CaptureTarget::PadAppend { row_index: index },
                                        gamepad_rx: Some(rx),
                                        owner,
                                    });
                                    *pending_slot().lock().unwrap() = None;
                                }
                            });
                        });

                        let can_reset = row.has_changes();
                        if ui
                            .add_enabled(
                                can_reset,
                                Button::new(t_reset).min_size(egui::vec2(reset_w, ROW_H)),
                            )
                            .clicked()
                        {
                            changes.push(BindingChange::Reset { index });
                        }
                    } else {
                        ui.allocate_ui_with_layout(
                            egui::vec2(SHORTCUT_KEYS_W, ROW_H),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(SHORTCUT_KEYS_W);
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let keys_text = format_keys(&row.keys);
                                if ui
                                    .add_sized(
                                        egui::vec2(SHORTCUT_KEYS_W - 24.0, ROW_H),
                                        Button::new(keys_text),
                                    )
                                    .clicked()
                                {
                                    *capture_slot().lock().unwrap() = Some(CaptureState {
                                        target: CaptureTarget::Shortcut { row_index: index },
                                        gamepad_rx: None,
                                        owner,
                                    });
                                    *pending_slot().lock().unwrap() = None;
                                }
                                if !row.keys.is_empty()
                                    && ui
                                        .add(
                                            Button::image(icons::button_icon(Lucide::X, ICON_PX))
                                                .min_size(egui::vec2(ROW_H, ROW_H)),
                                        )
                                        .on_hover_text(t_clear)
                                        .clicked()
                                {
                                    changes.push(BindingChange::Changed {
                                        index,
                                        keys: Some(vec![]),
                                        buttons: None,
                                    });
                                }
                            },
                        );

                        let remaining = ui.available_width();
                        if remaining > reset_w + SPACING {
                            ui.add_space(remaining - reset_w - SPACING);
                        }

                        let can_reset = row.has_changes();
                        if ui
                            .add_enabled(
                                can_reset,
                                Button::new(t_reset).min_size(egui::vec2(reset_w, ROW_H)),
                            )
                            .clicked()
                        {
                            changes.push(BindingChange::Reset { index });
                        }
                    }
                })
                .response;

            if row_resp.contains_pointer() {
                let description = if is_pad {
                    t.format_info("binding_row_desc_pad", &[("label", &row.label)])
                } else {
                    t.get_info("binding_row_desc_shortcut").to_string()
                };
                *new_hover = Some(OptionMeta {
                    label: row.label.clone(),
                    description,
                    default: format_binding_defaults(row),
                });
            }
        });
    }

    let cap_opt = capture_slot().lock().unwrap().take();
    let mut keep = false;

    if let Some(cap) = cap_opt.as_ref() {
        if cap.owner != owner {
            keep = true;
        } else {
            let row_index = cap.target.row_index();

            if row_index >= rows.len() {
                crate::input::cancel_gamepad_capture();
                *pending_slot().lock().unwrap() = None;
            } else {
                let row = &rows[row_index];
                let result = capture::render_capture_overlay(
                    ui.ctx(),
                    cap.target,
                    &row.label,
                    &row.keys,
                    cap.gamepad_rx.as_ref(),
                    t,
                );
                match result {
                    CaptureResult::Waiting => keep = true,
                    CaptureResult::KeyCaptured(combo) => {
                        let change = match cap.target {
                            CaptureTarget::Shortcut { .. } => Some(BindingChange::Changed {
                                index: row_index,
                                keys: Some(vec![combo]),
                                buttons: None,
                            }),
                            CaptureTarget::PadAppend { .. } => {
                                let existing_total =
                                    rows[row_index].keys.len() + rows[row_index].buttons.len();
                                if existing_total >= MAX_BINDINGS_PER_ROW {
                                    None
                                } else {
                                    let mut new_keys = rows[row_index].keys.clone();
                                    if !new_keys.contains(&combo) {
                                        new_keys.push(combo);
                                        Some(BindingChange::Changed {
                                            index: row_index,
                                            keys: Some(new_keys),
                                            buttons: None,
                                        })
                                    } else {
                                        None
                                    }
                                }
                            }
                        };
                        if let Some(c) = change {
                            changes.push(c);
                        }
                        crate::input::cancel_gamepad_capture();
                    }
                    CaptureResult::ButtonCaptured(name) => {
                        let existing_total =
                            rows[row_index].keys.len() + rows[row_index].buttons.len();
                        if existing_total < MAX_BINDINGS_PER_ROW {
                            let mut new_buttons = rows[row_index].buttons.clone();
                            if !new_buttons.iter().any(|b| b == &name) {
                                new_buttons.push(name);
                                changes.push(BindingChange::Changed {
                                    index: row_index,
                                    keys: None,
                                    buttons: Some(new_buttons),
                                });
                            }
                        }
                        crate::input::cancel_gamepad_capture();
                    }
                    CaptureResult::Cancelled => {
                        crate::input::cancel_gamepad_capture();
                    }
                }
            }
        }
    }

    if keep {
        *capture_slot().lock().unwrap() = cap_opt;
    }

    if had_capture || !changes.is_empty() {
        ui.ctx().request_repaint();
    }

    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_keys_empty() {
        assert_eq!(format_keys(&[]), "(none)");
    }

    #[test]
    fn format_keys_multi() {
        let keys = vec![KeyCombo::plain("J"), KeyCombo::plain("U")];
        assert_eq!(format_keys(&keys), "J, U");
    }

    #[test]
    fn has_changes_detects_key_diff() {
        let row = BindingRow {
            id: "a".into(),
            label: "A".into(),
            keys: vec![KeyCombo::plain("J")],
            buttons: vec![],
            default_keys: vec![KeyCombo::plain("K")],
            default_buttons: vec![],
            conflict: None,
        };
        assert!(row.has_changes());
    }

    #[test]
    fn dedupe_existing_key() {
        let existing = [KeyCombo::plain("J"), KeyCombo::plain("U")];
        let combo = KeyCombo::plain("J");
        assert!(existing.contains(&combo));
    }

    #[test]
    fn target_accepts() {
        let shortcut = CaptureTarget::Shortcut { row_index: 0 };
        let append = CaptureTarget::PadAppend { row_index: 0 };
        assert!(shortcut.is_shortcut());
        assert!(!shortcut.accepts_buttons());
        assert!(!append.is_shortcut());
        assert!(append.accepts_buttons());
        assert_eq!(shortcut.row_index(), 0);
        assert_eq!(append.row_index(), 0);
    }

    #[test]
    fn max_bindings_is_five() {
        assert_eq!(MAX_BINDINGS_PER_ROW, 5);
    }
}
