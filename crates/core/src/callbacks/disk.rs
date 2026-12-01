//! Libretro disk-control interface registration and helpers.

use crate::bindings::*;
use crate::ipc::DiskImage;
use crate::SharedState;
use std::ffi::{c_char, c_uint, CStr};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(crate) struct DiskControl {
    set_eject_state: Option<unsafe extern "C" fn(bool) -> bool>,
    get_image_index: Option<unsafe extern "C" fn() -> c_uint>,
    set_image_index: Option<unsafe extern "C" fn(c_uint) -> bool>,
    get_num_images: Option<unsafe extern "C" fn() -> c_uint>,
    get_image_path: Option<unsafe extern "C" fn(c_uint, *mut c_char, usize) -> bool>,
    get_image_label: Option<unsafe extern "C" fn(c_uint, *mut c_char, usize) -> bool>,
    replace_image_index: Option<unsafe extern "C" fn(c_uint, *const retro_game_info) -> bool>,
    add_image_index: Option<unsafe extern "C" fn() -> bool>,
}

impl DiskControl {
    pub(super) unsafe fn from_regular(data: *const retro_disk_control_callback) -> Option<Self> {
        if data.is_null() {
            return None;
        }
        // SAFETY: `data` is a non-null pointer to the callback struct
        // registered by the core for this call.
        let cb = unsafe { &*data };
        Some(Self {
            set_eject_state: cb.set_eject_state,
            get_image_index: cb.get_image_index,
            set_image_index: cb.set_image_index,
            get_num_images: cb.get_num_images,
            get_image_path: None,
            get_image_label: None,
            replace_image_index: cb.replace_image_index,
            add_image_index: cb.add_image_index,
        })
    }

    pub(super) unsafe fn from_ext(data: *const retro_disk_control_ext_callback) -> Option<Self> {
        if data.is_null() {
            return None;
        }
        // SAFETY: `data` is a non-null pointer to the callback struct
        // registered by the core for this call.
        let cb = unsafe { &*data };
        Some(Self {
            set_eject_state: cb.set_eject_state,
            get_image_index: cb.get_image_index,
            set_image_index: cb.set_image_index,
            get_num_images: cb.get_num_images,
            get_image_path: cb.get_image_path,
            get_image_label: cb.get_image_label,
            replace_image_index: cb.replace_image_index,
            add_image_index: cb.add_image_index,
        })
    }

    pub(crate) fn list(&self) -> (Vec<DiskImage>, u32) {
        // SAFETY: Function pointers were supplied by the core and are
        // valid while the core is loaded.
        let count = self.get_num_images.map(|f| unsafe { f() }).unwrap_or(0);
        // SAFETY: Same as above.
        let current = self.get_image_index.map(|f| unsafe { f() }).unwrap_or(0);
        let mut images = Vec::with_capacity(count as usize);
        for i in 0..count {
            let label = self.get_image_label.and_then(|f| {
                // SAFETY: `read_buffer` calls the core's label callback
                // with a frontend-owned buffer.
                unsafe { read_buffer(i, f) }
            });
            let label = label
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Disc {}", i + 1));
            let path = self.get_image_path.map_or_else(String::new, |f| {
                // SAFETY: Same as the label callback above.
                unsafe { read_buffer(i, f) }.unwrap_or_default()
            });
            images.push(DiskImage { label, path });
        }
        (images, current)
    }

    pub(crate) fn set_index(&self, index: u32) -> bool {
        let Some(set_index) = self.set_image_index else {
            return false;
        };
        if let Some(eject) = self.set_eject_state {
            // SAFETY: Core-provided disk callback.
            unsafe {
                eject(true);
            }
        }
        // SAFETY: Core-provided disk callback.
        let ok = unsafe { set_index(index) };
        if let Some(eject) = self.set_eject_state {
            // SAFETY: Core-provided disk callback.
            unsafe {
                eject(false);
            }
        }
        ok
    }

    /// Replace (or append) an image slot with an on-disk path, then make
    /// it the active disc. Used for frontend-discovered disc lists when
    /// the core did not load an `.m3u`.
    pub(crate) fn replace_or_add(&self, index: u32, path: &str) -> bool {
        let Some(replace) = self.replace_image_index else {
            return false;
        };
        // SAFETY: Core-provided disk callback.
        let count = self.get_num_images.map(|f| unsafe { f() }).unwrap_or(0);
        let mut i = count;
        if let Some(add) = self.add_image_index {
            while i <= index {
                // SAFETY: Core-provided disk callback.
                if !unsafe { add() } {
                    return false;
                }
                i += 1;
            }
        } else if index >= count {
            return false;
        }

        let Ok(path_c) = std::ffi::CString::new(path) else {
            return false;
        };
        let info = retro_game_info {
            path: path_c.as_ptr(),
            data: std::ptr::null(),
            size: 0,
            meta: std::ptr::null(),
        };
        // SAFETY: Core-provided callback; `info` lives for the call.
        let ok = unsafe { replace(index, &info) };
        if !ok {
            return false;
        }
        self.set_index(index)
    }
}

unsafe fn read_buffer(
    index: u32,
    f: unsafe extern "C" fn(c_uint, *mut c_char, usize) -> bool,
) -> Option<String> {
    // `c_char` is signed on some targets (x86 Linux) and unsigned on
    // others (aarch64 Linux); use the ABI type so the callback pointer
    // types match on every target.
    let mut buf = [0 as c_char; 1024];
    // SAFETY: Caller passed a core-provided callback and a valid,
    // writable buffer of the advertised length.
    let ok = unsafe { f(index, buf.as_mut_ptr(), buf.len()) };
    if !ok || buf[0] == 0 {
        return None;
    }
    // SAFETY: The callback wrote a NUL-terminated string into `buf`.
    let text = unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    Some(text)
}

pub(super) fn get_interface_version(data: *mut std::ffi::c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // Version 1 includes image labels/paths.
    // SAFETY: `data` is a non-null `u32` out-parameter per the ABI.
    unsafe {
        *(data as *mut u32) = 1;
    }
    true
}

pub(super) fn set_interface(data: *mut std::ffi::c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        *state.disk_control.lock().unwrap() = None;
        return true;
    }
    // SAFETY: `data` is the callback struct supplied by the core.
    let cb = unsafe { DiskControl::from_regular(data as *const retro_disk_control_callback) };
    *state.disk_control.lock().unwrap() = cb;
    true
}

pub(super) fn set_ext_interface(data: *mut std::ffi::c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        *state.disk_control.lock().unwrap() = None;
        return true;
    }
    // SAFETY: `data` is the extended callback struct supplied by the core.
    let cb = unsafe { DiskControl::from_ext(data as *const retro_disk_control_ext_callback) };
    *state.disk_control.lock().unwrap() = cb;
    true
}
