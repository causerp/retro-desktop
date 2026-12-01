//! `extern "C"` shims handed to the core via the interface bundle.
//! Every shim re-locks `state.hw.renderer`; do not call them from a
//! context that already holds the renderer lock.

use crate::bindings_hw::*;
use crate::hw::renderer::Renderer;
use std::ffi::{c_void, CStr};
use std::sync::atomic::{AtomicU32, Ordering};

use super::HwPendingImage;

/// Resolve a device-level Vulkan symbol, falling back to the
/// instance-level table if the device table returns null.
pub(crate) unsafe extern "C" fn hw_get_proc_address(sym: *const std::ffi::c_char) -> *mut c_void {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let should_log = n < 20 || n.is_multiple_of(120);

    if sym.is_null() {
        if should_log {
            log::warn!("hw_get_proc_address #{}: null symbol name", n);
        }
        return std::ptr::null_mut();
    }

    let result = if let Some(state) = crate::SHARED_STATE.get() {
        match state.hw.renderer.lock() {
            Ok(r) => match &*r {
                Renderer::Vulkan(v) => {
                    // SAFETY: `sym` was checked non-null above;
                    // libretro guarantees a NUL-terminated C string.
                    let name = unsafe { CStr::from_ptr(sym) };
                    let p = v.device.device_proc_addr(name);
                    if p.is_null() {
                        v.device.instance_proc_addr(name)
                    } else {
                        p
                    }
                }
                _ => std::ptr::null_mut(),
            },
            Err(_) => std::ptr::null_mut(),
        }
    } else {
        std::ptr::null_mut()
    };

    if should_log {
        // SAFETY: `sym` is non-null (checked above); NUL-terminated.
        let name = unsafe { CStr::from_ptr(sym) }.to_string_lossy();
        if result.is_null() {
            log::warn!("hw_get_proc_address #{}: {:?} -> null", n, name);
        } else {
            log::info!("hw_get_proc_address #{}: {:?} -> {:?}", n, name, result);
        }
    }
    result
}

/// Instance-level symbol resolution. Called by the core through
/// `get_instance_proc_addr` during `create_device` and `context_reset`.
pub(crate) unsafe extern "C" fn hw_get_instance_proc_addr(
    _instance: usize,
    name: *const std::ffi::c_char,
) -> *mut c_void {
    if name.is_null() {
        log::warn!("hw_get_instance_proc_addr: null symbol name");
        return std::ptr::null_mut();
    }
    // SAFETY: `name` was checked non-null above; NUL-terminated per
    // the libretro interface.
    let name_cstr = unsafe { CStr::from_ptr(name) };
    let name_str = name_cstr.to_string_lossy();

    let result = if let Some(state) = crate::SHARED_STATE.get() {
        match state.hw.renderer.lock() {
            Ok(r) => match &*r {
                Renderer::Vulkan(v) => v.device.instance_proc_addr(name_cstr),
                _ => std::ptr::null_mut(),
            },
            Err(_) => std::ptr::null_mut(),
        }
    } else {
        std::ptr::null_mut()
    };

    if result.is_null() {
        log::warn!("hw_get_instance_proc_addr: {:?} -> null", name_str);
    } else {
        log::info!("hw_get_instance_proc_addr: {:?} -> {:?}", name_str, result);
    }
    result
}

/// Device-level symbol resolution. Called by the core through
/// `get_device_proc_addr` during rendering.
pub(crate) unsafe extern "C" fn hw_get_device_proc_addr(
    _device: usize,
    name: *const std::ffi::c_char,
) -> *mut c_void {
    if name.is_null() {
        log::warn!("hw_get_device_proc_addr: null symbol name");
        return std::ptr::null_mut();
    }
    // SAFETY: `name` was checked non-null above; NUL-terminated.
    let name_cstr = unsafe { CStr::from_ptr(name) };
    let name_str = name_cstr.to_string_lossy();

    let result = if let Some(state) = crate::SHARED_STATE.get() {
        match state.hw.renderer.lock() {
            Ok(r) => match &*r {
                Renderer::Vulkan(v) => {
                    let p = v.device.device_proc_addr(name_cstr);
                    if p.is_null() {
                        v.device.instance_proc_addr(name_cstr)
                    } else {
                        p
                    }
                }
                _ => std::ptr::null_mut(),
            },
            Err(_) => std::ptr::null_mut(),
        }
    } else {
        std::ptr::null_mut()
    };

    if result.is_null() {
        log::warn!("hw_get_device_proc_addr: {:?} -> null", name_str);
    } else {
        log::info!("hw_get_device_proc_addr: {:?} -> {:?}", name_str, result);
    }
    result
}

/// Called by the core when it has rendered a frame into a `VkImage`.
/// Stores the image on the renderer's `pending_image` slot for
/// `video_callback(HW_FRAME_BUFFER_VALID)` to consume. See §11.65 for
/// the offset-16-vs-12 pad detail.
pub(crate) unsafe extern "C" fn hw_set_image(
    _handle: *mut c_void,
    image: *const retro_vulkan_image,
    _num_semaphores: u32,
    _semaphores: *const usize,
    _src_queue_family: u32,
) {
    if image.is_null() {
        return;
    }
    // SAFETY: `image` was validated non-null above; the libretro ABI
    // guarantees it points to a live `retro_vulkan_image` for the
    // duration of this callback.
    let image = unsafe { &*image };

    let vk_image = u64::from_ne_bytes(
        image.create_info[24..32]
            .try_into()
            .expect("create_info has 80 bytes"),
    );
    let format = u32::from_ne_bytes(
        image.create_info[36..40]
            .try_into()
            .expect("create_info has 80 bytes"),
    );
    let layout = image.image_layout;

    if vk_image == 0 {
        return;
    }

    let Some(state) = crate::SHARED_STATE.get() else {
        return;
    };
    let pending = HwPendingImage {
        vk_image,
        format,
        layout,
    };
    match state.hw.renderer.lock() {
        Ok(mut r) => match &mut *r {
            Renderer::Vulkan(v) => v.pending_image = Some(pending),
            _ => return,
        },
        Err(_) => return,
    }

    static FIRST: AtomicU32 = AtomicU32::new(0);
    let n = FIRST.fetch_add(1, Ordering::Relaxed);
    if n < 3 || n.is_multiple_of(120) {
        log::info!(
            "Vulkan set_image #{}: vk_image={:#x}, format={}, layout={} (stored for readback)",
            n,
            vk_image,
            format,
            layout
        );
    }
}

// Sync-index stubs. The interface requires non-null function pointers;
// returning constants matches the single-image-at-a-time model.
pub(crate) unsafe extern "C" fn hw_get_sync_index(_handle: *mut c_void) -> u32 {
    0
}
pub(crate) unsafe extern "C" fn hw_get_sync_index_mask(_handle: *mut c_void) -> u32 {
    1
}
pub(crate) unsafe extern "C" fn hw_set_command_buffers(
    _handle: *mut c_void,
    _num_cmd: u32,
    _cmd: *const usize,
) {
}
pub(crate) unsafe extern "C" fn hw_wait_sync_index(_handle: *mut c_void) {}
pub(crate) unsafe extern "C" fn hw_lock_queue(_handle: *mut c_void) {}
pub(crate) unsafe extern "C" fn hw_unlock_queue(_handle: *mut c_void) {}
pub(crate) unsafe extern "C" fn hw_set_signal_semaphore(_handle: *mut c_void, _semaphore: usize) {}
