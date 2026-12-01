//! Inline group editor opened by right-clicking a save-grid group header.

use super::common::{with_alpha, OsdLayout};
use crate::AppUi;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Stroke, StrokeKind, Vec2};
use egui_lucide::Lucide;
use retro_frontend::session::SessionView;
use retro_frontend::types::SaveListState;
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CreateFocus {
    Name,
    Add,
    Cancel,
}

pub(crate) struct GroupCreateContext {
    pub(super) name: String,
    pub(super) focus: CreateFocus,
    pub(super) focus_rename: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GroupFocus {
    Close,
    Name,
    Delete,
}

pub(crate) struct GroupContext {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) rename: String,
    pub(super) focus: GroupFocus,
    pub(super) focus_rename: bool,
    pub(super) confirm_delete: bool,
    pub(super) confirm_cancel_focus: bool,
    pub(super) pending_delete: bool,
}

impl GroupContext {
    pub(super) fn cycle_focus(&mut self, backwards: bool) {
        self.focus = if backwards {
            match self.focus {
                GroupFocus::Close => GroupFocus::Delete,
                GroupFocus::Name => GroupFocus::Close,
                GroupFocus::Delete => GroupFocus::Name,
            }
        } else {
            match self.focus {
                GroupFocus::Close => GroupFocus::Name,
                GroupFocus::Name => GroupFocus::Delete,
                GroupFocus::Delete => GroupFocus::Close,
            }
        };
        self.focus_rename = self.focus == GroupFocus::Name;
    }

    pub(super) fn text_focus(&self) -> bool {
        self.focus == GroupFocus::Name
    }
}

#[allow(deprecated)]
fn group_text_id() -> egui::Id {
    egui::Id::new("osd_group_name_edit")
}

impl AppUi {
    pub(super) fn open_group_create(&mut self) {
        self.save_context = None;
        self.group_context = None;
        self.group_create = Some(GroupCreateContext {
            name: "New Group".to_string(),
            focus: CreateFocus::Name,
            focus_rename: true,
        });
    }

    pub(super) fn commit_group_create(&mut self, session: &Arc<SessionView>) {
        let Some(create) = self.group_create.take() else {
            return;
        };
        let mut groups = session.save_groups.lock().unwrap();
        let base = if create.name.trim().is_empty() {
            "New Group".to_string()
        } else {
            create.name.trim().to_string()
        };
        let mut name = base.clone();
        let mut n = 2;
        while groups.iter().any(|group| group.name == name) {
            name = format!("{base} {n}");
            n += 1;
        }
        let id = format!(
            "group-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        groups.push(retro_frontend::SaveGroupInfo {
            id: id.clone(),
            name: name.clone(),
        });
        drop(groups);
        self.api.create_group(session.id, id, name);
    }

    pub(super) fn open_group_context(&mut self, id: String, name: String) {
        if id == "general" {
            return;
        }
        self.save_context = None;
        self.group_create = None;
        self.group_context = Some(GroupContext {
            id,
            name: name.clone(),
            rename: name,
            focus: GroupFocus::Name,
            focus_rename: true,
            confirm_delete: false,
            confirm_cancel_focus: false,
            pending_delete: false,
        });
    }

    pub(super) fn render_group_create(&mut self, ctx: &egui::Context, session: &Arc<SessionView>) {
        let Some(mut create) = self.group_create.take() else {
            return;
        };
        let game_rect = self.last_game_rect.unwrap_or_else(|| ctx.content_rect());
        let layout = OsdLayout::from_rect(game_rect);
        let palette = self.osd_palette;
        let t_title = self.translations.get_ui("group_create_title").to_string();
        let t_add = self.translations.get_ui("group_create_add").to_string();
        let t_name_hint = self.translations.get_ui("group_name_hint").to_string();
        let t_cancel = self.translations.get_ui("save_context_cancel").to_string();
        let metrics = super::common::dialog_metrics(game_rect, &layout);
        let panel = metrics.panel;
        self.osd_text_input_active = true;
        let mut close = false;
        let mut add = false;
        let mut edit_rect = panel;
        egui::Area::new(egui::Id::unique("osd_group_create"))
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
                    Color32::from_black_alpha(165),
                );
                ui.painter()
                    .rect_filled(panel, layout.corner, with_alpha(palette.bg, 245));
                ui.painter().rect_stroke(
                    panel,
                    layout.corner,
                    Stroke::new(1.0, palette.separator),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    metrics.title_pos,
                    Align2::LEFT_TOP,
                    &t_title,
                    super::common::title_font(&layout),
                    palette.text,
                );
                let text_rect = Rect::from_min_size(
                    metrics.content.min,
                    Vec2::new(metrics.content.width(), (layout.btn_font * 1.9).max(28.0)),
                );
                edit_rect = edit_rect.union(text_rect);
                let mut name = create.name.clone();
                let text_resp = super::common::text_input_with_hint(
                    ui,
                    text_rect,
                    &mut name,
                    &layout,
                    &palette,
                    &t_name_hint,
                );
                if create.focus_rename {
                    text_resp.request_focus();
                    create.focus_rename = false;
                }
                if create.focus == CreateFocus::Name {
                    text_resp.request_focus();
                }
                if text_resp.clicked() {
                    text_resp.request_focus();
                    create.focus = CreateFocus::Name;
                }
                if text_resp.changed() {
                    create.name = name;
                }
                let bw = metrics.button_w;
                let by = metrics.button_y;
                let add_rect = Rect::from_min_size(
                    egui::pos2(panel.left() + metrics.pad, by),
                    Vec2::new(bw, metrics.button_h),
                );
                let cancel_rect = Rect::from_min_size(
                    egui::pos2(panel.right() - metrics.pad - bw, by),
                    Vec2::new(bw, metrics.button_h),
                );
                edit_rect = edit_rect.union(add_rect).union(cancel_rect);
                if super::common::button_small(
                    ui,
                    add_rect,
                    &layout,
                    &palette,
                    t_add.as_str(),
                    create.focus == CreateFocus::Add,
                )
                .clicked()
                {
                    add = true;
                }
                if super::common::button_small(
                    ui,
                    cancel_rect,
                    &layout,
                    &palette,
                    t_cancel.as_str(),
                    create.focus == CreateFocus::Cancel,
                )
                .clicked()
                {
                    close = true;
                }
            });
        if add {
            self.group_create = Some(create);
            self.commit_group_create(session);
        } else if close {
            self.group_create = None;
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        } else {
            let click = ctx.input(|i| i.pointer.any_click());
            if click {
                let pos = ctx.input(|i| i.pointer.interact_pos());
                if pos.is_some_and(|p| !edit_rect.contains(p)) {
                    self.group_create = None;
                    return;
                }
            }
            self.group_create = Some(create);
        }
    }

    #[allow(deprecated)]
    pub(super) fn render_group_context(&mut self, ctx: &egui::Context, session: &Arc<SessionView>) {
        let Some(mut group) = self.group_context.take() else {
            return;
        };
        if !session.osd_open.load(Ordering::SeqCst) {
            return;
        }
        let game_rect = self.last_game_rect.unwrap_or_else(|| ctx.content_rect());
        let layout = OsdLayout::from_rect(game_rect);
        let palette = self.osd_palette;
        let t_title = self.translations.get_ui("group_context_title").to_string();
        let t_delete = self.translations.get_ui("group_context_delete").to_string();
        let t_close = self.translations.get_ui("save_context_close").to_string();
        let t_name_hint = self.translations.get_ui("group_name_hint").to_string();
        let t_cancel = self.translations.get_ui("save_context_cancel").to_string();
        let t_confirm = self
            .translations
            .get_ui("group_context_delete_confirm")
            .to_string();
        let t_confirm_body = self
            .translations
            .get_ui("group_context_delete_body")
            .to_string();

        if group.confirm_delete {
            let mut cancel = false;
            let metrics = super::common::dialog_metrics(game_rect, &layout);
            let panel = metrics.panel;
            egui::Area::new(egui::Id::unique("osd_group_editor"))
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
                        super::common::title_font(&layout),
                        palette.text,
                    );
                    ui.painter().text(
                        metrics.content.min,
                        Align2::LEFT_TOP,
                        t_confirm_body,
                        FontId::new(layout.bar_font, egui::FontFamily::Name("Bold".into())),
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
                        &layout,
                        &palette,
                        t_delete.as_str(),
                        Lucide::Trash,
                        !group.confirm_cancel_focus,
                    );
                    let no = super::common::button_small(
                        ui,
                        no_rect,
                        &layout,
                        &palette,
                        t_cancel.as_str(),
                        group.confirm_cancel_focus,
                    );
                    let ring = if group.confirm_cancel_focus {
                        no_rect
                    } else {
                        yes_rect
                    };
                    ui.painter().rect_stroke(
                        ring,
                        layout.corner,
                        Stroke::new(1.0, palette.selection),
                        StrokeKind::Inside,
                    );
                    if yes.clicked() {
                        group.pending_delete = true;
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
            if group.pending_delete {
                self.api.delete_group(session.id, group.id.clone());
                if let Ok(mut list) = session.save_list.lock() {
                    if let SaveListState::Ready(cards) = &mut *list {
                        for card in cards.iter_mut() {
                            if card.group_id == group.id {
                                card.group_id = "general".into();
                                card.group_name = "General".into();
                            }
                        }
                    }
                }
                session
                    .save_groups
                    .lock()
                    .unwrap()
                    .retain(|entry| entry.id != group.id);
                self.group_context = None;
                return;
            }
            if cancel {
                group.confirm_delete = false;
                group.confirm_cancel_focus = false;
                self.group_context = Some(group);
            } else {
                self.group_context = Some(group);
            }
            return;
        }

        self.osd_text_input_active = true;
        let mut close = false;
        let mut delete_requested = false;
        let mut rename_dirty = false;
        let metrics = super::common::dialog_metrics(game_rect, &layout);
        let panel = metrics.panel;
        let mut edit_rect = panel;
        egui::Area::new(egui::Id::unique("osd_group_editor"))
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
                    Color32::from_black_alpha(165),
                );
                ui.painter()
                    .rect_filled(panel, layout.corner, with_alpha(palette.bg, 245));
                ui.painter().rect_stroke(
                    panel,
                    layout.corner,
                    Stroke::new(1.0, palette.separator),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    metrics.title_pos,
                    Align2::LEFT_TOP,
                    &t_title,
                    super::common::title_font(&layout),
                    palette.text,
                );

                let text_rect = Rect::from_min_size(
                    metrics.content.min,
                    Vec2::new(metrics.content.width(), (layout.btn_font * 1.9).max(28.0)),
                );
                edit_rect = edit_rect.union(text_rect);
                let mut rename = group.rename.clone();
                let text_id = group_text_id();
                let text_resp = super::common::text_input_with_id_hint(
                    ui,
                    text_rect,
                    &mut rename,
                    &layout,
                    &palette,
                    text_id,
                    &t_name_hint,
                );
                if group.focus_rename {
                    ui.ctx().memory_mut(|m| m.request_focus(text_id));
                    group.focus_rename = false;
                }
                if group.focus == GroupFocus::Name && !text_resp.has_focus() {
                    ui.ctx().memory_mut(|m| m.request_focus(text_id));
                }
                if text_resp.clicked() {
                    text_resp.request_focus();
                    group.focus = GroupFocus::Name;
                }
                if text_resp.has_focus() {
                    group.focus = GroupFocus::Name;
                }
                if text_resp.changed() {
                    group.rename = rename.clone();
                    rename_dirty = true;
                }

                let delete_rect = Rect::from_min_size(
                    egui::pos2(panel.left() + metrics.pad, metrics.button_y),
                    Vec2::new(metrics.button_w, metrics.button_h),
                );
                edit_rect = edit_rect.union(delete_rect);
                let close_rect = Rect::from_min_size(
                    egui::pos2(
                        panel.right() - metrics.pad - metrics.button_w,
                        metrics.button_y,
                    ),
                    Vec2::new(metrics.button_w, metrics.button_h),
                );
                edit_rect = edit_rect.union(close_rect);
                let delete_resp = super::common::icon_button_small(
                    ui,
                    delete_rect,
                    &layout,
                    &palette,
                    t_delete.as_str(),
                    Lucide::Trash,
                    group.focus == GroupFocus::Delete,
                );
                let close_resp = super::common::button_small(
                    ui,
                    close_rect,
                    &layout,
                    &palette,
                    t_close.as_str(),
                    group.focus == GroupFocus::Close,
                );
                if delete_resp.clicked() {
                    group.focus = GroupFocus::Delete;
                    delete_requested = true;
                }
                if close_resp.clicked() {
                    group.focus = GroupFocus::Close;
                    close = true;
                }
            });

        if rename_dirty {
            let name = group.rename.clone();
            if !name.trim().is_empty() {
                self.api
                    .rename_group(session.id, group.id.clone(), name.clone());
                group.name = name.clone();
                if let Ok(mut list) = session.save_list.lock() {
                    if let SaveListState::Ready(cards) = &mut *list {
                        for card in cards.iter_mut() {
                            if card.group_id == group.id {
                                card.group_name = name.clone();
                            }
                        }
                    }
                }
                if let Some(entry) = session
                    .save_groups
                    .lock()
                    .unwrap()
                    .iter_mut()
                    .find(|entry| entry.id == group.id)
                {
                    entry.name = name.clone();
                }
            }
        }
        if delete_requested {
            group.confirm_delete = true;
            group.confirm_cancel_focus = false;
        }

        let pointer_click = ctx.input(|i| i.pointer.any_click());
        if pointer_click {
            let pos = ctx.input(|i| i.pointer.interact_pos());
            if pos.is_some_and(|p| !edit_rect.contains(p)) {
                close = true;
            }
        }
        if close {
            self.group_context = None;
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        } else {
            self.group_context = Some(group);
        }
    }
}
