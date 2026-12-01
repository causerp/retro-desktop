//! Path env handlers: `GET_SYSTEM_DIRECTORY`, `GET_SAVE_DIRECTORY`.
//! The `CString` is intentionally leaked so the pointer the core
//! caches stays valid for the process lifetime.
//!
//! `GET_SAVE_DIRECTORY` reads `current_save_dir`; it becomes
//! `<base>/saves/<console>` after `LoadGame`.

use crate::SharedState;
use std::ffi::{c_char, c_void, CString};
use std::sync::Arc;

#[repr(C)]
struct RetroGameInfoExt {
    full_path: *const c_char,
    archive_path: *const c_char,
    archive_file: *const c_char,
    dir: *const c_char,
    name: *const c_char,
    ext: *const c_char,
    meta: *const c_char,
    data: *const c_void,
    size: usize,
    file_in_archive: bool,
    persistent_data: bool,
}

fn leak_c_string(value: String) -> *const c_char {
    match CString::new(value) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null(),
    }
}

pub(super) fn get_game_info_ext(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    let Some(path) = state.rom_path.lock().unwrap().clone() else {
        return false;
    };
    let text = path.to_string_lossy().into_owned();
    let dir = path
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    let info = RetroGameInfoExt {
        full_path: leak_c_string(text),
        archive_path: std::ptr::null(),
        archive_file: std::ptr::null(),
        dir: leak_c_string(dir),
        name: leak_c_string(name),
        ext: leak_c_string(ext),
        meta: std::ptr::null(),
        data: std::ptr::null(),
        size: 0,
        file_in_archive: false,
        persistent_data: false,
    };

    // SAFETY: `data` is a non-null out-parameter for a
    // `const retro_game_info_ext *`. The box is intentionally leaked:
    // the core may retain the pointer until the load call returns.
    unsafe {
        *(data as *mut *const RetroGameInfoExt) = Box::into_raw(Box::new(info));
    }
    true
}

pub(super) fn get_system_directory(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    let _ = std::fs::create_dir_all(&state.system_dir);
    let dir = match CString::new(state.system_dir.to_string_lossy().into_owned()) {
        Ok(c) => c,
        Err(_) => return false,
    };
    // SAFETY: `data` is non-null and points to a `*const c_char`
    // out-parameter. The `CString` is forgotten so the pointer stays
    // valid for the core's lifetime; reclamation happens at process
    // exit.
    unsafe {
        let ptr = data as *mut *const c_char;
        *ptr = dir.as_ptr();
        std::mem::forget(dir);
    }
    true
}

pub(super) fn get_save_directory(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    let save_dir = state.current_save_dir.lock().unwrap().clone();
    let _ = std::fs::create_dir_all(&save_dir);
    let dir = match CString::new(save_dir.to_string_lossy().into_owned()) {
        Ok(c) => c,
        Err(_) => return false,
    };
    // SAFETY: `data` is non-null and points to a `*const c_char`
    // out-parameter. The `CString` is forgotten so the pointer stays
    // valid for the core's lifetime; reclamation happens at process
    // exit.
    unsafe {
        let ptr = data as *mut *const c_char;
        *ptr = dir.as_ptr();
        std::mem::forget(dir);
    }
    true
}
