//! Library scan lifecycle. All scan-related state (`LibraryCache`,
//! `Receiver<ScanProgress>`) is owned by the caller; these functions
//! spawn, rescan, and drain the background scanner without touching
//! `AppUi` or `egui`.

use crate::library::LibraryCache;
use app_config::{AppConfig, LibraryDb, ScanProgress};
use std::path::Path;
use std::sync::mpsc;
use std::sync::Arc;

/// Start a scan for every console with folders configured. Returns
/// `None` when the config has no folders or the config path has no
/// parent (broken portable setup).
///
/// The returned receiver is the caller's to poll with
/// `poll_library_scan`.
pub fn start_library_scan(
    config: &AppConfig,
    config_path: &Path,
    library_db: &Arc<LibraryDb>,
    library_cache: &mut LibraryCache,
    system_dir: &Path,
) -> Option<mpsc::Receiver<ScanProgress>> {
    let base_dir = config_path.parent()?;
    let cache_dir = base_dir.join("library").join("cache");
    let consoles: Vec<(String, Vec<std::path::PathBuf>)> = config
        .library
        .folders
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if consoles.is_empty() {
        log::warn!("Library scan requested with no folders configured");
        return None;
    }
    library_cache.warnings.clear();
    let total_folders: usize = consoles.iter().map(|(_, v)| v.len()).sum();
    log::info!(
        "Library scan: {} console(s), {} folder(s) total",
        consoles.len(),
        total_folders,
    );
    Some(app_config::spawn_scan(
        consoles,
        library_db.clone(),
        cache_dir,
        system_dir.to_path_buf(),
    ))
}

/// Rescan a single console. Clears that console's cache first so
/// files that no longer exist disappear.
pub fn rescan_console(
    config: &AppConfig,
    config_path: &Path,
    library_db: &Arc<LibraryDb>,
    library_cache: &mut LibraryCache,
    console_key: &str,
    system_dir: &Path,
) -> Option<mpsc::Receiver<ScanProgress>> {
    let Some(folders) = config.library.folders_for(console_key).map(|v| v.to_vec()) else {
        log::warn!("Rescan {} requested but no folders configured", console_key);
        return None;
    };
    let base_dir = config_path.parent()?;
    let cache_dir = base_dir.join("library").join("cache");
    library_cache.clear_console(console_key);
    library_cache.warnings.clear();
    let consoles = vec![(console_key.to_string(), folders)];
    Some(app_config::spawn_scan(
        consoles,
        library_db.clone(),
        cache_dir,
        system_dir.to_path_buf(),
    ))
}

pub fn rescan_source(
    config_path: &Path,
    library_db: &Arc<LibraryDb>,
    console_key: &str,
    source: &Path,
) -> Option<mpsc::Receiver<ScanProgress>> {
    let cache_dir = config_path.parent()?.join("library").join("cache");
    Some(app_config::spawn_source_scan(
        console_key.to_string(),
        source.to_path_buf(),
        library_db.clone(),
        cache_dir,
    ))
}

pub enum ScanPollResult {
    /// No scan running; caller does nothing.
    Idle,
    /// Scan still in progress; caller should schedule a repaint.
    Continue,
    /// Scan finished or the worker disappeared; caller's
    /// `Receiver<ScanProgress>` slot has been cleared.
    Finished,
}

/// Drain any pending messages from the scanner. Handles the "scan
/// just finished" cleanup (warnings logged, `scan_rx` cleared).
pub fn poll_library_scan(
    scan_rx: &mut Option<mpsc::Receiver<ScanProgress>>,
    library_cache: &mut LibraryCache,
) -> ScanPollResult {
    let Some(rx) = scan_rx.as_ref() else {
        return ScanPollResult::Idle;
    };
    loop {
        match rx.try_recv() {
            Ok(ScanProgress::ConsoleStarted { .. }) => {}
            Ok(ScanProgress::SourceFinished {
                console,
                entries,
                warnings,
            }) => {
                library_cache.merge_source(console, entries, warnings);
            }
            Ok(ScanProgress::ConsoleFinished {
                console,
                entries,
                warnings,
            }) => {
                library_cache.apply_console(console, entries, warnings);
            }
            Ok(ScanProgress::AllFinished) => {
                finish(scan_rx, library_cache);
                return ScanPollResult::Finished;
            }
            Err(mpsc::TryRecvError::Empty) => {
                return ScanPollResult::Continue;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                finish(scan_rx, library_cache);
                return ScanPollResult::Finished;
            }
        }
    }
}

fn finish(scan_rx: &mut Option<mpsc::Receiver<ScanProgress>>, library_cache: &LibraryCache) {
    for w in &library_cache.warnings {
        log::warn!("Library: {}", w);
    }
    log::info!("Library scan complete");
    *scan_rx = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_config::LibraryDb;
    use std::path::PathBuf;
    use std::sync::mpsc;

    fn config() -> AppConfig {
        serde_json::from_str(include_str!("../../../../config.json")).unwrap()
    }

    fn tmp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "retro-frontend-applib-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn start_with_no_folders_returns_none() {
        let cfg = config();
        assert!(cfg.library.is_empty());
        let dir = tmp_dir("start-empty");
        let cfg_path = dir.join("config.json");
        let mut cache = LibraryCache::new();
        let db = Arc::new(LibraryDb::default());
        let rx = start_library_scan(&cfg, &cfg_path, &db, &mut cache, &dir);
        assert!(rx.is_none());
        cleanup(&dir);
    }

    #[test]
    fn rescan_without_folders_returns_none() {
        let cfg = config();
        let dir = tmp_dir("rescan-empty");
        let cfg_path = dir.join("config.json");
        let mut cache = LibraryCache::new();
        let db = Arc::new(LibraryDb::default());
        let rx = rescan_console(&cfg, &cfg_path, &db, &mut cache, "genesis", &dir);
        assert!(rx.is_none());
        cleanup(&dir);
    }

    #[test]
    fn poll_with_no_receiver_is_idle() {
        let mut scan_rx: Option<mpsc::Receiver<ScanProgress>> = None;
        let mut cache = LibraryCache::new();
        let r = poll_library_scan(&mut scan_rx, &mut cache);
        assert!(matches!(r, ScanPollResult::Idle));
    }

    #[test]
    fn poll_with_empty_channel_is_continue() {
        let (_tx, rx) = mpsc::channel::<ScanProgress>();
        let mut scan_rx = Some(rx);
        let mut cache = LibraryCache::new();
        let r = poll_library_scan(&mut scan_rx, &mut cache);
        assert!(matches!(r, ScanPollResult::Continue));
        assert!(scan_rx.is_some());
    }

    #[test]
    fn poll_console_finished_applies_cache() {
        let (tx, rx) = mpsc::channel::<ScanProgress>();
        let mut scan_rx = Some(rx);
        let mut cache = LibraryCache::new();
        tx.send(ScanProgress::ConsoleFinished {
            console: "genesis".into(),
            entries: Vec::new(),
            warnings: Vec::new(),
        })
        .unwrap();
        let r = poll_library_scan(&mut scan_rx, &mut cache);
        assert!(matches!(r, ScanPollResult::Continue));
        assert!(cache.consoles_scanned.contains("genesis"));
    }

    #[test]
    fn poll_all_finished_clears_receiver() {
        let (tx, rx) = mpsc::channel::<ScanProgress>();
        let mut scan_rx = Some(rx);
        let mut cache = LibraryCache::new();
        tx.send(ScanProgress::AllFinished).unwrap();
        let r = poll_library_scan(&mut scan_rx, &mut cache);
        assert!(matches!(r, ScanPollResult::Finished));
        assert!(scan_rx.is_none());
    }

    #[test]
    fn poll_disconnected_clears_receiver() {
        let (tx, rx) = mpsc::channel::<ScanProgress>();
        let mut scan_rx = Some(rx);
        let mut cache = LibraryCache::new();
        drop(tx);
        let r = poll_library_scan(&mut scan_rx, &mut cache);
        assert!(matches!(r, ScanPollResult::Finished));
        assert!(scan_rx.is_none());
    }
}
