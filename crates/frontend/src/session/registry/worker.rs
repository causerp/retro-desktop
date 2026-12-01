//! Worker process startup and parent-side `SharedState` construction.

use super::SessionRegistry;
use crate::session::WorkerHandle;
use retro_core::SharedState;
use std::io::BufWriter;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

impl SessionRegistry {
    fn config_for_core(&self, core_path: &Path) -> retro_core::WorkerConfig {
        self.worker_config().core_compresses_saves_for(core_path)
    }

    pub(super) fn new_shared_state(&self, core_path: &Path) -> Arc<SharedState> {
        let cfg = self.config_for_core(core_path);
        let needs_mouse = app_config::CoreInfo::lookup_path(core_path)
            .map(|info| info.needs_mouse)
            .unwrap_or(false);
        Arc::new(SharedState::new(
            &cfg,
            self.logs.clone(),
            false,
            needs_mouse,
        ))
    }

    pub(super) fn spawn_worker_process(&self, core_path: &Path) -> WorkerHandle {
        let cfg = self.config_for_core(core_path);
        let exe = std::env::current_exe().expect("current_exe");
        let mut command = Command::new(exe);
        command.arg("--worker").arg(core_path).arg(cfg.to_json());
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Failed to spawn worker");
        let stdin = child.stdin.take().expect("child stdin");
        WorkerHandle {
            child,
            stdin: Arc::new(Mutex::new(BufWriter::new(stdin))),
        }
    }
}
