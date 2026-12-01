//! Per-session background threads: stderr reader, process monitor,
//! input forwarder, and video poller. Each thread is in its own
//! submodule; this file only wires them together.

mod forwarder;
mod monitor;
mod stderr;
mod video_poller;

use super::{SessionHandle, SessionRegistry};
use std::sync::mpsc;
use std::sync::Arc;

impl SessionRegistry {
    pub(super) fn start_threads(
        &self,
        handle: Arc<SessionHandle>,
        input_wake_rx: mpsc::Receiver<()>,
    ) {
        let session_id = handle.view.id;
        let child_stderr = handle
            .worker
            .lock()
            .unwrap()
            .as_mut()
            .and_then(|w| w.child.stderr.take());
        if let Some(stderr) = child_stderr {
            stderr::spawn(session_id, stderr, self.logs.clone());
        }

        monitor::spawn(handle.clone());
        forwarder::spawn(handle.clone(), input_wake_rx);

        let stdout = handle
            .worker
            .lock()
            .unwrap()
            .as_mut()
            .and_then(|w| w.child.stdout.take());
        if let Some(stdout) = stdout {
            video_poller::spawn(handle, stdout);
        }
    }
}
