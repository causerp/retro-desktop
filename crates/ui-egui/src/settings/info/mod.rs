//! Bottom info panel for the settings window. Warnings (if any), then
//! `Title | Default Value`, then description + hover hint when nothing
//! is hovered. §5.6.1.

mod collect;

use crate::widgets::label;
use crate::AppUi;
use egui::Ui;

use collect::section_info;

pub(crate) use retro_frontend::settings::types::OptionMeta;

#[derive(Clone, Debug)]
pub(crate) enum InfoLine {
    Warning(String),
    Info(String),
}

const MAX_LINES_SHOWN: usize = 5;

impl AppUi {
    pub(crate) fn render_info_panel(&mut self, ui: &mut Ui) {
        let palette = self.theme_palette;
        let text_color = palette.readable_text(palette.stripe);
        let info_lines = self.collect_info_lines();
        let t = &self.translations;

        ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);

        egui::Frame::default()
            .fill(palette.stripe)
            .stroke(egui::Stroke::new(1.0, palette.separator))
            .outer_margin(egui::Margin {
                left: 0,
                right: 0,
                top: 6,
                bottom: 0,
            })
            .inner_margin(egui::Margin {
                left: 6,
                right: 6,
                top: 2,
                bottom: 2,
            })
            .show(ui, |ui| {
                ui.style_mut().spacing.scroll.fade.strength = 0.0;

                egui::ScrollArea::vertical()
                    .id_salt("settings_info_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let content_rect = ui.max_rect();

                        if !info_lines.is_empty() {
                            let shown = info_lines.len().min(MAX_LINES_SHOWN);
                            for line in &info_lines[..shown] {
                                match line {
                                    InfoLine::Warning(text) => {
                                        let warning_color = palette.warning_color();
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            label(
                                                ui,
                                                egui::RichText::new("⚠ ")
                                                    .color(warning_color)
                                                    .size(16.0),
                                            );
                                            label(ui, egui::RichText::new(text).color(text_color));
                                        });
                                    }
                                    InfoLine::Info(text) => {
                                        label(ui, egui::RichText::new(text).color(text_color));
                                    }
                                }
                            }
                            if info_lines.len() > shown {
                                label(
                                    ui,
                                    egui::RichText::new(format!(
                                        "and {} more...",
                                        info_lines.len() - shown
                                    ))
                                    .color(text_color),
                                );
                            }
                            ui.add_space(2.0);
                            let sep_y = ui.cursor().top();
                            ui.painter().line_segment(
                                [
                                    egui::pos2(content_rect.left(), sep_y),
                                    egui::pos2(content_rect.right(), sep_y),
                                ],
                                egui::Stroke::new(1.0, text_color),
                            );
                            ui.add_space(2.0);
                        }

                        let (title, description, default, hovered) =
                            if let Some(meta) = &self.settings_hover_info {
                                if !meta.description.is_empty() {
                                    (
                                        meta.label.clone(),
                                        meta.description.clone(),
                                        meta.default.clone(),
                                        true,
                                    )
                                } else {
                                    let (t_title, t_desc) = section_info(self.current_tab, t);
                                    (t_title, t_desc, String::new(), false)
                                }
                            } else {
                                let (t_title, t_desc) = section_info(self.current_tab, t);
                                (t_title, t_desc, String::new(), false)
                            };

                        let title_resp = ui
                            .horizontal(|ui| {
                                label(
                                    ui,
                                    egui::RichText::new(&title)
                                        .font(crate::theme::bold(14.0))
                                        .color(text_color),
                                );
                                if !default.is_empty() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            label(
                                                ui,
                                                egui::RichText::new(&default).color(text_color),
                                            );
                                            ui.add_space(4.0);
                                            label(
                                                ui,
                                                egui::RichText::new(format!(
                                                    "{}:",
                                                    t.get_info("settings_default_label")
                                                ))
                                                .font(crate::theme::bold(14.0))
                                                .color(text_color),
                                            );
                                        },
                                    );
                                }
                            })
                            .response;

                        let sep_y = title_resp.rect.bottom() + 2.0;
                        ui.painter().line_segment(
                            [
                                egui::pos2(content_rect.left(), sep_y),
                                egui::pos2(content_rect.right(), sep_y),
                            ],
                            egui::Stroke::new(1.0, text_color),
                        );
                        ui.add_space(2.0);

                        label(ui, egui::RichText::new(description).color(text_color));
                        if !hovered {
                            label(
                                ui,
                                egui::RichText::new(t.get_info("settings_hover_hint"))
                                    .color(text_color),
                            );
                        }
                    });
            });
    }
}
