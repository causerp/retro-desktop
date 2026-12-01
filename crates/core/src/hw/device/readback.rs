//! Synchronous GPU→CPU readback of a core's `VkImage`. Blocks the
//! worker's core thread for one full round-trip per frame — see
//! §11.66 for why this is the achievable design.

use ash::vk;
use ash::vk::Handle;

use super::{HwDevice, ReadbackContext};

impl HwDevice {
    pub fn readback_hw_image(
        &mut self,
        vk_image: u64,
        format: u32,
        layout: u32,
        width: u32,
        height: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        const VK_FORMAT_R8G8B8A8_UNORM: u32 = 37;
        const VK_FORMAT_R8G8B8A8_SRGB: u32 = 43;
        const VK_FORMAT_B8G8R8A8_UNORM: u32 = 44;
        const VK_FORMAT_B8G8R8A8_SRGB: u32 = 50;

        let supported = matches!(
            format,
            VK_FORMAT_R8G8B8A8_UNORM
                | VK_FORMAT_R8G8B8A8_SRGB
                | VK_FORMAT_B8G8R8A8_UNORM
                | VK_FORMAT_B8G8R8A8_SRGB
        );
        if !supported {
            static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !ONCE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log::warn!(
                    "readback_hw_image: unsupported VkFormat {} \
                     (only R8G8B8A8 / B8G8R8A8 UNORM/SRGB are handled)",
                    format
                );
            }
            return false;
        }

        let needed = (width as u64) * (height as u64) * 4;
        if needed == 0 || needed > 64 * 1024 * 1024 {
            log_readback_first_failure("size", format, width, height, vk_image);
            return false;
        }

        if self.readback.is_none()
            || self
                .readback
                .as_ref()
                .map(|c| c.staging_capacity < needed)
                .unwrap_or(true)
        {
            self.readback = None;
            match self.create_readback_context(needed) {
                Some(ctx) => self.readback = Some(ctx),
                None => {
                    log::warn!(
                        "readback_hw_image: could not create readback context \
                         (command pool / fence / staging buffer allocation failed)"
                    );
                    log_readback_first_failure("context", format, width, height, vk_image);
                    return false;
                }
            }
        }

        // Use the same device the core rendered on (§11.66).
        let dev = self.readback_device();
        let readback_queue = self.readback_queue();

        let ctx = self.readback.as_ref().unwrap();
        let image = vk::Image::from_raw(vk_image);
        let extent = vk::Extent3D {
            width,
            height,
            depth: 1,
        };
        let src_layout = vk::ImageLayout::from_raw(layout as i32);

        // SAFETY: `ctx.fence` and `ctx.command_buffer` were created on
        // `dev`, are not in use (the caller holds `&mut self`), and
        // resetting them before re-recording is the documented
        // single-frame-cycle pattern.
        unsafe {
            let _ = dev.reset_fences(&[ctx.fence]);
            let _ =
                dev.reset_command_buffer(ctx.command_buffer, vk::CommandBufferResetFlags::empty());
        }

        let begin_info = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: `ctx.command_buffer` was reset above and belongs to
        // `dev`; `begin_info` is well-formed with ONE_TIME_SUBMIT.
        if unsafe { dev.begin_command_buffer(ctx.command_buffer, &begin_info) }.is_err() {
            log_readback_first_failure("begin_cmd", format, width, height, vk_image);
            return false;
        }

        let barrier_to_src = vk::ImageMemoryBarrier::default()
            .src_access_mask(
                vk::AccessFlags::MEMORY_WRITE | vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
            )
            .dst_access_mask(vk::AccessFlags::TRANSFER_READ)
            .old_layout(src_layout)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });
        // SAFETY: `dev` is the device that owns `image`; the command
        // buffer is recording; the barrier describes a valid COLOR
        // aspect transition from `src_layout` to TRANSFER_SRC.
        unsafe {
            dev.cmd_pipeline_barrier(
                ctx.command_buffer,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier_to_src],
            );
        }

        let region = vk::BufferImageCopy {
            buffer_offset: 0,
            buffer_row_length: 0,
            buffer_image_height: 0,
            image_subresource: vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            },
            image_offset: vk::Offset3D { x: 0, y: 0, z: 0 },
            image_extent: extent,
        };
        // SAFETY: `image` and `ctx.staging_buffer` were created on
        // `dev`; the region copies exactly `extent` pixels from
        // TRANSFER_SRC_OPTIMAL.
        unsafe {
            dev.cmd_copy_image_to_buffer(
                ctx.command_buffer,
                image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                ctx.staging_buffer,
                &[region],
            );
        }

        let barrier_back = vk::ImageMemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::TRANSFER_READ)
            .dst_access_mask(
                vk::AccessFlags::MEMORY_READ
                    | vk::AccessFlags::MEMORY_WRITE
                    | vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                    | vk::AccessFlags::SHADER_READ,
            )
            .old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .new_layout(src_layout)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });
        // SAFETY: `dev` owns `image`; the barrier restores the core's
        // `src_layout` so the core can present / render on the next
        // frame.
        unsafe {
            dev.cmd_pipeline_barrier(
                ctx.command_buffer,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier_back],
            );
        }

        // SAFETY: The command buffer has been recorded; ending it
        // before submit is required by the Vulkan command-buffer
        // lifecycle.
        if unsafe { dev.end_command_buffer(ctx.command_buffer) }.is_err() {
            log_readback_first_failure("end_cmd", format, width, height, vk_image);
            return false;
        }

        let cmd_bufs = [ctx.command_buffer];
        let submit = vk::SubmitInfo::default().command_buffers(&cmd_bufs);
        // SAFETY: `readback_queue` belongs to `dev` (either
        // `device_queue()` or `negotiated_queue`, both valid for
        // `dev`). `cmd_bufs` and `ctx.fence` were created on `dev`.
        // The caller holds `&mut self`, so no other thread submits to
        // this queue concurrently (this is the Phase 2b sync design;
        // the queue is also externally synchronized by the renderer
        // lock held by `video_callback`).
        unsafe {
            if dev
                .queue_submit(readback_queue, &[submit], ctx.fence)
                .is_err()
            {
                log_readback_first_failure("submit", format, width, height, vk_image);
                return false;
            }
            // 500 ms; if it hasn't signaled, the device is hung —
            // bail rather than blocking shutdown.
            if dev
                .wait_for_fences(&[ctx.fence], true, 500_000_000)
                .is_err()
            {
                log_readback_first_failure("fence_wait", format, width, height, vk_image);
                return false;
            }
        }

        // SAFETY: `ctx.staging_memory` was created on `dev` with
        // HOST_VISIBLE | HOST_COHERENT (see `create_readback_context`)
        // and is not currently mapped. `needed` is within
        // `ctx.staging_capacity`.
        let ptr = match unsafe {
            dev.map_memory(ctx.staging_memory, 0, needed, vk::MemoryMapFlags::empty())
        } {
            Ok(p) => p,
            Err(_) => {
                log_readback_first_failure("map", format, width, height, vk_image);
                return false;
            }
        };
        if ptr.is_null() {
            log_readback_first_failure("map_null", format, width, height, vk_image);
            return false;
        }
        // SAFETY: `ptr` points to `needed` bytes of mapped
        // HOST_COHERENT memory; the fence wait above guarantees the
        // copy has completed. We copy out and then unmap.
        unsafe {
            let src = std::slice::from_raw_parts(ptr as *const u8, needed as usize);
            out.clear();
            out.reserve(needed as usize);
            out.extend_from_slice(src);
            dev.unmap_memory(ctx.staging_memory);
        }

        // B8G8R8A8 -> R8G8B8A8 (swap R and B per pixel).
        if matches!(format, VK_FORMAT_B8G8R8A8_UNORM | VK_FORMAT_B8G8R8A8_SRGB) {
            let pixels = out.len() / 4;
            for i in 0..pixels {
                out.swap(i * 4, i * 4 + 2);
            }
        }

        true
    }

    fn create_readback_context(&self, min_capacity: u64) -> Option<ReadbackContext> {
        // Build the readback resources on the same device the copy
        // will execute on. `set_negotiated` clears any prior
        // `self.readback`, so the context is always consistent with
        // `readback_device` / `readback_qfi`.
        let dev = self.readback_device();
        let qfi = self.readback_qfi();
        let capacity = min_capacity.max(1024 * 1024);

        let pool_info = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(qfi);
        // SAFETY: `dev` is the readback device; `pool_info` names a
        // valid queue family on `dev`; no allocation state.
        let command_pool = unsafe { dev.create_command_pool(&pool_info, None) }.ok()?;

        let alloc_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        // SAFETY: `command_pool` was created on `dev` above;
        // `alloc_info` requests one primary command buffer.
        let cmd_buffers = unsafe { dev.allocate_command_buffers(&alloc_info) }.ok()?;
        let command_buffer = *cmd_buffers.first()?;

        let fence_info = vk::FenceCreateInfo::default();
        // SAFETY: `dev` is live; default `FenceCreateInfo` is an
        // unsignaled fence.
        let fence = unsafe { dev.create_fence(&fence_info, None) }.ok()?;

        let buf_info = vk::BufferCreateInfo::default()
            .size(capacity)
            .usage(vk::BufferUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: `dev` is live; `buf_info` requests a TRANSFER_DST
        // staging buffer sized `capacity`.
        let staging_buffer = unsafe { dev.create_buffer(&buf_info, None) }.ok()?;
        // SAFETY: `staging_buffer` was created on `dev`.
        let mem_reqs = unsafe { dev.get_buffer_memory_requirements(staging_buffer) };

        let mem_type_index = self.find_memory_type(
            mem_reqs.memory_type_bits,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            false,
        )?;

        let alloc = vk::MemoryAllocateInfo::default()
            .allocation_size(mem_reqs.size)
            .memory_type_index(mem_type_index);
        // SAFETY: `dev` is live; `alloc` requests `mem_reqs.size`
        // bytes of a HOST_VISIBLE | HOST_COHERENT memory type
        // (validated by `find_memory_type`).
        let staging_memory = unsafe { dev.allocate_memory(&alloc, None) }.ok()?;
        // SAFETY: `staging_buffer` was created on `dev`;
        // `staging_memory` was allocated on `dev` with a compatible
        // type (`find_memory_type` only returns types whose bit is in
        // `mem_reqs.memory_type_bits`).
        if unsafe { dev.bind_buffer_memory(staging_buffer, staging_memory, 0) }.is_err() {
            return None;
        }

        Some(ReadbackContext {
            command_pool,
            command_buffer,
            fence,
            staging_buffer,
            staging_memory,
            staging_capacity: capacity,
        })
    }
}

fn log_readback_first_failure(
    stage: &'static str,
    format: u32,
    width: u32,
    height: u32,
    image: u64,
) {
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ONCE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    log::warn!(
        "readback_hw_image failed at '{}' (format={}, {}x{}, image={:#x}); \
         subsequent failures will be silent",
        stage,
        format,
        width,
        height,
        image
    );
}
