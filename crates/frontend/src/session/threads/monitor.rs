//! Watches the worker child for unexpected exit and sets
//! `SharedState.crashed` on the active session's view.

use crate::session::SessionHandle;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

pub(super) fn spawn(monitor: Arc<SessionHandle>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(100));
        if monitor.stop.load(Ordering::SeqCst) {
            break;
        }
        let mut w_guard = monitor.worker.lock().unwrap();
        if let Some(w) = w_guard.as_mut() {
            if let Ok(Some(status)) = w.child.try_wait() {
                // Re-check `stop` after try_wait (§11.53).
                if monitor.stop.load(Ordering::SeqCst) {
                    *w_guard = None;
                    break;
                }
                let was_running = monitor.view.shared_state.running.load(Ordering::SeqCst);
                let msg = if was_running {
                    format!("Core exited unexpectedly (status: {:?})", status)
                } else {
                    format!("Worker exited unexpectedly (status: {:?})", status)
                };
                log::error!("[tab {}] {}", monitor.view.id, msg);
                *monitor.view.shared_state.crashed.lock().unwrap() = Some(msg);
                *w_guard = None;
            }
        }
    });
}
