//! Shared helpers for the widget wrappers.

use egui::Ui;

pub fn highlight_job(
    text: &str,
    search: &str,
    text_color: egui::Color32,
    match_bg: egui::Color32,
    match_fg: egui::Color32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let default_fmt = egui::text::TextFormat {
        color: text_color,
        ..Default::default()
    };

    if search.is_empty() {
        job.append(text, 0.0, default_fmt);
        return job;
    }

    let lower_text = text.to_lowercase();
    let lower_search = search.to_lowercase();
    let mut cursor = 0usize;

    while cursor < text.len() {
        if let Some(pos) = lower_text[cursor..].find(&lower_search) {
            let start = cursor + pos;
            let end = start + lower_search.len();
            if start > cursor {
                job.append(&text[cursor..start], 0.0, default_fmt.clone());
            }
            let mut hl_fmt = default_fmt.clone();
            hl_fmt.background = match_bg;
            hl_fmt.color = match_fg;
            job.append(&text[start..end], 0.0, hl_fmt);
            cursor = end;
        } else {
            job.append(&text[cursor..], 0.0, default_fmt);
            break;
        }
    }

    job
}

pub fn assert_leaf_context(_ui: &Ui) {}
