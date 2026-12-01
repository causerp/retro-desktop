//! `SET_MESSAGE` / `SET_MESSAGE_EXT` / `GET_MESSAGE_INTERFACE_VERSION`.

use crate::bindings::*;
use crate::{CoreMessage, SharedState};
use std::ffi::{c_void, CStr};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

pub(super) fn set_message_legacy(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to a `retro_message` per ABI.
    let msg = unsafe { &*(data as *const retro_message) };
    if msg.msg.is_null() {
        return true;
    }
    // SAFETY: NUL-terminated string per ABI; valid for this callback.
    let text = unsafe { CStr::from_ptr(msg.msg) }
        .to_string_lossy()
        .into_owned();
    if text.is_empty() {
        return true;
    }
    // Legacy has no duration unit but frames; convert at ~60fps.
    let duration_ms = msg.frames.saturating_mul(16);
    store_message(
        state,
        text,
        duration_ms,
        0,
        RETRO_MESSAGE_TARGET_ALL,
        RETRO_MESSAGE_TYPE_NOTIFICATION,
        RETRO_LOG_INFO,
        -1,
    );
    true
}

pub(super) fn set_message_ext(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to a `retro_message_ext` per ABI.
    let msg = unsafe { &*(data as *const retro_message_ext) };
    if msg.msg.is_null() {
        return true;
    }
    // SAFETY: NUL-terminated string per ABI; valid for this callback.
    let text = unsafe { CStr::from_ptr(msg.msg) }
        .to_string_lossy()
        .into_owned();
    if text.is_empty() {
        return true;
    }
    store_message(
        state,
        text,
        msg.duration,
        msg.priority,
        msg.target,
        msg.msg_type,
        msg.level,
        msg.progress,
    );
    true
}

pub(super) fn get_message_interface_version(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to an `unsigned` out-param per ABI.
    unsafe {
        *(data as *mut u32) = 1;
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn store_message(
    state: &Arc<SharedState>,
    text: String,
    duration_ms: u32,
    priority: u32,
    target: i32,
    msg_type: i32,
    level: i32,
    progress: i8,
) {
    let log_it = target == RETRO_MESSAGE_TARGET_ALL || target == RETRO_MESSAGE_TARGET_LOG;
    if log_it {
        match level {
            RETRO_LOG_DEBUG => log::debug!(target: "core", "{}", text),
            RETRO_LOG_WARN => log::warn!(target: "core", "{}", text),
            RETRO_LOG_ERROR => log::error!(target: "core", "{}", text),
            _ => log::info!(target: "core", "{}", text),
        }
    }

    let osd_it = target == RETRO_MESSAGE_TARGET_ALL || target == RETRO_MESSAGE_TARGET_OSD;
    if !osd_it {
        return;
    }

    let msg = CoreMessage {
        text,
        duration_ms,
        priority,
        target: target as u8,
        msg_type: msg_type as u8,
        level: level as u8,
        progress,
        received_at: Instant::now(),
    };
    *state.core_message.lock().unwrap() = Some(msg);
    state.core_message_version.fetch_add(1, Ordering::Relaxed);
}
