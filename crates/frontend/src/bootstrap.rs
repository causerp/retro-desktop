//! Startup phase: resolve paths, load config, install logging, open
//! the library DB, and resolve the save/state/system/core paths.
//! `setup()` returns a `Bootstrap` struct that the GUI consumes; no
//! runtime state (`SessionRegistry`, `AppUi`) is touched here.

use crate::core_cache::{self, ScanOutcome};
use crate::CoreCacheEntry;
use app_config::{AppConfig, AppPaths, Translations};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

pub struct Bootstrap {
    pub paths: AppPaths,
    pub config: AppConfig,
    pub translations: Translations,
    pub library_db: Arc<app_config::LibraryDb>,
    pub logs: retro_core::logs::LogBuffer,
    pub worker: retro_core::WorkerConfig,
    pub core_path: Option<PathBuf>,
    pub config_path: PathBuf,
}

pub fn setup() -> Bootstrap {
    let paths = AppPaths::resolve();
    if let Err(e) = paths.ensure_dirs() {
        eprintln!("Failed to create data directories: {}", e);
        std::process::exit(1);
    }

    let config_path = paths.config_file();
    let mut config = AppConfig::load(&config_path);
    apply_cli_core_override(&mut config, &config_path);

    let translations = Translations::load(&config.global.language);

    let library_db = load_library_db(&paths);
    let logs = setup_logging(&paths, &config);

    log::info!(
        "Running in {} mode; data dir: {}",
        if paths.portable {
            "portable"
        } else {
            "user-config"
        },
        paths.base_dir.display()
    );

    let dirs = resolve_dirs(&paths, &config);
    let core_path = resolve_core_path(&paths);
    log_core_path(&core_path, &paths);
    let worker = retro_core::WorkerConfig {
        log_level: config.logging.level.clone(),
        audio_frames: audio_buffer_frames(&config),
        hq_resampler: config.audio.hq_resampler,
        save_dir: dirs.save_dir,
        state_dir: dirs.state_dir,
        system_dir: dirs.system_dir,
        save_limit: config.save_states.effective_limit(),
        core_compresses_saves: false,
        rewind_frames: config.save_states.rewind_frames,
        rewind_granularity: config.save_states.effective_rewind_granularity(),
        rewind_buffer_mb: config.save_states.rewind_buffer_mb,
        fast_forward_ratio: config.emulation.fast_forward_ratio,
        speed: config.emulation.effective_speed(),
        audio_effects_muted: config.emulation.audio_effects_muted,
        ff_pitch_preserved: config.audio.ff_pitch_preserved,
        language: config.global.language.clone(),
    };

    Bootstrap {
        paths,
        config,
        translations,
        library_db,
        logs,
        worker,
        core_path,
        config_path,
    }
}

/// True when we are on Windows and Wine is detected. Wine's WGPU/Vulkan
/// shim is unreliable; the glow renderer is used instead.
#[allow(unsafe_code)]
pub fn is_running_under_wine() -> bool {
    #[cfg(windows)]
    {
        use windows::core::{s, PCSTR};
        use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

        const NTDLL_MODULE: PCSTR = s!("ntdll.dll");
        const WINE_DETECTION_PROC: PCSTR = s!("wine_get_version");

        // SAFETY: both calls use static, NUL-terminated module/proc
        // names for the ntdll loaded by the current process.
        let Ok(module) = (unsafe { GetModuleHandleA(NTDLL_MODULE) }) else {
            return false;
        };
        if module.is_invalid() {
            return false;
        }
        // SAFETY: `module` is a live ntdll HMODULE and the proc name is
        // a static NUL-terminated string; a missing export is handled
        // by the returned Option.
        unsafe { GetProcAddress(module, WINE_DETECTION_PROC).is_some() }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Used by the GUI to spawn the persistent core-introspection thread.
/// Reads `stem` from `rx`, calls `introspect_and_cache`, writes the
/// result into `cache`. Exits when the sender is dropped.
pub fn run_core_scanner(
    rx: mpsc::Receiver<String>,
    cache: Arc<Mutex<HashMap<String, CoreCacheEntry>>>,
    available_cores: Vec<(String, PathBuf)>,
    cache_dir: PathBuf,
) {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    for stem in rx.iter() {
        let Some((_, path)) = available_cores.iter().find(|(s, _)| s == &stem).cloned() else {
            log::warn!("Introspection requested for unknown core: {}", stem);
            continue;
        };
        cache
            .lock()
            .unwrap()
            .insert(stem.clone(), CoreCacheEntry::Scanning);
        let stem_for_panic = stem.clone();
        let entry = match catch_unwind(AssertUnwindSafe(|| {
            core_cache::introspect_and_cache(&stem, &path, &cache_dir)
        })) {
            Ok(ScanOutcome::Fresh(p)) | Ok(ScanOutcome::Updated(p)) => payload_to_entry(p),
            Ok(ScanOutcome::Failed(e)) => CoreCacheEntry::Failed(e),
            Err(_) => CoreCacheEntry::Failed("introspection panicked".to_string()),
        };
        cache.lock().unwrap().insert(stem_for_panic, entry);
    }
}

/// Spawn the session dispatcher thread. Every `SessionCmd` arrives on
/// `cmd_rx` and is forwarded to the registry. The thread exits when
/// the sender is dropped (typically at process teardown).
pub(crate) fn run_session_dispatcher(
    registry: Arc<crate::session::SessionRegistry>,
    cmd_rx: mpsc::Receiver<crate::session::SessionCmd>,
) -> std::thread::JoinHandle<()> {
    use crate::session::SessionCmd;

    std::thread::spawn(move || {
        while let Ok(cmd) = cmd_rx.recv() {
            match cmd {
                SessionCmd::NewTab => {
                    if registry.spawn().is_none() {
                        log::warn!("NewTab: no enabled core; not spawning a worker");
                    }
                }
                SessionCmd::Close { id } => registry.close(id),
                SessionCmd::SwitchTo { id } => registry.switch_to(id),
                SessionCmd::LoadRom {
                    id,
                    path,
                    core_options,
                    console,
                    multi_extract,
                    cheats,
                } => registry.load_rom(id, path, core_options, console, multi_extract, cheats),
                SessionCmd::LoadStandalone { id, core_stem } => {
                    registry.load_standalone(id, core_stem);
                }
                SessionCmd::CloseRom { id } => registry.close_rom(id),
                SessionCmd::Restart { id, core_options } => registry.restart(id, core_options),
                SessionCmd::SetPaused { id, paused } => registry.set_paused(id, paused),
                SessionCmd::SetPausedInternal { id, paused } => {
                    registry.set_paused_internal(id, paused);
                }
                SessionCmd::SetCheat { id, cheat } => registry.set_cheat(id, cheat),
                SessionCmd::ResetCheats { id } => registry.reset_cheats(id),
                SessionCmd::SetLanguage { tag } => registry.set_language(tag),
                SessionCmd::SetEnabledCores { stems } => registry.set_enabled_cores(stems),
                SessionCmd::ShutdownAll { done } => {
                    registry.shutdown_all();
                    let _ = done.send(());
                }
                SessionCmd::Control { id, msg } => registry.receive_control(id, msg),
            }
        }
    })
}

fn payload_to_entry(payload: core_cache::Payload) -> CoreCacheEntry {
    let out = retro_core::introspect::IntrospectOutput {
        api_version: payload.api_version.unwrap_or(0),
        library_name: payload.library_name.unwrap_or_default(),
        library_version: payload.library_version.unwrap_or_default(),
        supports_no_game: payload.supports_no_game,
        categories: payload.categories,
        options: payload.options,
    };
    CoreCacheEntry::Ok(out)
}

fn resolve_core_path(paths: &AppPaths) -> Option<PathBuf> {
    if let Some(arg) = std::env::args().nth(1) {
        let path = PathBuf::from(arg);
        if !app_config::CoreInfo::is_supported_path(&path) {
            eprintln!(
                "error: core {} is not supported by this build; run --list-cores",
                path.display()
            );
            std::process::exit(2);
        }
        return Some(path);
    }
    if let Ok(env) = std::env::var(app_config::env_vars::RETRO_CORE_PATH) {
        let path = PathBuf::from(env);
        if !app_config::CoreInfo::is_supported_path(&path) {
            eprintln!(
                "error: core {} is not supported by this build; run --list-cores",
                path.display()
            );
            std::process::exit(2);
        }
        return Some(path);
    }
    if let Some(p) = paths.find_default_core() {
        if app_config::CoreInfo::is_supported_path(&p) {
            return Some(p);
        }
    }
    let ext = app_config::core_library_extension();
    for dir in paths.core_search_paths() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ext))
            .filter(|p| app_config::CoreInfo::is_supported_path(p))
            .collect();
        candidates.sort();
        if let Some(path) = candidates.into_iter().next() {
            log::info!(
                "No default core found; falling back to first available: {}",
                path.display()
            );
            return Some(path);
        }
    }
    None
}

fn resolve_config_dir(paths: &AppPaths, override_: Option<&str>) -> Option<PathBuf> {
    let raw = override_?;
    let p = PathBuf::from(raw);
    Some(if p.is_absolute() {
        p
    } else {
        paths.base_dir.join(p)
    })
}

fn apply_cli_core_override(config: &mut AppConfig, config_path: &std::path::Path) {
    let cli_path = if let Some(arg) = std::env::args().nth(1) {
        Some(PathBuf::from(arg))
    } else {
        std::env::var(app_config::env_vars::RETRO_CORE_PATH)
            .ok()
            .map(PathBuf::from)
    };
    let Some(path) = cli_path else {
        return;
    };
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let stem = stem.to_string();
    if !app_config::CoreInfo::is_supported_stem(&stem) {
        return;
    }
    let mut changed = false;

    if let Some(info) = app_config::CoreInfo::lookup(&stem) {
        if info.enabled_by_default {
            let before = config.core_management.disabled_bundled.len();
            config
                .core_management
                .disabled_bundled
                .retain(|s| s != &stem);
            if config.core_management.disabled_bundled.len() != before {
                changed = true;
            }
        } else if !config
            .core_management
            .enabled_bundled
            .iter()
            .any(|s| s == &stem)
        {
            config.core_management.enabled_bundled.push(stem.clone());
            changed = true;
        }
    } else if !config
        .core_management
        .enabled_discovered
        .iter()
        .any(|s| s == &stem)
    {
        config.core_management.enabled_discovered.push(stem);
        changed = true;
    }

    if changed {
        config.save(config_path);
    }
}

fn load_library_db(paths: &AppPaths) -> Arc<app_config::LibraryDb> {
    let db = Arc::new(app_config::LibraryDb::load_from_dirs(
        &paths.database_search_paths(),
    ));
    log::info!(
        "Library DB: {} consoles, {} warnings",
        db.console_count(),
        db.warnings().len()
    );
    for w in db.warnings() {
        log::warn!("{}", w);
    }
    db
}

fn setup_logging(paths: &AppPaths, config: &AppConfig) -> retro_core::logs::LogBuffer {
    let log_file = if Path::new(&config.logging.path).is_absolute() {
        PathBuf::from(&config.logging.path)
    } else {
        paths.base_dir.join(&config.logging.path)
    };
    let logs = retro_core::logs::LogBuffer::new(config.logging.max_entries, log_file);
    let level_filter = config
        .logging
        .level
        .parse::<log::LevelFilter>()
        .unwrap_or(log::LevelFilter::Info);
    retro_core::logs::install_logger(logs.clone(), level_filter);
    logs.set_save_to_disk(config.logging.save_to_disk);
    logs
}

#[allow(clippy::struct_field_names)]
struct ResolvedDirs {
    save_dir: PathBuf,
    state_dir: PathBuf,
    system_dir: PathBuf,
}

fn resolve_dirs(paths: &AppPaths, config: &AppConfig) -> ResolvedDirs {
    let save_dir = resolve_config_dir(paths, config.paths.save_dir.as_deref())
        .unwrap_or_else(|| paths.saves_dir());
    let state_dir = resolve_config_dir(paths, config.paths.state_dir.as_deref())
        .unwrap_or_else(|| paths.states_dir());
    let system_dir = resolve_config_dir(paths, config.paths.system_dir.as_deref())
        .unwrap_or_else(|| paths.system_dir());
    for dir in [&save_dir, &state_dir, &system_dir] {
        if let Err(e) = std::fs::create_dir_all(dir) {
            log::warn!("Could not create {}: {}", dir.display(), e);
        }
    }
    log::info!(
        "Resolved dirs: save={} state={} system={}",
        save_dir.display(),
        state_dir.display(),
        system_dir.display()
    );
    ResolvedDirs {
        save_dir,
        state_dir,
        system_dir,
    }
}

fn audio_buffer_frames(config: &AppConfig) -> usize {
    match config.global.audio_latency.as_str() {
        "low" => 4096,
        "high" => 32768,
        _ => 16384,
    }
}

fn log_core_path(core_path: &Option<PathBuf>, paths: &AppPaths) {
    if let Some(ref p) = core_path {
        log::info!("Using core: {}", p.display());
    } else {
        log::warn!("No libretro cores found. Searched:");
        for p in paths.core_search_paths() {
            log::warn!("  {}", p.display());
        }
        log::warn!(
            "App will open without emulation. Place a core in one of those directories and restart."
        );
    }
}
