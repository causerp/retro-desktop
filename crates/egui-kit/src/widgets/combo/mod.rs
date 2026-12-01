//! Combo widgets.

pub mod editable;
pub mod frame;
pub mod popup;

pub use editable::{editable_combo, string_combo, EDITABLE_COMBO_WIDTH};
pub use popup::ComboItem;

use crate::widgets::selectable_table::{ellipsize, EllipsizeStyle};
use egui::Ui;
use frame::{combo_metrics, paint_combo_arrow, paint_combo_frame};
use popup::{peek_combo_state, show_combo_popup};

pub const DEFAULT_MAX_ITEMS: usize = 10;

pub struct ComboBox<'a> {
    id_salt: &'a str,
    label: Option<egui::WidgetText>,
    width: Option<f32>,
    height: Option<f32>,
    selected_text: Option<egui::WidgetText>,
    wrap: Option<bool>,
    close_behavior: Option<egui::PopupCloseBehavior>,
    items: Option<&'a [ComboItem]>,
    current: Option<&'a str>,
    popup_width: Option<f32>,
    auto_commit: bool,
    max_items: usize,
    popup_tooltip: bool,
    style: Option<egui::Style>,
    request_focus: bool,
}

impl<'a> ComboBox<'a> {
    pub fn new(id_salt: &'a str, label: impl Into<egui::WidgetText>) -> Self {
        let mut cb = Self::from_id_salt(id_salt);
        cb.label = Some(label.into());
        cb
    }

    pub fn from_id_salt(id_salt: &'a str) -> Self {
        Self {
            id_salt,
            label: None,
            width: None,
            height: None,
            selected_text: None,
            wrap: None,
            close_behavior: None,
            items: None,
            current: None,
            popup_width: None,
            auto_commit: false,
            max_items: DEFAULT_MAX_ITEMS,
            popup_tooltip: false,
            style: None,
            request_focus: false,
        }
    }

    pub fn from_label(label: &'a str) -> Self {
        Self::from_id_salt(label)
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn selected_text(mut self, text: impl Into<egui::WidgetText>) -> Self {
        self.selected_text = Some(text.into());
        self
    }

    pub fn wrap(mut self) -> Self {
        self.wrap = Some(true);
        self
    }

    pub fn truncate(mut self) -> Self {
        self.wrap = Some(false);
        self
    }

    pub fn close_behavior(mut self, cb: egui::PopupCloseBehavior) -> Self {
        self.close_behavior = Some(cb);
        self
    }

    pub fn items(mut self, items: &'a [ComboItem]) -> Self {
        self.items = Some(items);
        self
    }

    pub fn current(mut self, current: &'a str) -> Self {
        self.current = Some(current);
        self
    }

    pub fn popup_width(mut self, w: f32) -> Self {
        self.popup_width = Some(w);
        self
    }

    pub fn auto_commit(mut self) -> Self {
        self.auto_commit = true;
        self
    }

    pub fn popup_tooltip(mut self) -> Self {
        self.popup_tooltip = true;
        self
    }

    pub fn style(mut self, style: egui::Style) -> Self {
        self.style = Some(style);
        self
    }

    pub fn request_focus(mut self, request: bool) -> Self {
        self.request_focus = request;
        self
    }

    pub fn max_items(mut self, n: usize) -> Self {
        self.max_items = n;
        self
    }

    pub fn show_ui<R>(
        self,
        ui: &mut Ui,
        menu_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<Option<R>> {
        let mut ecb = if let Some(lbl) = self.label {
            egui::ComboBox::new(self.id_salt, lbl)
        } else {
            egui::ComboBox::from_id_salt(self.id_salt)
        };
        if let Some(w) = self.width {
            ecb = ecb.width(w);
        }
        if let Some(h) = self.height {
            ecb = ecb.height(h);
        }
        if let Some(st) = self.selected_text {
            ecb = ecb.selected_text(st);
        }
        if let Some(wrap) = self.wrap {
            ecb = if wrap { ecb.wrap() } else { ecb.truncate() };
        }
        if let Some(cb) = self.close_behavior {
            ecb = ecb.close_behavior(cb);
        }
        ecb.show_ui(ui, menu_contents)
    }

    pub fn show(self, ui: &mut Ui) -> Option<String> {
        let id_salt = self.id_salt;
        let items = self.items.unwrap_or(&[]);
        let current_value = self.current.unwrap_or("");
        let width = self.width.unwrap_or_else(|| ui.spacing().combo_width);
        let popup_width = self.popup_width.unwrap_or(width);
        let auto_commit = self.auto_commit;
        let max_items = self.max_items;
        let popup_tooltip = self.popup_tooltip;
        let style = self.style;
        let request_focus = self.request_focus;

        let current_label = items
            .iter()
            .find_map(|it| match it {
                ComboItem::Item { value, label, .. } if value == current_value => {
                    Some(label.as_str())
                }
                _ => None,
            })
            .unwrap_or(current_value);

        let was_open = peek_combo_state(ui, id_salt).was_open;
        let previous_style = style.as_ref().map(|_| ui.style().clone());
        if let Some(style) = &style {
            *ui.style_mut() = style.clone();
        }

        let metrics = combo_metrics(ui);
        // Stable id: the trigger is a focusable widget that lives in
        // the tab chain. An auto-generated id drifts when the widget
        // allocation count around it varies, causing `has_focus()` to
        // silently miss every frame. Stable id also lets
        // `had_focus_last_frame` reflect the true prior-frame state.
        let trigger_id = ui.make_persistent_id(("combo_trigger", id_salt));
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(width, metrics.height), egui::Sense::hover());
        let trigger_resp = ui.interact(rect, trigger_id, egui::Sense::click());
        if request_focus {
            ui.ctx().memory_mut(|m| m.request_focus(trigger_id));
        }

        // Lock ArrowUp/ArrowDown to this widget while focused. Without
        // this, egui's focus-navigation pass (which runs at frame start,
        // before any widget renders) treats the arrows as focus-movement
        // keys and moves focus off the combobox before our handler can
        // react. `consume_key` during rendering is too late — the filter
        // is consulted by the input pass, not by widget code.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                trigger_id,
                egui::EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        let frame = paint_combo_frame(ui, rect, trigger_resp.contains_pointer(), &metrics);

        let font = ui
            .style()
            .text_styles
            .get(&egui::TextStyle::Button)
            .cloned()
            .unwrap_or_else(|| egui::FontId::proportional(14.0));
        let display = ellipsize(
            ui.painter(),
            current_label,
            frame.text_rect.width(),
            &font,
            EllipsizeStyle::End,
        );
        ui.painter().with_clip_rect(frame.text_rect).text(
            egui::pos2(frame.text_rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            &display,
            font,
            frame.fg_color,
        );
        if display != current_label {
            let _ = trigger_resp.clone().on_hover_text(current_label);
        }
        paint_combo_arrow(ui, &frame, &metrics);

        if trigger_resp.has_focus() {
            ui.painter().rect_stroke(
                rect,
                ui.visuals().widgets.inactive.corner_radius,
                egui::Stroke::new(1.0, ui.visuals().selection.bg_fill),
                egui::StrokeKind::Inside,
            );
        }

        if trigger_resp.clicked() {
            ui.ctx().memory_mut(|m| m.request_focus(trigger_resp.id));
        }

        let mut result: Option<String> = None;

        // Closed-popup arrow cycle: fires for any focused combobox
        // regardless of `auto_commit`. `had_focus_last_frame` covers
        // the case where egui's own input handling moved focus off us
        // earlier this frame (arrow-key focus navigation in some
        // configurations). We consume the key and reclaim focus so
        // nothing else reacts to the same event.
        if !was_open {
            let now_focused = trigger_resp.has_focus();
            let had_last = ui.ctx().memory(|m| m.had_focus_last_frame(trigger_id));
            if now_focused || had_last {
                let down = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                let up = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                if down || up {
                    ui.input_mut(|i| {
                        if down {
                            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
                        }
                        if up {
                            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
                        }
                    });
                    ui.ctx().memory_mut(|m| m.request_focus(trigger_id));

                    let pickable: Vec<usize> = items
                        .iter()
                        .enumerate()
                        .filter_map(|(i, it)| matches!(it, ComboItem::Item { .. }).then_some(i))
                        .collect();
                    if !pickable.is_empty() {
                        let current_pos = pickable
                            .iter()
                            .position(|&i| {
                                matches!(
                                    &items[i],
                                    ComboItem::Item { value, .. } if value == current_value
                                )
                            })
                            .unwrap_or(0);
                        let next_pos = if down {
                            (current_pos + 1).min(pickable.len() - 1)
                        } else {
                            current_pos.saturating_sub(1)
                        };
                        if let Some(&idx) = pickable.get(next_pos) {
                            if let ComboItem::Item { value, .. } = &items[idx] {
                                result = Some(value.clone());
                            }
                        }
                    }
                }
            }
        }

        let popup = show_combo_popup(
            ui,
            &trigger_resp,
            id_salt,
            items,
            current_value,
            width,
            popup_width,
            auto_commit,
            max_items,
            popup_tooltip,
            style,
        );
        if popup.committed.is_some() {
            result = popup.committed;
        }
        if popup.should_refocus {
            ui.ctx().memory_mut(|m| m.request_focus(trigger_resp.id));
        }
        if let Some(previous) = previous_style {
            *ui.style_mut() = (*previous).clone();
        }

        result
    }
}

pub fn select_combo(
    ui: &mut Ui,
    id_salt: &str,
    current_value: &str,
    items: &[ComboItem],
    width: f32,
    popup_width: f32,
    auto_commit: bool,
) -> Option<String> {
    let mut cb = ComboBox::from_id_salt(id_salt)
        .items(items)
        .current(current_value)
        .width(width)
        .popup_width(popup_width);
    if auto_commit {
        cb = cb.auto_commit();
    }
    cb.show(ui)
}
