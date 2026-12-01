//! DMA-BUF import into a `wgpu::Device`. Linux-only; on other
//! platforms `import_dmabuf_texture` returns `None` and callers fall
//! through to the CPU path.

use crate::ipc::HwHandle;

pub fn import_dmabuf_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    handle: &HwHandle,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> Option<wgpu::Texture> {
    #[cfg(target_os = "linux")]
    {
        linux_impl(device, queue, handle, size, format)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (device, queue, handle, size, format);
        None
    }
}

#[cfg(target_os = "linux")]
fn linux_impl(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    handle: &HwHandle,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> Option<wgpu::Texture> {
    use std::os::fd::{FromRawFd, OwnedFd};
    use wgpu::TextureUses;
    use wgpu_hal::vulkan;

    fn pidfd_dup(pid: u32, target_fd: i32) -> std::io::Result<OwnedFd> {
        // SAFETY: `SYS_pidfd_open` takes (pid_t, unsigned int flags).
        let pidfd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0u32) } as i32;
        if pidfd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `SYS_pidfd_getfd` takes (int pidfd, int targetfd,
        // unsigned int flags).
        let new_fd = unsafe { libc::syscall(libc::SYS_pidfd_getfd, pidfd, target_fd, 0u32) } as i32;
        // SAFETY: `pidfd` was obtained from `SYS_pidfd_open`.
        unsafe { libc::close(pidfd) };
        if new_fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `new_fd` is a fresh fd from the kernel.
        Ok(unsafe { OwnedFd::from_raw_fd(new_fd) })
    }

    fn log_first_pixel(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hw_import_readback"),
            size: 4,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("hw_import_readback_encoder"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));

        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let poll_result = device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_millis(100)),
        });
        if let Err(e) = poll_result {
            log::warn!("hw import readback: poll failed: {:?}", e);
            return;
        }
        match rx.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok(Ok(())) => match slice.get_mapped_range() {
                Ok(data) => {
                    let px: [u8; 4] = data
                        .get(0..4)
                        .map(|s| [s[0], s[1], s[2], s[3]])
                        .unwrap_or([0; 4]);
                    log::info!(
                        "hw import readback: first pixel = [{}, {}, {}, {}]",
                        px[0],
                        px[1],
                        px[2],
                        px[3]
                    );
                    drop(data);
                    buffer.unmap();
                }
                Err(e) => log::warn!("hw import readback: get_mapped_range failed: {:?}", e),
            },
            Ok(Err(e)) => log::warn!("hw import readback: map_async failed: {:?}", e),
            Err(_) => log::warn!("hw import readback: map_async timed out"),
        }
    }

    let HwHandle::DmaBuf {
        worker_pid,
        fd,
        drm_modifier,
        stride,
        offset,
        ..
    } = handle
    else {
        log::warn!("import_dmabuf_texture: unexpected handle variant (not DmaBuf)");
        return None;
    };
    if size[0] == 0 || size[1] == 0 {
        log::warn!("import_dmabuf_texture: zero size {:?}; refusing", size);
        return None;
    }

    let owned_fd = match pidfd_dup(*worker_pid, *fd) {
        Ok(f) => f,
        Err(e) => {
            let hint = if e.raw_os_error() == Some(libc::EPERM) {
                " (EPERM: Yama ptrace_scope may be 2/3)"
            } else if e.raw_os_error() == Some(libc::ENOENT) {
                " (worker process may have exited)"
            } else {
                ""
            };
            log::warn!(
                "import_dmabuf_texture: pidfd_getfd(worker_pid={}, fd={}) failed: {}{}",
                worker_pid,
                fd,
                e,
                hint
            );
            return None;
        }
    };

    // SAFETY: `device` is the caller's wgpu device. `as_hal` returns
    // `Some` only when the device was created with the Vulkan
    // backend, which is what `eframe` uses on Linux (see
    // `gui.rs::linux_wgpu_configuration`). `None` means the caller
    // is on the glow renderer, which is a hard "not a HW-render
    // target" case handled by the log line below.
    let hal_device = match unsafe { device.as_hal::<vulkan::Api>() } {
        Some(d) => d,
        None => {
            log::warn!(
                "import_dmabuf_texture: parent device is not Vulkan; DMA-BUF import \
                 requires the eframe wgpu renderer on Linux"
            );
            return None;
        }
    };

    if !device
        .features()
        .contains(wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF)
    {
        log::warn!(
            "import_dmabuf_texture: parent device does not have VULKAN_EXTERNAL_MEMORY_DMA_BUF enabled"
        );
        return None;
    }

    let hal_desc = wgpu_hal::TextureDescriptor {
        label: Some("dmabuf_import"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUses::RESOURCE | wgpu::TextureUses::COPY_SRC,
        memory_flags: wgpu_hal::MemoryFlags::empty(),
        view_formats: Vec::new(),
    };

    // SAFETY: `owned_fd` is a fresh fd for the DMA-BUF the worker
    // exported; `hal_desc` describes the dimensions and format the
    // worker's `create_exportable_texture` used. `drm_modifier`,
    // `stride`, `offset` come from the worker's
    // `vkGetImageSubresourceLayout` call. All four are non-zero /
    // valid per `HwHandle::DmaBuf`'s contract; `owned_fd`'s
    // ownership transfers into `texture_from_dmabuf_fd` on success.
    let hal_texture = match unsafe {
        hal_device.texture_from_dmabuf_fd(owned_fd, &hal_desc, *drm_modifier, *stride, *offset)
    } {
        Ok(t) => t,
        Err(e) => {
            log::warn!(
                "import_dmabuf_texture: texture_from_dmabuf_fd failed: {:?} \
                 (drm_modifier={:#x}, stride={}, offset={}, size={:?}, format={:?})",
                e,
                drm_modifier,
                stride,
                offset,
                size,
                format
            );
            return None;
        }
    };

    let wgpu_desc = wgpu::TextureDescriptor {
        label: Some("dmabuf_import"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    };

    // SAFETY: `hal_texture` was created from the Vulkan HAL on the
    // caller's `device` (validated above). `wgpu_desc` describes the
    // same dimensions and format as `hal_desc`, which is required
    // by `create_texture_from_hal`. Initial `TextureUses` is
    // `COPY_DST` (matches the `RESOURCE | COPY_SRC` usage above plus
    // the fact that the parent may sample it immediately).
    let texture = unsafe {
        device.create_texture_from_hal::<vulkan::Api>(
            hal_texture,
            &wgpu_desc,
            TextureUses::COPY_DST,
        )
    };

    log::info!(
        "import_dmabuf_texture: imported {}x{} (worker_pid={}, fd={}, drm_modifier={:#x}, \
         stride={}, offset={})",
        size[0],
        size[1],
        worker_pid,
        fd,
        drm_modifier,
        stride,
        offset
    );

    log_first_pixel(device, queue, &texture);

    Some(texture)
}
