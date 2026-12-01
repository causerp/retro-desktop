//! Input env handlers: `SET_KEYBOARD_CALLBACK`,
//! `GET_INPUT_DEVICE_CAPABILITIES`.

use crate::bindings::*;
use crate::SharedState;
use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub(super) fn set_keyboard_callback(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to a
    // `retro_keyboard_callback` per the ABI.
    let cb_struct = unsafe { &*(data as *const retro_keyboard_callback) };
    let stored = cb_struct.callback;
    *state.keyboard_cb.lock().unwrap() = stored;
    if stored.is_some() {
        log::info!("Core registered keyboard callback");
    } else {
        log::info!("Core cleared keyboard callback");
    }
    true
}

pub(super) fn get_input_device_capabilities(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    let mut caps: u64 = 1 << RETRO_DEVICE_JOYPAD;
    if state.needs_mouse.load(Ordering::Relaxed) {
        caps |= 1 << RETRO_DEVICE_MOUSE;
    }
    // SAFETY: `data` is non-null and points to a `u64`
    // out-parameter per the ABI.
    unsafe {
        *(data as *mut u64) = caps;
    }
    true
}
