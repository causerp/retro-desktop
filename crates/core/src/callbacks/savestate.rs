//! `GET_SAVESTATE_CONTEXT` handler. Answers `NORMAL` so cores emit
//! pointer-free, disk-portable states.

use std::ffi::c_void;

const RETRO_SAVESTATE_CONTEXT_NORMAL: u32 = 0;

pub(super) fn get_savestate_context(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` is non-null and points to a `u32` out-parameter
    // per the ABI.
    unsafe {
        *(data as *mut u32) = RETRO_SAVESTATE_CONTEXT_NORMAL;
    }
    true
}
