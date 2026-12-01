//! Scan cache status. The Rescan All button lives in the toolbar row.

use crate::widgets::label;
use crate::AppUi;
use egui::Ui;

impl AppUi {
    pub(super) fn render_cache_status(&self, ui: &mut Ui) {
        let entry_count = self.library_cache.entry_count();
        let matched = self.library_cache.matched_count();
        let ago = match self.library_cache.oldest_scan() {
            Some(when) => retro_frontend::library::format_ago(when, &self.translations),
            None => self.translations.get_ui("library_ago_never").to_string(),
        };
        let cache_status = self.translations.format_ui(
            "library_cache_status",
            &[
                ("entries", &entry_count.to_string()),
                ("matched", &matched.to_string()),
                ("when", &ago),
            ],
        );
        label(ui, egui::RichText::new(cache_status).weak());
    }
}
