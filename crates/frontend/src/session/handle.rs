//! Worker handle and pending-ROM types for one session.

use retro_core::ipc::{write_msg, CheatCode, ControlMsg, MultiExtract, ParentMsg};
use std::io::BufWriter;
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub struct WorkerHandle {
    pub child: Child,
    pub stdin: Arc<Mutex<BufWriter<std::process::ChildStdin>>>,
}

pub struct PendingRomLoad {
    pub path: PathBuf,
    pub core_options: retro_core::ipc::CoreOptionValues,
    pub console: Option<String>,
    pub multi_extract: Option<MultiExtract>,
    pub cheats: Vec<CheatCode>,
}

pub struct SessionHandle {
    pub view: Arc<crate::session::SessionView>,
    pub worker: Mutex<Option<WorkerHandle>>,
    pub pending_rom: Mutex<Option<PendingRomLoad>>,
    pub stop: Arc<AtomicBool>,
    pub was_ever_loaded: AtomicBool,
}

impl SessionHandle {
    /// Send one control message to this session's worker. No-op when
    /// the worker has already exited.
    pub(crate) fn send_control(&self, msg: ControlMsg) {
        if let Some(w) = self.worker.lock().unwrap().as_mut() {
            if let Ok(mut stdin) = w.stdin.lock() {
                let _ = write_msg(&mut *stdin, &ParentMsg::Control(msg));
            }
        }
    }
}
