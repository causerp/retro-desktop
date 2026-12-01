//! Summary view: selector + scope + identity card + counts + footer
//! over all options in scope. Also owns the "not ready" state shown
//! while introspection is in flight.

use super::CoreOptionAction;
use crate::settings::common::settings_heading;
use crate::theme::warning_color;
use crate::widgets::{button, label, spinner};
use crate::AppUi;
use app_config::CoreInfo;
use egui::Ui;
use retro_frontend::session::SessionView;
use retro_frontend::CoreCacheEntry;
use retro_frontend::CoreOptions;
use std::sync::Arc;

impl AppUi {
    pub(super) fn render_core_options_summary(
        &mut self,
        ui: &mut Ui,
        selected_stem: &str,
        is_running: bool,
        options_opt: Option<CoreOptions>,
        session: Option<Arc<SessionView>>,
        search: &str,
    ) {
        let heading = self.translations.get_ui("core_options").to_string();
        settings_heading(ui, &heading, search);

        self.render_core_selector(ui, selected_stem, /* running */ None);

        if options_opt.is_none() {
            self.render_not_ready_state(ui, selected_stem, is_running);
            return;
        }

        let options = options_opt.as_ref().unwrap();

        self.render_core_identity_card(ui, CoreInfo::lookup(selected_stem), search);

        let n = options.options.len();
        let cat_count = options.categories.len()
            + usize::from(options.options.iter().any(|o| o.category.is_none()));
        let count_text = self.translations.format_settings(
            "core_options_summary_count",
            &[
                ("n", &n.to_string()),
                ("categories", &cat_count.to_string()),
            ],
        );
        label(ui, egui::RichText::new(count_text).weak());

        let core_overrides = self.load_overrides(selected_stem);
        let count = core_overrides.len();
        self.render_footer(
            ui,
            count,
            Some(CoreOptionAction::ResetAll {
                category_filter: None,
            }),
            &mut Vec::new(),
            selected_stem,
            session.as_ref(),
            is_running,
        );
    }

    fn render_not_ready_state(&mut self, ui: &mut Ui, selected_stem: &str, is_running: bool) {
        let cache = self.core_options_cache.lock().unwrap();
        let entry = cache.get(selected_stem).cloned();
        drop(cache);

        ui.add_space(8.0);
        match entry {
            Some(CoreCacheEntry::Scanning) => {
                ui.horizontal(|ui| {
                    spinner(ui);
                    label(
                        ui,
                        self.translations
                            .get_settings("core_options_scanning")
                            .to_string(),
                    );
                });
            }
            Some(CoreCacheEntry::Failed(e)) => {
                let palette = self.theme_palette;
                let warning = warning_color(palette.bg, palette.panel);
                ui.horizontal(|ui| {
                    label(ui, egui::RichText::new("!").color(warning).size(18.0));
                    let msg = self
                        .translations
                        .format_settings("core_options_introspect_failed", &[("msg", e.as_str())]);
                    label(ui, msg);
                });
                self.render_scan_button(ui, selected_stem);
            }
            _ => {
                label(
                    ui,
                    if is_running {
                        self.translations
                            .get_settings("core_options_no_live_options")
                            .to_string()
                    } else {
                        self.translations
                            .get_settings("core_options_not_scanned")
                            .to_string()
                    },
                );
                self.render_scan_button(ui, selected_stem);
            }
        }
    }

    fn render_scan_button(&mut self, ui: &mut Ui, stem: &str) {
        if button(
            ui,
            self.translations.get_settings("core_options_scan_button"),
        )
        .clicked()
        {
            self.core_options_nav
                .auto_scan_fired
                .insert(stem.to_string());
            self.core_options_cache
                .lock()
                .unwrap()
                .insert(stem.to_string(), CoreCacheEntry::Scanning);
            if let Err(e) = self.core_scan_trigger.send(stem.to_string()) {
                log::error!("Failed to send introspection trigger for {}: {}", stem, e);
            }
        }
    }
}
