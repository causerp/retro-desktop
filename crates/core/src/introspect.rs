//! Core introspection. Runs in a subprocess; never calls
//! `retro_load_game`, so `retro_deinit` is intentionally not invoked —
//! many cores crash when deinit runs without a matching load.

use crate::core::c_str_or_empty;
use crate::options::{CoreCategory, CoreOption, CoreOptionValue, CoreOptions};
use crate::{LibretroCore, SharedState};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntrospectOutput {
    pub api_version: u32,
    pub library_name: String,
    pub library_version: String,
    #[serde(default)]
    pub supports_no_game: bool,
    pub categories: Vec<IntrospectCategory>,
    pub options: Vec<IntrospectOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntrospectCategory {
    pub key: String,
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntrospectOption {
    pub key: String,
    pub desc: String,
    pub info: String,
    pub default_value: String,
    pub category: Option<String>,
    pub values: Vec<IntrospectOptionValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntrospectOptionValue {
    pub value: String,
    pub label: String,
}

const OPTIONS_POLL_INTERVAL: Duration = Duration::from_millis(5);

pub fn run_introspect(
    core_path: &Path,
    system_dir: PathBuf,
    save_dir: PathBuf,
    wait_for_options: Duration,
) -> Result<IntrospectOutput, String> {
    // SAFETY: Loading a native library executes its code. The caller
    // explicitly requested introspection on this core path; the process
    // is the dedicated `--introspect-core` subprocess.
    let core = unsafe { LibretroCore::load(core_path) }.map_err(|e| format!("load core: {}", e))?;

    let state = Arc::new(build_shared_state(system_dir, save_dir));
    core.init_callbacks(state.clone());

    let deadline = Instant::now() + wait_for_options;
    while state.core_options_version.load(Ordering::Relaxed) == 0 && Instant::now() < deadline {
        std::thread::sleep(OPTIONS_POLL_INTERVAL);
    }

    let api_version = core.api_version();
    let system_info = core.get_system_info();
    let library_name = c_str_or_empty(system_info.library_name);
    let library_version = c_str_or_empty(system_info.library_version);
    let supports_no_game = state.supports_no_game.load(Ordering::Relaxed);

    let options: CoreOptions = state.options.lock().unwrap().clone();
    let out = IntrospectOutput {
        api_version,
        library_name,
        library_version,
        supports_no_game,
        categories: options
            .categories
            .into_iter()
            .map(|c: CoreCategory| IntrospectCategory {
                key: c.key,
                desc: c.desc,
            })
            .collect(),
        options: options
            .options
            .into_iter()
            .map(|o: CoreOption| IntrospectOption {
                key: o.key,
                desc: o.desc,
                info: o.info,
                default_value: o.default_value,
                category: o.category,
                values: o
                    .values
                    .into_iter()
                    .map(|v: CoreOptionValue| IntrospectOptionValue {
                        value: v.value,
                        label: v.label,
                    })
                    .collect(),
            })
            .collect(),
    };

    // Never run `retro_deinit` here: no `retro_load_game` preceded it,
    // and many cores crash in teardown under that sequence. The
    // subprocess exits immediately; leak the handle.
    std::mem::forget(core);

    Ok(out)
}

fn build_shared_state(system_dir: PathBuf, save_dir: PathBuf) -> SharedState {
    let cfg = crate::worker::WorkerConfig::for_introspect(system_dir, save_dir);
    let logs = crate::logs::LogBuffer::new(64, std::env::temp_dir().join("retro-introspect.log"));
    SharedState::new(&cfg, logs, true, false)
}
