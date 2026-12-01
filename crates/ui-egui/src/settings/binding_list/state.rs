//! Process-wide transient state for the binding list: which row is
//! currently capturing a rebind, and the pending combo (a combo that
//! has been keyed but not yet committed — it commits when all keys
//! are released). Both are singletons; the app only ever has one
//! active rebind at a time.

use app_config::KeyCombo;
use gilrs::Button;
use retro_frontend::input::binding::types::CaptureTarget;
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub(super) struct CaptureState {
    pub(super) target: CaptureTarget,
    pub(super) gamepad_rx: Option<mpsc::Receiver<Button>>,
    /// Which binding list owns this capture. Shortcuts renders two
    /// lists per frame, so only the owner may draw the overlay or
    /// apply the captured binding.
    pub(super) owner: u8,
}

#[derive(Clone)]
pub(super) struct PendingCombo {
    pub(super) combo: KeyCombo,
    pub(super) started_at: Instant,
}

static CAPTURE_STATE: OnceLock<Mutex<Option<CaptureState>>> = OnceLock::new();
static PENDING_COMBO: OnceLock<Mutex<Option<PendingCombo>>> = OnceLock::new();

pub(super) fn capture_slot() -> &'static Mutex<Option<CaptureState>> {
    CAPTURE_STATE.get_or_init(|| Mutex::new(None))
}

pub(super) fn pending_slot() -> &'static Mutex<Option<PendingCombo>> {
    PENDING_COMBO.get_or_init(|| Mutex::new(None))
}

pub(crate) fn is_capturing() -> bool {
    capture_slot().lock().unwrap().is_some()
}

pub(crate) fn cancel_active_capture() {
    *capture_slot().lock().unwrap() = None;
    *pending_slot().lock().unwrap() = None;
    crate::input::cancel_gamepad_capture();
}
