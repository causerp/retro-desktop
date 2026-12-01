//! Deferred HW setup: negotiation `create_device` then
//! `context_reset`. Runs after `retro_load_game` (§11.64).

use crate::bindings_hw::*;
use crate::hw::renderer::Renderer;
use crate::SharedState;
use ash::vk::Handle;

use super::shims::hw_get_instance_proc_addr;

pub(crate) fn finish_setup(state: &SharedState) -> bool {
    // Step 1: negotiation create_device (if registered).
    let negotiation_ptr = {
        let mut renderer = match state.hw.renderer.lock() {
            Ok(r) => r,
            Err(_) => return false,
        };
        match &mut *renderer {
            Renderer::Vulkan(v) => v.negotiation.take(),
            _ => None,
        }
    };

    if let Some(ptr) = negotiation_ptr {
        let (instance_raw, gpu_raw) = {
            let renderer = match state.hw.renderer.lock() {
                Ok(r) => r,
                Err(_) => return false,
            };
            match &*renderer {
                Renderer::Vulkan(v) => (
                    v.device.raw_instance_handle().as_raw() as usize,
                    v.device.physical_device_handle().as_raw() as usize,
                ),
                _ => {
                    log::warn!(
                        "finish_hw_render_setup: negotiation registered but renderer is not Vulkan"
                    );
                    return false;
                }
            }
        };
        // Lock released before the call into the core.

        // SAFETY: `ptr` is the non-null pointer the core passed to
        // `SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE`; the core
        // guarantees it points to a live interface for the session.
        let iface =
            unsafe { &*(ptr as *const retro_hw_render_context_negotiation_interface_vulkan) };
        if let Some(create_device) = iface.create_device {
            // Linux uses DMA-BUF external memory; Windows uses NT
            // shared handles; macOS uses MoltenVK with no
            // external-memory sharing, so only the KHR entry-point
            // extensions are requested. The readback path itself does
            // not need any of these.
            #[cfg(target_os = "linux")]
            let ext_names: &[&[u8]] = &[
                b"VK_KHR_external_memory\0",
                b"VK_KHR_external_memory_fd\0",
                b"VK_KHR_get_memory_requirements2\0",
                b"VK_KHR_bind_memory2\0",
            ];
            #[cfg(windows)]
            let ext_names: &[&[u8]] = &[
                b"VK_KHR_external_memory\0",
                b"VK_KHR_external_memory_win32\0",
                b"VK_KHR_get_memory_requirements2\0",
                b"VK_KHR_bind_memory2\0",
            ];
            #[cfg(target_os = "macos")]
            let ext_names: &[&[u8]] = &[
                b"VK_KHR_get_memory_requirements2\0",
                b"VK_KHR_bind_memory2\0",
            ];

            let ext_ptrs: Vec<*const std::ffi::c_char> = ext_names
                .iter()
                .map(|s| s.as_ptr() as *const std::ffi::c_char)
                .collect();

            let mut ctx = retro_vulkan_context::default();
            log::info!("finish_hw_render_setup: invoking core create_device (negotiation)");
            // SAFETY: `create_device` is the function pointer the
            // core installed in its negotiation interface, with the
            // documented signature. `instance_raw` / `gpu_raw` are
            // live handles owned by the renderer's `HwDevice`.
            // `ext_ptrs` is a valid slice of NUL-terminated names;
            // `ctx` is a valid out-parameter.
            let ok = unsafe {
                create_device(
                    &mut ctx,
                    instance_raw,
                    gpu_raw,
                    0,
                    Some(hw_get_instance_proc_addr),
                    ext_ptrs.as_ptr(),
                    ext_ptrs.len() as u32,
                    std::ptr::null(),
                    0,
                    std::ptr::null(),
                )
            };
            if ok {
                log::info!(
                    "finish_hw_render_setup: create_device succeeded: device={:#x}, gpu={:#x}, \
                     queue={:#x}, queue_family_index={}",
                    ctx.device,
                    ctx.gpu,
                    ctx.queue,
                    ctx.queue_family_index
                );
                let mut renderer = match state.hw.renderer.lock() {
                    Ok(r) => r,
                    Err(_) => return false,
                };
                if let Renderer::Vulkan(v) = &mut *renderer {
                    v.negotiated_context = Some(ctx);
                    v.device
                        .set_negotiated(ctx.device, ctx.queue, ctx.queue_family_index);
                    log::info!(
                        "finish_hw_render_setup: readback device set to negotiated {:#x}",
                        ctx.device
                    );
                }
                drop(renderer);
            } else {
                log::warn!(
                    "finish_hw_render_setup: create_device returned false; \
                     falling back to wgpu-hal device"
                );
            }
        } else {
            log::warn!("finish_hw_render_setup: negotiation interface has no create_device");
        }
    } else {
        log::info!("finish_hw_render_setup: no negotiation interface; using wgpu-hal device");
    }

    // Step 2: context_reset. Extract the callback, release the lock,
    // then invoke — `context_reset` calls back through
    // `GET_HW_RENDER_INTERFACE`, which re-locks the renderer.
    let reset_cb = {
        let renderer = match state.hw.renderer.lock() {
            Ok(r) => r,
            Err(_) => return false,
        };
        match &*renderer {
            Renderer::Vulkan(v) => v.context_reset_cb,
            _ => None,
        }
    };

    match reset_cb {
        Some(reset_fn) => {
            log::info!(
                "finish_hw_render_setup: invoking core context_reset (fn=0x{:x})",
                reset_fn as usize
            );
            // SAFETY: `reset_fn` was registered by the core via
            // `SET_HW_RENDER` and is invoked only after `create_device`
            // (if any) has run, matching the libretro contract. The
            // core library is loaded for the session's lifetime.
            unsafe { reset_fn() };
            log::info!("finish_hw_render_setup: core context_reset returned");
            true
        }
        None => {
            log::debug!("finish_hw_render_setup: no core context_reset registered");
            false
        }
    }
}
