//! Language, theme, UI font, and zoom. Group 1 of the Interface tab.

use crate::settings::common::{settings_checkbox_row, settings_row_meta, COMBO_WIDTH};
use crate::settings::info::OptionMeta;
use crate::theme::Theme;
use crate::widgets::{button, editable_combo, select_combo, ComboItem, EDITABLE_COMBO_WIDTH};
use crate::AppUi;
use app_config::Translations;
use egui::Ui;

impl AppUi {
    pub(super) fn render_interface_appearance(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let t_language = self.translations.get_settings("language").to_string();
        let t_theme = self.translations.get_settings("theme").to_string();
        let t_osd_theme = self.translations.get_settings("osd_theme").to_string();
        let t_osd_same = self.translations.get_settings("osd_theme_same").to_string();
        let t_ui_font = self.translations.get_settings("ui_font").to_string();
        let t_osd_toasts = self
            .translations
            .get_settings("osd_notifications")
            .to_string();
        let t_zoom = self.translations.get_settings("zoom_factor").to_string();
        let t_reset = self.translations.get_settings("reset").to_string();
        let t_dark_themes = self.translations.get_settings("dark_themes").to_string();
        let t_light_themes = self.translations.get_settings("light_themes").to_string();

        let meta_language = OptionMeta {
            label: t_language.clone(),
            description: self.translations.get_info("language_desc").to_string(),
            default: Translations::native_name("en-US")
                .unwrap_or("English")
                .to_string(),
        };
        let meta_theme = OptionMeta {
            label: t_theme.clone(),
            description: self.translations.get_info("theme_desc").to_string(),
            default: "Fusion".to_string(),
        };
        let meta_osd_theme = OptionMeta {
            label: t_osd_theme.clone(),
            description: self.translations.get_info("osd_theme_desc").to_string(),
            default: t_osd_same.clone(),
        };
        let meta_osd_toasts = OptionMeta {
            label: t_osd_toasts.clone(),
            description: self
                .translations
                .get_info("osd_notifications_desc")
                .to_string(),
            default: "Checked".to_string(),
        };
        let meta_ui_font = OptionMeta {
            label: t_ui_font.clone(),
            description: self.translations.get_info("ui_font_desc").to_string(),
            default: "Embedded (Inter)".to_string(),
        };
        let meta_zoom = OptionMeta {
            label: t_zoom.clone(),
            description: self.translations.get_info("zoom_factor_desc").to_string(),
            default: String::new(),
        };

        ui.group(|ui| {
            let lang_before = self.config.global.language.clone();
            settings_row_meta(ui, &meta_language, search, new_hover, |ui| {
                let items: Vec<ComboItem> = Translations::supported()
                    .map(|(code, native)| ComboItem::item(code, native))
                    .collect();
                if let Some(v) = select_combo(
                    ui,
                    "lang",
                    &self.config.global.language,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    true,
                ) {
                    self.config.global.language = v;
                }
            });
            if self.config.global.language != lang_before {
                self.translations = Translations::load(&self.config.global.language);
                self.action_set_language(self.config.global.language.clone());
            }

            settings_row_meta(ui, &meta_theme, search, new_hover, |ui| {
                let mut items: Vec<ComboItem> = Vec::new();
                for t in Theme::SYSTEM {
                    items.push(ComboItem::item(t.config_value(), t.label()));
                }
                items.push(ComboItem::Separator);
                items.push(ComboItem::header(t_dark_themes.clone()));
                for t in Theme::DARK {
                    items.push(ComboItem::item(t.config_value(), t.label()));
                }
                items.push(ComboItem::Separator);
                items.push(ComboItem::header(t_light_themes.clone()));
                for t in Theme::LIGHT {
                    items.push(ComboItem::item(t.config_value(), t.label()));
                }
                if let Some(v) = select_combo(
                    ui,
                    "theme",
                    &self.config.global.theme,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    true,
                ) {
                    self.config.global.theme = v;
                }
            });

            settings_row_meta(ui, &meta_osd_theme, search, new_hover, |ui| {
                let mut items: Vec<ComboItem> = vec![ComboItem::item("", t_osd_same.clone())];
                for t in Theme::SYSTEM {
                    items.push(ComboItem::item(t.config_value(), t.label()));
                }
                items.push(ComboItem::Separator);
                items.push(ComboItem::header(t_dark_themes.clone()));
                for t in Theme::DARK {
                    items.push(ComboItem::item(t.config_value(), t.label()));
                }
                items.push(ComboItem::Separator);
                items.push(ComboItem::header(t_light_themes.clone()));
                for t in Theme::LIGHT {
                    items.push(ComboItem::item(t.config_value(), t.label()));
                }
                let current = self.config.global.osd_theme.clone().unwrap_or_default();
                if let Some(v) = select_combo(
                    ui,
                    "osd_theme",
                    &current,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    true,
                ) {
                    self.config.global.osd_theme = (!v.is_empty()).then_some(v);
                }
            });

            settings_checkbox_row(
                ui,
                &meta_osd_toasts,
                search,
                new_hover,
                true,
                &mut self.config.ui.osd_notifications,
            );

            settings_row_meta(ui, &meta_ui_font, search, new_hover, |ui| {
                let items = vec![
                    ComboItem::item("embedded", "Embedded (Inter)"),
                    ComboItem::item("system", "System Default"),
                    ComboItem::item("default", "egui (Ubuntu-Light)"),
                ];
                if let Some(v) = select_combo(
                    ui,
                    "ui_font",
                    &self.config.ui.ui_font,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    false,
                ) {
                    self.config.ui.ui_font = v;
                }
            });

            settings_row_meta(ui, &meta_zoom, search, new_hover, |ui| {
                let old_zoom = self.config.ui.zoom_factor;
                let mut pct = (old_zoom * 100.0).round() as u32;
                editable_combo(
                    ui,
                    "zoom_factor",
                    &mut pct,
                    &[80, 90, 100, 110, 125, 150, 175, 200, 250, 300],
                    "%",
                    EDITABLE_COMBO_WIDTH,
                    EDITABLE_COMBO_WIDTH,
                    |v| v.to_string(),
                    |s| s.trim().trim_end_matches('%').trim().parse::<u32>().ok(),
                    |v| v.clamp(80, 400),
                    false,
                );

                let new_zoom = pct as f32 / 100.0;
                if (new_zoom - old_zoom).abs() > 0.001 {
                    self.config.ui.zoom_factor = new_zoom;
                }

                if button(ui, t_reset.as_str()).clicked() {
                    self.config.ui.zoom_factor = 1.0;
                }
            });
        });
    }
}
