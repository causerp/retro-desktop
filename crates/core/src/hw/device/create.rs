//! `create_hw_device`: enumerate, prefer discrete GPU, open with
//! external-memory extensions, run self-test.
//!
//! ## Extensions
//!
//! Split into `CORE_DEVICE_EXTENSIONS` (always needed for the readback
//! path's KHR 2.0 entry points) and `PLATFORM_DEVICE_EXTENSIONS`
//! (external-memory sharing — DMA-BUF on Linux, NT handles on Windows,
//! nothing on macOS, where the readback path is CPU-only).
//! The readback path (`readback_hw_image`) does not require the
//! platform extensions; they are there for the zero-copy export path
//! and for cores whose negotiation `create_device` asks for them.

use ash::vk;
use std::ffi::CStr;
use wgpu_hal::vulkan;

use super::HwDevice;

/// Always-enabled device extensions. `VK_KHR_get_memory_requirements2`
/// and `VK_KHR_bind_memory2` provide the `*KHR` entry points the
/// self-test exercises; `VK_KHR_maintenance1` is required by some
/// external-memory paths.
pub(super) const CORE_DEVICE_EXTENSIONS: &[&CStr] = &[
    c"VK_KHR_get_memory_requirements2",
    c"VK_KHR_bind_memory2",
    c"VK_KHR_maintenance1",
];

/// Linux: DMA-BUF external memory for the zero-copy export path.
#[cfg(target_os = "linux")]
pub(super) const PLATFORM_DEVICE_EXTENSIONS: &[&CStr] = &[
    ash::khr::external_memory::NAME,
    ash::khr::external_memory_fd::NAME,
    ash::ext::external_memory_dma_buf::NAME,
    ash::ext::image_drm_format_modifier::NAME,
];

/// Windows: NT shared-handle external memory. Same purpose as Linux's
/// DMA-BUF path; used only when a future zero-copy export is enabled.
#[cfg(windows)]
pub(super) const PLATFORM_DEVICE_EXTENSIONS: &[&CStr] = &[
    ash::khr::external_memory::NAME,
    ash::khr::external_memory_win32::NAME,
];

/// macOS: no platform-specific extensions. Vulkan arrives through
/// MoltenVK; the CPU readback path needs no external-memory sharing.
#[cfg(target_os = "macos")]
pub(super) const PLATFORM_DEVICE_EXTENSIONS: &[&CStr] = &[];

pub(super) const DEVICE_FUNCTION_SELF_TEST: &[&str] = &[
    "vkCreateImage",
    "vkCreateImageView",
    "vkCreateBuffer",
    "vkCreateRenderPass",
    "vkCreateFramebuffer",
    "vkCreateGraphicsPipelines",
    "vkCreateSampler",
    "vkAllocateMemory",
    "vkBindImageMemory",
    "vkBindBufferMemory",
    "vkCreateCommandPool",
    "vkAllocateCommandBuffers",
    "vkBeginCommandBuffer",
    "vkEndCommandBuffer",
    "vkQueueSubmit",
    "vkQueueWaitIdle",
    "vkCmdBeginRenderPass",
    "vkCmdEndRenderPass",
    "vkCmdBindPipeline",
    "vkCmdDraw",
    "vkCmdDrawIndexed",
    "vkCmdCopyBufferToImage",
    "vkCmdPipelineBarrier",
    "vkCreateShaderModule",
    "vkDestroyShaderModule",
    "vkGetImageMemoryRequirements2KHR",
    "vkBindImageMemory2KHR",
    "vkGetBufferMemoryRequirements2KHR",
    "vkBindBufferMemory2KHR",
];

fn supported_device_extensions(
    instance: &ash::Instance,
    physical_device: vk::PhysicalDevice,
) -> Vec<&'static CStr> {
    let mut supported = Vec::new();
    let desired = CORE_DEVICE_EXTENSIONS
        .iter()
        .chain(PLATFORM_DEVICE_EXTENSIONS.iter());
    // SAFETY: `instance` and `physical_device` are live; the call
    // enumerates extension properties only.
    match unsafe { instance.enumerate_device_extension_properties(physical_device) } {
        Ok(props) => {
            for p in &props {
                let name = match p.extension_name_as_c_str() {
                    Ok(n) => n,
                    Err(_) => continue,
                };
                if let Some(&want) = desired.clone().find(|&&d| d == name) {
                    supported.push(want);
                }
            }
        }
        Err(e) => {
            log::warn!(
                "create_hw_device: enumerate_device_extension_properties failed ({}); \
                 falling back to core extensions only",
                e
            );
            supported.extend_from_slice(CORE_DEVICE_EXTENSIONS);
        }
    }
    supported
}

pub fn create_hw_device() -> Option<HwDevice> {
    let mut instance_desc = wgpu::InstanceDescriptor::new_without_display_handle();
    instance_desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(instance_desc);

    let adapters: Vec<wgpu::Adapter> =
        pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let discrete_idx = adapters
        .iter()
        .position(|a| a.get_info().device_type == wgpu::DeviceType::DiscreteGpu);
    let adapter = match discrete_idx {
        Some(i) => adapters.into_iter().nth(i)?,
        None => adapters.into_iter().next()?,
    };

    let info = adapter.get_info();
    log::info!(
        "worker hw device: adapter={:?} device_type={:?} backend={:?} driver={:?}",
        info.name,
        info.device_type,
        info.backend,
        info.driver
    );

    // SAFETY: `adapter` was returned by wgpu and is a Vulkan adapter
    // (the instance was restricted to Backends::VULKAN above).
    let hal_adapter = unsafe { adapter.as_hal::<vulkan::Api>() }?;

    let raw_instance: ash::Instance = hal_adapter.shared_instance().raw_instance().clone();
    let physical_device: vk::PhysicalDevice = hal_adapter.raw_physical_device();

    let supported_exts = supported_device_extensions(&raw_instance, physical_device);
    log::info!(
        "worker hw device: enabling {} device extensions: {:?}",
        supported_exts.len(),
        supported_exts
    );

    let desc = wgpu::DeviceDescriptor {
        label: Some("retro-hw-export"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        ..Default::default()
    };

    // SAFETY: `hal_adapter` is live; the callback only appends to
    // `args.extensions`, which is a `Vec` owned by the call.
    let hal_open = unsafe {
        hal_adapter
            .open_with_callback(
                desc.required_features,
                &desc.required_limits,
                &desc.memory_hints,
                Some(Box::new(move |args| {
                    for &name in &supported_exts {
                        if !args.extensions.contains(&name) {
                            args.extensions.push(name);
                        }
                    }
                })),
            )
            .ok()?
    };

    // SAFETY: `hal_open` was returned by `open_with_callback` on the
    // same `adapter`; pairing is required by wgpu-hal.
    let (device, queue) =
        unsafe { adapter.create_device_from_hal::<vulkan::Api>(hal_open, &desc) }.ok()?;

    let (raw_device, queue_family_index) = {
        // SAFETY: `device` was just created from the Vulkan HAL on
        // this adapter.
        let hal_device = unsafe { device.as_hal::<vulkan::Api>() }?;
        let raw_device = hal_device.raw_device().clone();
        let qfi = hal_device.queue_family_index();
        (raw_device, qfi)
    };

    // SAFETY: Loading the Vulkan loader is a normal initialization
    // step; the loader is installed when wgpu was able to enumerate
    // adapters above.
    let entry = unsafe { ash::Entry::load() }.ok()?;

    // SAFETY: `raw_instance` and `physical_device` are live.
    let memory_properties =
        unsafe { raw_instance.get_physical_device_memory_properties(physical_device) };

    log::info!(
        "worker hw device: queue_family_index={}, raw_device={:?}, physical_device={:?}",
        queue_family_index,
        raw_device.handle(),
        physical_device
    );

    let hw = HwDevice {
        device,
        queue,
        memory_properties,
        entry,
        raw_instance,
        raw_device,
        physical_device,
        queue_family_index,
        readback: None,
        negotiated_ash: None,
        negotiated_queue: None,
        negotiated_qfi: None,
    };

    let mut missing: Vec<&str> = Vec::new();
    for name in DEVICE_FUNCTION_SELF_TEST {
        let cname = match std::ffi::CString::new(*name) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let p = hw.device_proc_addr(&cname);
        if p.is_null() {
            log::error!("worker hw device self-test: {} -> NULL", name);
            missing.push(name);
        }
    }
    if missing.is_empty() {
        log::info!(
            "worker hw device self-test: all {} functions resolvable",
            DEVICE_FUNCTION_SELF_TEST.len()
        );
    } else {
        log::error!(
            "worker hw device self-test: {} of {} functions are NULL ({:?})",
            missing.len(),
            DEVICE_FUNCTION_SELF_TEST.len(),
            missing
        );
    }

    Some(hw)
}
