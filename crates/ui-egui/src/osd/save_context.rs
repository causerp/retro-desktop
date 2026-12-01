//! Inline save-card editor drawn over the OSD grid.
//!
//! The card itself stays in the grid. Everything else is dimmed and a
//! small set of OSD-styled controls is painted on/around the card.

use super::common::{with_alpha, OsdLayout};
use crate::theme::ThemePalette;
use crate::AppUi;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Vec2};
use egui_lucide::Lucide;
use retro_egui_kit::widgets::{ComboBox, ComboItem};
use retro_frontend::session::SessionView;
use retro_frontend::types::SaveListState;
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EditFocus {
    Pin,
    Rename,
    Group,
    Delete,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EditAction {
    TogglePin,
    ConfirmDelete,
    DeleteConfirmed,
}

#[derive(Clone)]
pub(crate) struct SaveContext {
    pub(super) focus: EditFocus,
    pub(super) pending: Option<EditAction>,
    pub(super) index: usize,
    pub(super) file: String,
    pub(super) pinned: bool,
    pub(super) rename: String,
    pub(super) focus_rename: bool,
    pub(super) confirm_delete: bool,
    /// False = Delete is focused, true = Cancel is focused.
    pub(super) confirm_cancel_focus: bool,
    pub(super) group_id: String,
    pub(super) group_name: String,
    pub(super) pending_move: Option<(String, String)>,
}

impl SaveContext {
    pub(super) fn cycle_edit_focus(&mut self, backwards: bool) {
        // Top-to-bottom, left-to-right.
        const ORDER: [EditFocus; 5] = [
            EditFocus::Pin,
            EditFocus::Rename,
            EditFocus::Group,
            EditFocus::Delete,
            EditFocus::Close,
        ];
        let idx = ORDER.iter().position(|f| *f == self.focus).unwrap_or(0);
        let next = if backwards {
            (idx + ORDER.len() - 1) % ORDER.len()
        } else {
            (idx + 1) % ORDER.len()
        };
        self.focus = ORDER[next];
        self.focus_rename = self.focus == EditFocus::Rename;
    }

    pub(super) fn text_focus(&self) -> bool {
        self.focus == EditFocus::Rename
    }
}

impl AppUi {
    pub(super) fn open_save_context(&mut self, session: &Arc<SessionView>, index: usize) {
        let Some(card) = super::grid::card_at(session, index) else {
            return;
        };
        self.osd_last_click = None;
        self.group_context = None;
        self.group_create = None;
        self.save_context = Some(SaveContext {
            focus: EditFocus::Rename,
            pending: None,
            index,
            file: card.file,
            pinned: card.pinned,
            rename: card.name,
            focus_rename: true,
            confirm_delete: false,
            confirm_cancel_focus: false,
            group_id: card.group_id.clone(),
            group_name: card.group_name,
            pending_move: None,
        });
    }

    pub(super) fn render_save_context(&mut self, ctx: &egui::Context, session: &Arc<SessionView>) {
        let Some(mut menu) = self.save_context.take() else {
            return;
        };
        if !session.osd_open.load(Ordering::SeqCst) {
            return;
        }
        let Some(card) = super::grid::card_at(session, menu.index) else {
            self.save_context = Some(menu);
            return;
        };
        let game_rect = self.last_game_rect.unwrap_or_else(|| ctx.content_rect());
        let layout = OsdLayout::from_rect(game_rect);
        let palette = self.osd_palette;
        let t_title = self.translations.get_ui("save_context_title").to_string();
        let t_pinned = self.translations.get_ui("save_context_pinned").to_string();
        let t_name_hint = self
            .translations
            .get_ui("save_context_name_hint")
            .to_string();
        let t_delete = self.translations.get_ui("save_context_delete").to_string();
        let t_confirm = self
            .translations
            .get_ui("save_context_delete_confirm")
            .to_string();
        let t_cancel = self.translations.get_ui("save_context_cancel").to_string();
        let t_close = self.translations.get_ui("save_context_close").to_string();
        let thumb = self
            .save_thumbs
            .get(ctx, &card)
            .map(|thumb| (thumb.texture.clone(), thumb.size));
        let (card_w, card_h) = super::grid::card_size(&layout);
        let base = super::common::dialog_metrics(game_rect, &layout);
        let pad = base.pad;
        let gap = (pad * 0.4).max(6.0);
        let title_h = layout.title_font * 1.35;
        let pin_h = (layout.bar_font * 1.7).max(24.0);
        let text_h = (layout.bar_font * 1.9).max(28.0);
        let group_h = (layout.btn_font * 1.7).max(26.0);
        let button_h = base.button_h;
        let panel = Rect::from_center_size(
            game_rect.center(),
            Vec2::new(
                base.panel.width().max(card_w + pad * 2.0),
                pad * 2.0
                    + title_h
                    + card_h
                    + gap
                    + pin_h
                    + gap
                    + text_h
                    + gap
                    + group_h
                    + gap
                    + button_h
                    + gap,
            ),
        );
        let title_pos = egui::pos2(panel.left() + pad, panel.top() + pad);
        let button_y = panel.bottom() - pad - button_h;
        let content_top = title_pos.y + title_h + gap;
        let content = Rect::from_min_max(
            egui::pos2(panel.left() + pad, content_top),
            egui::pos2(panel.right() - pad, button_y - gap),
        );
        let metrics = super::common::DialogMetrics {
            panel,
            pad,
            title_pos,
            content,
            button_y,
            button_h,
            button_w: (panel.width() - pad * 3.0) * 0.5,
        };

        if menu.confirm_delete {
            self.render_delete_confirmation(
                ctx, &mut menu, game_rect, &layout, &palette, &t_confirm, &t_delete, &t_cancel,
            );
            return;
        }

        self.osd_text_input_active = true;
        let mut close = false;
        let mut rename_dirty = false;
        let mut pin_toggle = false;
        if let Some(action) = menu.pending.take() {
            match action {
                EditAction::TogglePin => pin_toggle = true,
                EditAction::ConfirmDelete => {
                    menu.confirm_delete = true;
                    menu.confirm_cancel_focus = false;
                }
                EditAction::DeleteConfirmed => {
                    self.api.delete_save(session.id, menu.file.clone());
                    if let Ok(mut list) = session.save_list.lock() {
                        if let SaveListState::Ready(cards) = &mut *list {
                            cards.retain(|card| card.file != menu.file);
                        }
                    }
                    return;
                }
            }
        }

        egui::Area::new(egui::Id::unique("osd_save_editor"))
            .order(egui::Order::Tooltip)
            .fixed_pos(game_rect.min)
            .interactable(true)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(game_rect);
                ui.set_max_size(game_rect.size());
                let p = palette;
                ui.painter().rect_filled(
                    game_rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(165),
                );
                ui.painter()
                    .rect_filled(panel, layout.corner, with_alpha(p.bg, 248));
                ui.painter().rect_stroke(
                    panel,
                    layout.corner,
                    Stroke::new(1.0, p.separator),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    metrics.title_pos,
                    Align2::LEFT_TOP,
                    &t_title,
                    super::common::title_font(&layout),
                    p.text,
                );
                let preview = Rect::from_min_size(
                    egui::pos2(
                        metrics.content.center().x - card_w * 0.5,
                        metrics.content.top(),
                    ),
                    Vec2::new(card_w, card_h),
                );
                if let Some((texture, size)) = thumb.as_ref() {
                    let tw = size[0] as f32;
                    let th = size[1] as f32;
                    let scale = (preview.width() / tw).min(preview.height() / th).max(0.0);
                    let draw =
                        Rect::from_center_size(preview.center(), Vec2::new(tw * scale, th * scale));
                    ui.painter().image(
                        texture.id(),
                        draw,
                        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter()
                        .rect_filled(preview, layout.corner, with_alpha(p.panel, 230));
                }
                ui.painter().rect_stroke(
                    preview,
                    layout.corner,
                    Stroke::new(1.0, p.separator),
                    StrokeKind::Inside,
                );
                let overlay_h = (layout.bar_font * 2.2).min(preview.height() * 0.5);
                let overlay = Rect::from_min_max(
                    egui::pos2(preview.left() + 1.0, preview.bottom() - overlay_h),
                    egui::pos2(preview.right() - 1.0, preview.bottom() - 1.0),
                );
                ui.painter()
                    .rect_filled(overlay, egui::CornerRadius::ZERO, with_alpha(p.bg, 220));
                let name_font = FontId::new(layout.bar_font, egui::FontFamily::Name("Bold".into()));
                let display_name = super::grid::truncate_to_width(
                    ui,
                    &card.name,
                    &name_font,
                    (overlay.width() - 8.0).max(1.0),
                );
                let name_y = overlay.center().y - layout.bar_font * 0.35;
                ui.painter().text(
                    egui::pos2(overlay.center().x, name_y),
                    Align2::CENTER_CENTER,
                    display_name,
                    name_font,
                    p.text,
                );
                let date_text = card
                    .timestamp
                    .strip_suffix('Z')
                    .unwrap_or(&card.timestamp)
                    .split_once('.')
                    .map_or_else(|| card.timestamp.clone(), |(whole, _)| whole.to_string())
                    .replace('T', " ");
                ui.painter().text(
                    egui::pos2(
                        overlay.center().x,
                        overlay.bottom() - layout.bar_font * 0.45,
                    ),
                    Align2::CENTER_CENTER,
                    date_text,
                    FontId::new(
                        (layout.bar_font * 0.8).max(10.0),
                        egui::FontFamily::Name("Bold".into()),
                    ),
                    p.text.gamma_multiply(0.75),
                );

                let check_size = (layout.bar_font * 1.2).max(18.0);
                let pin_y = preview.bottom() + gap;
                let check_rect = Rect::from_min_size(
                    egui::pos2(metrics.content.left(), pin_y),
                    Vec2::splat(check_size),
                );
                let pin_label = t_pinned.clone();
                let label_galley = ui.painter().layout_no_wrap(
                    pin_label.clone(),
                    FontId::new(layout.bar_font, egui::FontFamily::Name("Bold".into())),
                    p.text,
                );
                let pin_target = Rect::from_min_max(
                    check_rect.min,
                    egui::pos2(
                        check_rect.right() + 6.0 + label_galley.size().x,
                        check_rect.bottom(),
                    ),
                );
                let pin_resp = ui.interact(
                    pin_target,
                    ui.scope_id().with("save-edit-pin"),
                    Sense::click(),
                );
                let check_fill = if menu.pinned {
                    with_alpha(p.selection, 225)
                } else {
                    with_alpha(p.panel, 220)
                };
                ui.painter()
                    .rect_filled(check_rect, layout.corner, check_fill);
                ui.painter().rect_stroke(
                    check_rect,
                    layout.corner,
                    Stroke::new(1.0, p.separator),
                    StrokeKind::Inside,
                );
                if menu.pinned {
                    paint_icon(ui, check_rect, Lucide::Check, p.text);
                }
                ui.painter().galley(
                    egui::pos2(
                        check_rect.right() + 6.0,
                        check_rect.center().y - label_galley.size().y * 0.5,
                    ),
                    label_galley,
                    p.text,
                );
                if menu.focus == EditFocus::Pin {
                    ui.painter().rect_stroke(
                        pin_target.expand(1.0),
                        layout.corner,
                        Stroke::new(1.0, p.selection),
                        StrokeKind::Inside,
                    );
                }
                if pin_resp.clicked() {
                    menu.focus = EditFocus::Pin;
                    pin_toggle = true;
                }

                let gap = metrics.pad * 0.4;
                let control_w = metrics.content.width();
                let text_h = (layout.bar_font * 1.9).max(28.0);
                let text_rect = Rect::from_min_size(
                    egui::pos2(metrics.content.left(), check_rect.bottom() + gap),
                    Vec2::new(control_w, text_h),
                );
                let mut rename = menu.rename.clone();
                let text_resp = super::common::text_input_with_hint(
                    ui,
                    text_rect,
                    &mut rename,
                    &layout,
                    &p,
                    &t_name_hint,
                );
                if menu.focus_rename {
                    menu.focus_rename = false;
                }
                if menu.focus == EditFocus::Rename {
                    text_resp.request_focus();
                }
                if text_resp.clicked() {
                    text_resp.request_focus();
                    menu.focus = EditFocus::Rename;
                }
                if text_resp.has_focus() {
                    menu.focus = EditFocus::Rename;
                }
                if text_resp.changed() {
                    menu.rename = rename.clone();
                    rename_dirty = true;
                }

                let group_rect = Rect::from_min_size(
                    egui::pos2(metrics.content.left(), text_rect.bottom() + gap),
                    Vec2::new(control_w, (layout.btn_font * 1.7).max(26.0)),
                );
                let groups = session.save_groups.lock().unwrap().clone();
                let items: Vec<ComboItem> = groups
                    .iter()
                    .map(|group| ComboItem::item(group.id.clone(), group.name.clone()))
                    .collect();
                let mut selected_group = None;
                if !items.is_empty() {
                    ui.visuals_mut().override_text_color = None;
                    let combo_style = super::common::style_for_palette(ui.ctx(), &p, &layout);
                    let combo =
                        ui.scope_builder(egui::UiBuilder::new().max_rect(group_rect), |ui| {
                            ComboBox::from_id_salt("osd-save-group-combo")
                                .items(&items)
                                .current(&menu.group_id)
                                .width(control_w)
                                .popup_width(control_w)
                                .popup_tooltip()
                                .style(combo_style)
                                .request_focus(menu.focus == EditFocus::Group)
                                .show(ui)
                        });
                    selected_group = combo.inner;
                }
                if let Some(group_id) = selected_group {
                    if let Some(group) = groups.iter().find(|group| group.id == group_id) {
                        menu.group_id = group.id.clone();
                        menu.group_name = group.name.clone();
                        menu.pending_move = Some((group.id.clone(), group.name.clone()));
                    }
                }

                let delete_rect = Rect::from_min_size(
                    egui::pos2(panel.left() + metrics.pad, metrics.button_y),
                    Vec2::new(metrics.button_w, metrics.button_h),
                );
                let close_rect = Rect::from_min_size(
                    egui::pos2(
                        panel.right() - metrics.pad - metrics.button_w,
                        metrics.button_y,
                    ),
                    Vec2::new(metrics.button_w, metrics.button_h),
                );
                let delete_resp = super::common::icon_button_small(
                    ui,
                    delete_rect,
                    &layout,
                    &p,
                    t_delete.as_str(),
                    Lucide::Trash,
                    menu.focus == EditFocus::Delete,
                );
                let close_resp = super::common::button_small(
                    ui,
                    close_rect,
                    &layout,
                    &p,
                    t_close.as_str(),
                    menu.focus == EditFocus::Close,
                );
                if delete_resp.clicked() {
                    menu.focus = EditFocus::Delete;
                    menu.confirm_delete = true;
                    menu.confirm_cancel_focus = false;
                }
                if close_resp.clicked() {
                    menu.focus = EditFocus::Close;
                    close = true;
                }
            });

        if rename_dirty {
            let name = menu.rename.clone();
            self.api
                .rename_save(session.id, menu.file.clone(), name.clone());
            update_card(&session.save_list, &menu.file, |card| card.name = name);
        }
        if pin_toggle {
            menu.pinned = !menu.pinned;
            let pinned = menu.pinned;
            self.api
                .set_save_pinned(session.id, menu.file.clone(), pinned);
            update_card(&session.save_list, &menu.file, |card| card.pinned = pinned);
        }

        if !close {
            let click = ctx.input(|i| i.pointer.any_click());
            if click {
                let pos = ctx.input(|i| i.pointer.interact_pos());
                if pos.is_some_and(|p| !panel.contains(p)) {
                    close = true;
                }
            }
        }

        if close {
            if let Some((group_id, group_name)) = menu.pending_move.take() {
                self.api
                    .move_save(session.id, menu.file.clone(), group_id, group_name);
                self.request_save_list(session);
            }
            self.save_context = None;
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        } else {
            self.save_context = Some(menu);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_delete_confirmation(
        &mut self,
        ctx: &egui::Context,
        menu: &mut SaveContext,
        game_rect: Rect,
        layout: &OsdLayout,
        palette: &ThemePalette,
        t_confirm: &str,
        t_delete: &str,
        t_cancel: &str,
    ) {
        let mut cancel = false;
        let metrics = super::common::dialog_metrics(game_rect, layout);
        let panel = metrics.panel;
        egui::Area::new(egui::Id::unique("osd_save_editor"))
            .order(egui::Order::Tooltip)
            .fixed_pos(game_rect.min)
            .interactable(true)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(game_rect);
                ui.set_max_size(game_rect.size());
                ui.painter().rect_filled(
                    game_rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(175),
                );
                ui.painter()
                    .rect_filled(panel, layout.corner, with_alpha(palette.bg, 250));
                ui.painter().rect_stroke(
                    panel,
                    layout.corner,
                    Stroke::new(1.0, palette.separator),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    metrics.title_pos,
                    Align2::LEFT_TOP,
                    t_confirm,
                    super::common::title_font(layout),
                    palette.text,
                );
                let bw = metrics.button_w;
                let by = metrics.button_y;
                let button_h = metrics.button_h;
                let yes_rect = Rect::from_min_size(
                    egui::pos2(panel.left() + metrics.pad, by),
                    Vec2::new(bw, button_h),
                );
                let no_rect = Rect::from_min_size(
                    egui::pos2(panel.right() - metrics.pad - bw, by),
                    Vec2::new(bw, button_h),
                );
                let yes = super::common::icon_button_small(
                    ui,
                    yes_rect,
                    layout,
                    palette,
                    t_delete,
                    Lucide::Trash,
                    !menu.confirm_cancel_focus,
                );
                let no = super::common::button_small(
                    ui,
                    no_rect,
                    layout,
                    palette,
                    t_cancel,
                    menu.confirm_cancel_focus,
                );
                if yes.clicked() {
                    menu.pending = Some(EditAction::DeleteConfirmed);
                }
                if no.clicked() {
                    cancel = true;
                }
                let click = ui.ctx().input(|i| i.pointer.any_click());
                if click {
                    let pos = ui.ctx().input(|i| i.pointer.interact_pos());
                    if pos.is_some_and(|p| !panel.contains(p)) {
                        cancel = true;
                    }
                }
            });
        if cancel {
            menu.confirm_delete = false;
            menu.confirm_cancel_focus = false;
        }
        self.save_context = Some(menu.clone());
    }
}

pub(super) fn paint_icon(ui: &egui::Ui, rect: Rect, glyph: Lucide, color: Color32) {
    glyph
        .size(rect.width().min(rect.height()))
        .color(color)
        .stroke_width(1.75)
        .image()
        .paint_at(ui, rect);
}

fn update_card(
    save_list: &std::sync::Mutex<SaveListState>,
    file: &str,
    f: impl FnOnce(&mut retro_frontend::SaveCard),
) {
    if let Ok(mut list) = save_list.lock() {
        if let SaveListState::Ready(cards) = &mut *list {
            if let Some(card) = cards.iter_mut().find(|card| card.file == file) {
                f(card);
            }
        }
    }
}
