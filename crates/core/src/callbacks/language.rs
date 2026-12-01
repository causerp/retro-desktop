//! `GET_USERNAME` / `GET_LANGUAGE`.

use crate::SharedState;
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

static USERNAME: OnceLock<Option<CString>> = OnceLock::new();

fn cached_username() -> Option<&'static CString> {
    USERNAME
        .get_or_init(|| {
            std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .or_else(|_| std::env::var("LOGNAME"))
                .ok()
                .and_then(|s| {
                    if s.is_empty() {
                        None
                    } else {
                        CString::new(s).ok()
                    }
                })
        })
        .as_ref()
}

pub(super) fn get_username(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    let out = data as *mut *const c_char;
    match cached_username() {
        Some(c) => {
            // SAFETY: `out` is non-null per the null check above; ABI says
            // it points to a `*const c_char` we may write. `c` lives in a
            // OnceLock and stays valid for the process lifetime.
            unsafe {
                *out = c.as_ptr();
            }
        }
        None => {
            // SAFETY: Same as above; NULL means "no name, use default".
            unsafe {
                *out = std::ptr::null();
            }
        }
    }
    true
}

pub(super) fn get_language(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    let lang = state.language.load(Ordering::Relaxed) as c_int;
    // SAFETY: `data` is non-null per the null check above; ABI says it
    // points to an `int`-sized `retro_language` we may write.
    unsafe {
        *(data as *mut c_int) = lang;
    }
    true
}
