//! Status-bar format template. Group 3 of the Interface tab.

use crate::settings::common::settings_checkbox_row;
use crate::settings::info::OptionMeta;
use crate::widgets::{label, string_combo};
use crate::AppUi;
use egui::Ui;

impl AppUi {
    pub(super) fn render_interface_status_bar(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let t_status_bar_enabled = self
            .translations
            .get_settings("status_bar_enabled")
            .to_string();
        let meta_enabled = OptionMeta {
            label: t_status_bar_enabled.clone(),
            description: self
                .translations
                .get_info("status_bar_enabled_desc")
                .to_string(),
            default: "Checked".to_string(),
        };
        let t_status_bar_format = self
            .translations
            .get_settings("status_bar_format")
            .to_string();
        let t_hint = self
            .translations
            .get_info("status_bar_format_hint")
            .to_string();

        const FORMATS: &[&str] = &[
            "{core} | {internal} | {scale} | {shader}",
            "{core} | {internal} -> {display} | {scale} | {shader}",
            "{core} | {internal} -> {draw} ({scale}) | {aspect} | {filter} / {shader}",
            "{core} | {internal} -> {display} ({scale}) (draw {draw}) | {aspect} | {filter} / {shader}",
            "{core} | {internal} | {display} | {draw} | {scale} | {aspect} | {filter} | {shader} | {rewind}",
            "Core: {core} | Internal: {internal} -> Display: {display} | Scale: {scale} | Shader: {shader}",
            "Core: {core} | Internal: {internal} -> Draw: {draw} ({scale}) | Aspect: {aspect} | Filter: {filter} / Shader: {shader}",
            "Core: {core} | Aspect: {aspect} | Internal: {internal} | Display: {display} | Draw: {draw} | Scale: {scale} | Filter: {filter} | Shader: {shader} | Rewind: {rewind}",
        ];
        let presets: Vec<(&str, &str)> = FORMATS.iter().map(|f| (*f, *f)).collect();

        ui.group(|ui| {
            settings_checkbox_row(
                ui,
                &meta_enabled,
                search,
                new_hover,
                true,
                &mut self.config.ui.status_bar_enabled,
            );
            ui.add_space(4.0);
            label(
                ui,
                egui::RichText::new(&t_status_bar_format).font(crate::theme::bold(14.0)),
            );
            ui.add_space(4.0);

            let width = ui.available_width().max(200.0);
            let tooltip_current = self.config.ui.status_bar_format.clone();
            let resp = string_combo(
                ui,
                "status_bar_format",
                &mut self.config.ui.status_bar_format,
                &presets,
                width,
                false,
            );
            resp.on_hover_text(&tooltip_current);

            ui.add_space(6.0);
            label(
                ui,
                egui::RichText::new("Preview").font(crate::theme::bold(13.0)),
            );
            let preview = status_preview(self);
            egui::Frame::default()
                .fill(self.theme_palette.bg)
                .stroke(egui::Stroke::new(1.0, self.theme_palette.separator))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(preview).color(self.theme_palette.text),
                        )
                        .truncate(),
                    );
                });

            ui.add_space(4.0);
            label(ui, egui::RichText::new(&t_hint).weak().small());
        });
    }
}

fn status_preview(app: &AppUi) -> String {
    let t = &app.translations;
    let filter = if app.config.global.video_filter == "bilinear" {
        t.get_ui("status_filter_bilinear").to_string()
    } else {
        t.get_ui("status_filter_nearest").to_string()
    };
    let shader = match app.config.global.video_shader.as_str() {
        "super_eagle" => t.get_settings("video_shader_super_eagle").to_string(),
        "mmpx" => t.get_settings("video_shader_mmpx").to_string(),
        "2xsai" => t.get_settings("video_shader_2xsai").to_string(),
        "bicubic" => t.get_settings("video_shader_bicubic").to_string(),
        "xbrz" => t.get_settings("video_shader_xbrz").to_string(),
        _ => t.get_settings("video_shader_none").to_string(),
    };
    let aspect = match app.config.video.aspect_ratio.as_str() {
        "4:3" => "4:3".to_string(),
        "16:9" => "16:9".to_string(),
        "square" => t.get_settings("video_aspect_square").to_string(),
        "stretch" => t.get_settings("video_aspect_stretch").to_string(),
        _ => t.get_settings("video_aspect_core").to_string(),
    };
    let vars: [(&str, &str); 9] = [
        ("core", "SwanStation"),
        ("internal", "320x240"),
        ("draw", "1280x960"),
        ("display", "1280x960"),
        ("scale", "4x"),
        ("filter", filter.as_str()),
        ("shader", shader.as_str()),
        ("aspect", aspect.as_str()),
        ("rewind", "5.0s/1f"),
    ];
    let mut result = app.config.ui.status_bar_format.clone();
    for (name, value) in vars {
        result = result.replace(&format!("{{{}}}", name), value);
    }
    result
}
