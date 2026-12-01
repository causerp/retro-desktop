//! Software-render path. `SwRenderer` is a zero-sized marker for the
//! SW enum variant; `present_cpu` is the conversion, shared with
//! `VulkanRenderer::present` for CPU frames from HW cores.

use crate::video::{PixelFormat, VideoFrame};
use crate::SharedState;
use std::ffi::c_void;

/// Zero-sized marker for enum symmetry with `VulkanRenderer`.
pub(crate) struct SwRenderer;

/// Convert a raw pixel buffer into a `VideoFrame`, reusing a pool
/// buffer. Caller guarantees `data` is valid for `height * pitch`
/// bytes. Lock order (§11.57): pop, release, convert; poller recycles.
pub(crate) unsafe fn present_cpu(
    state: &SharedState,
    data: *const c_void,
    width: u32,
    height: u32,
    pitch: usize,
    format: PixelFormat,
) -> super::renderer::PresentOutcome {
    let buf = {
        let mut pool = state.video_buffer_pool.lock().unwrap();
        pool.pop().unwrap_or_default()
    };
    // SAFETY: caller contract on `FrameSource::Raw` /
    // `present_cpu`'s own contract — `data` is valid for
    // `height * pitch` bytes for the duration of this call.
    let frame = unsafe { VideoFrame::from_raw_into(data, width, height, pitch, format, buf) };
    match frame {
        Some(f) => super::renderer::PresentOutcome::Cpu(f),
        None => super::renderer::PresentOutcome::Handled,
    }
}
