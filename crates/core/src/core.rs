//! `LibretroCore`: dlopen, symbol resolution, callback registration,
//! and safe wrappers around `retro_load_game` / `retro_run` / etc.

use crate::bindings::*;
use crate::callbacks::*;
use crate::shared_state::SharedState;
use crate::CoreError;
use crate::SHARED_STATE;
use libloading::Library;
use std::ffi::{c_uint, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct LibretroCore {
    pub _lib: Library,

    pub retro_init: unsafe extern "C" fn(),
    pub retro_deinit: unsafe extern "C" fn(),
    pub retro_api_version: unsafe extern "C" fn() -> c_uint,
    pub retro_get_system_info: unsafe extern "C" fn(info: *mut retro_system_info),
    pub retro_get_system_av_info: unsafe extern "C" fn(info: *mut retro_system_av_info),
    pub retro_set_environment: unsafe extern "C" fn(cb: retro_environment_t),
    pub retro_set_video_refresh: unsafe extern "C" fn(cb: retro_video_refresh_t),
    pub retro_set_audio_sample: unsafe extern "C" fn(cb: retro_audio_sample_t),
    pub retro_set_audio_sample_batch: unsafe extern "C" fn(cb: retro_audio_sample_batch_t),
    pub retro_set_input_poll: unsafe extern "C" fn(cb: retro_input_poll_t),
    pub retro_set_input_state: unsafe extern "C" fn(cb: retro_input_state_t),
    pub retro_load_game: unsafe extern "C" fn(game: *const retro_game_info) -> bool,
    pub retro_unload_game: unsafe extern "C" fn(),
    pub retro_run: unsafe extern "C" fn(),
    pub retro_reset: unsafe extern "C" fn(),

    pub retro_serialize_size: unsafe extern "C" fn() -> usize,
    pub retro_serialize: unsafe extern "C" fn(data: *mut std::ffi::c_void, size: usize) -> bool,
    pub retro_unserialize: unsafe extern "C" fn(data: *const std::ffi::c_void, size: usize) -> bool,

    pub retro_cheat_reset: unsafe extern "C" fn(),
    pub retro_cheat_set:
        unsafe extern "C" fn(index: c_uint, enabled: bool, code: *const std::ffi::c_char),

    pub retro_get_memory_data: unsafe extern "C" fn(id: c_uint) -> *mut std::ffi::c_void,
    pub retro_get_memory_size: unsafe extern "C" fn(id: c_uint) -> usize,

    pub retro_get_eject_state: Option<unsafe extern "C" fn() -> bool>,
    pub retro_set_eject_state: Option<unsafe extern "C" fn(ejected: bool) -> bool>,

    pub rom_data: Mutex<Option<Vec<u8>>>,
    is_loaded: AtomicBool,
}

impl LibretroCore {
    /// # Safety
    /// Loading a native library executes its code. User must only pass
    /// trusted paths.
    pub unsafe fn load(path: &Path) -> Result<Self, CoreError> {
        if !app_config::CoreInfo::is_supported_path(path) {
            return Err(CoreError::Unsupported(path.display().to_string()));
        }
        // SAFETY: Caller accepted the risk.
        let lib = Library::new(path)?;

        macro_rules! load_sym {
            ($name:expr) => {
                // SAFETY: Type matches symbol signature per libretro ABI.
                unsafe {
                    *lib.get($name)
                        .map_err(|_| CoreError::MissingSymbol(stringify!($name).to_string()))?
                }
            };
        }

        macro_rules! load_optional_sym {
            ($name:expr) => {
                // SAFETY: Same as load_sym!, but missing is allowed.
                unsafe { lib.get($name).ok().map(|s| *s) }
            };
        }

        Ok(Self {
            retro_init: load_sym!(b"retro_init\0"),
            retro_deinit: load_sym!(b"retro_deinit\0"),
            retro_api_version: load_sym!(b"retro_api_version\0"),
            retro_get_system_info: load_sym!(b"retro_get_system_info\0"),
            retro_get_system_av_info: load_sym!(b"retro_get_system_av_info\0"),
            retro_set_environment: load_sym!(b"retro_set_environment\0"),
            retro_set_video_refresh: load_sym!(b"retro_set_video_refresh\0"),
            retro_set_audio_sample: load_sym!(b"retro_set_audio_sample\0"),
            retro_set_audio_sample_batch: load_sym!(b"retro_set_audio_sample_batch\0"),
            retro_set_input_poll: load_sym!(b"retro_set_input_poll\0"),
            retro_set_input_state: load_sym!(b"retro_set_input_state\0"),
            retro_load_game: load_sym!(b"retro_load_game\0"),
            retro_unload_game: load_sym!(b"retro_unload_game\0"),
            retro_run: load_sym!(b"retro_run\0"),
            retro_reset: load_sym!(b"retro_reset\0"),
            retro_serialize_size: load_sym!(b"retro_serialize_size\0"),
            retro_serialize: load_sym!(b"retro_serialize\0"),
            retro_unserialize: load_sym!(b"retro_unserialize\0"),
            retro_cheat_reset: load_sym!(b"retro_cheat_reset\0"),
            retro_cheat_set: load_sym!(b"retro_cheat_set\0"),
            retro_get_memory_data: load_sym!(b"retro_get_memory_data\0"),
            retro_get_memory_size: load_sym!(b"retro_get_memory_size\0"),
            retro_get_eject_state: load_optional_sym!(b"retro_get_eject_state\0"),
            retro_set_eject_state: load_optional_sym!(b"retro_set_eject_state\0"),
            _lib: lib,
            rom_data: Mutex::new(None),
            is_loaded: AtomicBool::new(false),
        })
    }

    pub fn init_callbacks(&self, shared_state: Arc<SharedState>) {
        if SHARED_STATE.set(shared_state).is_err() {
            log::error!(
                "SHARED_STATE already set; this core will bind to the previously installed state."
            );
        }

        // SAFETY: Setter functions called with our own extern "C"
        // functions whose signatures match libretro.
        unsafe {
            // Environment must exist before init. Video/audio/input are
            // registered after init: some cores (Mesen) do not allocate
            // the callback slots until retro_init().
            (self.retro_set_environment)(env_callback);
            (self.retro_init)();
            (self.retro_set_video_refresh)(video_callback);
            (self.retro_set_audio_sample)(audio_callback);
            (self.retro_set_audio_sample_batch)(audio_batch_callback);
            (self.retro_set_input_poll)(input_poll_callback);
            (self.retro_set_input_state)(input_state_callback);
        }
    }

    pub fn api_version(&self) -> u32 {
        // SAFETY: Symbol loaded from the core library.
        unsafe { (self.retro_api_version)() }
    }

    /// Core library name and version copied out of `retro_get_system_info`.
    pub fn system_info_strings(&self) -> (String, String) {
        let info = self.get_system_info();
        (
            c_str_or_empty(info.library_name),
            c_str_or_empty(info.library_version),
        )
    }

    pub fn get_system_info(&self) -> retro_system_info {
        let mut info = retro_system_info {
            library_name: std::ptr::null(),
            library_version: std::ptr::null(),
            valid_extensions: std::ptr::null(),
            need_fullpath: false,
            block_extract: false,
        };
        // SAFETY: Core writes to `info` which we own exclusively.
        unsafe { (self.retro_get_system_info)(&mut info) };
        info
    }

    pub fn need_fullpath(&self) -> bool {
        self.get_system_info().need_fullpath
    }

    pub fn get_system_av_info(&self) -> retro_system_av_info {
        let mut av = retro_system_av_info {
            geometry: retro_game_geometry {
                base_width: 256,
                base_height: 224,
                max_width: 256,
                max_height: 224,
                aspect_ratio: 1.0,
            },
            timing: retro_system_timing {
                fps: 60.0,
                sample_rate: 32000.0,
            },
        };

        // SAFETY: Core writes to av which we own exclusively.
        unsafe { (self.retro_get_system_av_info)(&mut av) };
        av
    }

    /// Load a ROM. `need_fullpath = false`: pass `Some(rom_data)`. For
    /// `need_fullpath = true`: pass `None`, core opens `path` itself.
    pub fn load_game(&self, rom_path: &str, rom_data: Option<Vec<u8>>) -> bool {
        if self.is_loaded.load(Ordering::Relaxed) {
            log::error!("load_game called while already loaded; call unload_game first");
            return false;
        }

        let c_path = match CString::new(rom_path) {
            Ok(p) => p,
            Err(_) => {
                log::error!("ROM path contains an interior NUL byte: {:?}", rom_path);
                return false;
            }
        };

        let (data_ptr, size) = match rom_data.as_ref() {
            Some(d) => (d.as_ptr() as *const std::ffi::c_void, d.len()),
            None => (std::ptr::null(), 0),
        };

        let game_info = retro_game_info {
            path: c_path.as_ptr(),
            data: data_ptr,
            size,
            meta: std::ptr::null(),
        };

        // SAFETY: c_path lives through the call; rom_data kept alive
        // until unload_game.
        let result = unsafe { (self.retro_load_game)(&game_info) };

        if result {
            *self.rom_data.lock().unwrap() = rom_data;
            self.is_loaded.store(true, Ordering::Relaxed);
        }

        result
    }

    /// Boot with no content. Valid only for cores declaring
    /// `SET_SUPPORT_NO_GAME`.
    pub fn load_game_standalone(&self) -> bool {
        if self.is_loaded.load(Ordering::Relaxed) {
            log::error!("load_game_standalone called while already loaded");
            return false;
        }

        // SAFETY: retro_load_game loaded; NULL game_info is the
        // standalone contract.
        let result = unsafe { (self.retro_load_game)(std::ptr::null()) };

        if result {
            *self.rom_data.lock().unwrap() = None;
            self.is_loaded.store(true, Ordering::Relaxed);
        }

        result
    }

    /// Borrow the core's battery-backed save RAM (libretro id 0).
    pub fn save_ram(&self) -> Option<&[u8]> {
        // SAFETY: Core-provided memory callback; the returned pointer is
        // valid until the game is unloaded.
        let size = unsafe { (self.retro_get_memory_size)(0) };
        // SAFETY: Same callback contract.
        let data = unsafe { (self.retro_get_memory_data)(0) } as *const u8;
        if size == 0 || data.is_null() {
            return None;
        }
        // SAFETY: Core guarantees `data` is valid for `size` bytes while loaded.
        Some(unsafe { std::slice::from_raw_parts(data, size) })
    }

    /// Copy persisted bytes into the core's save RAM after loading a game.
    pub fn restore_save_ram(&self, bytes: &[u8]) -> bool {
        // SAFETY: Core-provided memory callback; valid while loaded.
        let size = unsafe { (self.retro_get_memory_size)(0) };
        // SAFETY: Same callback contract.
        let data = unsafe { (self.retro_get_memory_data)(0) } as *mut u8;
        if size == 0 || data.is_null() {
            return false;
        }
        let n = size.min(bytes.len());
        // SAFETY: Both buffers are valid for `n` bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, n);
        }
        true
    }

    pub fn unload_game(&self) {
        if !self.is_loaded.load(Ordering::Relaxed) {
            return;
        }

        // SAFETY: Safe to call after load_game succeeded.
        unsafe { (self.retro_unload_game)() };

        *self.rom_data.lock().unwrap() = None;
        self.is_loaded.store(false, Ordering::Relaxed);
    }

    pub fn run(&self) {
        if !self.is_loaded.load(Ordering::Relaxed) {
            log::error!("retro_run called before load_game; frame skipped");
            return;
        }
        // SAFETY: Safe once load_game succeeded and callbacks are
        // registered.
        unsafe { (self.retro_run)() };
    }

    pub fn reset(&self) {
        if !self.is_loaded.load(Ordering::Relaxed) {
            log::error!("retro_reset called before load_game; ignored");
            return;
        }
        // SAFETY: Same contract as run.
        unsafe { (self.retro_reset)() };
    }

    pub fn serialize_size(&self) -> usize {
        if !self.is_loaded.load(Ordering::Relaxed) {
            return 0;
        }
        // SAFETY: Safe once `load_game` succeeded.
        unsafe { (self.retro_serialize_size)() }
    }

    pub fn serialize(&self, buf: &mut [u8]) -> bool {
        if !self.is_loaded.load(Ordering::Relaxed) || buf.is_empty() {
            return false;
        }
        // SAFETY: `buf` is a valid mutable slice; the core writes into it.
        unsafe { (self.retro_serialize)(buf.as_mut_ptr() as *mut std::ffi::c_void, buf.len()) }
    }

    pub fn unserialize(&self, buf: &[u8]) -> bool {
        if !self.is_loaded.load(Ordering::Relaxed) || buf.is_empty() {
            return false;
        }
        // SAFETY: `buf` is a valid slice; the core reads from it.
        unsafe { (self.retro_unserialize)(buf.as_ptr() as *const std::ffi::c_void, buf.len()) }
    }

    pub fn cheat_reset(&self) {
        if !self.is_loaded.load(Ordering::Relaxed) {
            return;
        }
        // SAFETY: Safe once load_game succeeded.
        unsafe { (self.retro_cheat_reset)() };
    }

    pub fn cheat_set(&self, index: u32, enabled: bool, code: &str) -> bool {
        if !self.is_loaded.load(Ordering::Relaxed) {
            return false;
        }
        let c_code = match CString::new(code) {
            Ok(c) => c,
            Err(_) => {
                log::warn!("cheat code contains an interior NUL byte; ignored");
                return false;
            }
        };
        // SAFETY: `c_code` lives through the call; index and enabled
        // are plain ABI values.
        unsafe { (self.retro_cheat_set)(index, enabled, c_code.as_ptr()) };
        true
    }
}

impl Drop for LibretroCore {
    fn drop(&mut self) {
        // SAFETY: `init_callbacks` runs on every path that keeps a
        // `LibretroCore` alive, so `retro_init` has executed.
        unsafe { (self.retro_deinit)() };
    }
}

pub(crate) fn c_str_or_empty(ptr: *const std::ffi::c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: libretro guarantees `library_name` / `library_version` are
    // NUL-terminated strings valid for the lifetime of the loaded core.
    unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}
