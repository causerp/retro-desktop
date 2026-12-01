//! Core enable/disable handshake. Bundled cores with
//! `enabled_by_default: true` flip by config-list mutation; disabled
//! bundled cores need a successful introspection load test before
//! their stem lands in `enabled_discovered`.

use super::AppUi;

use retro_frontend::CoreCacheEntry;
use std::collections::HashSet;

impl AppUi {
    pub(crate) fn send_enabled_cores_snapshot(&self) {
        let stems: HashSet<String> = self
            .available_cores
            .iter()
            .filter(|(s, _)| self.is_core_enabled(s))
            .map(|(s, _)| s.clone())
            .collect();
        self.api.set_enabled_cores(stems);
    }

    fn clear_core_cache(&mut self, stem: &str) {
        self.core_options_cache.lock().unwrap().remove(stem);
        if let Some(base) = self.config_path.parent() {
            let path = base
                .join("library")
                .join("cache")
                .join("cores")
                .join(format!("{}.json", stem));
            let _ = std::fs::remove_file(path);
        }
    }

    pub(crate) fn toggle_core_enabled(&mut self, stem: &str) {
        let on_disk = self.available_cores.iter().any(|(s, _)| s == stem);
        if !on_disk {
            return;
        }

        if let Some(info) = app_config::CoreInfo::lookup(stem) {
            if info.enabled_by_default {
                if self
                    .config
                    .core_management
                    .disabled_bundled
                    .iter()
                    .any(|s| s == stem)
                {
                    self.config
                        .core_management
                        .disabled_bundled
                        .retain(|s| s != stem);
                } else {
                    self.config
                        .core_management
                        .disabled_bundled
                        .push(stem.to_string());
                }
            } else if self
                .config
                .core_management
                .enabled_bundled
                .iter()
                .any(|s| s == stem)
            {
                self.config
                    .core_management
                    .enabled_bundled
                    .retain(|s| s != stem);
            } else {
                self.config
                    .core_management
                    .enabled_bundled
                    .push(stem.to_string());
            }
            self.save_config();
            self.send_enabled_cores_snapshot();
            return;
        }

        let is_enabled = self
            .config
            .core_management
            .enabled_discovered
            .iter()
            .any(|s| s == stem);
        if is_enabled {
            self.config
                .core_management
                .enabled_discovered
                .retain(|s| s != stem);
            self.save_config();
            self.send_enabled_cores_snapshot();
            return;
        }

        if self.pending_enable.contains(stem) {
            return;
        }

        self.clear_core_cache(stem);

        self.pending_enable.insert(stem.to_string());
        self.core_options_cache
            .lock()
            .unwrap()
            .insert(stem.to_string(), CoreCacheEntry::Scanning);
        if let Err(e) = self.core_scan_trigger.send(stem.to_string()) {
            log::error!("Failed to send introspection trigger for {}: {}", stem, e);
            self.pending_enable.remove(stem);
        }
    }

    pub(crate) fn drain_pending_enable(&mut self, ctx: &egui::Context) {
        if self.pending_enable.is_empty() {
            return;
        }

        let mut completed: Vec<(String, bool)> = Vec::new();
        {
            let cache = self.core_options_cache.lock().unwrap();
            for stem in self.pending_enable.iter() {
                match cache.get(stem) {
                    Some(CoreCacheEntry::Ok(_)) => completed.push((stem.clone(), true)),
                    Some(CoreCacheEntry::Failed(_)) => completed.push((stem.clone(), false)),
                    _ => {}
                }
            }
        }

        if completed.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }

        let mut any_enabled = false;
        for (stem, ok) in completed {
            self.pending_enable.remove(&stem);
            if ok
                && !self
                    .config
                    .core_management
                    .enabled_discovered
                    .iter()
                    .any(|s| s == &stem)
            {
                self.config.core_management.enabled_discovered.push(stem);
                any_enabled = true;
            }
        }
        if any_enabled {
            self.save_config();
            self.send_enabled_cores_snapshot();
        }
    }
}
