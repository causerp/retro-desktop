//! `HwDevice`: the worker's Vulkan device wrapper. Owns the device,
//! queue, memory-properties snapshot, and the negotiated-device
//! override. Submodules: `create` (device open) and `readback` (sync
//! GPU→CPU copy).

mod create;
mod readback;

pub use self::create::create_hw_device;

use ash::vk;
use ash::vk::Handle;
use std::ffi::CStr;

/// Readback resources; replaced when a frame outgrows
/// `staging_capacity`.
pub(super) struct ReadbackContext {
    /// Kept alive so `command_buffer` (allocated from it) remains
    /// valid per the Vulkan spec.
    #[allow(dead_code)]
    pub(super) command_pool: vk::CommandPool,
    pub(super) command_buffer: vk::CommandBuffer,
    pub(super) fence: vk::Fence,
    pub(super) staging_buffer: vk::Buffer,
    pub(super) staging_memory: vk::DeviceMemory,
    pub(super) staging_capacity: u64,
}

// SAFETY: All fields are raw Vulkan handles plus a `u64`; the
// handles are valid for the lifetime of the owning `HwDevice`.
// Sending the handle wrappers across threads is safe because Vulkan
// handles are opaque pointers; access is serialized by the caller
// (the `readback` field lives inside `HwDevice`, which is itself
// behind a `Mutex` in `SharedState`).
unsafe impl Send for ReadbackContext {}
// SAFETY: See the `Send` impl above.
unsafe impl Sync for ReadbackContext {}

pub struct HwDevice {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    memory_properties: vk::PhysicalDeviceMemoryProperties,
    entry: ash::Entry,
    pub(super) raw_instance: ash::Instance,
    pub(super) raw_device: ash::Device,
    physical_device: vk::PhysicalDevice,
    queue_family_index: u32,
    readback: Option<ReadbackContext>,
    /// Negotiated device; when `Some`, readback uses it instead of
    /// `raw_device`. §11.66.
    negotiated_ash: Option<ash::Device>,
    negotiated_queue: Option<vk::Queue>,
    negotiated_qfi: Option<u32>,
}

impl HwDevice {
    pub fn raw_instance_handle(&self) -> vk::Instance {
        self.raw_instance.handle()
    }

    pub fn raw_device_handle(&self) -> vk::Device {
        self.raw_device.handle()
    }

    pub fn physical_device_handle(&self) -> vk::PhysicalDevice {
        self.physical_device
    }

    pub fn queue_family_index(&self) -> u32 {
        self.queue_family_index
    }

    pub fn device_queue(&self) -> vk::Queue {
        // SAFETY: `raw_device` and `queue_family_index` belong to the
        // same live `VkDevice`, discovered at device creation. Queue
        // index 0 is guaranteed valid by the Vulkan spec after
        // `vkGetDeviceQueue` for that family.
        unsafe { self.raw_device.get_device_queue(self.queue_family_index, 0) }
    }

    pub fn instance_proc_addr(&self, name: &CStr) -> *mut std::ffi::c_void {
        // SAFETY: `entry` and `raw_instance` are live for the
        // lifetime of `HwDevice`; `name` is a NUL-terminated C string.
        let pfn = unsafe {
            (self.entry.static_fn().get_instance_proc_addr)(
                self.raw_instance.handle(),
                name.as_ptr(),
            )
        };
        if let Some(f) = pfn {
            return f as *mut std::ffi::c_void;
        }
        // SAFETY: Same as above; the *global* command path uses a NULL
        // instance. Per Vulkan, global commands are only reachable this
        // way. §11.62.
        let pfn_global = unsafe {
            (self.entry.static_fn().get_instance_proc_addr)(vk::Instance::null(), name.as_ptr())
        };
        match pfn_global {
            Some(f) => f as *mut std::ffi::c_void,
            None => std::ptr::null_mut(),
        }
    }

    pub fn device_proc_addr(&self, name: &CStr) -> *mut std::ffi::c_void {
        // SAFETY: `raw_instance` and `raw_device` are live for the
        // lifetime of `HwDevice`; `name` is NUL-terminated.
        let pfn = unsafe {
            (self.raw_instance.fp_v1_0().get_device_proc_addr)(
                self.raw_device.handle(),
                name.as_ptr(),
            )
        };
        match pfn {
            Some(f) => f as *mut std::ffi::c_void,
            None => std::ptr::null_mut(),
        }
    }

    /// Stash the core's negotiated `VkDevice` on this `HwDevice` so
    /// readback uses the same device the core rendered on. See
    /// §11.66.
    pub fn set_negotiated(&mut self, device_raw: usize, queue_raw: usize, qfi: u32) {
        let raw_device = vk::Device::from_raw(device_raw as u64);
        // SAFETY: `raw_device` is the VkDevice the core returned from
        // `create_device` in this same session. It was created against
        // `self.raw_instance` and is still live; the core has not
        // called `context_destroy`. The instance outlives this call
        // (owned by `self`). `create_device` returned `true`, so the
        // handle is a valid VkDevice per the libretro negotiation
        // contract.
        let ash_dev = unsafe { ash::Device::load(self.raw_instance.fp_v1_0(), raw_device) };
        self.negotiated_ash = Some(ash_dev);
        self.negotiated_queue = Some(vk::Queue::from_raw(queue_raw as u64));
        self.negotiated_qfi = Some(qfi);
        self.readback = None;
    }

    pub(super) fn readback_device(&self) -> &ash::Device {
        self.negotiated_ash.as_ref().unwrap_or(&self.raw_device)
    }

    fn readback_queue(&self) -> vk::Queue {
        match self.negotiated_queue {
            Some(q) => q,
            None => self.device_queue(),
        }
    }

    fn readback_qfi(&self) -> u32 {
        self.negotiated_qfi.unwrap_or(self.queue_family_index)
    }

    pub(super) fn find_memory_type(
        &self,
        memory_type_bits: u32,
        required: vk::MemoryPropertyFlags,
        fallback_to_any: bool,
    ) -> Option<u32> {
        let props = &self.memory_properties;
        for i in 0..props.memory_type_count {
            let bit = 1u32 << i;
            if memory_type_bits & bit == 0 {
                continue;
            }
            if props.memory_types[i as usize]
                .property_flags
                .contains(required)
            {
                return Some(i);
            }
        }
        if fallback_to_any {
            for i in 0..props.memory_type_count {
                if memory_type_bits & (1u32 << i) != 0 {
                    return Some(i);
                }
            }
        }
        None
    }
}
