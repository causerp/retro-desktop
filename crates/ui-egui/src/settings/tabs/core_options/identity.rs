//! Core identity card: display name, systems, compatibility pill,
//! notes, and known issues.

use crate::settings::common::settings_heading;
use crate::theme::warning_color;
use crate::widgets::{label, separator};
use crate::AppUi;
use app_config::{Compatibility, ConsoleDb, CoreInfo};
use egui::Ui;

impl AppUi {
    pub(super) fn render_core_identity_card(
        &self,
        ui: &mut Ui,
        info: Option<&'static CoreInfo>,
        search: &str,
    ) {
        let palette = self.theme_palette;
        let Some(info) = info else {
            let msg = self
                .translations
                .get_ui("core_options_unknown_core")
                .to_string();
            label(ui, msg);
            separator(ui);
            return;
        };

        settings_heading(ui, info.display_name, search);

        let sys_names: Vec<&str> = info
            .systems
            .iter()
            .filter_map(|s| ConsoleDb::lookup(s).map(|c| c.display_name))
            .collect();
        if !sys_names.is_empty() {
            let systems = self
                .translations
                .format_settings("core_options_systems", &[("list", &sys_names.join(", "))]);
            label(ui, egui::RichText::new(systems).color(palette.text).weak());
        }

        let warning = warning_color(palette.bg, palette.panel);
        ui.horizontal(|ui| {
            let (compat_label, fill) = match info.compatibility {
                Compatibility::Stable => (
                    self.translations
                        .get_settings("core_options_compat_stable")
                        .to_string(),
                    palette.selection,
                ),
                Compatibility::Experimental => (
                    self.translations
                        .get_settings("core_options_compat_experimental")
                        .to_string(),
                    palette.button_hover,
                ),
                Compatibility::Broken => (
                    self.translations
                        .get_settings("core_options_compat_broken")
                        .to_string(),
                    warning,
                ),
            };
            egui::Frame::default()
                .fill(fill)
                .corner_radius(egui::CornerRadius::same(3))
                .inner_margin(egui::Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    label(
                        ui,
                        egui::RichText::new(compat_label.as_str())
                            .color(palette.readable_text(fill)),
                    );
                });
            if !info.notes.is_empty() {
                label(
                    ui,
                    egui::RichText::new(info.notes).color(palette.text).weak(),
                );
            }
        });

        if !info.known_issues.is_empty() {
            let known_issues = self.translations.format_settings(
                "core_options_known_issues",
                &[("n", &info.known_issues.len().to_string())],
            );
            egui::CollapsingHeader::new(egui::RichText::new(known_issues).color(warning))
                .default_open(false)
                .id_salt(("core_known_issues", info.display_name))
                .show(ui, |ui| {
                    for issue in info.known_issues {
                        ui.horizontal(|ui| {
                            label(ui, egui::RichText::new("!").color(warning));
                            label(ui, *issue);
                        });
                    }
                });
        }

        separator(ui);
    }
}
