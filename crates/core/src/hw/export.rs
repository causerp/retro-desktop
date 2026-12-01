//! DMA-BUF export of a `VkImage`. Returns the fd, stride, and offset
//! the parent needs for import; `OwnedFd` closes on drop.

use crate::ipc::HwHandle;
use ash::vk;
use std::os::fd::{FromRawFd, OwnedFd};
use wgpu::TextureUses;
use wgpu_hal::vulkan;

use super::device::HwDevice;

const DRM_FORMAT_MOD_LINEAR: u64 = 0;

pub struct ExportableTexture {
    pub texture: wgpu::Texture,
    pub handle: HwHandle,
    pub size: [u32; 2],
    pub fd: OwnedFd,
}

impl HwDevice {
    pub fn create_exportable_texture(&self, width: u32, height: u32) -> Option<ExportableTexture> {
        if width == 0 || height == 0 {
            return None;
        }

        // SAFETY: `self.device` was created from the Vulkan HAL in
        // `create_hw_device`; the adapter was restricted to
        // `Backends::VULKAN`.
        let hal_device = unsafe { self.device.as_hal::<vulkan::Api>() }?;

        let mut external_info = vk::ExternalMemoryImageCreateInfo {
            handle_types: vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT,
            ..Default::default()
        };

        let image_info = vk::ImageCreateInfo {
            image_type: vk::ImageType::TYPE_2D,
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D {
                width,
                height,
                depth: 1,
            },
            mip_levels: 1,
            array_layers: 1,
            samples: vk::SampleCountFlags::TYPE_1,
            tiling: vk::ImageTiling::LINEAR,
            usage: vk::ImageUsageFlags::TRANSFER_DST
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::SAMPLED,
            initial_layout: vk::ImageLayout::UNDEFINED,
            ..Default::default()
        }
        .push_next(&mut external_info);

        // SAFETY: `raw_device` is live; `image_info` is well-formed
        // and its `pNext` chain is live for the duration of this call
        // (`external_info` is a stack local).
        let vk_image = unsafe { self.raw_device.create_image(&image_info, None) }
            .map_err(|_| ())
            .ok()?;

        // SAFETY: `vk_image` was just created on `raw_device`.
        let mem_reqs = unsafe { self.raw_device.get_image_memory_requirements(vk_image) };
        let memory_type_index = self.find_memory_type(
            mem_reqs.memory_type_bits,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
            true,
        )?;

        let mut export_info = vk::ExportMemoryAllocateInfo {
            handle_types: vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT,
            ..Default::default()
        };

        let alloc_info = vk::MemoryAllocateInfo {
            allocation_size: mem_reqs.size,
            memory_type_index,
            ..Default::default()
        }
        .push_next(&mut export_info);

        // SAFETY: `raw_device` is live; `alloc_info` is well-formed
        // and its `pNext` chain is live for the duration of this call.
        let vk_memory = match unsafe { self.raw_device.allocate_memory(&alloc_info, None) } {
            Ok(m) => m,
            Err(_) => {
                // SAFETY: `vk_image` was created on `raw_device` and
                // has not been bound; destroying it here is the
                // matching teardown.
                unsafe { self.raw_device.destroy_image(vk_image, None) };
                return None;
            }
        };

        // SAFETY: `vk_image` and `vk_memory` are live and were
        // created on `raw_device`; the memory is compatible per
        // `mem_reqs`.
        if unsafe { self.raw_device.bind_image_memory(vk_image, vk_memory, 0) }.is_err() {
            // SAFETY: `vk_memory` was just allocated on `raw_device`
            // and has not been bound; `vk_image` was created there
            // too and has not been bound either.
            unsafe {
                self.raw_device.free_memory(vk_memory, None);
                self.raw_device.destroy_image(vk_image, None);
            }
            return None;
        }

        let external_memory_fd =
            ash::khr::external_memory_fd::Device::new(&self.raw_instance, &self.raw_device);
        let fd_info = vk::MemoryGetFdInfoKHR {
            memory: vk_memory,
            handle_type: vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT,
            ..Default::default()
        };

        // SAFETY: `external_memory_fd` was constructed from the
        // instance and device that own `vk_memory`; `fd_info` refers
        // to `vk_memory` which was allocated with
        // `DMA_BUF_EXT` handle type above.
        let raw_fd = match unsafe { external_memory_fd.get_memory_fd(&fd_info) } {
            Ok(f) => f,
            Err(_) => {
                // SAFETY: Same as the earlier failure teardown; both
                // handles are live and belong to `raw_device`.
                unsafe {
                    self.raw_device.free_memory(vk_memory, None);
                    self.raw_device.destroy_image(vk_image, None);
                }
                return None;
            }
        };

        // SAFETY: `raw_fd` was returned by `vkGetMemoryFdKHR`, which
        // transfers ownership of the fd to the caller. Wrapping it in
        // `OwnedFd` gives us Drop-based cleanup.
        let owned_fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };
        let handle_fd = {
            use std::os::fd::AsRawFd;
            owned_fd.as_raw_fd()
        };

        let subresource = vk::ImageSubresource {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            mip_level: 0,
            array_layer: 0,
        };
        // SAFETY: `vk_image` is live; subresource indices are within
        // bounds (`mip_level=0`, `array_layer=0` for a freshly
        // created single-level image).
        let layout = unsafe {
            self.raw_device
                .get_image_subresource_layout(vk_image, subresource)
        };

        let drop_device = self.raw_device.clone();
        let drop_memory = vk_memory;
        let drop_image = vk_image;
        // SAFETY: `drop_callback` runs when the `wgpu_hal::Texture`
        // wrapper is dropped. At that point the wrappers below no
        // longer reference `vk_image` or `vk_memory`. `drop_device`
        // is a cloned handle to the same `VkDevice`; destroying the
        // image and freeing the memory on that handle is the
        // matching teardown for the `create_image` and
        // `allocate_memory` above.
        let drop_callback: wgpu_hal::DropCallback = Box::new(move || unsafe {
            drop_device.destroy_image(drop_image, None);
            drop_device.free_memory(drop_memory, None);
        });

        let hal_desc = wgpu_hal::TextureDescriptor {
            label: Some("exportable"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUses::COPY_DST
                | wgpu::TextureUses::COPY_SRC
                | wgpu::TextureUses::RESOURCE,
            memory_flags: wgpu_hal::MemoryFlags::empty(),
            view_formats: Vec::new(),
        };

        // SAFETY: `vk_image` was created on `raw_device` and is
        // compatible with `hal_desc` (extent, format, mip level,
        // sample count match); `drop_callback` handles teardown;
        // `TextureMemory::External` tells wgpu-hal not to try to
        // manage the memory.
        let hal_texture = unsafe {
            hal_device.texture_from_raw(
                vk_image,
                &hal_desc,
                Some(drop_callback),
                wgpu_hal::vulkan::TextureMemory::External,
            )
        };

        let wgpu_desc = wgpu::TextureDescriptor {
            label: Some("exportable"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };

        // SAFETY: `hal_texture` was just created from the Vulkan HAL
        // on `self.device`; `wgpu_desc` describes the same
        // dimensions/format as `hal_desc`; the initial `TextureUses`
        // is `UNINITIALIZED`, so the wgpu-hal wrapper starts in a
        // defined state.
        let texture = unsafe {
            self.device.create_texture_from_hal::<vulkan::Api>(
                hal_texture,
                &wgpu_desc,
                TextureUses::UNINITIALIZED,
            )
        };

        Some(ExportableTexture {
            texture,
            handle: HwHandle::DmaBuf {
                worker_pid: std::process::id(),
                fd: handle_fd,
                drm_modifier: DRM_FORMAT_MOD_LINEAR,
                stride: layout.row_pitch,
                offset: layout.offset,
                // The Vulkan test pattern exports once at startup and
                // never re-exports; a constant generation is sufficient.
                generation: 1,
            },
            size: [width, height],
            fd: owned_fd,
        })
    }
}
