//! Aggregates info-panel lines for the current tab, plus fallback
//! title/description.

use super::InfoLine;
use crate::AppUi;
use retro_frontend::types::SettingsTab;

impl AppUi {
    pub(super) fn collect_info_lines(&mut self) -> Vec<InfoLine> {
        let mut lines = Vec::new();
        match self.current_tab {
            SettingsTab::Shortcuts => {
                let session = self.active_session();
                let runtime_console = self.resolve_runtime_console(session.as_ref());
                let report = retro_frontend::input::conflicts::detect(
                    &self.config,
                    runtime_console,
                    &self.translations,
                );
                if report.has_shortcut_conflicts() {
                    lines.push(InfoLine::Warning(format!(
                        "{} conflicting shortcut binding{} (rows marked with '!' fire alongside).",
                        report.shortcut_count(),
                        if report.shortcut_count() == 1 {
                            ""
                        } else {
                            "s"
                        },
                    )));
                }
            }
            SettingsTab::Library => {
                if !self.library_cache.warnings.is_empty() {
                    let n = self.library_cache.warnings.len();
                    lines.push(InfoLine::Warning(format!(
                        "{} library warning{}",
                        n,
                        if n == 1 { "" } else { "s" },
                    )));
                }

                let mut crc_disabled_names: Vec<&'static str> = Vec::new();
                for key in self.config.library.configured_consoles() {
                    if let Some(console) = app_config::ConsoleDb::lookup(key) {
                        if !console.crc_scan {
                            crc_disabled_names.push(console.display_name);
                        }
                    }
                }
                if !crc_disabled_names.is_empty() {
                    crc_disabled_names.sort();
                    let list = crc_disabled_names.join(", ");
                    lines.push(InfoLine::Info(self.translations.format_ui(
                        "library_crc_scan_disabled_note",
                        &[("consoles", &list)],
                    )));
                }
            }
            _ => {}
        }
        lines
    }
}

pub(super) use retro_frontend::settings::section_info;
