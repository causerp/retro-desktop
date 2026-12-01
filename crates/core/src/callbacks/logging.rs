//! `GET_LOG_INTERFACE` handler and the vsnprintf shim that bridges
//! the core's log callback into `log::*`.

use std::ffi::{c_char, c_uint, c_void, CStr};

#[cfg(not(all(windows, target_env = "msvc")))]
use std::ffi::c_int;

#[cfg(not(all(windows, target_env = "msvc")))]
extern "C" {
    fn vsnprintf(s: *mut c_char, n: usize, format: *const c_char, ap: *mut c_void) -> c_int;
}

pub(super) fn get_log_interface(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    #[repr(C)]
    struct RetroLogCallback {
        log: unsafe extern "C" fn(c_uint, *const c_char, ...),
    }
    // SAFETY: `data` is non-null and points to a `RetroLogCallback`
    // whose layout matches libretro's `retro_log_callback`; we are
    // filling its single function-pointer field with our shim.
    unsafe {
        let cb = data as *mut RetroLogCallback;
        (*cb).log = retro_log_shim;
    }
    true
}

fn dispatch(level: c_uint, msg: &str) {
    match level {
        0 => log::debug!(target: "core", "{}", msg),
        1 => log::info!(target: "core", "{}", msg),
        2 => log::warn!(target: "core", "{}", msg),
        3 => log::error!(target: "core", "{}", msg),
        _ => log::debug!(target: "core", "{}", msg),
    }
}

// MSVC: `vsnprintf` and `_vsnprintf` both fail to link against the
// CRT configuration Rust's `*-pc-windows-msvc` targets set up (the
// msvcrt.lib forwarders require UCRT import stubs the toolchain does
// not add). Rust also cannot reliably forward a C variadic `...` to
// another variadic function on MSVC (the `va_list` ABI differs from
// SysV). Log the raw format string; `%s` / `%d` etc. stay visible,
// substitution is skipped. Diagnostics still readable; build works.
#[cfg(all(windows, target_env = "msvc"))]
unsafe extern "C" fn retro_log_shim(level: c_uint, fmt: *const c_char, _args: ...) {
    if fmt.is_null() {
        return;
    }
    // SAFETY: `fmt` is a NUL-terminated C string owned by the core
    // and valid for the duration of this callback.
    let msg = CStr::from_ptr(fmt).to_string_lossy();
    dispatch(level, &msg);
}

#[cfg(not(all(windows, target_env = "msvc")))]
unsafe extern "C" fn retro_log_shim(level: c_uint, fmt: *const c_char, mut args: ...) {
    if fmt.is_null() {
        return;
    }
    let mut buf = [0u8; 8192];
    // SAFETY: `vsnprintf` writes at most `buf.len()` bytes into `buf`;
    // `fmt` and `args` come from the core and are valid for the
    // duration of this call.
    let written = vsnprintf(
        buf.as_mut_ptr() as *mut c_char,
        buf.len(),
        fmt,
        &mut args as *mut _ as *mut c_void,
    );
    buf[buf.len() - 1] = 0;
    if written < 0 {
        return;
    }
    // SAFETY: `buf` is NUL-terminated (either by `vsnprintf` or by
    // the line above).
    let msg = CStr::from_ptr(buf.as_ptr() as *const c_char).to_string_lossy();
    dispatch(level, &msg);
}
