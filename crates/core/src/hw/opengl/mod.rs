//! Cross-platform OpenGL Core backend.
//!
//! ## Design
//!
//! The core renders into a frontend-owned FBO (returned by
//! `get_current_framebuffer`), exactly like RetroArch, minir, sdlarch,
//! and Ludo. `context_reset` runs **after** `retro_load_game` returns,
//! with the FBO already sized to `max_width × max_height`, so cores
//! that cache the framebuffer dimensions at reset (gliden64, Kronos,
//! parallel-psx) see the correct size.
//!
//! ## Frame transfer
//!
//! CPU readback (`glReadPixels`). The process split means the parent
//! cannot sample the worker's GL texture directly. Every working
//! multi-process libretro frontend uses the same approach.
//!
//! ## Context creation
//!
//! `context.rs` wraps glutin, which handles EGL (Linux), WGL
//! (Windows), and CGL (macOS). The FBO ring, readback, flip, version
//! negotiation, and deferred `context_reset` are identical on all
//! three platforms — they are plain core GL 3.3.

mod context;
pub(crate) mod shims;

pub(crate) use context::EgContext;

use crate::video::VideoFrame;
use crate::SharedState;
use glow::HasContext;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub(crate) struct GlRenderer {
    pub(crate) egl: EgContext,
    /// `retro_hw_render_callback::bottom_left_origin`. Atomic because
    /// it can be refreshed on a repeat `SET_HW_RENDER` (second load in
    /// the same worker, if we ever go back to in-process reloads)
    /// while the readback thread reads it.
    bottom_left_origin: AtomicBool,
    frame_count: AtomicU32,
    context_reset_cb: Option<unsafe extern "C" fn()>,
}

impl GlRenderer {
    pub(crate) fn new(
        egl: EgContext,
        bottom_left_origin: bool,
        context_reset_cb: Option<unsafe extern "C" fn()>,
    ) -> Option<Self> {
        Some(Self {
            egl,
            bottom_left_origin: AtomicBool::new(bottom_left_origin),
            frame_count: AtomicU32::new(0),
            context_reset_cb,
        })
    }

    /// Refresh per-load state on a repeat `SET_HW_RENDER` in the same
    /// session. `playback.rs` respawns the worker on every second load,
    /// so this path is not exercised in normal use; kept correct in
    /// case the policy changes.
    pub(crate) fn update_for_reload(
        &mut self,
        bottom_left_origin: bool,
        context_reset_cb: Option<unsafe extern "C" fn()>,
    ) {
        self.bottom_left_origin
            .store(bottom_left_origin, Ordering::Release);
        self.context_reset_cb = context_reset_cb;
    }

    pub(crate) fn prepare_for_reset(
        &mut self,
        max_w: u32,
        max_h: u32,
        base_w: u32,
        base_h: u32,
    ) -> Option<unsafe extern "C" fn()> {
        log::info!(
            "opengl: core reports max {}x{}, base {}x{}",
            max_w,
            max_h,
            base_w,
            base_h
        );
        self.context_reset_cb.take()
    }

    /// Called by `video_callback` on the core's render thread.
    pub(crate) fn present_hw(
        &mut self,
        state: &SharedState,
        width: u32,
        height: u32,
    ) -> Option<VideoFrame> {
        let n = self.frame_count.fetch_add(1, Ordering::Relaxed);
        let log_at_info = n < 5;

        if !self.egl.make_current() {
            log::error!(
                "opengl: present_hw frame {}: make_current failed; dropping frame",
                n
            );
            return None;
        }

        let Some(fbo_raw) = shims::current_ring_fbo() else {
            if log_at_info {
                log::warn!("opengl: present_hw frame {}: no ring FBO yet", n);
            }
            return None;
        };

        if let Some(finish) = self.egl.gl_finish {
            // SAFETY: `finish` resolved to a non-null `glFinish`.
            // Context current on caller thread.
            unsafe { finish() };
        }

        let needed = (width as usize) * (height as usize) * 4;
        if needed == 0 || needed > 64 * 1024 * 1024 {
            log::warn!(
                "opengl: present_hw frame {}: bad frame size {}x{}",
                n,
                width,
                height
            );
            return None;
        }

        let mut buf = {
            let mut pool = state.video_buffer_pool.lock().unwrap();
            pool.pop().unwrap_or_default()
        };
        buf.clear();
        buf.resize(needed, 0);

        let fbo = glow::NativeFramebuffer(std::num::NonZeroU32::new(fbo_raw).unwrap());

        // SAFETY: GL context is current; `fbo` is a valid GL name for
        // this context; `buf` is exactly `width * height * 4` bytes.
        unsafe {
            self.egl
                .glow
                .bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
            // GLideN64 can leave `glReadBuffer` set to `GL_NONE` after
            // an internal depth/stencil pass; force COLOR_ATTACHMENT0
            // so the readback does not fail with GL_INVALID_OPERATION.
            self.egl.glow.read_buffer(glow::COLOR_ATTACHMENT0);
            self.egl.glow.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.egl.glow.pixel_store_i32(glow::PACK_ROW_LENGTH, 0);
            self.egl.glow.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut buf)),
            );
            self.egl.glow.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        }

        // Drain stale GL errors left by the core's rendering. On frame 0,
        // Kronos momentarily renders into an incomplete FBO during its
        // first-render setup; the readback still returns valid data and
        // the error clears by frame 1.
        if let Some(get_err) = self.egl.gl_get_error {
            // SAFETY: `get_err` resolved to a non-null `glGetError`;
            // context current.
            let stale = unsafe { get_err() };
            if stale != 0 {
                log::debug!(
                    "opengl: present_hw frame {} drained stale GL error 0x{:x} from core",
                    n,
                    stale
                );
            }
        }

        // Only warn about errors our readback produced.
        if let Some(get_err) = self.egl.gl_get_error {
            // SAFETY: Same as above.
            let err = unsafe { get_err() };
            if err != 0 {
                log::warn!(
                    "opengl: present_hw frame {} readback GL error: 0x{:x}",
                    n,
                    err
                );
            }
        }

        let flip = self.bottom_left_origin.load(Ordering::Acquire);
        if flip {
            flip_rows_vertical(&mut buf, width, height);
        }

        if log_at_info {
            log::info!(
                "opengl: present_hw frame {} readback {}x{} (flip={})",
                n,
                width,
                height,
                flip
            );
        } else {
            log::debug!(
                "opengl: present_hw frame {} readback {}x{}",
                n,
                width,
                height
            );
        }

        Some(VideoFrame {
            width: width as usize,
            height: height as usize,
            rgba_data: buf,
        })
    }
}

fn flip_rows_vertical(buf: &mut [u8], width: u32, height: u32) {
    let row_bytes = (width as usize) * 4;
    let h = height as usize;
    if row_bytes == 0 || h < 2 {
        return;
    }
    let mut tmp = vec![0u8; row_bytes];
    for y in 0..(h / 2) {
        let top = y * row_bytes;
        let bot = (h - 1 - y) * row_bytes;
        tmp.copy_from_slice(&buf[top..top + row_bytes]);
        buf.copy_within(bot..bot + row_bytes, top);
        buf[bot..bot + row_bytes].copy_from_slice(&tmp);
    }
}
