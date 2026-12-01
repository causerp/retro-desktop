//! Core enable/disable with the discovered-load-test handshake.

use crate::CoreCacheEntry;
use app_config::AppConfig;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// Returns `true` when the caller should rebuild its row model.
pub fn toggle_core(
    config: &mut AppConfig,
    config_path: &Path,
    stem: &str,
    on_disk: bool,
    pending: &mut HashSet<String>,
    trigger: &mpsc::Sender<String>,
    cache: &Arc<Mutex<HashMap<String, CoreCacheEntry>>>,
) -> bool {
    if !on_disk {
        return false;
    }

    if let Some(info) = app_config::CoreInfo::lookup(stem) {
        if info.enabled_by_default {
            if config
                .core_management
                .disabled_bundled
                .iter()
                .any(|s| s == stem)
            {
                config
                    .core_management
                    .disabled_bundled
                    .retain(|s| s != stem);
            } else {
                config
                    .core_management
                    .disabled_bundled
                    .push(stem.to_string());
            }
        } else if config
            .core_management
            .enabled_bundled
            .iter()
            .any(|s| s == stem)
        {
            config.core_management.enabled_bundled.retain(|s| s != stem);
        } else {
            config
                .core_management
                .enabled_bundled
                .push(stem.to_string());
        }
        config.save(config_path);
        return true;
    }

    let enabled = config
        .core_management
        .enabled_discovered
        .iter()
        .any(|s| s == stem);
    if enabled {
        config
            .core_management
            .enabled_discovered
            .retain(|s| s != stem);
        config.save(config_path);
        return true;
    }

    if pending.contains(stem) {
        return false;
    }

    cache.lock().unwrap().remove(stem);
    pending.insert(stem.to_string());
    cache
        .lock()
        .unwrap()
        .insert(stem.to_string(), CoreCacheEntry::Scanning);
    let _ = trigger.send(stem.to_string());
    true
}

/// Called once per frame. Returns `true` when any pending scan completed.
pub fn drain_pending_enables(
    config: &mut AppConfig,
    config_path: &Path,
    pending: &mut HashSet<String>,
    cache: &Arc<Mutex<HashMap<String, CoreCacheEntry>>>,
) -> bool {
    if pending.is_empty() {
        return false;
    }

    let mut completed: Vec<(String, bool)> = Vec::new();
    {
        let c = cache.lock().unwrap();
        for stem in pending.iter() {
            match c.get(stem) {
                Some(CoreCacheEntry::Ok(_)) => completed.push((stem.clone(), true)),
                Some(CoreCacheEntry::Failed(_)) => completed.push((stem.clone(), false)),
                _ => {}
            }
        }
    }

    if completed.is_empty() {
        return false;
    }

    let mut enabled_any = false;
    for (stem, ok) in completed {
        pending.remove(&stem);
        if ok
            && !config
                .core_management
                .enabled_discovered
                .iter()
                .any(|s| s == &stem)
        {
            config.core_management.enabled_discovered.push(stem);
            enabled_any = true;
        }
    }

    if enabled_any {
        config.save(config_path);
    }
    true
}

pub fn enabled_stems(config: &AppConfig, available: &[(String, PathBuf)]) -> HashSet<String> {
    available
        .iter()
        .filter(|(s, _)| config.core_management.is_enabled(s))
        .map(|(s, _)| s.clone())
        .collect()
}
