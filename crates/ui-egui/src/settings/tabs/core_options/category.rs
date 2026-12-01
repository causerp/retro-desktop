//! Per-category view: heading + selector + scope + option rows for one
//! category + category-scoped footer.

use super::CoreOptionAction;
use crate::settings::common::settings_heading;
use crate::settings::info::OptionMeta;
use crate::AppUi;
use app_config::CoreInfo;
use egui::Ui;
use retro_frontend::session::SessionView;
use retro_frontend::CoreOptions;
use std::collections::HashMap;
use std::sync::Arc;

impl AppUi {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_core_options_category(
        &mut self,
        ui: &mut Ui,
        selected_stem: &str,
        is_running: bool,
        options: CoreOptions,
        session: Option<Arc<SessionView>>,
        category: &str,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let core_display = CoreInfo::lookup(selected_stem)
            .map(|i| i.display_name.to_string())
            .unwrap_or_else(|| selected_stem.to_string());

        let cat_display = if category == "__general__" {
            self.translations
                .get_settings("core_options_category_general")
                .to_string()
        } else {
            options
                .categories
                .iter()
                .find(|c| c.key == category)
                .map(|c| c.desc.clone())
                .unwrap_or_else(|| category.to_string())
        };
        let heading = format!("{} - {}", cat_display, core_display);
        settings_heading(ui, &heading, search);

        self.render_core_selector(ui, selected_stem, /* running */ None);

        let core_overrides = self.load_overrides(selected_stem);

        let mut actions: Vec<CoreOptionAction> = Vec::new();
        self.render_options_for_category(
            ui,
            &options,
            &core_overrides,
            Some(category),
            search,
            new_hover,
            &mut actions,
        );

        let count = count_overrides_in_category(&options, &core_overrides, Some(category));
        let reset_all_action = CoreOptionAction::ResetAll {
            category_filter: Some(category.to_string()),
        };
        self.render_footer(
            ui,
            count,
            Some(reset_all_action),
            &mut actions,
            selected_stem,
            session.as_ref(),
            is_running,
        );
    }
}

fn count_overrides_in_category(
    options: &CoreOptions,
    overrides: &HashMap<String, String>,
    category: Option<&str>,
) -> usize {
    match category {
        None => overrides.len(),
        Some("__general__") => overrides
            .iter()
            .filter(|(k, _)| {
                options
                    .options
                    .iter()
                    .find(|o| &o.key == *k)
                    .is_some_and(|o| o.category.is_none())
            })
            .count(),
        Some(cat) => overrides
            .iter()
            .filter(|(k, _)| {
                options
                    .options
                    .iter()
                    .find(|o| &o.key == *k)
                    .and_then(|o| o.category.as_deref())
                    == Some(cat)
            })
            .count(),
    }
}
