//! Layout math and shared rendering for the OSD button grid.

use super::PageRenderResult;
use crate::theme::ThemePalette;
use app_config::Translations;
use egui_lucide::Lucide;

const REF_TOP_BAR_H: f32 = 64.0;
const REF_BOT_BAR_H: f32 = 40.0;
const REF_PADDING: f32 = 24.0;
const REF_BTN_FONT: f32 = 24.0;
const REF_BAR_FONT: f32 = 18.0;
const REF_TITLE_FONT: f32 = 30.0;
const MIN_BAR_FONT: f32 = 14.0;
const MIN_BOT_BAR_H: f32 = 38.0;
const REF_BTN_BOTTOM_MARGIN: f32 = 20.0;
const SLOT_COUNT: f32 = 10.0;
const SLOT_GAP_RATIO: f32 = 0.15;
const BUTTON_WIDTH_RATIO: f32 = 0.35;
const REF_ASPECT_9_16: f32 = 9.0 / 16.0;

pub(crate) struct OsdLayout {
    pub(super) rect: egui::Rect,
    pub(super) w: f32,
    pub(super) top_bar_h: f32,
    pub(super) bot_bar_h: f32,
    pub(super) padding: f32,
    pub(super) btn_bottom_margin: f32,
    pub(super) slot_h: f32,
    pub(super) gap: f32,
    pub(super) btn_w: f32,
    pub(super) btn_font: f32,
    pub(super) bar_font: f32,
    pub(super) title_font: f32,
    pub(super) corner: egui::CornerRadius,
    pub(super) bold_offset: egui::Vec2,
}

impl OsdLayout {
    pub(crate) fn from_rect(rect: egui::Rect) -> Self {
        let w = rect.width();
        let h = rect.height();
        let h_scale = (h / 720.0).max(0.5);

        let top_bar_h = REF_TOP_BAR_H * h_scale;
        let bot_bar_h = (REF_BOT_BAR_H * h_scale).max(MIN_BOT_BAR_H);
        let padding = REF_PADDING * h_scale;
        let btn_bottom_margin = REF_BTN_BOTTOM_MARGIN * h_scale;

        let ref_middle_h =
            (w * REF_ASPECT_9_16 - top_bar_h - bot_bar_h - btn_bottom_margin).max(0.0);
        let slot_h =
            (ref_middle_h / (SLOT_COUNT + (SLOT_COUNT - 1.0) * SLOT_GAP_RATIO)).max(20.0 * h_scale);
        let gap = slot_h * SLOT_GAP_RATIO;
        let btn_w = w * BUTTON_WIDTH_RATIO;
        let btn_font = REF_BTN_FONT * h_scale;
        let bar_font = (REF_BAR_FONT * h_scale).max(MIN_BAR_FONT);
        let title_font = REF_TITLE_FONT * h_scale;
        let corner = egui::CornerRadius::same(2);
        let bold_offset = egui::vec2(0.6 * h_scale, 0.0);

        Self {
            rect,
            w,
            top_bar_h,
            bot_bar_h,
            padding,
            btn_bottom_margin,
            slot_h,
            gap,
            btn_w,
            btn_font,
            bar_font,
            title_font,
            corner,
            bold_offset,
        }
    }

    pub(crate) fn prompt_font(&self) -> f32 {
        self.btn_font
    }

    pub(crate) fn prompt_padding(&self) -> egui::Vec2 {
        egui::vec2(self.padding * 0.7, self.padding * 0.45)
    }

    pub(crate) fn prompt_corner(&self) -> egui::CornerRadius {
        self.corner
    }

    /// Old card-sized 4:3 content area between the bars.
    pub(super) fn content_rect_4_3(&self) -> egui::Rect {
        let top = self.rect.top() + self.top_bar_h + self.padding;
        let bottom = self.rect.bottom() - self.bot_bar_h - self.padding;
        let avail_w = (self.w - 2.0 * self.padding).max(1.0);
        let avail_h = (bottom - top).max(1.0);
        let mut h = avail_h;
        let mut w = h * 4.0 / 3.0;
        if w > avail_w {
            w = avail_w;
            h = w * 3.0 / 4.0;
        }
        egui::Rect::from_center_size(
            egui::pos2(self.rect.center().x, top + avail_h * 0.5),
            egui::vec2(w, h),
        )
    }

    pub(super) fn paint_bold(
        &self,
        ui: &egui::Ui,
        pos: egui::Pos2,
        align: egui::Align2,
        text: &str,
        font: egui::FontId,
        color: egui::Color32,
    ) {
        ui.painter()
            .text(pos + self.bold_offset, align, text, font.clone(), color);
        ui.painter().text(pos, align, text, font, color);
    }
}

/// Standard OSD button. New OSD screens should use this instead of
/// hand-painting fills, borders, or focus states.
pub(super) fn title_font(layout: &OsdLayout) -> egui::FontId {
    egui::FontId::new(layout.title_font, egui::FontFamily::Name("Bold".into()))
}

/// Fit a button label by reducing its size first, then ellipsizing.
pub(super) fn fit_button_text(
    ui: &egui::Ui,
    text: &str,
    layout: &OsdLayout,
    max_width: f32,
    small: bool,
) -> (egui::FontId, String) {
    let mut font = button_font(layout, small);
    let min_size = (layout.bar_font * 0.8).max(11.0);
    while font.size > min_size {
        let width = ui
            .painter()
            .layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE)
            .size()
            .x;
        if width <= max_width {
            return (font, text.to_string());
        }
        font.size = (font.size - 1.0).max(min_size);
    }
    let text = super::grid::truncate_to_width(ui, text, &font, max_width);
    (font, text)
}

pub(super) fn button_font(layout: &OsdLayout, small: bool) -> egui::FontId {
    let size = if small {
        (layout.btn_font * 0.82).max(layout.bar_font)
    } else {
        layout.btn_font
    };
    egui::FontId::new(size, egui::FontFamily::Name("Bold".into()))
}

pub(super) fn button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    layout: &OsdLayout,
    p: &ThemePalette,
    label: &str,
    focused: bool,
) -> egui::Response {
    button_impl(ui, rect, layout, p, label, focused, false)
}

pub(super) fn button_small(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    layout: &OsdLayout,
    p: &ThemePalette,
    label: &str,
    focused: bool,
) -> egui::Response {
    button_impl(ui, rect, layout, p, label, focused, true)
}

fn button_impl(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    layout: &OsdLayout,
    p: &ThemePalette,
    label: &str,
    focused: bool,
    small: bool,
) -> egui::Response {
    let id = ui
        .scope_id()
        .with(("osd-button", label, rect.left() as i32, rect.top() as i32));
    let resp = ui.interact(rect, id, egui::Sense::click());
    let fill = if focused {
        with_alpha(p.selection, 235)
    } else if resp.hovered() {
        with_alpha(p.button_hover, 235)
    } else {
        with_alpha(p.button, 230)
    };
    ui.painter().rect_filled(rect, layout.corner, fill);
    let text_color = p.readable_text(fill);
    if focused {
        ui.painter().rect_stroke(
            rect,
            layout.corner,
            egui::Stroke::new(1.0, p.selection),
            egui::StrokeKind::Inside,
        );
    }
    let text_left = rect.left() + layout.padding * if small { 0.45 } else { 0.75 };
    let (font, label) = fit_button_text(
        ui,
        label,
        layout,
        (rect.right() - layout.padding * 0.45 - text_left).max(1.0),
        small,
    );
    ui.painter().text(
        egui::pos2(text_left, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        text_color,
    );
    resp
}

/// Standard OSD icon+text button.
pub(super) fn icon_button_small(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    layout: &OsdLayout,
    p: &ThemePalette,
    label: &str,
    glyph: Lucide,
    focused: bool,
) -> egui::Response {
    icon_button_impl(ui, rect, layout, p, label, glyph, focused, true)
}

#[allow(clippy::too_many_arguments)]
fn icon_button_impl(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    layout: &OsdLayout,
    p: &ThemePalette,
    label: &str,
    glyph: Lucide,
    focused: bool,
    small: bool,
) -> egui::Response {
    let id = ui.scope_id().with((
        "osd-icon-button",
        label,
        rect.left() as i32,
        rect.top() as i32,
    ));
    let resp = ui.interact(rect, id, egui::Sense::click());
    let fill = if focused {
        with_alpha(p.selection, 235)
    } else if resp.hovered() {
        with_alpha(p.button_hover, 235)
    } else {
        with_alpha(p.button, 230)
    };
    ui.painter().rect_filled(rect, layout.corner, fill);
    let text_color = p.readable_text(fill);
    if focused {
        ui.painter().rect_stroke(
            rect,
            layout.corner,
            egui::Stroke::new(1.0, p.selection),
            egui::StrokeKind::Inside,
        );
    }
    let font = button_font(layout, small);
    let icon_size = (font.size * 1.1).min(rect.height() - 4.0).max(12.0);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(
            rect.left() + layout.padding * 0.6 + icon_size * 0.5,
            rect.center().y,
        ),
        egui::vec2(icon_size, icon_size),
    );
    glyph
        .size(icon_size)
        .color(text_color)
        .stroke_width(1.75)
        .image()
        .paint_at(ui, icon_rect);
    let text_left = icon_rect.right() + 8.0;
    let (font, label) = fit_button_text(
        ui,
        label,
        layout,
        (rect.right() - layout.padding * 0.45 - text_left).max(1.0),
        small,
    );
    ui.painter().text(
        egui::pos2(text_left, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        text_color,
    );
    resp
}

/// Shared geometry for every centered OSD modal dialog.
pub(super) struct DialogMetrics {
    pub panel: egui::Rect,
    pub pad: f32,
    pub title_pos: egui::Pos2,
    pub content: egui::Rect,
    pub button_y: f32,
    pub button_h: f32,
    pub button_w: f32,
}

pub(super) fn dialog_metrics(game_rect: egui::Rect, layout: &OsdLayout) -> DialogMetrics {
    let panel = egui::Rect::from_center_size(
        game_rect.center(),
        egui::vec2(
            (game_rect.width() * 0.52).max(320.0),
            (game_rect.height() * 0.38).max(190.0),
        ),
    );
    let pad = layout.padding * 0.7;
    let title_pos = egui::pos2(panel.left() + pad, panel.top() + pad);
    let button_h = (layout.bar_font * 1.7).max(22.0);
    let button_y = panel.bottom() - pad - button_h;
    let content_top = title_pos.y + layout.title_font * 1.35 + pad * 0.4;
    let content = egui::Rect::from_min_max(
        egui::pos2(panel.left() + pad, content_top),
        egui::pos2(panel.right() - pad, button_y - pad * 0.4),
    );
    DialogMetrics {
        panel,
        pad,
        title_pos,
        content,
        button_y,
        button_h,
        button_w: (panel.width() - pad * 3.0) * 0.5,
    }
}

/// Style that makes standard egui widgets use the OSD palette.
pub(super) fn style_for_palette(
    ctx: &egui::Context,
    p: &ThemePalette,
    layout: &OsdLayout,
) -> egui::Style {
    let theme = if p.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let mut style = (*ctx.style_of(theme)).clone();
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    p.apply(&mut visuals);
    style.visuals = visuals;
    style.spacing.interact_size.y = (layout.btn_font * 1.7).max(24.0);
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(layout.bar_font, egui::FontFamily::Name("Bold".into())),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(layout.bar_font, egui::FontFamily::Name("Bold".into())),
    );
    style
}

/// Shared single-line OSD text input. Both save and group editors use
/// this so focus, styling, and vertical alignment behave identically.
pub(super) fn text_input_with_hint(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    value: &mut String,
    layout: &OsdLayout,
    palette: &ThemePalette,
    hint: &str,
) -> egui::Response {
    text_input_impl(ui, rect, value, layout, palette, None, Some(hint))
}

pub(super) fn text_input_with_id_hint(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    value: &mut String,
    layout: &OsdLayout,
    palette: &ThemePalette,
    id: egui::Id,
    hint: &str,
) -> egui::Response {
    text_input_impl(ui, rect, value, layout, palette, Some(id), Some(hint))
}

fn text_input_impl(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    value: &mut String,
    layout: &OsdLayout,
    palette: &ThemePalette,
    id: Option<egui::Id>,
    hint: Option<&str>,
) -> egui::Response {
    ui.visuals_mut().extreme_bg_color = palette.panel;
    ui.visuals_mut().override_text_color = Some(palette.text);
    ui.visuals_mut().text_cursor.stroke.color = palette.text;
    ui.visuals_mut().selection.bg_fill = palette.selection;
    ui.visuals_mut().selection.stroke.color = palette.text;
    ui.painter().rect_filled(rect, layout.corner, palette.panel);

    let pad_x = (layout.padding * 0.42).round().clamp(10.0, 20.0);
    let pad_y = (layout.padding * 0.15).round().clamp(2.0, 8.0);
    let inner = egui::Rect::from_min_max(
        rect.min + egui::vec2(pad_x, pad_y),
        rect.max - egui::vec2(pad_x, pad_y),
    );
    let edit_id = id.unwrap_or_else(|| {
        ui.scope_id()
            .with(("osd-text-input", rect.left() as i32, rect.top() as i32))
    });
    let mut edit = egui::TextEdit::singleline(value)
        .id(edit_id)
        .font(egui::FontId::new(
            layout.bar_font,
            egui::FontFamily::Name("Bold".into()),
        ))
        .text_color(palette.text)
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::ZERO)
        .desired_width(inner.width())
        .frame(egui::Frame::NONE);
    if let Some(hint) = hint {
        edit = edit.hint_text(hint);
    }
    let resp = ui.put(inner, edit);
    let hit = ui.interact(rect, edit_id.with("left-padding-hit"), egui::Sense::click());
    if hit.clicked() {
        ui.ctx().memory_mut(|m| m.request_focus(edit_id));
    }
    let border = if resp.has_focus() || hit.has_focus() {
        palette.selection
    } else {
        palette.separator
    };
    ui.painter().rect_stroke(
        rect,
        layout.corner,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    resp
}

/// Top-left pin badge rectangle shared by save cards and their editor.
pub(super) fn pin_marker_rect(card: egui::Rect, layout: &OsdLayout) -> egui::Rect {
    let size = (layout.bar_font * 2.6).max(36.0);
    egui::Rect::from_min_size(card.min + egui::vec2(1.0, 1.0), egui::vec2(size, size))
}

pub(super) fn with_alpha(col: egui::Color32, a: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_button_grid(
    ui: &egui::Ui,
    layout: &OsdLayout,
    palette: &ThemePalette,
    translations: &Translations,
    items: &[(&str, bool)],
    icons: &[Option<Lucide>],
    focus: usize,
    hover_pos: Option<egui::Pos2>,
    any_click: bool,
) -> PageRenderResult {
    let p = palette;
    let middle_bottom = layout.rect.bottom() - layout.bot_bar_h - layout.btn_bottom_margin;
    let n = items.len();
    let mut clicked_item: Option<usize> = None;

    for (idx, (label_key, disabled)) in items.iter().enumerate() {
        let label = translations.get_ui(label_key);
        let from_bottom = (n - idx) as f32;
        let top_y = middle_bottom - from_bottom * layout.slot_h - (from_bottom - 1.0) * layout.gap;
        let btn_rect = egui::Rect::from_min_size(
            egui::pos2(layout.rect.left() + layout.padding, top_y),
            egui::vec2(layout.btn_w, layout.slot_h),
        );

        let focused = focus == idx;
        let enabled = !*disabled;
        let hovered = enabled && hover_pos.is_some_and(|p| btn_rect.contains(p));

        let btn_fill = if !enabled {
            with_alpha(p.button, 180)
        } else if hovered {
            with_alpha(p.button_hover, 235)
        } else if focused {
            with_alpha(p.selection, 235)
        } else {
            with_alpha(p.button, 230)
        };
        ui.painter().rect_filled(btn_rect, layout.corner, btn_fill);

        let btn_text_color = p.readable_text(btn_fill);
        let btn_text_color = if enabled {
            btn_text_color
        } else {
            btn_text_color.gamma_multiply(0.65)
        };
        let icon_size = (layout.btn_font * 0.9).max(14.0);
        let icon_gap = (layout.padding * 0.35).max(6.0);
        let icon = icons.get(idx).copied().flatten();
        let text_left = if let Some(glyph) = icon {
            let icon_rect = egui::Rect::from_min_size(
                egui::pos2(
                    btn_rect.left() + layout.padding * 0.6,
                    btn_rect.center().y - icon_size * 0.5,
                ),
                egui::vec2(icon_size, icon_size),
            );
            glyph
                .size(icon_size)
                .color(btn_text_color)
                .stroke_width(1.75)
                .image()
                .paint_at(ui, icon_rect);
            icon_rect.right() + icon_gap
        } else {
            btn_rect.left() + layout.padding * 0.75
        };
        ui.painter().text(
            egui::pos2(text_left, btn_rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            button_font(layout, false),
            btn_text_color,
        );

        if enabled && any_click && hovered {
            clicked_item = Some(idx);
        }
    }

    PageRenderResult {
        clicked_item,
        double_clicked_item: None,
        context_item: None,
        scroll_to: None,
        group_item: None,
        new_group_clicked: false,
    }
}
