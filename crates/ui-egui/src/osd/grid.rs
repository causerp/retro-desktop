//! Load/save OSD cards: a fixed 3x3 grid per JSON group.
//!
//! Groups render in index order, with the group name from JSON as the
//! section header. The grid stretches to the game area; extra rows scroll.

use super::common::{pin_marker_rect, with_alpha, OsdLayout};
use super::{PageAction, PageRenderResult};
use crate::theme::ThemePalette;
use crate::AppUi;
use app_config::Translations;
use egui_lucide::Lucide;
use retro_frontend::session::SessionView;
use retro_frontend::types::{OsdConfirm, OsdPage, SaveListState};
use retro_frontend::SaveCard;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub(crate) const TITLE_LOAD: &str = "osd_load_state_title";
pub(crate) const TITLE_SAVE: &str = "osd_save_state_title";
const EMPTY: &str = "osd_save_empty";
const LOADING: &str = "osd_save_loading";
const CONFIRM_HINT: &str = "osd_load_confirm_hint";

const WHEEL_STEP: f32 = 64.0;

pub(super) fn title_key(page: OsdPage) -> &'static str {
    match page {
        OsdPage::SaveState => TITLE_SAVE,
        _ => TITLE_LOAD,
    }
}

pub(super) fn back_action() -> PageAction {
    PageAction::NavigateTo(OsdPage::Main)
}

#[derive(Default)]
pub(crate) struct ThumbCache {
    map: HashMap<String, SaveThumb>,
}

pub(super) struct SaveThumb {
    pub(super) texture: egui::TextureHandle,
    pub(super) size: [u32; 2],
    pub(super) png_len: usize,
}

impl ThumbCache {
    pub(super) fn get(&mut self, ctx: &egui::Context, card: &SaveCard) -> Option<&SaveThumb> {
        let png = card.screenshot_png.as_ref()?;
        let stale = self
            .map
            .get(&card.file)
            .is_none_or(|thumb| thumb.png_len != png.len());
        if stale {
            let image = image::load_from_memory(png).ok()?.to_rgba8();
            let size = [image.width(), image.height()];
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [size[0] as usize, size[1] as usize],
                image.as_raw(),
            );
            let texture = ctx.load_texture(
                format!("save-thumb-{}", card.file),
                color,
                egui::TextureOptions::LINEAR,
            );
            self.map.insert(
                card.file.clone(),
                SaveThumb {
                    texture,
                    size,
                    png_len: png.len(),
                },
            );
        }
        self.map.get(&card.file)
    }

    fn prune(&mut self, cards: &[SaveCard]) {
        self.map
            .retain(|file, _| cards.iter().any(|card| &card.file == file));
    }
}

impl AppUi {
    /// Ask the worker for the current card list. Call on page entry or
    /// after a save result.
    pub(super) fn request_save_list(&self, session: &Arc<SessionView>) {
        if session.id == 0 {
            return;
        }
        *session.save_list.lock().unwrap() = SaveListState::Loading;
        {
            let mut osd = session.osd.lock().unwrap();
            osd.list_requested = true;
        }
        self.api.list_saves(session.id);
    }

    /// Refresh the grid once a save result has arrived.
    pub(super) fn maybe_refresh_save_list(&mut self, session: &Arc<SessionView>) {
        let version = session.shared_state.result_version.load(Ordering::SeqCst);
        let refresh = {
            let mut osd = session.osd.lock().unwrap();
            if osd.awaiting_save_result && version != osd.seen_result_version {
                osd.awaiting_save_result = false;
                osd.seen_result_version = version;
                osd.list_requested = false;
                true
            } else {
                false
            }
        };
        if refresh {
            self.grid_scroll = 0.0;
            self.request_save_list(session);
        }
    }

    pub(super) fn handle_grid_input(&mut self, ctx: &egui::Context, session: &Arc<SessionView>) {
        let (page, mut focus, has_confirm) = {
            let osd = session.osd.lock().unwrap();
            (osd.page, osd.focus, osd.confirm.is_some())
        };
        let sections = sections_from_session(session);
        let cards: usize = sections.iter().map(|s| s.count).sum();
        let total = cards + 1;
        if focus >= total {
            focus = total.saturating_sub(1);
            session.osd.lock().unwrap().focus = focus;
        }

        let rect = self.last_game_rect.unwrap_or_else(|| ctx.content_rect());
        let layout = OsdLayout::from_rect(rect);
        let metrics = grid_layout(&layout, page, has_confirm, &sections, 0.0);
        self.grid_scroll = self.grid_scroll.clamp(0.0, metrics.max_scroll);

        if let Some(context) = self.save_context.as_mut() {
            if self.osd_keys.esc {
                if context.confirm_delete {
                    context.confirm_delete = false;
                } else {
                    self.save_context = None;
                }
                return;
            }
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
            if wheel_dy.abs() > 0.001 {
                self.grid_scroll =
                    (self.grid_scroll - wheel_dy * WHEEL_STEP).clamp(0.0, metrics.max_scroll);
            }
            return;
        }

        if self.osd_keys.esc {
            if has_confirm {
                session.osd.lock().unwrap().confirm = None;
                return;
            }
            self.apply_page_action(session, back_action());
            return;
        }

        let nav =
            self.osd_keys.up || self.osd_keys.down || self.osd_keys.left || self.osd_keys.right;
        if nav {
            let nav_sections: Vec<GroupSection> = sections
                .iter()
                .filter(|section| section.count > 0)
                .cloned()
                .collect();
            let next = if focus == cards {
                cards.saturating_sub(1)
            } else {
                let next = move_focus(focus, &nav_sections, metrics.cols, &self.osd_keys);
                if next == focus
                    && focus + 1 == cards
                    && (self.osd_keys.down || self.osd_keys.right)
                {
                    cards
                } else {
                    next
                }
            };
            {
                let mut osd = session.osd.lock().unwrap();
                osd.confirm = None;
                osd.focus = next;
            }
            if next == cards {
                self.grid_scroll = metrics.max_scroll;
            } else {
                scroll_to_focus(&mut self.grid_scroll, &metrics, page, next);
            }
            return;
        }

        // The wheel scrolls the page; it never moves focus.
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
        if wheel_dy.abs() > 0.001 {
            self.grid_scroll =
                (self.grid_scroll - wheel_dy * WHEEL_STEP).clamp(0.0, metrics.max_scroll);
            return;
        }

        if self.osd_keys.enter {
            if focus == cards {
                self.open_group_create();
            } else {
                self.activate_grid_item(session, focus, false);
            }
        }
    }

    fn begin_osd_save(&mut self, session: &Arc<SessionView>) {
        {
            let mut osd = session.osd.lock().unwrap();
            osd.awaiting_save_result = true;
            osd.seen_result_version = session.shared_state.result_version.load(Ordering::SeqCst);
            osd.list_requested = true;
        }
        *session.save_list.lock().unwrap() = SaveListState::Loading;
    }

    pub(super) fn activate_grid_item(
        &mut self,
        session: &Arc<SessionView>,
        index: usize,
        force: bool,
    ) {
        let page = session.osd.lock().unwrap().page;
        match page {
            OsdPage::SaveState => {
                if let Some(card) = card_at(session, index) {
                    self.api.save_state_to_file(session.id, card.file);
                    self.begin_osd_save(session);
                    self.close_osd_and_unpause(session);
                }
            }
            OsdPage::LoadState => {
                let Some(card) = card_at(session, index) else {
                    return;
                };
                if card.core_matches || force {
                    session.osd.lock().unwrap().confirm = None;
                    self.api.load_state_file(session.id, card.file);
                    self.close_osd_and_unpause(session);
                    return;
                }

                let already_confirmed = session
                    .osd
                    .lock()
                    .unwrap()
                    .confirm
                    .as_ref()
                    .is_some_and(|c| c.file == card.file);
                if already_confirmed {
                    session.osd.lock().unwrap().confirm = None;
                    self.suppress_load_warning = true;
                    self.api.load_state_file(session.id, card.file);
                    self.close_osd_and_unpause(session);
                } else {
                    let message = format!(
                        "State was saved with {} {}, not the running core.",
                        card.core_name, card.core_version
                    );
                    session.osd.lock().unwrap().confirm = Some(OsdConfirm {
                        file: card.file,
                        message,
                    });
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
struct GroupSection {
    id: String,
    name: String,
    start: usize,
    count: usize,
}

fn sections_from_cards(cards: &[SaveCard]) -> Vec<GroupSection> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..=cards.len() {
        if i == cards.len() || cards[i].group_id != cards[start].group_id {
            let name = if cards[start].group_name.is_empty() {
                cards[start].group_id.clone()
            } else {
                cards[start].group_name.clone()
            };
            out.push(GroupSection {
                id: cards[start].group_id.clone(),
                name,
                start,
                count: i - start,
            });
            start = i;
        }
    }
    out
}

fn sections_from_groups(
    cards: &[SaveCard],
    groups: &[retro_frontend::SaveGroupInfo],
) -> Vec<GroupSection> {
    let mut out = Vec::new();
    for group in groups {
        let start = cards
            .iter()
            .position(|card| card.group_id == group.id)
            .unwrap_or(cards.len());
        let count = cards
            .iter()
            .filter(|card| card.group_id == group.id)
            .count();
        out.push(GroupSection {
            id: group.id.clone(),
            name: if group.name.is_empty() {
                group.id.clone()
            } else {
                group.name.clone()
            },
            start,
            count,
        });
    }
    out
}

fn sections_from_session(session: &Arc<SessionView>) -> Vec<GroupSection> {
    let groups = session.save_groups.lock().unwrap().clone();
    match &*session.save_list.lock().unwrap() {
        SaveListState::Ready(cards) => {
            if groups.is_empty() {
                sections_from_cards(cards)
            } else {
                sections_from_groups(cards, &groups)
            }
        }
        _ => Vec::new(),
    }
}

struct SectionLayout {
    id: String,
    name: String,
    start: usize,
    count: usize,
    header_y: f32,
    cards_y: f32,
    rows: usize,
}

struct GridMetrics {
    grid: egui::Rect,
    banner_rect: Option<egui::Rect>,
    gap: f32,
    cols: usize,
    cell_w: f32,
    cell_h: f32,
    row_pitch: f32,
    header_h: f32,
    sections: Vec<SectionLayout>,
    total_height: f32,
    max_scroll: f32,
    scroll_track: Option<egui::Rect>,
    new_group_h: f32,
    new_group_rect: egui::Rect,
}

/// Card dimensions used by the grid, shared with the card editor.
pub(super) fn card_size(layout: &OsdLayout) -> (f32, f32) {
    let content = layout.content_rect_4_3();
    let gap = layout.gap.max(6.0);
    let cell_w = ((content.width() - 2.0 * gap) / 3.0).max(1.0);
    let cell_h = (cell_w * 0.72).clamp(110.0, 220.0);
    (cell_w, cell_h)
}

fn grid_layout(
    layout: &OsdLayout,
    _page: OsdPage,
    has_confirm: bool,
    sections: &[GroupSection],
    editor_extra: f32,
) -> GridMetrics {
    let content = layout.content_rect_4_3();
    let gap = layout.gap.max(6.0);
    let mut top = content.top();
    let mut banner_rect = None;
    if has_confirm {
        let h = (content.height() * 0.09).clamp(28.0, 48.0);
        banner_rect = Some(egui::Rect::from_min_size(
            egui::pos2(content.left(), top),
            egui::vec2(content.width(), h),
        ));
        top += h + gap;
    }

    let grid = egui::Rect::from_min_max(egui::pos2(content.left(), top), content.max);
    let cols = 3usize;
    let header_h = (layout.bar_font * 1.85).max(22.0);
    let group_gap = gap * 1.25;
    let cell_w = ((grid.width() - 2.0 * gap) / 3.0).max(1.0);
    let cell_h = (cell_w * 0.72).clamp(110.0, 220.0);
    let row_pitch = cell_h + gap;

    let mut laid = Vec::with_capacity(sections.len());
    let mut y = 0.0;
    for section in sections {
        let rows = section.count.div_ceil(cols);
        let header_y = y;
        y += header_h + gap * 0.5;
        let cards_y = y;
        y += rows as f32 * cell_h + rows.saturating_sub(1) as f32 * gap;
        y += group_gap;
        laid.push(SectionLayout {
            id: section.id.clone(),
            name: section.name.clone(),
            start: section.start,
            count: section.count,
            header_y,
            cards_y,
            rows,
        });
    }
    let total_height = if laid.is_empty() {
        0.0
    } else {
        (y - group_gap).max(0.0)
    };
    let new_group_h = (layout.btn_font * 1.9).max(28.0);
    let new_group_rect = egui::Rect::from_min_size(
        egui::pos2(grid.left(), grid.top() + total_height + gap),
        egui::vec2(grid.width(), new_group_h),
    );
    let max_scroll = (total_height + gap + new_group_h + editor_extra - grid.height()).max(0.0);
    let scroll_track = (max_scroll > 0.0).then(|| {
        egui::Rect::from_min_size(
            egui::pos2(grid.right() - 10.0, grid.top()),
            egui::vec2(10.0, grid.height()),
        )
    });

    GridMetrics {
        grid,
        banner_rect,
        gap,
        cols,
        cell_w,
        cell_h,
        row_pitch,
        header_h,
        sections: laid,
        total_height,
        max_scroll,
        scroll_track,
        new_group_h,
        new_group_rect,
    }
}

fn scroll_to_focus(scroll: &mut f32, m: &GridMetrics, _page: OsdPage, focus: usize) {
    let card = focus;
    let Some((section, local)) = m
        .sections
        .iter()
        .find(|s| card >= s.start && card < s.start + s.count)
        .map(|s| (s, card - s.start))
    else {
        return;
    };
    let row = local / m.cols;
    let top = section.cards_y + row as f32 * m.row_pitch;
    let bottom = top + m.cell_h;
    let first_row_top = if local < m.cols {
        section.header_y
    } else {
        top
    };
    if first_row_top < *scroll {
        *scroll = first_row_top;
    } else if bottom > *scroll + m.grid.height() {
        *scroll = bottom - m.grid.height();
    }
    *scroll = scroll.clamp(0.0, m.max_scroll);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_grid(
    ui: &mut egui::Ui,
    layout: &OsdLayout,
    palette: &ThemePalette,
    translations: &Translations,
    session: &Arc<SessionView>,
    page: OsdPage,
    focus: usize,
    confirm: Option<&OsdConfirm>,
    scroll: f32,
    thumbs: &mut ThumbCache,
) -> PageRenderResult {
    let list = session.save_list.lock().unwrap();
    let cards: &[SaveCard] = match &*list {
        SaveListState::Ready(cards) => cards,
        _ => &[],
    };
    let groups = session.save_groups.lock().unwrap().clone();
    thumbs.prune(cards);
    let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());
    let any_click = ui.ctx().input(|i| i.pointer.any_click());

    let sections = if groups.is_empty() {
        sections_from_cards(cards)
    } else {
        sections_from_groups(cards, &groups)
    };
    let m = grid_layout(layout, page, confirm.is_some(), &sections, 0.0);
    let scroll = scroll.clamp(0.0, m.max_scroll);
    let mut clicked_item = None;
    let mut double_clicked_item = None;
    let mut context_item = None;
    let mut scroll_to = None;
    let mut group_item = None;
    let mut new_group_clicked = false;

    if let (Some(banner), Some(confirm)) = (m.banner_rect, confirm) {
        let fill = with_alpha(palette.warning_color(), 235);
        ui.painter().rect_filled(banner, layout.corner, fill);
        ui.painter().rect_stroke(
            banner,
            layout.corner,
            egui::Stroke::new(1.0, palette.warning_color()),
            egui::StrokeKind::Inside,
        );
        let text_color = palette.text;
        let banner_painter = ui.painter().with_clip_rect(banner);
        banner_painter.text(
            egui::pos2(banner.left() + 8.0, banner.center().y),
            egui::Align2::LEFT_CENTER,
            truncate(&confirm.message, 64),
            egui::FontId::new(layout.bar_font, egui::FontFamily::Name("Bold".into())),
            text_color,
        );
        let hint = translations.get_ui(CONFIRM_HINT);
        banner_painter.text(
            egui::pos2(banner.right() - 8.0, banner.center().y),
            egui::Align2::RIGHT_CENTER,
            hint,
            egui::FontId::new(layout.bar_font * 0.9, egui::FontFamily::Name("Bold".into())),
            text_color,
        );
    }

    let status = match &*list {
        SaveListState::Loading => Some(translations.get_ui(LOADING).to_string()),
        SaveListState::Error(e) => Some(e.clone()),
        SaveListState::Ready(cards) if cards.is_empty() => {
            Some(translations.get_ui(EMPTY).to_string())
        }
        SaveListState::Ready(_) => None,
    };
    if let Some(text) = status {
        if matches!(*list, SaveListState::Loading) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        let color = palette.text;
        ui.painter().text(
            m.grid.center(),
            egui::Align2::CENTER_CENTER,
            truncate(&text, 72),
            egui::FontId::new(
                (layout.btn_font * 0.7).max(14.0),
                egui::FontFamily::Name("Bold".into()),
            ),
            color,
        );
    }

    let card_focus = focus;
    let text_color = palette.text;
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(m.grid);

    for section in &m.sections {
        let header_y = m.grid.top() + section.header_y - scroll;
        let header_rect = egui::Rect::from_min_size(
            egui::pos2(m.grid.left(), header_y),
            egui::vec2(m.grid.width(), m.header_h),
        );
        if header_rect.intersects(m.grid) {
            let header_font = egui::FontId::new(
                layout.bar_font * 1.35,
                egui::FontFamily::Name("Bold".into()),
            );
            let header_text = truncate(&section.name, 64);
            let text_width = ui
                .painter()
                .layout_no_wrap(header_text.clone(), header_font.clone(), text_color)
                .size()
                .x;
            let hit = egui::Rect::from_min_size(
                header_rect.min,
                egui::vec2(
                    (text_width + 10.0).min(header_rect.width()),
                    header_rect.height(),
                ),
            )
            .intersect(m.grid);
            let resp = ui
                .interact(
                    hit,
                    ui.scope_id().with(("save-group", section.id.as_str())),
                    egui::Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.secondary_clicked() {
                group_item = Some((section.id.clone(), section.name.clone()));
            }
            if resp.hovered() {
                ui.painter()
                    .rect_filled(hit, layout.corner, with_alpha(palette.button_hover, 150));
            }
            let clip = ui.painter().with_clip_rect(m.grid);
            clip.text(
                egui::pos2(header_rect.left(), header_rect.center().y),
                egui::Align2::LEFT_CENTER,
                header_text,
                header_font,
                text_color,
            );
            ui.painter().line_segment(
                [
                    egui::pos2(header_rect.left(), header_rect.bottom()),
                    egui::pos2(header_rect.right(), header_rect.bottom()),
                ],
                egui::Stroke::new(1.0, palette.separator),
            );
        }

        for row in 0..section.rows {
            for col in 0..m.cols {
                let local = row * m.cols + col;
                if local >= section.count {
                    break;
                }
                let idx = section.start + local;
                let Some(card) = cards.get(idx) else {
                    continue;
                };
                let card_rect = egui::Rect::from_min_size(
                    egui::pos2(
                        m.grid.left() + col as f32 * (m.cell_w + m.gap),
                        m.grid.top() + section.cards_y + row as f32 * m.row_pitch - scroll,
                    ),
                    egui::vec2(m.cell_w, m.cell_h),
                );
                let card_hit = card_rect.intersect(m.grid);
                if card_hit.is_negative() {
                    continue;
                }
                let focused = card_focus == idx;
                let hovered = hover_pos.is_some_and(|p| card_hit.contains(p));
                let resp = ui.interact(
                    card_hit,
                    ui.scope_id().with(("save-card", idx)),
                    egui::Sense::click(),
                );
                if resp.secondary_clicked() {
                    context_item = Some(idx);
                }

                let fill = if focused {
                    with_alpha(palette.selection, 210)
                } else if hovered {
                    with_alpha(palette.button_hover, 210)
                } else {
                    with_alpha(palette.panel, 235)
                };
                ui.painter().rect_filled(card_rect, layout.corner, fill);
                let border = if focused {
                    egui::Stroke::new(2.0, palette.selection)
                } else {
                    egui::Stroke::new(1.0, palette.separator)
                };
                ui.painter().rect_stroke(
                    card_rect,
                    layout.corner,
                    border,
                    egui::StrokeKind::Inside,
                );

                if any_click && resp.clicked() {
                    clicked_item = Some(idx);
                }
                if any_click && resp.double_clicked() {
                    double_clicked_item = Some(idx);
                }

                let inner = egui::Rect::from_min_max(
                    egui::pos2(card_rect.left() + 4.0, card_rect.top() + 2.0),
                    egui::pos2(card_rect.right() - 4.0, card_rect.bottom() - 2.0),
                );
                let title_size = (card_rect.height() * 0.145).clamp(12.0, 21.0);
                let title_font =
                    egui::FontId::new(title_size, egui::FontFamily::Name("Bold".into()));
                let date_size = (title_size * 0.78).max(10.0);
                let date_font = egui::FontId::new(date_size, egui::FontFamily::Name("Bold".into()));
                let title_h = title_size * 1.2;
                let date_h = date_size * 1.2;
                let image_rect = inner;
                if let Some(thumb) = thumbs.get(ui.ctx(), card) {
                    let (tw, th) = (thumb.size[0] as f32, thumb.size[1] as f32);
                    let scale = (image_rect.width() / tw)
                        .min(image_rect.height() / th)
                        .max(0.0);
                    let size = egui::vec2(tw * scale, th * scale);
                    let draw = egui::Rect::from_center_size(image_rect.center(), size);
                    ui.painter().image(
                        thumb.texture.id(),
                        draw,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                } else {
                    ui.painter().rect_filled(
                        image_rect,
                        layout.corner,
                        with_alpha(palette.bg, 180),
                    );
                }

                let clip = ui.painter().with_clip_rect(card_rect);
                let overlay_h = (title_h + date_h + 4.0).min(inner.height());
                // Keep the selected border visible: inset by the border
                // width on the sides and bottom.
                let border_inset = 2.0;
                let overlay = egui::Rect::from_min_max(
                    egui::pos2(card_rect.left() + border_inset, inner.bottom() - overlay_h),
                    egui::pos2(
                        card_rect.right() - border_inset,
                        card_rect.bottom() - border_inset,
                    ),
                );
                let overlay_fill = with_alpha(palette.bg, 185);
                ui.painter()
                    .rect_filled(overlay, egui::CornerRadius::ZERO, overlay_fill);
                let text_color = palette.text;
                let text_w = (overlay.width() - 8.0).max(1.0);
                let block_h = title_h + date_h + 1.0;
                let title_y = overlay.top() + ((overlay.height() - block_h) * 0.5).max(1.0);
                let date_y = title_y + title_h + 1.0;
                if !card.name.is_empty() {
                    let title = truncate_to_width(ui, &card.name, &title_font, text_w);
                    clip.text(
                        egui::pos2(overlay.center().x, title_y),
                        egui::Align2::CENTER_TOP,
                        title.clone(),
                        title_font.clone(),
                        egui::Color32::from_black_alpha(150),
                    );
                    clip.text(
                        egui::pos2(overlay.center().x, title_y + 1.0),
                        egui::Align2::CENTER_TOP,
                        title,
                        title_font,
                        text_color,
                    );
                }
                let date_text = display_timestamp(&card.timestamp);
                let date = truncate_to_width(ui, &date_text, &date_font, text_w);
                clip.text(
                    egui::pos2(overlay.center().x, date_y),
                    egui::Align2::CENTER_TOP,
                    date,
                    date_font,
                    text_color.gamma_multiply(0.75),
                );
                if card.pinned {
                    let pin = pin_marker_rect(card_rect, layout);
                    let fill = with_alpha(palette.panel, 180);
                    ui.painter().rect_filled(pin, layout.corner, fill);
                    ui.painter().rect_stroke(
                        pin,
                        layout.corner,
                        egui::Stroke::new(1.0, palette.separator),
                        egui::StrokeKind::Inside,
                    );
                    let icon = pin.shrink(4.0);
                    Lucide::Pin
                        .size(icon.width())
                        .color(palette.text)
                        .stroke_width(1.75)
                        .image()
                        .paint_at(ui, icon);
                }
            }
        }
    }

    let new_group_rect = egui::Rect::from_min_size(
        egui::pos2(m.grid.left(), m.new_group_rect.top() - scroll),
        egui::vec2(m.grid.width(), m.new_group_h),
    );
    if new_group_rect.intersects(m.grid) {
        let hit = new_group_rect.intersect(m.grid);
        let resp = super::common::button(
            ui,
            new_group_rect,
            layout,
            palette,
            translations.get_ui("osd_new_group"),
            focus >= cards.len(),
        );
        let _ = hit;
        if resp.clicked() {
            new_group_clicked = true;
        }
    }

    if let Some(hit) = m.scroll_track {
        let visual = egui::Rect::from_min_size(
            egui::pos2(hit.right() - 5.0, hit.top()),
            egui::vec2(5.0, hit.height()),
        );
        ui.painter()
            .rect_filled(visual, 2.0, with_alpha(palette.separator, 120));
        let thumb_h =
            (m.grid.height() * m.grid.height() / m.total_height).clamp(16.0, m.grid.height());
        let thumb_y = m.grid.top() + (m.grid.height() - thumb_h) * (scroll / m.max_scroll);
        let thumb = egui::Rect::from_min_size(
            egui::pos2(visual.left(), thumb_y),
            egui::vec2(visual.width(), thumb_h),
        );
        ui.painter().rect_filled(thumb, 2.0, palette.selection);

        let resp = ui.interact(
            hit,
            ui.scope_id().with("save-scrollbar"),
            egui::Sense::click_and_drag(),
        );
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let travel = (hit.height() - thumb_h).max(1.0);
                let y = (pos.y - hit.top() - thumb_h * 0.5).clamp(0.0, travel);
                scroll_to = Some((y / travel) * m.max_scroll);
            }
        }
    }
    ui.set_clip_rect(old_clip);

    PageRenderResult {
        clicked_item,
        double_clicked_item,
        context_item,
        scroll_to,
        group_item,
        new_group_clicked,
    }
}

pub(super) fn card_at(session: &Arc<SessionView>, index: usize) -> Option<SaveCard> {
    match &*session.save_list.lock().unwrap() {
        SaveListState::Ready(cards) => cards.get(index).cloned(),
        _ => None,
    }
}

fn move_focus(
    focus: usize,
    sections: &[GroupSection],
    cols: usize,
    keys: &crate::app::OsdKeyboardCapture,
) -> usize {
    let cols = cols.max(1);
    let Some((section_idx, section)) = sections
        .iter()
        .enumerate()
        .find(|(_, s)| focus >= s.start && focus < s.start + s.count)
    else {
        return focus;
    };
    let local = focus - section.start;
    let col = local % cols;

    if keys.up {
        if local >= cols {
            return focus - cols;
        }
        if section_idx > 0 {
            let prev = &sections[section_idx - 1];
            let last_row = (prev.count - 1) / cols;
            let target = prev.start + last_row * cols + col;
            return target.min(prev.start + prev.count - 1);
        }
        return focus;
    }
    if keys.down {
        if local + cols < section.count {
            return focus + cols;
        }
        if section_idx + 1 < sections.len() {
            let next = &sections[section_idx + 1];
            let target = next.start + col;
            return if target < next.start + next.count {
                target
            } else {
                next.start + next.count - 1
            };
        }
        return focus;
    }
    if keys.left && col > 0 {
        return focus - 1;
    }
    if keys.right && col + 1 < cols && local + 1 < section.count {
        return focus + 1;
    }
    focus
}

fn display_timestamp(raw: &str) -> String {
    let without_z = raw.strip_suffix('Z').unwrap_or(raw);
    let without_ms = without_z
        .split_once('.')
        .map_or(without_z, |(whole, _)| whole);
    without_ms.replacen('T', " ", 1)
}

pub(super) fn truncate_to_width(
    ui: &egui::Ui,
    text: &str,
    font: &egui::FontId,
    max_width: f32,
) -> String {
    let fits = |candidate: &str| {
        ui.painter()
            .layout_no_wrap(candidate.to_string(), font.clone(), egui::Color32::WHITE)
            .size()
            .x
            <= max_width
    };
    if fits(text) {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let mut candidate: String = chars.iter().collect();
        candidate.push_str("...");
        if fits(&candidate) {
            return candidate;
        }
    }
    "...".to_string()
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('.');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::OsdKeyboardCapture;

    fn keys(up: bool, down: bool, left: bool, right: bool) -> OsdKeyboardCapture {
        OsdKeyboardCapture {
            up,
            down,
            left,
            right,
            enter: false,
            esc: false,
        }
    }

    fn section(name: &str, start: usize, count: usize) -> GroupSection {
        GroupSection {
            id: name.to_ascii_lowercase(),
            name: name.into(),
            start,
            count,
        }
    }

    fn focus(focus: usize, count: usize, cols: usize, keys: &OsdKeyboardCapture) -> usize {
        move_focus(focus, &[section("General", 0, count)], cols, keys)
    }

    #[test]
    fn load_grid_moves_without_wrapping() {
        assert_eq!(focus(0, 9, 3, &keys(false, false, false, true)), 1);
        assert_eq!(focus(0, 9, 3, &keys(false, false, true, false)), 0);
        assert_eq!(focus(8, 9, 3, &keys(false, true, false, false)), 8);
        assert_eq!(focus(0, 9, 3, &keys(true, false, false, false)), 0);
    }

    #[test]
    fn wide_grid_uses_more_columns() {
        assert_eq!(focus(0, 20, 5, &keys(false, false, false, true)), 1);
        assert_eq!(focus(0, 20, 5, &keys(false, true, false, false)), 5);
        assert_eq!(focus(5, 20, 5, &keys(true, false, false, false)), 0);
    }

    #[test]
    fn save_grid_moves_like_load_grid() {
        assert_eq!(focus(0, 10, 3, &keys(false, true, false, false)), 3);
        assert_eq!(focus(3, 10, 3, &keys(true, false, false, false)), 0);
        assert_eq!(focus(1, 10, 3, &keys(false, false, false, true)), 2);
        // Right never spills into a shorter next row.
        assert_eq!(focus(4, 5, 3, &keys(false, false, false, true)), 4);
    }

    #[test]
    fn focus_crosses_group_rows() {
        let sections = [section("a", 0, 2), section("b", 2, 2)];
        assert_eq!(
            move_focus(0, &sections, 3, &keys(false, true, false, false)),
            2
        );
        assert_eq!(
            move_focus(1, &sections, 3, &keys(false, true, false, false)),
            3
        );
        assert_eq!(
            move_focus(2, &sections, 3, &keys(true, false, false, false)),
            0
        );
        assert_eq!(
            move_focus(3, &sections, 3, &keys(true, false, false, false)),
            1
        );
    }

    #[test]
    fn fixed_three_column_layout_keeps_old_card_size() {
        let layout = OsdLayout::from_rect(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(960.0, 720.0),
        ));
        let nine = grid_layout(
            &layout,
            OsdPage::LoadState,
            false,
            &[section("General", 0, 9)],
            0.0,
        );
        assert_eq!(nine.cols, 3);
        assert!((110.0..=220.0).contains(&nine.cell_h));

        let many = grid_layout(
            &layout,
            OsdPage::LoadState,
            false,
            &[section("General", 0, 20)],
            0.0,
        );
        assert!(many.total_height > many.grid.height());
        assert!(many.max_scroll > 0.0);

        let mut scroll = 0.0;
        scroll_to_focus(&mut scroll, &many, OsdPage::LoadState, 19);
        assert!(scroll > 0.0);
    }

    #[test]
    fn timestamp_display_drops_t_and_milliseconds() {
        assert_eq!(
            display_timestamp("2026-01-01T00:00:00.000Z"),
            "2026-01-01 00:00:00"
        );
    }

    #[test]
    fn group_sections_keep_json_order_and_names() {
        let cards = vec![
            test_card("secret", "Special Secret Areas", "a"),
            test_card("secret", "Special Secret Areas", "b"),
            test_card("general", "General", "c"),
        ];
        let sections = sections_from_cards(&cards);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, "Special Secret Areas");
        assert_eq!(sections[0].start, 0);
        assert_eq!(sections[0].count, 2);
        assert_eq!(sections[1].name, "General");
        assert_eq!(sections[1].start, 2);
        assert_eq!(sections[1].count, 1);
    }

    fn test_card(group_id: &str, group_name: &str, file: &str) -> SaveCard {
        SaveCard {
            file: format!("{file}.rdstate"),
            group_id: group_id.into(),
            group_name: group_name.into(),
            name: file.into(),
            timestamp: "2026-01-01T00:00:00.000Z".into(),
            core_name: "FakeCore".into(),
            core_version: "1.0".into(),
            core_matches: true,
            version_matches: true,
            pinned: false,
            screenshot_png: None,
        }
    }

    #[test]
    fn render_grid_does_not_block_on_multiple_groups() {
        use crate::theme::Theme;
        use retro_frontend::session::SessionView;
        use retro_frontend::types::SaveListState;

        let cfg = retro_frontend::WorkerConfig::for_introspect(
            std::env::temp_dir(),
            std::env::temp_dir(),
        );
        let logs =
            retro_frontend::LogBuffer::new(8, std::env::temp_dir().join("retro-grid-test.log"));
        let state = std::sync::Arc::new(retro_frontend::SharedState::new(&cfg, logs, false, false));
        let (tx, _rx) = std::sync::mpsc::channel();
        let session = std::sync::Arc::new(SessionView::new(
            1,
            state,
            tx,
            std::path::PathBuf::from("fake.so"),
        ));
        let mut cards = Vec::new();
        for i in 0..12 {
            cards.push(test_card("general", "General", &format!("g{i}")));
        }
        for i in 0..3 {
            cards.push(test_card(
                "secret",
                "Special Secret Areas",
                &format!("s{i}"),
            ));
        }
        *session.save_list.lock().unwrap() = SaveListState::Ready(cards);

        let translations = app_config::Translations::load("en-US");
        let palette = Theme::Fusion.palette(false);
        let mut thumbs = ThumbCache::default();
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(960.0, 720.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let layout = OsdLayout::from_rect(ui.ctx().content_rect());
            let _ = render_grid(
                ui,
                &layout,
                &palette,
                &translations,
                &session,
                OsdPage::LoadState,
                0,
                None,
                180.0,
                &mut thumbs,
            );
        });
        output.textures_delta.clear();
    }

    #[test]
    fn short_text_gets_an_ascii_ellipsis() {
        assert_eq!(truncate("hello", 10), "hello");
        assert_eq!(truncate("hello world", 5), "hell.");
    }
}
