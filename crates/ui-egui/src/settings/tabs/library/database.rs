//! Database path display + "Open folder" + loaded-DB summary.

use crate::widgets::{button, label, Label};
use crate::AppUi;
use egui::Ui;
use std::path::{Path, PathBuf};

fn open_in_file_manager(path: &Path) {
    if !path.exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

impl AppUi {
    pub(super) fn render_database_section(&mut self, ui: &mut Ui) {
        let db_dir = self
            .config_path
            .parent()
            .map(|p| p.join("library").join("databases"))
            .unwrap_or_else(|| PathBuf::from("."));
        ui.horizontal(|ui| {
            label(ui, self.translations.get_ui("library_database_path"));
            ui.add(
                Label::new(
                    egui::RichText::new(self.display_path(&db_dir))
                        .monospace()
                        .small(),
                )
                .truncate(),
            );
        });
        if button(ui, self.translations.get_ui("library_database_open")).clicked() {
            open_in_file_manager(&db_dir);
        }

        let consoles_loaded = self.library_db.console_count();
        let entries_total: usize = self.library_db.consoles().map(|c| c.len()).sum();
        label(
            ui,
            self.translations.format_ui(
                "library_dbs_loaded",
                &[
                    ("consoles", &consoles_loaded.to_string()),
                    ("entries", &entries_total.to_string()),
                ],
            ),
        );
        for console in self.library_db.consoles() {
            label(
                ui,
                egui::RichText::new(format!(
                    "  {}: {} entries",
                    console.console_key,
                    console.len()
                ))
                .weak()
                .small(),
            );
        }
    }
}
