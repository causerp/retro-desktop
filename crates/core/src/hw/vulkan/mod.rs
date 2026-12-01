//! Vulkan backend. Locking: `finish_setup` and the shims never hold
//! `state.hw.renderer` across a call into the core; `present_hw` is
//! called with the lock held and must not re-lock.

pub(crate) mod bundle;
pub(crate) mod setup;
pub(crate) mod shims;

pub(crate) use setup::finish_setup;
pub(crate) use shims::hw_get_proc_address;

use crate::bindings_hw::retro_vulkan_context;
use crate::video::VideoFrame;
use crate::SharedState;
use std::sync::atomic::{AtomicBool, Ordering};

use super::device::HwDevice;

/// The image a hardware-rendered core most recently handed us via
/// `retro_vulkan_set_image_t`. Populated by `shims::hw_set_image`;
/// consumed by `present_hw`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HwPendingImage {
    pub(crate) vk_image: u64,
    pub(crate) format: u32,
    pub(crate) layout: u32,
}

pub struct VulkanRenderer {
    pub(crate) device: HwDevice,
    pub(crate) context_reset_cb: Option<unsafe extern "C" fn()>,
    /// Raw pointer value the core passed to
    /// `SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE`. Non-null means
    /// the core negotiated its own `VkDevice`; `setup::finish_setup`
    /// takes it to run `create_device`.
    pub(crate) negotiation: Option<usize>,
    pub(crate) negotiated_context: Option<retro_vulkan_context>,
    pub(crate) pending_image: Option<HwPendingImage>,
}

impl VulkanRenderer {
    pub(crate) fn new(device: HwDevice, context_reset_cb: Option<unsafe extern "C" fn()>) -> Self {
        Self {
            device,
            context_reset_cb,
            negotiation: None,
            negotiated_context: None,
            pending_image: None,
        }
    }

    /// Synchronous readback of the pending image. Blocks the core
    /// thread for one GPU round-trip per frame — see §11.66 for why
    /// this is the achievable design.
    pub(crate) fn present_hw(
        &mut self,
        state: &SharedState,
        width: u32,
        height: u32,
    ) -> Option<VideoFrame> {
        let img = self.pending_image.take()?;
        let mut buf = {
            let mut pool = state.video_buffer_pool.lock().unwrap();
            pool.pop().unwrap_or_default()
        };
        let success = self.device.readback_hw_image(
            img.vk_image,
            img.format,
            img.layout,
            width,
            height,
            &mut buf,
        );
        if !success {
            if buf.capacity() > 0 {
                let mut pool = state.video_buffer_pool.lock().unwrap();
                if pool.len() < 4 {
                    buf.clear();
                    pool.push(buf);
                }
            }
            return None;
        }
        static FIRST: AtomicBool = AtomicBool::new(true);
        if FIRST.swap(false, Ordering::Relaxed) {
            log::info!(
                "video_callback: first HW frame readback: {}x{}, {} bytes",
                width,
                height,
                buf.len()
            );
        }
        Some(VideoFrame {
            width: width as usize,
            height: height as usize,
            rgba_data: buf,
        })
    }
}
