//! `Renderer` dispatch enum: one variant per backend.

use crate::video::{PixelFormat, VideoFrame};
use crate::SharedState;
use std::ffi::c_void;

#[cfg(windows)]
use super::d3d11::D3d11Renderer;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
use super::opengl::GlRenderer;
use super::sw::SwRenderer;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
use super::vulkan::VulkanRenderer;

pub(crate) enum Renderer {
    Sw(SwRenderer),
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    Vulkan(Box<VulkanRenderer>),
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    Opengl(Box<GlRenderer>),
    #[cfg(windows)]
    D3d11(Box<D3d11Renderer>),
}

pub(crate) enum FrameSource {
    Raw {
        data: *const c_void,
        width: u32,
        height: u32,
        pitch: usize,
        format: PixelFormat,
    },
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    HwImage { width: u32, height: u32 },
}

pub(crate) enum PresentOutcome {
    Cpu(VideoFrame),
    /// Zero-copy hook. Kept for the test pattern (`RETRO_HW_TEST_PATTERN=1`
    /// uses `WorkerMsg::HwReady` directly) and for a future zero-copy
    /// backend. No renderer constructs it today.
    #[allow(dead_code)]
    HwFrame(crate::ipc::HwHandle, [u32; 2]),
    Handled,
}

impl Renderer {
    pub(crate) fn install_default_sw() -> Self {
        Renderer::Sw(SwRenderer)
    }

    /// # Safety
    /// `FrameSource::Raw.data` must point to at least `height * pitch`
    /// valid bytes for the duration of this call.
    pub(crate) unsafe fn present(
        &mut self,
        state: &SharedState,
        src: FrameSource,
    ) -> PresentOutcome {
        match self {
            Renderer::Sw(_) => match src {
                FrameSource::Raw {
                    data,
                    width,
                    height,
                    pitch,
                    format,
                } => {
                    // SAFETY: caller contract on `FrameSource::Raw`.
                    unsafe { super::sw::present_cpu(state, data, width, height, pitch, format) }
                }
                #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
                FrameSource::HwImage { .. } => {
                    log::warn!(
                        "video_callback: HW_FRAME_BUFFER_VALID with SW renderer; dropping frame"
                    );
                    PresentOutcome::Handled
                }
            },
            #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
            Renderer::Vulkan(v) => match src {
                FrameSource::HwImage { width, height } => {
                    match v.present_hw(state, width, height) {
                        Some(f) => PresentOutcome::Cpu(f),
                        None => PresentOutcome::Handled,
                    }
                }
                FrameSource::Raw {
                    data,
                    width,
                    height,
                    pitch,
                    format,
                } => {
                    // SAFETY: caller contract on `FrameSource::Raw`.
                    unsafe { super::sw::present_cpu(state, data, width, height, pitch, format) }
                }
            },
            #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
            Renderer::Opengl(g) => match src {
                FrameSource::HwImage { width, height } => {
                    match g.present_hw(state, width, height) {
                        Some(f) => PresentOutcome::Cpu(f),
                        None => PresentOutcome::Handled,
                    }
                }
                FrameSource::Raw {
                    data,
                    width,
                    height,
                    pitch,
                    format,
                } => {
                    // SAFETY: caller contract on `FrameSource::Raw`.
                    unsafe { super::sw::present_cpu(state, data, width, height, pitch, format) }
                }
            },
            #[cfg(windows)]
            Renderer::D3d11(d) => match src {
                FrameSource::HwImage { width, height } => {
                    match d.present_hw(state, width, height) {
                        Some(f) => PresentOutcome::Cpu(f),
                        None => PresentOutcome::Handled,
                    }
                }
                FrameSource::Raw {
                    data,
                    width,
                    height,
                    pitch,
                    format,
                } => {
                    // SAFETY: caller contract on `FrameSource::Raw`.
                    unsafe { super::sw::present_cpu(state, data, width, height, pitch, format) }
                }
            },
        }
    }
}

/// Deferred HW setup. Runs after `retro_load_game`; the FBO is sized
/// to the core's reported `max_width × max_height` (GL), the readback
/// device is set up (Vulkan), or the framebuffer is confirmed (D3D11).
/// The core's `context_reset` is invoked **with the renderer lock
/// dropped** so re-entry through `get_proc_address` /
/// `GET_HW_RENDER_INTERFACE` does not deadlock.
pub(crate) fn finish_setup(state: &SharedState) -> bool {
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    {
        use std::sync::atomic::Ordering;

        let max_w = state.max_width.load(Ordering::Relaxed);
        let max_h = state.max_height.load(Ordering::Relaxed);
        let base_w = state.base_width.load(Ordering::Relaxed);
        let base_h = state.base_height.load(Ordering::Relaxed);

        enum Which {
            None,
            #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
            Vulkan,
            #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
            Opengl,
            #[cfg(windows)]
            D3d11,
        }
        let which = {
            let r = match state.hw.renderer.lock() {
                Ok(r) => r,
                Err(_) => return false,
            };
            match &*r {
                Renderer::Sw(_) => Which::None,
                #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
                Renderer::Vulkan(_) => Which::Vulkan,
                #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
                Renderer::Opengl(_) => Which::Opengl,
                #[cfg(windows)]
                Renderer::D3d11(_) => Which::D3d11,
            }
        };
        match which {
            Which::None => false,
            #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
            Which::Vulkan => super::vulkan::finish_setup(state),
            #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
            Which::Opengl => {
                let cb = {
                    let mut r = match state.hw.renderer.lock() {
                        Ok(r) => r,
                        Err(_) => return false,
                    };
                    match &mut *r {
                        Renderer::Opengl(g) => g.prepare_for_reset(max_w, max_h, base_w, base_h),
                        _ => None,
                    }
                };
                match cb {
                    Some(f) => {
                        log::info!(
                            "finish_setup: invoking OpenGL context_reset (deferred, FBO {}x{})",
                            max_w.max(base_w),
                            max_h.max(base_h)
                        );
                        // SAFETY: `f` was registered by the core via
                        // SET_HW_RENDER. Renderer lock is dropped;
                        // callback re-entry into `get_proc_address`
                        // can re-lock cleanly.
                        unsafe { f() };
                        log::info!("finish_setup: OpenGL context_reset returned");
                        true
                    }
                    None => {
                        log::warn!("finish_setup: OpenGL core did not register context_reset");
                        false
                    }
                }
            }
            #[cfg(windows)]
            Which::D3d11 => {
                let cb = {
                    let mut r = match state.hw.renderer.lock() {
                        Ok(r) => r,
                        Err(_) => return false,
                    };
                    match &mut *r {
                        Renderer::D3d11(d) => d.prepare_for_reset(max_w, max_h, base_w, base_h),
                        _ => None,
                    }
                };
                match cb {
                    Some(f) => {
                        log::info!(
                            "finish_setup: invoking D3D11 context_reset (deferred, framebuffer {}x{})",
                            max_w.max(base_w),
                            max_h.max(base_h)
                        );
                        // SAFETY: `f` was registered by the core via
                        // SET_HW_RENDER. Renderer lock is dropped;
                        // callback re-entry into
                        // `GET_HW_RENDER_INTERFACE` can re-lock cleanly.
                        unsafe { f() };
                        log::info!("finish_setup: D3D11 context_reset returned");
                        true
                    }
                    None => {
                        log::warn!("finish_setup: D3D11 core did not register context_reset");
                        false
                    }
                }
            }
        }
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        let _ = state;
        false
    }
}
