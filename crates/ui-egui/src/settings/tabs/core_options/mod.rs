//! Core Settings tab: summary + per-category views.

mod category;
mod identity;
mod rows;
mod selector;
mod summary;

use crate::settings::info::OptionMeta;
use crate::widgets::{label, separator, Button};
use crate::AppUi;
use egui::Ui;
use retro_frontend::session::SessionView;
use retro_frontend::settings::core_options_apply::{
    apply_reset_all_core_options, apply_reset_core_option, apply_set_core_option,
    introspect_to_core_options, SessionContext,
};
use retro_frontend::settings::types::CoreSettingsScope;
use retro_frontend::CoreCacheEntry;
use retro_frontend::CoreOptions;
use std::collections::HashMap;
use std::sync::Arc;

pub(super) const DOT_COL_W: f32 = 8.0;
pub(super) const RESET_BTN_W: f32 = 20.0;
pub(super) const RESET_TO_WIDGET_GAP: f32 = 6.0;
pub(super) const RIGHT_GAP: f32 = 12.0;
pub(super) const ROW_HEIGHT: f32 = 20.0;
pub(super) const WIDGET_COL_W: f32 = 200.0;
pub(super) const WIDGET_POPUP_W: f32 = WIDGET_COL_W * 2.0;

#[derive(Clone)]
pub(super) enum CoreOptionAction {
    Set { key: String, value: String },
    Reset { key: String, default: String },
    ResetAll { category_filter: Option<String> },
}

impl AppUi {
    fn session_ctx(&self, session: Option<&Arc<SessionView>>) -> Option<SessionContext> {
        session.map(|s| SessionContext { id: s.id })
    }

    fn apply_set_core_option(
        &mut self,
        session: Option<&Arc<SessionView>>,
        core_stem: &str,
        scope: CoreSettingsScope,
        key: &str,
        value: String,
    ) -> Result<(), String> {
        let ctx = self.session_ctx(session);
        apply_set_core_option(
            &mut self.config,
            &self.config_path,
            &self.api,
            ctx,
            core_stem,
            scope,
            key,
            value,
        )
    }

    fn apply_reset_core_option(
        &mut self,
        session: Option<&Arc<SessionView>>,
        core_stem: &str,
        scope: CoreSettingsScope,
        key: &str,
        default: &str,
    ) -> Result<(), String> {
        let ctx = self.session_ctx(session);
        apply_reset_core_option(
            &mut self.config,
            &self.config_path,
            &self.api,
            ctx,
            core_stem,
            scope,
            key,
            default,
        )
    }

    fn apply_reset_all_core_options(
        &mut self,
        session: Option<&Arc<SessionView>>,
        core_stem: &str,
        scope: CoreSettingsScope,
        category_filter: Option<&str>,
        declared: Option<&CoreOptions>,
    ) -> Result<(), String> {
        let ctx = self.session_ctx(session);
        apply_reset_all_core_options(
            &mut self.config,
            &self.config_path,
            &self.api,
            ctx,
            core_stem,
            scope,
            category_filter,
            declared,
        )
    }

    pub(crate) fn selected_core_options(&self, stem: &str) -> Option<CoreOptions> {
        let session = self.active_session();
        let running_stem = session.as_ref().and_then(|s| {
            s.core_path
                .lock()
                .unwrap()
                .file_stem()
                .and_then(|f| f.to_str())
                .map(String::from)
        });

        if running_stem.as_deref() == Some(stem) {
            session.map(|s| s.shared_state.options.lock().unwrap().clone())
        } else {
            let cache = self.core_options_cache.lock().unwrap();
            match cache.get(stem) {
                Some(CoreCacheEntry::Ok(out)) => Some(introspect_to_core_options(out)),
                _ => None,
            }
        }
    }

    pub(crate) fn render_settings_tab_core_options(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let session = self.active_session();
        let running_stem: Option<String> = session.as_ref().and_then(|s| {
            s.core_path
                .lock()
                .unwrap()
                .file_stem()
                .and_then(|f| f.to_str())
                .map(String::from)
        });

        if let Some(running) = running_stem.as_ref() {
            if self.core_options_nav.last_running_stem.as_deref() != Some(running.as_str()) {
                self.core_options_nav.last_running_stem = Some(running.clone());
                self.core_options_nav.selected_stem = Some(running.clone());
                self.core_options_nav.selected_category = None;
            }
        } else {
            self.core_options_nav.last_running_stem = None;
        }

        let selected_stem: String = self
            .core_options_nav
            .selected_stem
            .clone()
            .filter(|s| self.available_cores.iter().any(|(k, _)| k == s) && self.is_core_enabled(s))
            .or_else(|| {
                running_stem
                    .clone()
                    .filter(|s| self.available_cores.iter().any(|(k, _)| k == s))
            })
            .or_else(|| {
                let mut enabled: Vec<&(String, std::path::PathBuf)> = self
                    .available_cores
                    .iter()
                    .filter(|(k, _)| self.is_core_enabled(k))
                    .collect();
                enabled.sort_by(|a, b| a.0.cmp(&b.0));
                enabled.first().map(|(k, _)| k.clone())
            })
            .unwrap_or_default();

        if selected_stem.is_empty() {
            label(
                ui,
                self.translations
                    .get_settings("core_options_no_cores")
                    .to_string(),
            );
            return;
        }

        let is_running = running_stem.as_ref() == Some(&selected_stem);

        if !is_running {
            self.maybe_auto_scan(&selected_stem);
        }

        let options_opt = self.selected_core_options(&selected_stem);

        let category = self.core_options_nav.selected_category.clone();
        if category.is_some() && options_opt.is_none() {
            self.core_options_nav.selected_category = None;
        }

        match self.core_options_nav.selected_category.clone() {
            None => self.render_core_options_summary(
                ui,
                &selected_stem,
                is_running,
                options_opt,
                session,
                search,
            ),
            Some(cat) => self.render_core_options_category(
                ui,
                &selected_stem,
                is_running,
                options_opt.unwrap(),
                session,
                &cat,
                search,
                new_hover,
            ),
        }
    }

    pub(super) fn load_overrides(&self, selected_stem: &str) -> HashMap<String, String> {
        self.config
            .core_options
            .get(selected_stem)
            .cloned()
            .unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_footer(
        &mut self,
        ui: &mut Ui,
        override_count: usize,
        reset_all_action: Option<CoreOptionAction>,
        actions: &mut Vec<CoreOptionAction>,
        selected_stem: &str,
        session: Option<&Arc<SessionView>>,
        is_running: bool,
    ) {
        let count_text = if override_count == 1 {
            self.translations
                .get_settings("core_options_overrides_singular")
                .to_string()
        } else {
            self.translations.format_settings(
                "core_options_overrides_plural",
                &[("n", &override_count.to_string())],
            )
        };
        let footer_text = count_text;

        let reset_all_label = self
            .translations
            .get_settings("core_options_reset_all")
            .to_string();
        ui.add_space(8.0);
        separator(ui);
        ui.horizontal(|ui| {
            label(ui, footer_text);
            if ui
                .add_enabled(override_count > 0, Button::new(reset_all_label))
                .clicked()
            {
                if let Some(a) = reset_all_action.clone() {
                    actions.push(a);
                }
            }
        });

        let session_for_writes: Option<&Arc<SessionView>> = if is_running { session } else { None };
        for action in actions.drain(..) {
            match action {
                CoreOptionAction::Set { key, value } => {
                    if let Err(e) = self.apply_set_core_option(
                        session_for_writes,
                        selected_stem,
                        CoreSettingsScope::Core,
                        &key,
                        value,
                    ) {
                        log::warn!("core_options: set {} failed: {}", key, e);
                    }
                }
                CoreOptionAction::Reset { key, default } => {
                    if let Err(e) = self.apply_reset_core_option(
                        session_for_writes,
                        selected_stem,
                        CoreSettingsScope::Core,
                        &key,
                        &default,
                    ) {
                        log::warn!("core_options: reset {} failed: {}", key, e);
                    }
                }
                CoreOptionAction::ResetAll { category_filter } => {
                    let declared = self.selected_core_options(selected_stem);
                    if let Err(e) = self.apply_reset_all_core_options(
                        session_for_writes,
                        selected_stem,
                        CoreSettingsScope::Core,
                        category_filter.as_deref(),
                        declared.as_ref(),
                    ) {
                        log::warn!("core_options: reset all failed: {}", e);
                    }
                }
            }
        }
    }

    fn maybe_auto_scan(&mut self, stem: &str) {
        let needs_scan = {
            let cache = self.core_options_cache.lock().unwrap();
            matches!(
                cache.get(stem),
                None | Some(CoreCacheEntry::NotScanned | CoreCacheEntry::Failed(_))
            )
        };
        if !needs_scan {
            return;
        }
        if !self
            .core_options_nav
            .auto_scan_fired
            .insert(stem.to_string())
        {
            return;
        }
        self.core_options_cache
            .lock()
            .unwrap()
            .insert(stem.to_string(), CoreCacheEntry::Scanning);
        if let Err(e) = self.core_scan_trigger.send(stem.to_string()) {
            log::error!("Failed to send introspection trigger for {}: {}", stem, e);
        }
    }
}
