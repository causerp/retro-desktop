//! Debug-only static producer for `RETRO_HW_TEST_PATTERN=1`. Writes a
//! static pattern, exports the texture via DMA-BUF, and idles. Two
//! ordering rules: **write + poll before `HwReady`** (else the parent
//! imports uninitialized memory), and **keep the fd alive** by binding
//! it inside the producer closure — Rust 2021 disjoint captures would
//! otherwise drop `.fd` before the parent's `pidfd_getfd`. Phase
//! 0b-2c of §15.

#[cfg(target_os = "linux")]
use crate::ipc::{write_msg, WorkerMsg};
use crate::SharedState;
use std::io::{self, BufWriter};
#[cfg(target_os = "linux")]
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
#[cfg(target_os = "linux")]
use std::time::Duration;

#[cfg(target_os = "linux")]
use std::os::fd::AsRawFd;

#[cfg(target_os = "linux")]
pub(super) fn run_test_pattern(
    state: Arc<SharedState>,
    ipc_out: Arc<Mutex<BufWriter<io::Stdout>>>,
) {
    use crate::hw::ExportableTexture;

    const WIDTH: u32 = 320;
    const HEIGHT: u32 = 240;

    let hw_device = match crate::hw::create_hw_device() {
        Some(d) => d,
        None => {
            log::error!(
                "HW test pattern: create_hw_device failed. \
                 No Vulkan GPU with VK_EXT_external_memory_dma_buf, or \
                 no Vulkan device at all. Worker stays idle."
            );
            return;
        }
    };

    let exportable = match hw_device.create_exportable_texture(WIDTH, HEIGHT) {
        Some(e) => e,
        None => {
            log::error!(
                "HW test pattern: create_exportable_texture failed. \
                 The chosen Vulkan device can enumerate but cannot \
                 export a DMA-BUF. Worker stays idle."
            );
            return;
        }
    };

    let ExportableTexture {
        texture,
        handle,
        size,
        fd,
    } = exportable;

    let width = WIDTH as usize;
    let height = HEIGHT as usize;
    let mut rgba = vec![0u8; width * height * 4];
    for i in 0..(width * height) {
        rgba[i * 4] = 255;
        rgba[i * 4 + 1] = 0;
        rgba[i * 4 + 2] = 0;
        rgba[i * 4 + 3] = 255;
    }
    for y in 0..height {
        let x = y % width;
        let i = (y * width + x) * 4;
        rgba[i] = 255;
        rgba[i + 1] = 255;
        rgba[i + 2] = 255;
        rgba[i + 3] = 255;
    }

    hw_device.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some((width * 4) as u32),
            rows_per_image: Some(height as u32),
        },
        wgpu::Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
    );
    let poll_result = hw_device.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    log::info!(
        "HW test pattern: wrote static frame (poll={:?})",
        poll_result
    );

    {
        let mut out = ipc_out.lock().unwrap();
        let _ = write_msg(
            &mut *out,
            &WorkerMsg::HwReady {
                handle: handle.clone(),
                size,
                format: 0,
            },
        );
        let _ = write_msg(
            &mut *out,
            &WorkerMsg::GameLoaded {
                fps: 60.0,
                sample_rate: 0.0,
                base_width: WIDTH,
                base_height: HEIGHT,
                aspect_ratio: 4.0 / 3.0,
            },
        );
    }
    log::info!(
        "HW test pattern: exported {}x{} texture, HwReady sent (worker_pid={}, fd={})",
        WIDTH,
        HEIGHT,
        std::process::id(),
        fd.as_raw_fd()
    );

    std::thread::spawn(move || {
        let _fd_keepalive = fd;
        let _texture_keepalive = texture;
        loop {
            if state.shutdown_requested.load(Ordering::SeqCst) {
                log::info!("HW test pattern: shutdown requested, exiting idler");
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

#[cfg(not(target_os = "linux"))]
pub(super) fn run_test_pattern(
    _state: Arc<SharedState>,
    _ipc_out: Arc<Mutex<BufWriter<io::Stdout>>>,
) {
    log::error!(
        "RETRO_HW_TEST_PATTERN=1 set but hardware render is only \
         implemented on Linux. Worker stays idle."
    );
}
