//! `extern "C"` callbacks handed to the core via
//! `retro_hw_render_callback`. D3D11 cores use
//! `GET_HW_RENDER_INTERFACE` for the device/context and
//! `get_current_framebuffer` for the render target; they do not call
//! `get_proc_address`. The proc-address shim therefore returns null and
//! logs at debug level so we notice if a core ever asks for something.

use crate::hw::renderer::Renderer;
use std::ffi::{c_char, c_void, CStr};

pub(crate) unsafe extern "C" fn hw_d3d11_get_current_framebuffer() -> usize {
    if let Some(state) = crate::SHARED_STATE.get() {
        if let Ok(r) = state.hw.renderer.lock() {
            if let Renderer::D3d11(v) = &*r {
                return v.framebuffer_ptr();
            }
        }
    }
    0
}

pub(crate) unsafe extern "C" fn hw_d3d11_get_proc_address(name: *const c_char) -> *mut c_void {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    if n < 5 {
        let name_str = if name.is_null() {
            "<null>".to_string()
        } else {
            // SAFETY: `name` was checked non-null above; libretro
            // guarantees it is a NUL-terminated C string.
            unsafe { CStr::from_ptr(name) }
                .to_string_lossy()
                .into_owned()
        };
        log::debug!(
            "d3d11: get_proc_address({:?}) -> null (D3D11 cores use the interface)",
            name_str
        );
    }
    std::ptr::null_mut()
}
