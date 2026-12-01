//! Core selector combo with per-core scan-status badge.

use crate::widgets::{select_combo, ComboItem};
use crate::AppUi;
use egui::Ui;
use retro_frontend::CoreCacheEntry;
use std::collections::HashMap;

pub(super) struct SelectorEntry {
    pub(super) stem: String,
    pub(super) display: String,
    pub(super) badge: String,
    pub(super) tooltip: Option<String>,
}

const SELECTOR_WIDTH: f32 = 380.0;

impl AppUi {
    pub(super) fn render_core_selector(
        &mut self,
        ui: &mut Ui,
        selected_stem: &str,
        running_stem: Option<&str>,
    ) {
        let cache_snapshot: HashMap<String, CoreCacheEntry> =
            self.core_options_cache.lock().unwrap().clone();
        let running_owned: Option<String> = running_stem.map(str::to_string).or_else(|| {
            self.active_session().and_then(|s| {
                s.core_path
                    .lock()
                    .unwrap()
                    .file_stem()
                    .and_then(|f| f.to_str())
                    .map(String::from)
            })
        });
        let running_stem = running_owned.as_deref();

        let mut entries: Vec<SelectorEntry> = self
            .available_cores
            .iter()
            .filter(|(stem, _)| self.is_core_enabled(stem) || Some(stem.as_str()) == running_stem)
            .map(|(stem, _path)| {
                let display = self.core_display_name(stem);
                let (badge, tooltip) = if Some(stem.as_str()) == running_stem {
                    (
                        self.translations
                            .get_settings("core_options_badge_running")
                            .to_string(),
                        None,
                    )
                } else {
                    match cache_snapshot.get(stem) {
                        Some(CoreCacheEntry::Ok(_)) => (
                            self.translations
                                .get_settings("core_options_badge_cached")
                                .to_string(),
                            None,
                        ),
                        Some(CoreCacheEntry::Scanning) => (
                            self.translations
                                .get_settings("core_options_badge_scanning")
                                .to_string(),
                            None,
                        ),
                        Some(CoreCacheEntry::Failed(e)) => (
                            self.translations
                                .get_settings("core_options_badge_failed")
                                .to_string(),
                            Some(e.clone()),
                        ),
                        _ => (
                            self.translations
                                .get_settings("core_options_badge_not_scanned")
                                .to_string(),
                            None,
                        ),
                    }
                };
                SelectorEntry {
                    stem: stem.clone(),
                    display,
                    badge,
                    tooltip,
                }
            })
            .collect();

        entries.sort_by(|a, b| {
            let a_known = app_config::CoreInfo::lookup(&a.stem).is_some();
            let b_known = app_config::CoreInfo::lookup(&b.stem).is_some();
            match (a_known, b_known) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.display.to_lowercase().cmp(&b.display.to_lowercase()),
            }
        });

        let items: Vec<ComboItem> = entries
            .iter()
            .map(|e| {
                let label = format!("{}  ({})", e.display, e.badge);
                match &e.tooltip {
                    Some(tt) => ComboItem::item_with_tooltip(e.stem.as_str(), label, tt.as_str()),
                    None => ComboItem::item(e.stem.as_str(), label),
                }
            })
            .collect();

        let mut new_selection: Option<String> = None;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                self.translations
                    .get_settings("core_options_core_label")
                    .to_string(),
            );
            if let Some(v) = select_combo(
                ui,
                "core_options_selector",
                selected_stem,
                &items,
                SELECTOR_WIDTH,
                SELECTOR_WIDTH,
                false,
            ) {
                new_selection = Some(v);
            }
        });
        if let Some(new_stem) = new_selection {
            if new_stem != selected_stem {
                self.core_options_nav.selected_stem = Some(new_stem);
                self.core_options_nav.selected_category = None;
            }
        }
        ui.separator();
    }
}
