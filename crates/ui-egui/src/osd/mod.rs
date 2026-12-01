//! In-game OSD (pause menu). Opened by ESC while a game is running.

mod close_game;
pub(crate) mod common;
pub(crate) mod grid;
mod group_context;
mod main;
mod save_context;

pub(crate) use group_context::{GroupContext, GroupCreateContext};
pub(crate) use save_context::SaveContext;

/// Small centered themed message used by loading/waiting/resume overlays.
pub(crate) fn render_message(
    ctx: &egui::Context,
    game_rect: egui::Rect,
    text: &str,
    p: &crate::theme::ThemePalette,
) {
    let layout = layout_for(game_rect);
    let font = egui::FontId::new(layout.prompt_font(), egui::FontFamily::Name("Bold".into()));
    let galley = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_string(), font, p.text));
    let bg = egui::Color32::from_rgba_unmultiplied(p.bg.r(), p.bg.g(), p.bg.b(), 210);
    let bg_rect = egui::Rect::from_center_size(
        game_rect.center(),
        galley.size() + layout.prompt_padding() * 2.0,
    );
    egui::Area::new(egui::Id::unique(("osd-message", text)))
        .order(egui::Order::Foreground)
        .fixed_pos(bg_rect.min)
        .interactable(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(game_rect);
            ui.painter()
                .rect_filled(bg_rect, layout.prompt_corner(), bg);
            ui.painter().rect_stroke(
                bg_rect,
                layout.prompt_corner(),
                egui::Stroke::new(1.0, p.separator),
                egui::StrokeKind::Inside,
            );
            ui.painter()
                .galley(bg_rect.center() - galley.size() * 0.5, galley, p.text);
        });
}

/// OSD layout metrics for shared overlays such as the resume prompt.
pub(crate) fn layout_for(rect: egui::Rect) -> OsdLayout {
    OsdLayout::from_rect(rect)
}

use crate::AppUi;
use common::{with_alpha, OsdLayout};
use egui_lucide::Lucide;
use retro_frontend::session::SessionView;
use retro_frontend::types::OsdPage;
use std::sync::atomic::Ordering;
use std::sync::Arc;

enum PageAction {
    None,
    NavigateTo(OsdPage),
    CloseOsd,
    ResetAndClose,
    CloseRomAndClose,
}

fn surrender_text_focus(ctx: &egui::Context) {
    if let Some(id) = ctx.memory(|m| m.focused()) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
}

struct PageRenderResult {
    clicked_item: Option<usize>,
    double_clicked_item: Option<usize>,
    context_item: Option<usize>,
    scroll_to: Option<f32>,
    group_item: Option<(String, String)>,
    new_group_clicked: bool,
}

fn osd_items(page: OsdPage) -> &'static [(&'static str, bool)] {
    match page {
        OsdPage::Main => main::items(),
        OsdPage::CloseGame => close_game::items(),
        OsdPage::LoadState | OsdPage::SaveState => &[],
    }
}

fn osd_page_icon(page: OsdPage) -> Option<Lucide> {
    match page {
        OsdPage::Main => Some(Lucide::Pause),
        OsdPage::CloseGame => Some(Lucide::X),
        OsdPage::LoadState => Some(Lucide::Upload),
        OsdPage::SaveState => Some(Lucide::Save),
    }
}

fn osd_page_title_key(page: OsdPage) -> &'static str {
    match page {
        OsdPage::Main => main::page_title_key(),
        OsdPage::CloseGame => close_game::page_title_key(),
        OsdPage::LoadState | OsdPage::SaveState => grid::title_key(page),
    }
}

fn first_enabled_index(page: OsdPage) -> usize {
    osd_items(page)
        .iter()
        .position(|(_, disabled)| !disabled)
        .unwrap_or(0)
}

fn next_enabled_index(page: OsdPage, from: usize, delta: isize) -> usize {
    let items = osd_items(page);
    let count = items.len();
    if count == 0 {
        return 0;
    }
    let mut idx = from as isize;
    for _ in 0..count {
        idx = (idx + delta).rem_euclid(count as isize);
        if let Some((_, false)) = items.get(idx as usize) {
            return idx as usize;
        }
    }
    from
}

impl AppUi {
    fn finish_save_editor(&mut self, session: &Arc<SessionView>) {
        let Some(context) = self.save_context.take() else {
            return;
        };
        if let Some((group_id, group_name)) = context.pending_move {
            self.api
                .move_save(session.id, context.file, group_id, group_name);
            self.request_save_list(session);
        }
    }

    pub(crate) fn handle_osd_input(
        &mut self,
        ctx: &egui::Context,
        session: &Arc<SessionView>,
    ) -> bool {
        let osd_open = session.osd_open.load(Ordering::SeqCst);
        if !osd_open {
            self.osd_pad_mask = 0;
            let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if esc && self.config.ui.osd_enabled {
                self.open_osd(ctx, session);
                return true;
            }
            return false;
        }

        if self.group_create.is_some() {
            if self.osd_tab {
                let mut leave_text = false;
                if let Some(create) = self.group_create.as_mut() {
                    leave_text = create.focus == crate::osd::group_context::CreateFocus::Name;
                    create.focus = if self.osd_shift_tab {
                        match create.focus {
                            crate::osd::group_context::CreateFocus::Name => {
                                crate::osd::group_context::CreateFocus::Cancel
                            }
                            crate::osd::group_context::CreateFocus::Add => {
                                crate::osd::group_context::CreateFocus::Name
                            }
                            crate::osd::group_context::CreateFocus::Cancel => {
                                crate::osd::group_context::CreateFocus::Add
                            }
                        }
                    } else {
                        match create.focus {
                            crate::osd::group_context::CreateFocus::Name => {
                                crate::osd::group_context::CreateFocus::Add
                            }
                            crate::osd::group_context::CreateFocus::Add => {
                                crate::osd::group_context::CreateFocus::Cancel
                            }
                            crate::osd::group_context::CreateFocus::Cancel => {
                                crate::osd::group_context::CreateFocus::Name
                            }
                        }
                    };
                    create.focus_rename =
                        create.focus == crate::osd::group_context::CreateFocus::Name;
                }
                if leave_text {
                    surrender_text_focus(ctx);
                }
                return true;
            }
            let (esc, enter) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Enter),
                )
            });
            if esc {
                self.group_create = None;
                surrender_text_focus(ctx);
                return true;
            }
            if enter {
                use crate::osd::group_context::CreateFocus;
                let focus = self.group_create.as_ref().map(|create| create.focus);
                match focus {
                    Some(CreateFocus::Name) | Some(CreateFocus::Add) => {
                        self.commit_group_create(session);
                    }
                    Some(CreateFocus::Cancel) => {
                        self.group_create = None;
                        surrender_text_focus(ctx);
                    }
                    None => {}
                }
                return true;
            }
            return true;
        }

        if self.group_context.is_some() {
            if self
                .group_context
                .as_ref()
                .is_some_and(|context| context.confirm_delete)
            {
                let pad = self.osd_dpad_mask(ctx, session);
                let rising = pad & !self.osd_pad_mask;
                self.osd_pad_mask = pad;
                if self.osd_tab {
                    if let Some(context) = self.group_context.as_mut() {
                        context.confirm_cancel_focus = !context.confirm_cancel_focus;
                    }
                    return true;
                }
                let (esc, enter, space, left, right, up, down) = ctx.input(|i| {
                    (
                        i.key_pressed(egui::Key::Escape),
                        i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Space),
                        i.key_pressed(egui::Key::ArrowLeft),
                        i.key_pressed(egui::Key::ArrowRight),
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::ArrowDown),
                    )
                });
                let left = left || (rising & (1 << 6)) != 0;
                let right = right || (rising & (1 << 7)) != 0;
                let up = up || (rising & (1 << 4)) != 0;
                let down = down || (rising & (1 << 5)) != 0;
                if left || up {
                    if let Some(context) = self.group_context.as_mut() {
                        context.confirm_cancel_focus = false;
                    }
                    return true;
                }
                if right || down {
                    if let Some(context) = self.group_context.as_mut() {
                        context.confirm_cancel_focus = true;
                    }
                    return true;
                }
                if esc {
                    if let Some(context) = self.group_context.as_mut() {
                        context.confirm_delete = false;
                        context.confirm_cancel_focus = false;
                    }
                    return true;
                }
                if enter || space {
                    let cancel_focus = self
                        .group_context
                        .as_ref()
                        .is_some_and(|context| context.confirm_cancel_focus);
                    if let Some(context) = self.group_context.as_mut() {
                        if cancel_focus {
                            context.confirm_delete = false;
                            context.confirm_cancel_focus = false;
                        } else {
                            context.pending_delete = true;
                        }
                    }
                    return true;
                }
                return true;
            }
            self.osd_pad_mask = self.osd_dpad_mask(ctx, session);
            if self.osd_tab {
                let mut leave_text = false;
                if let Some(context) = self.group_context.as_mut() {
                    context.cycle_focus(self.osd_shift_tab);
                    leave_text = !context.text_focus();
                }
                if leave_text {
                    surrender_text_focus(ctx);
                }
                return true;
            }
            let (esc, enter) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Enter),
                )
            });
            if esc {
                self.group_context = None;
                surrender_text_focus(ctx);
                return true;
            }
            if enter {
                use crate::osd::group_context::GroupFocus;
                let focus = self.group_context.as_ref().map(|context| context.focus);
                match focus {
                    Some(GroupFocus::Delete) => {
                        if let Some(context) = self.group_context.as_mut() {
                            context.confirm_delete = true;
                            context.confirm_cancel_focus = false;
                        }
                    }
                    Some(GroupFocus::Close) | Some(GroupFocus::Name) => {
                        self.group_context = None;
                        surrender_text_focus(ctx);
                    }
                    None => {}
                }
                return true;
            }
            return true;
        }

        if self.save_context.is_some() {
            if self
                .save_context
                .as_ref()
                .is_some_and(|context| context.confirm_delete)
            {
                let pad = self.osd_dpad_mask(ctx, session);
                let rising = pad & !self.osd_pad_mask;
                self.osd_pad_mask = pad;
                if self.osd_tab {
                    if let Some(context) = self.save_context.as_mut() {
                        context.confirm_cancel_focus = !context.confirm_cancel_focus;
                    }
                    return true;
                }
                let (esc, enter, space, left, right, up, down) = ctx.input(|i| {
                    (
                        i.key_pressed(egui::Key::Escape),
                        i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Space),
                        i.key_pressed(egui::Key::ArrowLeft),
                        i.key_pressed(egui::Key::ArrowRight),
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::ArrowDown),
                    )
                });
                let left = left || (rising & (1 << 6)) != 0;
                let right = right || (rising & (1 << 7)) != 0;
                let up = up || (rising & (1 << 4)) != 0;
                let down = down || (rising & (1 << 5)) != 0;
                if left || up {
                    if let Some(context) = self.save_context.as_mut() {
                        context.confirm_cancel_focus = false;
                    }
                    return true;
                }
                if right || down {
                    if let Some(context) = self.save_context.as_mut() {
                        context.confirm_cancel_focus = true;
                    }
                    return true;
                }
                if esc {
                    if let Some(context) = self.save_context.as_mut() {
                        context.confirm_delete = false;
                        context.confirm_cancel_focus = false;
                    }
                    return true;
                }
                if enter || space {
                    use crate::osd::save_context::EditAction;
                    let cancel_focus = self
                        .save_context
                        .as_ref()
                        .is_some_and(|context| context.confirm_cancel_focus);
                    if let Some(context) = self.save_context.as_mut() {
                        if cancel_focus {
                            context.confirm_delete = false;
                            context.confirm_cancel_focus = false;
                        } else {
                            context.pending = Some(EditAction::DeleteConfirmed);
                        }
                    }
                    return true;
                }
                return true;
            }
            self.osd_pad_mask = self.osd_dpad_mask(ctx, session);
            if self.osd_tab {
                let backwards = self.osd_shift_tab;
                let mut leave_text = false;
                if let Some(context) = self.save_context.as_mut() {
                    context.cycle_edit_focus(backwards);
                    leave_text = !context.text_focus();
                }
                if leave_text {
                    surrender_text_focus(ctx);
                }
                return true;
            }
            // The editor owns keyboard input while it is open. Enter
            // activates the focused control (or closes from the text
            // field); Space toggles the pinned checkbox.
            let (esc, enter, space) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Space),
                )
            });
            if esc {
                self.finish_save_editor(session);
                surrender_text_focus(ctx);
                return true;
            }
            if enter || space {
                use crate::osd::save_context::EditAction;
                use crate::osd::save_context::EditFocus;
                let focus = self.save_context.as_ref().map(|c| c.focus);
                match (focus, enter, space) {
                    (Some(EditFocus::Pin), _, _) if enter || space => {
                        if let Some(context) = self.save_context.as_mut() {
                            context.pending = Some(EditAction::TogglePin);
                        }
                        if space {
                            ctx.input_mut(|i| {
                                let _ = i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
                            });
                        }
                        return true;
                    }
                    (Some(EditFocus::Delete), true, _) => {
                        if let Some(context) = self.save_context.as_mut() {
                            context.pending = Some(EditAction::ConfirmDelete);
                        }
                        return true;
                    }
                    (Some(EditFocus::Close), true, _) | (Some(EditFocus::Rename), true, _) => {
                        self.finish_save_editor(session);
                        surrender_text_focus(ctx);
                        return true;
                    }
                    _ => {}
                }
            }
            // Keep wheel scrolling available while the editor is open.
            self.handle_grid_input(ctx, session);
            return true;
        }

        let pad = self.osd_dpad_mask(ctx, session);
        let rising = pad & !self.osd_pad_mask;
        self.osd_pad_mask = pad;
        self.osd_keys.up |= rising & (1 << 4) != 0;
        self.osd_keys.down |= rising & (1 << 5) != 0;
        self.osd_keys.left |= rising & (1 << 6) != 0;
        self.osd_keys.right |= rising & (1 << 7) != 0;

        let page = session.osd.lock().unwrap().page;
        if page.is_save_grid() {
            if self.osd_keys.enter {
                self.osd_enter_latched = true;
            }
            self.handle_grid_input(ctx, session);
            return true;
        }
        if self.osd_keys.esc {
            let action = match page {
                OsdPage::Main => main::handle_esc(),
                OsdPage::CloseGame => close_game::handle_esc(),
                OsdPage::LoadState | OsdPage::SaveState => grid::back_action(),
            };
            self.apply_page_action(session, action);
            return true;
        }
        if osd_items(page).is_empty() {
            return true;
        }

        if self.osd_keys.up {
            let mut g = session.osd.lock().unwrap();
            g.focus = next_enabled_index(g.page, g.focus, -1);
        }
        if self.osd_keys.down {
            let mut g = session.osd.lock().unwrap();
            g.focus = next_enabled_index(g.page, g.focus, 1);
        }

        // Read raw `MouseWheel` events to prevent double-triggering from smooth scroll.
        let wheel_dy: f32 = ctx.input(|i| {
            i.raw
                .events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                })
                .sum()
        });
        if wheel_dy > 0.0 {
            let mut g = session.osd.lock().unwrap();
            g.focus = next_enabled_index(g.page, g.focus, -1);
        } else if wheel_dy < 0.0 {
            let mut g = session.osd.lock().unwrap();
            g.focus = next_enabled_index(g.page, g.focus, 1);
        }
        if self.osd_keys.enter {
            self.osd_enter_latched = true;
            let focus = session.osd.lock().unwrap().focus;
            self.activate_osd_item(session, focus);
        }
        true
    }

    pub(crate) fn space_is_shortcut_bound(&self) -> bool {
        self.config
            .shortcuts
            .bindings
            .values()
            .flatten()
            .any(|binding| {
                binding.key.eq_ignore_ascii_case("Space")
                    && !binding.ctrl
                    && !binding.shift
                    && !binding.alt
            })
    }

    pub(crate) fn open_osd(&mut self, ctx: &egui::Context, session: &Arc<SessionView>) {
        session.osd_open.store(true, Ordering::SeqCst);
        // Opening the OSD replaces an active resume prompt. Keep the game
        // paused, but clear the auto-resume flags so editing a save cannot
        // also start the game.
        session
            .shared_state
            .resume_paused
            .store(false, Ordering::SeqCst);
        session
            .shared_state
            .focus_paused
            .store(false, Ordering::SeqCst);
        self.last_resume_paused = false;
        self.osd_pad_mask = self.osd_dpad_mask(ctx, session);
        {
            let mut g = session.osd.lock().unwrap();
            g.page = OsdPage::Main;
            g.focus = first_enabled_index(OsdPage::Main);
            g.confirm = None;
            g.list_requested = false;
            g.awaiting_save_result = false;
        }
        self.grid_scroll = 0.0;
        self.save_context = None;
        self.group_context = None;
        self.group_create = None;
        surrender_text_focus(ctx);
        self.osd_last_click = None;
        self.osd_enter_latched = false;
        if session.id != 0 {
            self.action_set_paused_internal(session.id, true);
        }
        if self.mouse_grabbed {
            self.release_grab(ctx, session, &false);
        }
    }

    pub(crate) fn close_osd_and_unpause(&mut self, session: &Arc<SessionView>) {
        self.save_context = None;
        self.group_context = None;
        self.osd_last_click = None;
        session.osd_open.store(false, Ordering::SeqCst);
        if session.id != 0 {
            self.action_set_paused(session.id, false);
        }
    }

    fn apply_page_action(&mut self, session: &Arc<SessionView>, action: PageAction) {
        match action {
            PageAction::None => {}
            PageAction::NavigateTo(page) => {
                {
                    let mut g = session.osd.lock().unwrap();
                    g.page = page;
                    g.focus = first_enabled_index(page);
                    g.confirm = None;
                    g.list_requested = false;
                    g.awaiting_save_result = false;
                }
                if page.is_save_grid() {
                    self.grid_scroll = 0.0;
                    self.request_save_list(session);
                }
            }
            PageAction::CloseOsd => self.close_osd_and_unpause(session),
            PageAction::ResetAndClose => {
                self.action_reset(session);
                self.close_osd_and_unpause(session);
            }
            PageAction::CloseRomAndClose => {
                session.osd_open.store(false, Ordering::SeqCst);
                self.action_close_rom(session.id);
            }
        }
    }

    fn activate_osd_item(&mut self, session: &Arc<SessionView>, index: usize) {
        let page = session.osd.lock().unwrap().page;
        let disabled = match osd_items(page).get(index) {
            Some((_, disabled)) => *disabled,
            None => return,
        };
        if disabled {
            return;
        }
        if page.is_save_grid() {
            self.activate_grid_item(session, index, false);
            return;
        }
        let action = match page {
            OsdPage::Main => main::activate(index),
            OsdPage::CloseGame => close_game::activate(index),
            OsdPage::LoadState | OsdPage::SaveState => PageAction::None,
        };
        self.apply_page_action(session, action);
    }

    #[allow(deprecated)]
    pub(crate) fn render_osd(&mut self, ctx: &egui::Context, session: Option<&Arc<SessionView>>) {
        // Parent OSD frame: child overlays opt in to keeping egui text focus.
        self.osd_text_input_active = false;
        let Some(session) = session else { return };
        if !session.osd_open.load(Ordering::SeqCst) {
            return;
        }
        let rect = self.last_game_rect.unwrap_or_else(|| ctx.content_rect());
        let layout = OsdLayout::from_rect(rect);

        let p = self.osd_palette;
        let (page, focus, confirm) = {
            let g = session.osd.lock().unwrap();
            (g.page, g.focus, g.confirm.clone())
        };
        if page.is_save_grid() {
            self.maybe_refresh_save_list(session);
        }
        let game_title = session.title.lock().unwrap().clone();

        let page_title = self
            .translations
            .get_ui(osd_page_title_key(page))
            .to_string();
        let t_hints = self.translations.get_ui("osd_hints").to_string();

        let hover_pos = ctx.input(|i| i.pointer.hover_pos());
        let any_click = ctx.input(|i| i.pointer.any_click());

        let group_was_open = self.group_context.is_some();
        let group_create_was_open = self.group_create.is_some();
        let mut clicked_item: Option<usize> = None;
        let mut double_clicked_item: Option<usize> = None;
        let mut context_item: Option<usize> = None;
        let mut group_item: Option<(String, String)> = None;
        let mut scroll_to: Option<f32> = None;

        egui::Area::new(egui::Id::new("osd_panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .interactable(true)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect);
                let bg = with_alpha(p.bg, 200);
                let text_color = p.readable_text(p.bg);
                let text_hint = text_color;
                let sep = egui::Stroke::new(1.0, p.separator);

                ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, bg);

                let top_rect =
                    egui::Rect::from_min_size(rect.min, egui::vec2(layout.w, layout.top_bar_h));
                ui.painter()
                    .rect_filled(top_rect, egui::CornerRadius::ZERO, with_alpha(p.bg, 238));
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left(), top_rect.bottom()),
                        egui::pos2(rect.right(), top_rect.bottom()),
                    ],
                    sep,
                );
                layout.paint_bold(
                    ui,
                    egui::pos2(rect.left() + layout.padding, top_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &game_title,
                    egui::FontId::proportional(layout.title_font),
                    text_color,
                );
                let title_font = egui::FontId::proportional(layout.title_font);
                let title_width = ui
                    .painter()
                    .layout_no_wrap(page_title.clone(), title_font.clone(), text_color)
                    .size()
                    .x;
                if let Some(icon) = osd_page_icon(page) {
                    let icon_size = layout.title_font * 0.85;
                    let icon_rect = egui::Rect::from_min_size(
                        egui::pos2(
                            rect.right() - layout.padding - title_width - icon_size - 8.0,
                            top_rect.center().y - icon_size * 0.5,
                        ),
                        egui::vec2(icon_size, icon_size),
                    );
                    icon.size(icon_size)
                        .color(text_color)
                        .stroke_width(1.75)
                        .image()
                        .paint_at(ui, icon_rect);
                }
                layout.paint_bold(
                    ui,
                    egui::pos2(rect.right() - layout.padding, top_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    page_title.as_str(),
                    title_font,
                    text_color,
                );

                let bot_rect = egui::Rect::from_min_size(
                    egui::pos2(rect.left(), rect.bottom() - layout.bot_bar_h),
                    egui::vec2(layout.w, layout.bot_bar_h),
                );
                ui.painter()
                    .rect_filled(bot_rect, egui::CornerRadius::ZERO, with_alpha(p.bg, 238));
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left(), bot_rect.top()),
                        egui::pos2(rect.right(), bot_rect.top()),
                    ],
                    sep,
                );
                let hint_galley = ui.painter().layout(
                    t_hints.clone(),
                    egui::FontId::new(layout.bar_font, egui::FontFamily::Name("Bold".into())),
                    text_hint,
                    (rect.width() - layout.padding * 2.0).max(1.0),
                );
                ui.painter().galley(
                    bot_rect.center() - hint_galley.size() * 0.5,
                    hint_galley,
                    text_hint,
                );

                let result = match page {
                    OsdPage::Main => main::render_body(
                        ui,
                        &layout,
                        &p,
                        &self.translations,
                        focus,
                        hover_pos,
                        any_click,
                    ),
                    OsdPage::CloseGame => close_game::render_body(
                        ui,
                        &layout,
                        &p,
                        &self.translations,
                        focus,
                        hover_pos,
                        any_click,
                    ),
                    OsdPage::LoadState | OsdPage::SaveState => grid::render_grid(
                        ui,
                        &layout,
                        &p,
                        &self.translations,
                        session,
                        page,
                        focus,
                        confirm.as_ref(),
                        self.grid_scroll,
                        &mut self.save_thumbs,
                    ),
                };

                if let Some(idx) = result.clicked_item {
                    clicked_item = Some(idx);
                }
                if let Some(idx) = result.double_clicked_item {
                    double_clicked_item = Some(idx);
                }
                if let Some(idx) = result.context_item {
                    context_item = Some(idx);
                }
                if result.group_item.is_some() {
                    group_item = result.group_item;
                }
                if result.new_group_clicked {
                    self.open_group_create();
                }
                if result.scroll_to.is_some() {
                    scroll_to = result.scroll_to;
                }
            });

        if self.save_context.is_some() || self.group_context.is_some() {
            if let Some(scroll) = scroll_to {
                self.grid_scroll = scroll;
            }
            if let Some(idx) = context_item {
                self.open_save_context(session, idx);
            }
        } else if let Some((id, name)) = group_item {
            self.open_group_context(id, name);
        } else if let Some(scroll) = scroll_to {
            self.grid_scroll = scroll;
        } else if let Some(idx) = context_item {
            self.open_save_context(session, idx);
        } else if let Some(idx) = double_clicked_item {
            self.osd_last_click = None;
            session.osd.lock().unwrap().focus = idx;
            if page.is_save_grid() {
                self.activate_grid_item(session, idx, true);
            } else {
                self.activate_osd_item(session, idx);
            }
        } else if let Some(idx) = clicked_item {
            session.osd.lock().unwrap().focus = idx;
            if !page.is_save_grid() {
                self.osd_last_click = None;
                self.activate_osd_item(session, idx);
            } else {
                let now = std::time::Instant::now();
                let double = self.osd_last_click.is_some_and(|(last, at)| {
                    last == idx && now.duration_since(at) < std::time::Duration::from_millis(450)
                });
                self.osd_last_click = Some((idx, now));
                if double {
                    self.osd_last_click = None;
                    self.activate_grid_item(session, idx, true);
                }
            }
        }

        self.render_save_context(ctx, session);
        if group_was_open && self.save_context.is_none() {
            self.render_group_context(ctx, session);
        }
        if group_create_was_open && self.save_context.is_none() {
            self.render_group_create(ctx, session);
        }
    }
}

/// Top-left action notifications. Non-interactable, short-lived, and
/// clipped to the game rectangle.
pub(crate) fn render_toasts(
    ctx: &egui::Context,
    game_rect: egui::Rect,
    toasts: &[crate::app::OsdToast],
    p: &crate::theme::ThemePalette,
    translations: &app_config::Translations,
) {
    let layout = layout_for(game_rect);
    let font = egui::FontId::new(
        layout.prompt_font() * 0.82,
        egui::FontFamily::Name("Bold".into()),
    );
    let mut y = game_rect.top() + 12.0;
    for (i, toast) in toasts.iter().enumerate() {
        let elapsed = toast.created.elapsed().as_secs_f32();
        let alpha = if elapsed > 1.7 {
            ((2.0 - elapsed) / 0.3).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let key = match toast.msg {
            crate::app::ToastMsg::StateSaved => "osd_toast_state_saved",
            crate::app::ToastMsg::StateLoaded => "osd_toast_state_loaded",
            crate::app::ToastMsg::ScreenshotSaved => "osd_toast_screenshot_saved",
            crate::app::ToastMsg::SaveFailed => "osd_toast_save_failed",
            crate::app::ToastMsg::LoadFailed => "osd_toast_load_failed",
        };
        let text = translations.get_ui(key).to_string();
        let text_color = p.text.gamma_multiply(alpha);
        let galley = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text, font.clone(), text_color));
        let pad = egui::vec2(10.0, 6.0);
        let bg_rect = egui::Rect::from_min_size(
            egui::pos2(game_rect.left() + 12.0, y),
            galley.size() + pad * 2.0,
        );
        let bg = egui::Color32::from_rgba_unmultiplied(
            p.bg.r(),
            p.bg.g(),
            p.bg.b(),
            (220.0 * alpha) as u8,
        );
        let stroke = egui::Color32::from_rgba_unmultiplied(
            p.separator.r(),
            p.separator.g(),
            p.separator.b(),
            (alpha * 255.0) as u8,
        );
        egui::Area::new(egui::Id::unique(("osd-toast", i)))
            .order(egui::Order::Foreground)
            .fixed_pos(bg_rect.min)
            .interactable(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(game_rect);
                ui.painter()
                    .rect_filled(bg_rect, layout.prompt_corner(), bg);
                ui.painter().rect_stroke(
                    bg_rect,
                    layout.prompt_corner(),
                    egui::Stroke::new(1.0, stroke),
                    egui::StrokeKind::Inside,
                );
                ui.painter()
                    .galley(bg_rect.left_top() + pad, galley, text_color);
            });
        y = bg_rect.bottom() + 6.0;
    }
}
