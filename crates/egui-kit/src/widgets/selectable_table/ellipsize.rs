//! Text ellipsization and the standard metadata cell renderer.
//! `Middle` preserves trailing characters (region / version tags);
//! `End` trims them (metadata columns).

use super::DEFAULT_CELL_PAD_LEFT;
use egui::{Color32, FontId, Sense, Ui};

/// How to truncate text that overflows its cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EllipsizeStyle {
    /// `<prefix>...<suffix>` — preserves the trailing characters.
    /// Used for names where region / version / language tags live at
    /// the end of the string.
    Middle,
    /// `<prefix>...` — trims the tail. Used for metadata columns
    /// where trailing characters carry no distinguishing information.
    End,
}

pub fn ellipsize(
    painter: &egui::Painter,
    text: &str,
    max_w: f32,
    font: &FontId,
    style: EllipsizeStyle,
) -> String {
    let measure = |s: &str| {
        painter
            .layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };

    if measure(text) <= max_w {
        return text.to_string();
    }

    let ellipsis = "...";
    let ellipsis_w = measure(ellipsis);

    match style {
        EllipsizeStyle::End => {
            let budget = max_w - ellipsis_w;
            if budget <= 0.0 {
                return ellipsis.to_string();
            }
            let mut prefix = String::new();
            for c in text.chars() {
                let trial = format!("{}{}", prefix, c);
                if measure(&trial) > budget {
                    break;
                }
                prefix.push(c);
            }
            format!("{}{}", prefix, ellipsis)
        }
        EllipsizeStyle::Middle => {
            const SUFFIX_CHARS: usize = 8;
            let chars: Vec<char> = text.chars().collect();
            let suffix_len = SUFFIX_CHARS.min(chars.len());
            let (prefix_chars, suffix_chars) = chars.split_at(chars.len() - suffix_len);
            let suffix: String = suffix_chars.iter().collect();
            let suffix_w = measure(&suffix);

            let prefix_budget = max_w - ellipsis_w - suffix_w;
            if prefix_budget <= 0.0 {
                let alt = format!("{}{}", ellipsis, suffix);
                if measure(&alt) <= max_w {
                    return alt;
                }
                return ellipsis.to_string();
            }

            let mut prefix = String::new();
            for c in prefix_chars {
                let trial = format!("{}{}", prefix, c);
                if measure(&trial) > prefix_budget {
                    break;
                }
                prefix.push(*c);
            }
            format!("{}{}{}", prefix, ellipsis, suffix)
        }
    }
}

pub fn render_meta_cell(
    ui: &mut Ui,
    text: &str,
    panel_bg: Color32,
    text_color: Color32,
    search: &str,
) {
    let pad = DEFAULT_CELL_PAD_LEFT;
    let total_w = ui.available_width().max(1.0);
    let text_avail = (total_w - pad).max(1.0);
    let font = FontId::proportional(14.0);
    let display = ellipsize(ui.painter(), text, text_avail, &font, EllipsizeStyle::End);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(total_w, 16.0), Sense::hover());
    let mut job = crate::widgets::common::highlight_job(
        &display,
        search,
        text_color,
        ui.visuals().selection.bg_fill,
        ui.visuals().selection.stroke.color,
    );
    for section in &mut job.sections {
        section.format.font_id = font.clone();
    }
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        egui::pos2(rect.left() + pad, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );
    if display != text {
        resp.on_hover_text(text);
    }
    let _ = panel_bg;
}
