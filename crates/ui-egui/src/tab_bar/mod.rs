//! Firefox-style tab bar with overflow scrolling and hover-freeze.
//! Only rendered when `config.tab_bar.enabled`. Hosts the hamburger
//! when present; `+` is the only new-tab affordance (`Ctrl+T` aside).

mod overflow;
mod render;
mod state;

pub(crate) use state::TabBarState;

use crate::icons;
use crate::widgets::Button;
use crate::AppUi;
use egui::Ui;
use egui_lucide::Lucide;
use retro_frontend::session::SessionView;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const MIN_PER_TAB: f32 = 72.0;
const MAX_PER_TAB: f32 = 240.0;
const STRIP_HEIGHT: f32 = 26.0;
const BTN_W: f32 = 24.0;
const HAMBURGER_W: f32 = 26.0;
const TAB_ICON_PX: f32 = 18.0;

pub(crate) const TAB_BAR_PADDING: f32 = 4.0;
const SCROLL_MARGIN: f32 = TAB_BAR_PADDING;

impl AppUi {
    #[allow(deprecated)]
    pub(crate) fn render_tab_bar(&mut self, ui: &mut Ui) {
        let mut pending_switch: Option<u64> = None;
        let mut pending_close: Option<u64> = None;
        let mut new_tab = false;
        let mut settle_on_blank = false;

        let palette = self.theme_palette;
        let active_view = self.active_session();
        let active_id = self.active.load(Ordering::Relaxed);
        let osd_open = active_view
            .as_ref()
            .map(|s| s.osd_open.load(Ordering::SeqCst))
            .unwrap_or(false);
        let mouse_grabbed = self.mouse_grabbed;

        let t_scroll_left = self.translations.get_ui("tab_bar_scroll_left").to_string();
        let t_scroll_right = self.translations.get_ui("tab_bar_scroll_right").to_string();
        let t_new_tab_tip = format!("{} (Ctrl+T)", self.translations.get_ui("tab_bar_new_tab"));

        let panel = egui::Panel::top("tab_bar")
            .frame(
                egui::Frame::default()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin {
                        left: 6,
                        // Shift the right end of the tab bar left so the
                        // right arrow has clearance from the window edge.
                        right: 44,
                        top: 4,
                        bottom: 4,
                    }),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ui.spacing_mut().interact_size = egui::vec2(BTN_W, STRIP_HEIGHT);

                // Render left-to-right. The right chrome is rendered
                // last and the gap before it absorbs leftover width.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let available = ui.available_rect_before_wrap();
                    let total_w = available.width();

                    // Snapshot sessions so UI closures do not hold
                    // a borrow into `self`.
                    let sessions: Vec<Arc<SessionView>> =
                        self.sessions.lock().unwrap().iter().cloned().collect();

                    let current_count = sessions.len();
                    let layout_count = self.tab_bar_state.layout_count(current_count).max(1);
                    let spacing = TAB_BAR_PADDING;

                    // Fixed left chrome: hamburger + left arrow. The right
                    // arrow is always last and anchored at the far right.
                    // The plus follows the tabs normally, or sits next to
                    // the right arrow when the tabs overflow.
                    let left_chrome_w = HAMBURGER_W + spacing + BTN_W + spacing;
                    let plus_w = spacing + BTN_W + spacing;
                    let right_arrow_w = BTN_W;
                    let max_strip_w = (total_w - left_chrome_w - plus_w - right_arrow_w).max(0.0);

                    let needed_min_at_min_width =
                        layout_count as f32 * MIN_PER_TAB + (layout_count - 1) as f32 * spacing;
                    let overflowing = needed_min_at_min_width > max_strip_w;

                    let per_tab = ((max_strip_w - (layout_count - 1) as f32 * spacing)
                        / layout_count as f32)
                        .clamp(MIN_PER_TAB, MAX_PER_TAB);

                    let content_w = current_count as f32 * per_tab
                        + (current_count.saturating_sub(1)) as f32 * spacing;
                    let strip_w = if overflowing { max_strip_w } else { content_w };

                    let max_scroll = (content_w - strip_w).max(0.0);
                    self.tab_bar_state.scroll_x =
                        self.tab_bar_state.scroll_x.clamp(0.0, max_scroll);

                    let active_idx = sessions.iter().position(|s| s.id == active_id);
                    overflow::ensure_active_visible(
                        &mut self.tab_bar_state,
                        active_id,
                        active_idx,
                        per_tab,
                        spacing,
                        strip_w,
                        max_scroll,
                    );

                    let stride = per_tab + spacing;

                    let mut switch_prev = false;
                    let mut switch_next = false;

                    self.render_hamburger_button(ui);
                    ui.add_space(spacing);

                    let left_resp = ui
                        .add_enabled_ui(overflowing, |ui| {
                            ui.add_sized(
                                [BTN_W, STRIP_HEIGHT],
                                Button::image(icons::button_icon(Lucide::ChevronLeft, TAB_ICON_PX)),
                            )
                        })
                        .inner
                        .on_hover_text(t_scroll_left.as_str());
                    if left_resp.clicked() {
                        switch_prev = true;
                    }
                    ui.add_space(spacing);

                    let (strip_rect, _) = ui.allocate_exact_size(
                        egui::vec2(strip_w, STRIP_HEIGHT),
                        egui::Sense::hover(),
                    );

                    let wheel_enabled = overflowing && !osd_open && !mouse_grabbed;
                    overflow::handle_wheel(
                        &mut self.tab_bar_state,
                        ui.ctx(),
                        strip_rect,
                        stride,
                        max_scroll,
                        wheel_enabled,
                    );

                    let out = ui
                        .scope(|ui| {
                            let clip = strip_rect.intersect(ui.clip_rect());
                            ui.set_clip_rect(clip);
                            render::render_tabs(
                                ui,
                                &sessions,
                                active_id,
                                strip_rect,
                                per_tab,
                                spacing,
                                self.tab_bar_state.scroll_x,
                                overflowing,
                                palette,
                            )
                        })
                        .inner;

                    if out.pending_switch.is_some() {
                        pending_switch = out.pending_switch;
                    }
                    if out.pending_close.is_some() {
                        pending_close = out.pending_close;
                    }

                    settle_on_blank = overflowing
                        && current_count < self.tab_bar_state.committed_count
                        && ui.ctx().pointer_hover_pos().is_some_and(|pos| {
                            let last_right =
                                strip_rect.left() + content_w - self.tab_bar_state.scroll_x;
                            strip_rect.contains(pos) && pos.x >= last_right
                        });

                    ui.add_space(spacing);

                    if ui
                        .add_sized(
                            [BTN_W, STRIP_HEIGHT],
                            Button::image(icons::button_icon(Lucide::Plus, TAB_ICON_PX)),
                        )
                        .on_hover_text(t_new_tab_tip.as_str())
                        .clicked()
                    {
                        new_tab = true;
                    }
                    ui.add_space(spacing);

                    // Put all remaining space between `+` (which stays
                    // next to the last tab) and the fixed right arrow.
                    let used = left_chrome_w + strip_w + plus_w + right_arrow_w;
                    ui.add_space((total_w - used).max(0.0));

                    let right_resp = ui
                        .add_enabled_ui(overflowing, |ui| {
                            ui.add_sized(
                                [BTN_W, STRIP_HEIGHT],
                                Button::image(icons::button_icon(
                                    Lucide::ChevronRight,
                                    TAB_ICON_PX,
                                )),
                            )
                        })
                        .inner
                        .on_hover_text(t_scroll_right.as_str());
                    if right_resp.clicked() {
                        switch_next = true;
                    }

                    // < and > move the active tab left/right.
                    if switch_prev {
                        if let Some(idx) = active_idx {
                            if idx > 0 {
                                pending_switch = sessions.get(idx - 1).map(|s| s.id);
                            }
                        }
                    }
                    if switch_next {
                        if let Some(idx) = active_idx {
                            if idx + 1 < sessions.len() {
                                pending_switch = sessions.get(idx + 1).map(|s| s.id);
                            }
                        }
                    }
                });
            });

        let is_hovering = ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|pos| panel.response.rect.contains(pos));

        let current_count = self.sessions.lock().unwrap().len();
        self.tab_bar_state
            .sync(current_count, is_hovering, settle_on_blank);

        if let Some(id) = pending_switch {
            self.api.switch_to(id);
        }
        if let Some(id) = pending_close {
            self.api.close(id);
        }
        if new_tab {
            self.api.new_tab();
        }
    }
}
