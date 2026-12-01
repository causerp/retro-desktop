//! ROM library scan lifecycle (UI side). The scan itself, the cache
//! mutations, and the "scan finished" cleanup live in
//! `retro_frontend::app::library`. This file keeps the two guards
//! that depend on `AppUi.library_scan_rx` and the status-bar text
//! that depends on the active session.

use crate::AppUi;
use retro_frontend::app::library::ScanPollResult;
use retro_frontend::library::SortColumn;
use retro_frontend::types::AppState;

impl AppUi {
    pub(crate) fn start_library_scan(&mut self) {
        if self.library_scan_rx.is_some() {
            log::debug!("Library scan requested but one is already running");
            return;
        }
        self.library_scan_source = None;
        if let Some(rx) = retro_frontend::app::library::start_library_scan(
            &self.config,
            &self.config_path,
            &self.library_db,
            &mut self.library_cache,
            &self.system_dir,
        ) {
            self.library_scan_rx = Some(rx);
        }
    }

    pub(crate) fn rescan_source(&mut self, console_key: &str, source: &std::path::Path) {
        if self.library_scan_rx.is_some() {
            return;
        }
        self.library_scan_source = Some((console_key.to_string(), source.to_path_buf()));
        self.library_cache.remove_source(console_key, source);
        if let Some(rx) = retro_frontend::app::library::rescan_source(
            &self.config_path,
            &self.library_db,
            console_key,
            source,
        ) {
            self.library_scan_rx = Some(rx);
        }
    }

    pub(crate) fn kick_library_scan_if_needed(&mut self) {
        if self.library_scan_rx.is_some() {
            return;
        }
        let configured: Vec<&str> = self.config.library.configured_consoles().collect();
        if configured.is_empty() {
            return;
        }
        if !self.library_cache.configured_but_unscanned(&configured) {
            return;
        }
        self.library_scan_source = None;
        if let Some(rx) = retro_frontend::app::library::start_library_scan(
            &self.config,
            &self.config_path,
            &self.library_db,
            &mut self.library_cache,
            &self.system_dir,
        ) {
            self.library_scan_rx = Some(rx);
        }
    }

    pub(crate) fn poll_library_scan(&mut self, ctx: &egui::Context) {
        match retro_frontend::app::library::poll_library_scan(
            &mut self.library_scan_rx,
            &mut self.library_cache,
        ) {
            ScanPollResult::Idle => {}
            ScanPollResult::Finished => {
                self.library_scan_source = None;
            }
            ScanPollResult::Continue => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }

    pub(crate) fn library_status_text(&self) -> Option<String> {
        let session = self.active_session()?;
        let is_library = matches!(*session.app_state.lock().unwrap(), AppState::Library);
        if !is_library {
            return None;
        }

        if self.library_scan_rx.is_some() {
            return Some(self.translations.format_ui(
                "library_status_scanning",
                &[("n", &self.library_cache.entry_count().to_string())],
            ));
        }

        let (filter, search) = {
            let lib = session.library.lock().unwrap();
            (lib.filter.clone(), lib.search.clone())
        };
        let rows = retro_frontend::library::build_filtered_rows(
            &self.library_cache,
            &filter,
            &search,
            SortColumn::Name,
            true,
        );

        if let retro_frontend::library::LibraryFilter::Console(key) = &filter {
            if let Some(console) = app_config::ConsoleDb::lookup(key) {
                if !console.crc_scan {
                    return Some(self.translations.format_ui(
                        "library_status_crc_disabled",
                        &[
                            ("n", &rows.len().to_string()),
                            ("console", console.display_name),
                        ],
                    ));
                }
            }
        }

        let matched = rows.iter().filter(|r| r.matched() || r.standalone).count();
        let unrecognized = rows.len().saturating_sub(matched);
        Some(self.translations.format_ui(
            "library_status_counts",
            &[
                ("matched", &matched.to_string()),
                ("unrecognized", &unrecognized.to_string()),
            ],
        ))
    }
}
