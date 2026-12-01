//! Composition root shared by every UI adapter.
//!
//! A UI calls [`start`] once and renders from the returned handles. It
//! does not construct a registry, spawn the initial worker, start the
//! dispatcher, or wire the core scanner itself.

use crate::bootstrap::{self, Bootstrap};
use crate::session::{SessionApi, SessionRegistry, SessionView};
use crate::CoreCacheEntry;
use app_config::{AppConfig, AppPaths, LibraryDb, Translations};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

pub struct Runtime {
    pub paths: AppPaths,
    pub states_dir: PathBuf,
    pub config: AppConfig,
    pub config_path: PathBuf,
    pub translations: Translations,
    pub library_db: Arc<LibraryDb>,
    pub logs: retro_core::logs::LogBuffer,
    pub views: Arc<Mutex<Vec<Arc<SessionView>>>>,
    pub active: Arc<AtomicU64>,
    pub api: SessionApi,
    pub system_dir: PathBuf,
    pub available_cores: Vec<(String, PathBuf)>,
    pub core_options_cache: Arc<Mutex<HashMap<String, CoreCacheEntry>>>,
    pub core_scan_trigger: mpsc::Sender<String>,
    _dispatcher: std::thread::JoinHandle<()>,
}

pub fn start() -> Runtime {
    crate::input::gamepad::spawn_gamepad_thread();

    let boot = bootstrap::setup();
    let Bootstrap {
        paths,
        config,
        translations,
        library_db,
        logs,
        worker,
        core_path,
        config_path,
    } = boot;

    let system_dir = worker.system_dir.clone();
    let states_dir = paths.states_dir();
    let registry = Arc::new(SessionRegistry::new(
        core_path,
        paths.core_search_paths(),
        worker,
        logs.clone(),
    ));

    let enabled_stems: HashSet<String> = registry
        .available_cores_vec()
        .iter()
        .filter(|(s, _)| config.core_management.is_enabled(s))
        .map(|(s, _)| s.clone())
        .collect();
    registry.set_enabled_cores(enabled_stems);
    let resume = crate::session::SessionResume::load(&paths.base_dir);
    if resume.tabs.is_empty() {
        let _ = registry.spawn();
    } else {
        let mut ids = Vec::new();
        for tab in resume.tabs {
            let Some(view) = registry.spawn() else {
                continue;
            };
            ids.push(view.id);
            *view.title.lock().unwrap() = tab.title;
            *view.last_rom.lock().unwrap() = tab.rom;
            *view.last_load_console.lock().unwrap() = tab.console;
            *view.last_standalone_stem.lock().unwrap() = tab.standalone;
            *view.resume_state.lock().unwrap() = tab.resume_state;
            *view.last_multi_extract.lock().unwrap() = tab.multi_extract.map(Into::into);
            *view.last_cheats.lock().unwrap() = tab.cheats.into_iter().map(Into::into).collect();
            view.resume_applied
                .store(false, std::sync::atomic::Ordering::SeqCst);
            crate::session::resume::apply_library(&view, tab.library);
        }
        if let Some(id) = ids.get(resume.active.min(ids.len().saturating_sub(1))) {
            registry.switch_to(*id);
        }
        if ids.is_empty() {
            let _ = registry.spawn();
        }
    }

    let available_cores = registry.available_cores_vec();
    let core_options_cache: Arc<Mutex<HashMap<String, CoreCacheEntry>>> =
        Arc::new(Mutex::new(HashMap::new()));

    let (core_scan_trigger, core_scan_trigger_rx) = mpsc::channel::<String>();
    {
        let cache = core_options_cache.clone();
        let cores = available_cores.clone();
        let cache_dir = paths.base_dir.join("library").join("cache").join("cores");
        std::thread::spawn(move || {
            bootstrap::run_core_scanner(core_scan_trigger_rx, cache, cores, cache_dir);
        });
    }

    let (api, cmd_rx) = SessionApi::channel();
    let dispatcher = bootstrap::run_session_dispatcher(registry.clone(), cmd_rx);

    Runtime {
        paths,
        states_dir,
        config,
        config_path,
        translations,
        library_db,
        logs,
        views: registry.views.clone(),
        active: registry.active.clone(),
        api,
        system_dir,
        available_cores,
        core_options_cache,
        core_scan_trigger,
        _dispatcher: dispatcher,
    }
}
