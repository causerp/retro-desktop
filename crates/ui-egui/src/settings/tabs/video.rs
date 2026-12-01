//! Video tab: filter, window size, aspect, hardware rendering.
//! `hw_fallback_to_software` is disabled when `hw_render == "disabled"`.

use crate::settings::common::{
    settings_checkbox_row, settings_heading, settings_row_meta, COMBO_WIDTH,
};
use crate::settings::info::OptionMeta;
use crate::widgets::{select_combo, ComboItem};
use crate::AppUi;
use egui::Ui;

impl AppUi {
    pub(crate) fn render_settings_tab_video(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let wine = retro_frontend::bootstrap::is_running_under_wine();
        let t_heading = self.translations.get_ui("video").to_string();
        let t_video_filter = self.translations.get_settings("video_filter").to_string();
        let t_nearest = self
            .translations
            .get_settings("video_filter_nearest")
            .to_string();
        let t_bilinear = self
            .translations
            .get_settings("video_filter_bilinear")
            .to_string();
        let t_shader = self.translations.get_settings("video_shader").to_string();
        let t_shader_none = self
            .translations
            .get_settings("video_shader_none")
            .to_string();
        let t_shader_super_eagle = self
            .translations
            .get_settings("video_shader_super_eagle")
            .to_string();
        let t_shader_xbrz = self
            .translations
            .get_settings("video_shader_xbrz")
            .to_string();
        let t_shader_bicubic = self
            .translations
            .get_settings("video_shader_bicubic")
            .to_string();
        let t_shader_mmpx = self
            .translations
            .get_settings("video_shader_mmpx")
            .to_string();
        let t_shader_2xsai = self
            .translations
            .get_settings("video_shader_2xsai")
            .to_string();
        let t_aspect = self
            .translations
            .get_settings("video_aspect_ratio")
            .to_string();
        let t_keep_aspect = self
            .translations
            .get_settings("video_keep_aspect")
            .to_string();
        let t_integer_scale = self
            .translations
            .get_settings("video_integer_scale")
            .to_string();
        let t_hw_render = self
            .translations
            .get_settings("video_hw_render")
            .to_string();
        let t_hw_fallback = self
            .translations
            .get_settings("video_hw_fallback")
            .to_string();

        let meta_filter = OptionMeta {
            label: t_video_filter.clone(),
            description: self.translations.get_info("video_filter_desc").to_string(),
            default: t_nearest.clone(),
        };
        let meta_shader = OptionMeta {
            label: t_shader.clone(),
            description: if wine {
                self.translations
                    .get_info("video_shader_wine_desc")
                    .to_string()
            } else {
                self.translations.get_info("video_shader_desc").to_string()
            },
            default: t_shader_2xsai.clone(),
        };
        let meta_aspect = OptionMeta {
            label: t_aspect.clone(),
            description: self
                .translations
                .get_info("video_aspect_ratio_desc")
                .to_string(),
            default: aspect_label(&self.translations, "square"),
        };
        let meta_keep_aspect = OptionMeta {
            label: t_keep_aspect.clone(),
            description: self
                .translations
                .get_info("video_keep_aspect_desc")
                .to_string(),
            default: "Checked".to_string(),
        };
        let meta_integer_scale = OptionMeta {
            label: t_integer_scale.clone(),
            description: self
                .translations
                .get_info("video_integer_scale_desc")
                .to_string(),
            default: "Unchecked".to_string(),
        };
        let meta_hw_render = OptionMeta {
            label: t_hw_render.clone(),
            description: self
                .translations
                .get_info("video_hw_render_desc")
                .to_string(),
            default: hw_render_label(&self.translations, "auto"),
        };
        let meta_hw_fallback = OptionMeta {
            label: t_hw_fallback.clone(),
            description: self
                .translations
                .get_info("video_hw_fallback_desc")
                .to_string(),
            default: "Checked".to_string(),
        };

        settings_heading(ui, t_heading.as_str(), search);
        ui.group(|ui| {
            ui.add_enabled_ui(wine || self.config.global.video_shader == "none", |ui| {
                settings_row_meta(ui, &meta_filter, search, new_hover, |ui| {
                    let items = vec![
                        ComboItem::item("nearest", t_nearest.as_str()),
                        ComboItem::item("bilinear", t_bilinear.as_str()),
                    ];
                    if let Some(v) = select_combo(
                        ui,
                        "vf",
                        &self.config.global.video_filter,
                        &items,
                        COMBO_WIDTH,
                        COMBO_WIDTH,
                        false,
                    ) {
                        self.config.global.video_filter = v;
                    }
                });
            });

            ui.add_enabled_ui(!wine, |ui| {
                settings_row_meta(ui, &meta_shader, search, new_hover, |ui| {
                    let items = vec![
                        ComboItem::item("none", t_shader_none.as_str()),
                        ComboItem::item("2xsai", t_shader_2xsai.as_str()),
                        ComboItem::item("bicubic", t_shader_bicubic.as_str()),
                        ComboItem::item("mmpx", t_shader_mmpx.as_str()),
                        ComboItem::item("super_eagle", t_shader_super_eagle.as_str()),
                        ComboItem::item("xbrz", t_shader_xbrz.as_str()),
                    ];
                    if let Some(v) = select_combo(
                        ui,
                        "vshader",
                        &self.config.global.video_shader,
                        &items,
                        COMBO_WIDTH,
                        COMBO_WIDTH,
                        false,
                    ) {
                        self.config.global.video_shader = v;
                    }
                });
            });

            settings_row_meta(ui, &meta_aspect, search, new_hover, |ui| {
                let items: Vec<ComboItem> = ["core", "4:3", "16:9", "square", "stretch"]
                    .iter()
                    .map(|key| ComboItem::item(*key, aspect_label(&self.translations, key)))
                    .collect();
                if let Some(v) = select_combo(
                    ui,
                    "video_aspect",
                    &self.config.video.aspect_ratio,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    false,
                ) {
                    self.config.video.aspect_ratio = v;
                }
            });

            settings_checkbox_row(
                ui,
                &meta_keep_aspect,
                search,
                new_hover,
                self.config.video.aspect_ratio == "stretch",
                &mut self.config.video.keep_aspect,
            );

            settings_checkbox_row(
                ui,
                &meta_integer_scale,
                search,
                new_hover,
                true,
                &mut self.config.video.integer_scale,
            );

            settings_row_meta(ui, &meta_hw_render, search, new_hover, |ui| {
                let items: Vec<ComboItem> = ["auto", "disabled", "vulkan", "d3d12", "d3d11"]
                    .iter()
                    .map(|key| ComboItem::item(*key, hw_render_label(&self.translations, key)))
                    .collect();
                if let Some(v) = select_combo(
                    ui,
                    "video_hw_render",
                    &self.config.video.hw_render,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    false,
                ) {
                    self.config.video.hw_render = v;
                }
            });

            let hw_fallback_enabled = self.config.video.hw_render != "disabled";
            settings_checkbox_row(
                ui,
                &meta_hw_fallback,
                search,
                new_hover,
                hw_fallback_enabled,
                &mut self.config.video.hw_fallback_to_software,
            );
        });
    }
}

fn aspect_label(t: &app_config::Translations, key: &str) -> String {
    match key {
        "core" => t.get_settings("video_aspect_core").to_string(),
        "4:3" => t.get_settings("video_aspect_4_3").to_string(),
        "16:9" => t.get_settings("video_aspect_16_9").to_string(),
        "square" => t.get_settings("video_aspect_square").to_string(),
        "stretch" => t.get_settings("video_aspect_stretch").to_string(),
        other => other.to_string(),
    }
}

fn hw_render_label(t: &app_config::Translations, key: &str) -> String {
    match key {
        "auto" => t.get_settings("video_hw_render_auto").to_string(),
        "disabled" => t.get_settings("video_hw_render_disabled").to_string(),
        "vulkan" => t.get_settings("video_hw_render_vulkan").to_string(),
        "d3d12" => t.get_settings("video_hw_render_d3d12").to_string(),
        "d3d11" => t.get_settings("video_hw_render_d3d11").to_string(),
        other => other.to_string(),
    }
}
