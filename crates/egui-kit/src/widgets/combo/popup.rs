//! Shared combo popup. Hover reasserts the highlight only when the
//! pointer moved this frame, so arrow keys are not fought by a
//! stationary mouse. Popup width matches the trigger width exactly
//! (`set_width` not `set_min_width`); long labels are ellipsized.
//! Height caps at `max_items` rows and scrolls beyond that.

use super::frame::POPUP_FRAME_OVERHEAD;
use crate::widgets::selectable_table::{ellipsize, EllipsizeStyle};
use egui::{Key, RichText, Sense};

pub enum ComboItem {
    Item {
        value: String,
        label: String,
        tooltip: Option<String>,
    },
    Separator,
    Header(String),
}

impl ComboItem {
    pub fn item(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Item {
            value: value.into(),
            label: label.into(),
            tooltip: None,
        }
    }

    pub fn item_with_tooltip(
        value: impl Into<String>,
        label: impl Into<String>,
        tooltip: impl Into<String>,
    ) -> Self {
        Self::Item {
            value: value.into(),
            label: label.into(),
            tooltip: Some(tooltip.into()),
        }
    }

    pub fn header(label: impl Into<String>) -> Self {
        Self::Header(label.into())
    }
}

#[derive(Clone, Copy, Default)]
pub struct ComboPopupState {
    pub highlight: usize,
    pub was_open: bool,
    pub last_pointer: Option<egui::Pos2>,
}

pub struct ComboPopupResult {
    pub committed: Option<String>,
    pub should_refocus: bool,
}

fn state_id(ui: &egui::Ui, id_salt: &str) -> egui::Id {
    ui.scope_id().with(("combo_popup_state", id_salt))
}

pub fn peek_combo_state(ui: &egui::Ui, id_salt: &str) -> ComboPopupState {
    let id = state_id(ui, id_salt);
    ui.data(|d| d.get_temp::<ComboPopupState>(id))
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
pub fn show_combo_popup(
    ui: &egui::Ui,
    anchor: &egui::Response,
    id_salt: &str,
    items: &[ComboItem],
    current_value: &str,
    trigger_width: f32,
    popup_min_width: f32,
    auto_commit: bool,
    max_items: usize,
    popup_tooltip: bool,
    style: Option<egui::Style>,
) -> ComboPopupResult {
    let ctx = ui.ctx().clone();
    let id = state_id(ui, id_salt);
    let state = ctx
        .data(|d| d.get_temp::<ComboPopupState>(id))
        .unwrap_or_default();

    let pickable: Vec<usize> = items
        .iter()
        .enumerate()
        .filter_map(|(i, it)| matches!(it, ComboItem::Item { .. }).then_some(i))
        .collect();
    if pickable.is_empty() {
        return ComboPopupResult {
            committed: None,
            should_refocus: false,
        };
    }

    let current_pos = pickable
        .iter()
        .position(|&i| {
            matches!(
                &items[i],
                ComboItem::Item { value, .. } if value == current_value
            )
        })
        .unwrap_or(0);
    let mut highlight = if state.was_open {
        state.highlight.min(pickable.len() - 1)
    } else {
        current_pos
    };
    let mut last_pointer = state.last_pointer;

    let mut committed: Option<String> = None;
    let mut should_refocus = false;
    let mut still_open = false;

    let mut popup =
        egui::Popup::menu(anchor).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    if popup_tooltip {
        popup = popup.kind(egui::PopupKind::Tooltip);
    }
    if let Some(style) = style {
        popup = popup.style(style);
    }
    popup.show(|ui| {
        still_open = true;

        if state.was_open {
            if ui.input(|i| i.key_pressed(Key::Tab)) {
                ui.close();
                still_open = false;
                return;
            }

            if ui.input(|i| i.key_pressed(Key::Escape)) {
                should_refocus = true;
                ui.close();
                still_open = false;
                return;
            }

            let arrow_down = ui.input(|i| i.key_pressed(Key::ArrowDown));
            let arrow_up = ui.input(|i| i.key_pressed(Key::ArrowUp));
            if arrow_down {
                highlight = (highlight + 1).min(pickable.len() - 1);
                if auto_commit {
                    if let ComboItem::Item { value, .. } = &items[pickable[highlight]] {
                        committed = Some(value.clone());
                    }
                }
            }
            if arrow_up {
                highlight = highlight.saturating_sub(1);
                if auto_commit {
                    if let ComboItem::Item { value, .. } = &items[pickable[highlight]] {
                        committed = Some(value.clone());
                    }
                }
            }

            if ui.input(|i| i.key_pressed(Key::Enter)) {
                if !auto_commit {
                    if let ComboItem::Item { value, .. } = &items[pickable[highlight]] {
                        committed = Some(value.clone());
                    }
                }
                should_refocus = true;
                ui.close();
                still_open = false;
                return;
            }
        }

        let text_color = ui.visuals().text_color();
        let selection_fill = ui.visuals().selection.bg_fill;
        let selection_text = ui.visuals().selection.stroke.color;
        let row_height = ui.spacing().interact_size.y;
        let font = ui
            .style()
            .text_styles
            .get(&egui::TextStyle::Button)
            .cloned()
            .unwrap_or_else(|| egui::FontId::proportional(14.0));

        // Exact width: popup content width = trigger width (or the
        // explicit popup width if larger). `set_width` (not
        // `set_min_width`) prevents content from growing the popup
        // past the trigger.
        ui.set_width(
            (popup_min_width - POPUP_FRAME_OVERHEAD).max(trigger_width - POPUP_FRAME_OVERHEAD),
        );

        let max_h = row_height * (max_items.max(1) as f32);

        let mut hovered_highlight: Option<usize> = None;
        let mut closed_early = false;

        egui::ScrollArea::vertical()
            .max_height(max_h)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let mut p = 0usize;
                for it in items {
                    match it {
                        ComboItem::Item {
                            value,
                            label,
                            tooltip,
                        } => {
                            let is_hl = p == highlight;
                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), row_height),
                                Sense::click(),
                            );
                            if is_hl {
                                ui.painter().rect_filled(
                                    row_rect,
                                    egui::CornerRadius::same(2),
                                    selection_fill,
                                );
                            }
                            let fg = if is_hl { selection_text } else { text_color };
                            let display = ellipsize(
                                ui.painter(),
                                label,
                                (row_rect.width() - 12.0).max(1.0),
                                &font,
                                EllipsizeStyle::End,
                            );
                            ui.painter().text(
                                egui::pos2(row_rect.left() + 6.0, row_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &display,
                                font.clone(),
                                fg,
                            );
                            if let Some(tt) = tooltip {
                                let _ = row_resp.clone().on_hover_text(tt);
                            }
                            if row_resp.clicked() {
                                committed = Some(value.clone());
                                should_refocus = true;
                                ui.close();
                                closed_early = true;
                                return;
                            }
                            if row_resp.contains_pointer() {
                                hovered_highlight = Some(p);
                            }
                            p += 1;
                        }
                        ComboItem::Separator => {
                            ui.separator();
                        }
                        ComboItem::Header(text) => {
                            ui.label(RichText::new(text).small().weak());
                        }
                    }
                }
            });

        if closed_early {
            still_open = false;
            return;
        }

        let current_ptr = ui.input(|i| i.pointer.latest_pos());
        let mouse_moved = if state.was_open {
            match (last_pointer, current_ptr) {
                (Some(prev), Some(curr)) => (prev - curr).length_sq() > 0.0,
                (None, Some(_)) => true,
                _ => false,
            }
        } else {
            false
        };

        if mouse_moved {
            if let Some(hp) = hovered_highlight {
                if hp != highlight {
                    highlight = hp;
                    if auto_commit {
                        if let ComboItem::Item { value, .. } = &items[pickable[hp]] {
                            committed = Some(value.clone());
                        }
                    }
                }
            }
        }

        if current_ptr.is_some() {
            last_pointer = current_ptr;
        }
    });

    ctx.data_mut(|d| {
        d.insert_temp(
            id,
            ComboPopupState {
                highlight,
                was_open: still_open,
                last_pointer,
            },
        );
    });

    ComboPopupResult {
        committed,
        should_refocus,
    }
}
