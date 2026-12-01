//! Session registry struct, constructor, and core-set bookkeeping.

mod dispatch;
mod lifecycle;
mod playback;
mod worker;

use super::SessionHandle;
use crate::session::SessionView;
use retro_core::ipc::{write_msg, ControlMsg, ParentMsg};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub struct SessionRegistry {
    pub views: Arc<Mutex<Vec<Arc<SessionView>>>>,
    pub active: Arc<AtomicU64>,
    handles: Mutex<HashMap<u64, Arc<SessionHandle>>>,
    next_id: AtomicU64,
    default_core_path: Option<PathBuf>,
    available_cores: HashMap<String, PathBuf>,
    /// Set of core stems the user has enabled. `None` = not yet
    /// synced (treat all as enabled, used for the very first spawn).
    enabled_cores: Mutex<Option<HashSet<String>>>,
    /// Every setting that affects a newly spawned worker. Persistent
    /// commands update this via `WorkerConfig::apply_control` before
    /// reaching the live worker, so the next tab inherits them.
    pub(super) worker: Mutex<retro_core::WorkerConfig>,
    pub(super) logs: retro_core::logs::LogBuffer,
}

fn scan_cores(dirs: &[PathBuf]) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let ext_ok = matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("so") | Some("dylib") | Some("dll")
            );
            if !ext_ok {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if app_config::CoreInfo::is_supported_stem(stem) {
                    map.entry(stem.to_string()).or_insert(path);
                } else {
                    log::info!("Registry: ignoring unsupported core {:?}", stem);
                }
            }
        }
    }
    map
}

impl SessionRegistry {
    pub fn new(
        core_path: Option<PathBuf>,
        core_dirs: Vec<PathBuf>,
        worker: retro_core::WorkerConfig,
        logs: retro_core::logs::LogBuffer,
    ) -> Self {
        let core_path = core_path.filter(|p| app_config::CoreInfo::is_supported_path(p));
        let mut available_cores = scan_cores(&core_dirs);
        if let Some(ref cp) = core_path {
            if let Some(stem) = cp.file_stem().and_then(|s| s.to_str()) {
                available_cores.insert(stem.to_string(), cp.clone());
            }
        }
        log::info!(
            "Registry: default core {:?}, {} cores available, hq_resampler={}",
            core_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "<none>".to_string()),
            available_cores.len(),
            worker.hq_resampler
        );

        Self {
            views: Arc::new(Mutex::new(Vec::new())),
            active: Arc::new(AtomicU64::new(0)),
            handles: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            default_core_path: core_path,
            available_cores,
            enabled_cores: Mutex::new(None),
            worker: Mutex::new(worker),
            logs,
        }
    }

    /// Clone the current spawn config. Callers mutate the clone for a
    /// specific core path and pass it to `SharedState::new` / the child.
    pub(super) fn worker_config(&self) -> retro_core::WorkerConfig {
        self.worker.lock().unwrap().clone()
    }

    /// Snapshot `(stem, path)` pairs. Includes disabled cores so the
    /// UI can show them in the Core Management tab; downstream code
    /// filters by `is_core_enabled`.
    pub fn available_cores_vec(&self) -> Vec<(String, PathBuf)> {
        self.available_cores
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    /// Arc of the currently-active session view, if any.
    pub fn active_view(&self) -> Option<Arc<SessionView>> {
        let id = self.active.load(Ordering::Relaxed);
        self.views
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.id == id)
            .cloned()
    }

    /// True if `stem` is enabled. When `enabled_cores` has not been
    /// set yet (very first spawn), everything is treated as enabled.
    pub(super) fn is_core_enabled(&self, stem: &str) -> bool {
        match self.enabled_cores.lock().unwrap().as_ref() {
            None => true,
            Some(set) => set.contains(stem),
        }
    }

    /// Replace the enabled-core set.
    pub fn set_enabled_cores(&self, stems: HashSet<String>) {
        log::info!("Registry: enabled core set updated ({} stems)", stems.len());
        *self.enabled_cores.lock().unwrap() = Some(stems);
    }

    pub fn switch_to(&self, id: u64) {
        let handles = self.handles.lock().unwrap();
        for (hid, handle) in handles.iter() {
            let is_active = *hid == id;
            let user_paused = handle.view.shared_state.user_paused.load(Ordering::SeqCst);
            let osd_open_this = handle.view.osd_open.load(Ordering::SeqCst);
            let running = handle.view.shared_state.running.load(Ordering::SeqCst);
            if !is_active && running && !osd_open_this {
                handle
                    .view
                    .shared_state
                    .resume_paused
                    .store(true, Ordering::SeqCst);
            }
            let resume_paused = handle
                .view
                .shared_state
                .resume_paused
                .load(Ordering::SeqCst);
            let paused = user_paused || osd_open_this || resume_paused || !is_active;
            handle
                .view
                .shared_state
                .paused
                .store(paused, Ordering::SeqCst);
            handle
                .view
                .shared_state
                .active
                .store(is_active, Ordering::SeqCst);
            if let Some(w) = handle.worker.lock().unwrap().as_mut() {
                let _ = write_msg(
                    &mut *w.stdin.lock().unwrap(),
                    &ParentMsg::control(ControlMsg::SetPaused { paused }),
                );
            }
        }
        self.active.store(id, Ordering::Relaxed);
    }
}
