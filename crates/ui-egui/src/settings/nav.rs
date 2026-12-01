//! Left navigation panel for the settings window. Two levels: top
//! tabs, then a Core Options sub-nav (gray core-name label + one row
//! per declared category).

use crate::settings::common::highlight_job;
use crate::theme::{bold, ThemePalette};
use crate::widgets::{label, separator};
use crate::AppUi;
use app_config::CoreInfo;
use egui::Ui;
use retro_frontend::types::SettingsTab;

const NAV_BUTTON_CORNER: u8 = 2;
const NAV_BUTTON_LEFT_PAD: f32 = 8.0;
const NAV_BUTTON_GAP: f32 = 4.0;
const NAV_INFO_FONT_SIZE: f32 = 11.0;

fn nav_button(
    ui: &mut Ui,
    search: &str,
    label_text: &str,
    is_selected: bool,
    is_dimmed: bool,
    palette: ThemePalette,
) -> egui::Response {
    let width = ui.available_width();
    let fill_height = ui.spacing().interact_size.y;
    let total_height = fill_height + NAV_BUTTON_GAP;

    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(width, total_height), egui::Sense::click());
    let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(width, fill_height));

    let hovered = resp.hovered();
    let bg = if is_selected {
        palette.selection_bg
    } else if hovered {
        palette.button_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    let text_color = if is_selected {
        palette.readable_text(palette.selection_bg)
    } else {
        palette.text
    };

    let text_avail = (fill_rect.width() - NAV_BUTTON_LEFT_PAD - 4.0).max(1.0);

    let was_truncated = {
        let style_font = egui::TextStyle::Body.resolve(ui.style());
        let unwrapped =
            ui.painter()
                .layout_no_wrap(label_text.to_string(), style_font, egui::Color32::WHITE);
        unwrapped.size().x > text_avail
    };

    ui.scope(|ui| {
        if is_dimmed {
            ui.set_opacity(0.35);
        }

        if bg != egui::Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(fill_rect, egui::CornerRadius::same(NAV_BUTTON_CORNER), bg);
        }

        let mut job = highlight_job(
            label_text,
            search,
            text_color,
            ui.visuals().selection.bg_fill,
            ui.visuals().selection.stroke.color,
        );
        job.wrap = egui::text::TextWrapping {
            max_width: text_avail,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('\u{2026}'),
        };
        let galley = ui.painter().layout_job(job);
        let text_pos = egui::pos2(
            fill_rect.left() + NAV_BUTTON_LEFT_PAD,
            fill_rect.center().y - galley.size().y * 0.5,
        );
        let clipped = ui.painter().with_clip_rect(fill_rect);
        clipped.galley(text_pos, galley, text_color);

        if resp.has_focus() {
            ui.painter().rect_stroke(
                fill_rect,
                egui::CornerRadius::same(NAV_BUTTON_CORNER),
                egui::Stroke::new(1.0, palette.selection),
                egui::StrokeKind::Inside,
            );
        }
    });

    if was_truncated {
        resp.clone().on_hover_text(label_text);
    }

    resp
}

fn nav_core_name_label(ui: &mut Ui, text: &str, palette: ThemePalette) {
    let width = ui.available_width();
    let fill_height = ui.spacing().interact_size.y;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, fill_height), egui::Sense::hover());
    let text_avail = (rect.width() - NAV_BUTTON_LEFT_PAD - 4.0).max(1.0);

    let font = bold(NAV_INFO_FONT_SIZE);
    let was_truncated = {
        let unwrapped =
            ui.painter()
                .layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE);
        unwrapped.size().x > text_avail
    };

    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::text::TextFormat {
            font_id: font,
            color: palette.text,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: text_avail,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    let galley = ui.painter().layout_job(job);
    let text_pos = egui::pos2(
        rect.left() + NAV_BUTTON_LEFT_PAD,
        rect.center().y - galley.size().y * 0.5,
    );
    let clipped = ui.painter().with_clip_rect(rect);
    let dim_color = palette.text.gamma_multiply(0.6);
    clipped.galley(text_pos, galley, dim_color);

    if was_truncated {
        resp.on_hover_text(text);
    }
}

fn render_core_options_subnav(app: &mut AppUi, ui: &mut Ui, search: &str, palette: ThemePalette) {
    let running_stem: Option<String> = app.active_session().and_then(|s| {
        s.core_path
            .lock()
            .unwrap()
            .file_stem()
            .and_then(|f| f.to_str())
            .map(String::from)
    });
    let stem = app
        .core_options_nav
        .selected_stem
        .clone()
        .filter(|s| app.available_cores.iter().any(|(k, _)| k == s))
        .or_else(|| running_stem.clone())
        .or_else(|| app.available_cores.first().map(|(k, _)| k.clone()));

    let Some(stem) = stem else {
        return;
    };

    let options_opt = app.selected_core_options(&stem);

    let categories: Vec<(String, String, bool)> = match &options_opt {
        Some(o) => {
            let search_lower = search.to_lowercase();
            let mut v: Vec<(String, String, bool)> = o
                .categories
                .iter()
                .map(|c| {
                    let matches = search.is_empty()
                        || c.desc.to_lowercase().contains(&search_lower)
                        || o.options.iter().any(|opt| {
                            opt.category.as_deref() == Some(c.key.as_str())
                                && (opt.desc.to_lowercase().contains(&search_lower)
                                    || opt.key.to_lowercase().contains(&search_lower))
                        });
                    (c.key.clone(), c.desc.clone(), matches)
                })
                .collect();
            if o.options.iter().any(|opt| opt.category.is_none()) {
                let general_matches = search.is_empty()
                    || o.options.iter().any(|opt| {
                        opt.category.is_none()
                            && (opt.desc.to_lowercase().contains(&search_lower)
                                || opt.key.to_lowercase().contains(&search_lower))
                    });
                v.push((
                    "__general__".to_string(),
                    app.translations
                        .get_settings("core_options_category_general")
                        .to_string(),
                    general_matches,
                ));
            }
            v
        }
        None => Vec::new(),
    };

    if categories.is_empty() {
        return;
    }

    if let Some(sel) = app.core_options_nav.selected_category.as_deref() {
        if !categories.iter().any(|(k, _, _)| k == sel) {
            app.core_options_nav.selected_category = None;
        }
    }

    let core_display = CoreInfo::lookup(&stem)
        .map(|i| i.display_name.to_string())
        .unwrap_or_else(|| stem.clone());
    nav_core_name_label(ui, &core_display, palette);

    let on_core_options_tab = app.current_tab == SettingsTab::CoreOptions;

    for (key, category_label, matches) in &categories {
        let is_selected = on_core_options_tab
            && app.core_options_nav.selected_category.as_deref() == Some(key.as_str());
        let is_dimmed = !*matches && !is_selected;
        let resp = nav_button(ui, search, category_label, is_selected, is_dimmed, palette);
        if resp.clicked() {
            app.current_tab = SettingsTab::CoreOptions;
            app.core_options_nav.selected_category = Some(key.clone());
            resp.scroll_to_me(None);
        }
    }
}

impl AppUi {
    pub(crate) fn render_settings_nav(&mut self, ui: &mut Ui) {
        let settings_title = self.translations.get_ui("settings").to_string();
        let palette = self.theme_palette;
        let nav_labels: [(SettingsTab, String); 9] = [
            (
                SettingsTab::Interface,
                self.translations.get_ui("interface").to_string(),
            ),
            (
                SettingsTab::Emulation,
                self.translations.get_ui("menu_emulation").to_string(),
            ),
            (
                SettingsTab::Input,
                self.translations.get_ui("input").to_string(),
            ),
            (
                SettingsTab::Video,
                self.translations.get_ui("video").to_string(),
            ),
            (
                SettingsTab::Audio,
                self.translations.get_ui("audio").to_string(),
            ),
            (
                SettingsTab::Shortcuts,
                self.translations.get_ui("shortcuts").to_string(),
            ),
            (
                SettingsTab::Library,
                self.translations.get_ui("library").to_string(),
            ),
            (
                SettingsTab::Bios,
                self.translations.get_ui("bios").to_string(),
            ),
            (
                SettingsTab::CoreManagement,
                self.translations.get_ui("core_management").to_string(),
            ),
        ];

        ui.add_space(8.0);
        label(ui, egui::RichText::new(settings_title).heading());
        separator(ui);

        let search = self.settings_search.clone();
        let search = search.as_str();

        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (tab, tab_label) in &nav_labels {
                let is_selected = self.current_tab == *tab;
                let resp = nav_button(ui, search, tab_label, is_selected, false, palette);
                if resp.clicked() {
                    self.current_tab = *tab;
                }
            }
        });
        separator(ui);

        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            let core_label = self.translations.get_ui("core_options").to_string();
            let is_core_selected = self.current_tab == SettingsTab::CoreOptions
                && self.core_options_nav.selected_category.is_none();
            let resp = nav_button(ui, search, &core_label, is_core_selected, false, palette);
            if resp.clicked() {
                self.current_tab = SettingsTab::CoreOptions;
                self.core_options_nav.selected_category = None;
            }

            render_core_options_subnav(self, ui, search, palette);
        });
    }
}
