//! Process-wide `VulkanInterfaceBundle` handed to the core via
//! `GET_HW_RENDER_INTERFACE`. Populated once from `HwDevice` +
//! negotiated context, cached in `INTERFACE`. See AGENTS.md §11.65.

use crate::bindings_hw::*;
use ash::vk::Handle;
use std::ffi::c_void;
use std::sync::OnceLock;

use super::shims::{
    hw_get_device_proc_addr, hw_get_instance_proc_addr, hw_get_sync_index, hw_get_sync_index_mask,
    hw_lock_queue, hw_set_command_buffers, hw_set_image, hw_set_signal_semaphore, hw_unlock_queue,
    hw_wait_sync_index,
};
use super::VulkanRenderer;

pub(crate) struct VulkanInterfaceBundle {
    pub(crate) interface: retro_hw_render_interface_vulkan,
    // `PhantomData<*mut ()>` makes the struct `!Send + !Sync` by
    // default; the unsafe impls below override that because the raw
    // pointers in `interface` are opaque Vulkan handles, not
    // dereferenceable, and `INTERFACE` is populated once.
    _pin: std::marker::PhantomData<*mut ()>,
}

// SAFETY: The struct holds raw Vulkan handles (usize / *mut c_void
// from the negotiated device) that are nominally !Send because raw
// pointers are not Send. Vulkan handles are opaque values we only
// pass back to the core through the interface; access is serialized
// by INTERFACE's OnceLock (populated once, read thereafter).
unsafe impl Send for VulkanInterfaceBundle {}
// SAFETY: See the Send impl above; the same reasoning applies to
// concurrent reads.
unsafe impl Sync for VulkanInterfaceBundle {}

static INTERFACE: OnceLock<Box<VulkanInterfaceBundle>> = OnceLock::new();

impl VulkanRenderer {
    /// Return the process-wide `VulkanInterfaceBundle` (populated once).
    /// `callbacks_hw::set_hw_render`'s duplicate-request guard is
    /// load-bearing: a second accept would return stale handles.
    pub(crate) fn interface_bundle(&self) -> Option<&'static VulkanInterfaceBundle> {
        let (instance_raw, gpu_raw, device_raw, queue_raw, qfi) = match self.negotiated_context {
            Some(ctx) => {
                let inst = self.device.raw_instance_handle().as_raw() as usize;
                log::info!(
                    "interface_bundle: using NEGOTIATED device: instance={:#x}, gpu={:#x}, \
                     device={:#x}, queue={:#x}, queue_index={}",
                    inst,
                    ctx.gpu,
                    ctx.device,
                    ctx.queue,
                    ctx.queue_family_index
                );
                (inst, ctx.gpu, ctx.device, ctx.queue, ctx.queue_family_index)
            }
            None => {
                let inst = self.device.raw_instance_handle().as_raw() as usize;
                let gpu = self.device.physical_device_handle().as_raw() as usize;
                let dev = self.device.raw_device_handle().as_raw() as usize;
                let q = self.device.device_queue().as_raw() as usize;
                let qfi = self.device.queue_family_index();
                log::info!(
                    "interface_bundle: using wgpu-hal device: instance={:#x}, gpu={:#x}, \
                     device={:#x}, queue={:#x}, queue_index={}",
                    inst,
                    gpu,
                    dev,
                    q,
                    qfi
                );
                (inst, gpu, dev, q, qfi)
            }
        };

        let bundle = INTERFACE.get_or_init(|| {
            let mut b = Box::new(VulkanInterfaceBundle {
                interface: retro_hw_render_interface_vulkan {
                    interface_type:
                        retro_hw_render_interface_type::RETRO_HW_RENDER_INTERFACE_VULKAN,
                    interface_version: RETRO_HW_RENDER_INTERFACE_VULKAN_VERSION,
                    handle: std::ptr::null_mut(),
                    instance: instance_raw,
                    gpu: gpu_raw,
                    device: device_raw,
                    queue: queue_raw,
                    queue_index: qfi,
                    get_device_proc_addr: Some(hw_get_device_proc_addr),
                    get_instance_proc_addr: Some(hw_get_instance_proc_addr),
                    set_image: Some(hw_set_image),
                    get_sync_index: Some(hw_get_sync_index),
                    get_sync_index_mask: Some(hw_get_sync_index_mask),
                    set_command_buffers: Some(hw_set_command_buffers),
                    wait_sync_index: Some(hw_wait_sync_index),
                    lock_queue: Some(hw_lock_queue),
                    unlock_queue: Some(hw_unlock_queue),
                    set_signal_semaphore: Some(hw_set_signal_semaphore),
                },
                _pin: std::marker::PhantomData,
            });
            let iface_ptr: *mut retro_hw_render_interface_vulkan = &mut b.interface;
            b.interface.handle = iface_ptr as *mut c_void;
            b
        });
        Some(bundle.as_ref())
    }
}
