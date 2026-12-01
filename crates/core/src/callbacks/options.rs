//! Core option env handlers: `SET_CORE_OPTIONS*`, `SET_VARIABLES`,
//! `GET_VARIABLE*`, `GET_CORE_OPTIONS_VERSION`. See §11.56 for the
//! single-slot CString cache contract.

use crate::bindings::*;
use crate::options::CoreOptions;
use crate::SharedState;
use std::ffi::{c_void, CStr, CString};
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub(super) fn get_core_options_version(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to a `u32`
    // out-parameter per the libretro ABI.
    unsafe {
        *(data as *mut u32) = 2;
    }
    true
}

pub(super) fn set_core_options_v2(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    // SAFETY: `data` is null or points to a valid
    // `retro_core_options_v2` with NUL-terminated arrays;
    // `parse_v2` handles null.
    let opts = unsafe { CoreOptions::parse_v2(data as *const retro_core_options_v2) };
    *state.options.lock().unwrap() = opts;
    state.core_options_version.fetch_add(1, Ordering::Relaxed);
    true
}

pub(super) fn set_core_options_v2_intl(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to a
    // `retro_core_options_v2_intl` per the ABI.
    let intl = unsafe { &*(data as *const retro_core_options_v2_intl) };
    let ptr = if !intl.local.is_null() {
        intl.local
    } else {
        intl.us
    };
    // SAFETY: `ptr` is `intl.us` or `intl.local`, both
    // NUL-terminated arrays of `retro_core_options_v2` per the ABI.
    let opts = unsafe { CoreOptions::parse_v2(ptr) };
    *state.options.lock().unwrap() = opts;
    state.core_options_version.fetch_add(1, Ordering::Relaxed);
    true
}

pub(super) fn set_core_options(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    // SAFETY: `data` is a null-terminated array of
    // `retro_core_option_definition`; `parse_v1` handles null.
    let opts = unsafe { CoreOptions::parse_v1(data as *const retro_core_option_definition) };
    *state.options.lock().unwrap() = opts;
    state.core_options_version.fetch_add(1, Ordering::Relaxed);
    true
}

pub(super) fn set_core_options_intl(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to a
    // `retro_core_options_intl` per the ABI.
    let intl = unsafe { &*(data as *const retro_core_options_intl) };
    let ptr = if !intl.local.is_null() {
        intl.local
    } else {
        intl.us
    };
    // SAFETY: `ptr` is `intl.us` or `intl.local`, both
    // NUL-terminated arrays per the ABI.
    let opts = unsafe { CoreOptions::parse_v1(ptr) };
    *state.options.lock().unwrap() = opts;
    state.core_options_version.fetch_add(1, Ordering::Relaxed);
    true
}

pub(super) fn set_variables(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    // SAFETY: `data` is a null-terminated array of
    // `retro_variable`; `parse_legacy` handles null.
    let opts = unsafe { CoreOptions::parse_legacy(data as *const retro_variable) };
    *state.options.lock().unwrap() = opts;
    state.core_options_version.fetch_add(1, Ordering::Relaxed);
    true
}

pub(super) fn get_variable(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to a
    // `retro_variable` per the ABI.
    let var = unsafe { &mut *(data as *mut retro_variable) };
    if var.key.is_null() {
        return false;
    }
    // SAFETY: `var.key` was validated non-null above; it is a
    // NUL-terminated string per the ABI.
    let key = unsafe { CStr::from_ptr(var.key) }
        .to_string_lossy()
        .into_owned();
    let value = state
        .core_option_values
        .lock()
        .unwrap()
        .get(&key)
        .cloned()
        .or_else(|| {
            state
                .options
                .lock()
                .unwrap()
                .options
                .iter()
                .find(|o| o.key == key)
                .map(|o| o.default_value.clone())
        });
    match value {
        Some(v) => {
            let c = match CString::new(v) {
                Ok(c) => c,
                Err(_) => return false,
            };
            let mut last = state.core_option_last_cstring.lock().unwrap();
            *last = Some(c);
            var.value = last.as_ref().unwrap().as_ptr();
            true
        }
        None => {
            var.value = std::ptr::null();
            false
        }
    }
}

pub(super) fn get_variable_update(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    let updated = state.core_options_update.swap(false, Ordering::SeqCst);
    // SAFETY: `data` is non-null and points to a `bool`
    // out-parameter per the ABI.
    unsafe {
        *(data as *mut bool) = updated;
    }
    true
}
