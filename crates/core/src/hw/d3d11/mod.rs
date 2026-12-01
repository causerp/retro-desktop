//! D3D11 backend (Windows only).
//!
//! The frontend owns the device and the framebuffer
//! `ID3D11Texture2D` the core renders into. The core obtains the
//! framebuffer pointer through `get_current_framebuffer` and the
//! device/context through `GET_HW_RENDER_INTERFACE`. `present_hw`
//! reads the framebuffer back to CPU and pushes a `VideoFrame`
//! through the existing SHM transport to the parent — same path as
//! the OpenGL backend.
//!
//! The framebuffer is created once at `SET_HW_RENDER` time at a fixed
//! default upper bound (1920x1080) and held stable for the session,
//! mirroring the OpenGL backend's arm-time sizing. Recreating the
//! framebuffer after the core has cached the pointer would invalidate
//! the cached pointer (gliden64, Kronos). `prepare_for_reset` therefore
//! only logs the core's reported maximum; frames larger than the
//! framebuffer are dropped at present time.

pub(crate) mod bundle;
mod device;
mod readback;
mod shims;

pub(crate) use device::{create_d3d11_device, D3d11Device};
pub(crate) use shims::{hw_d3d11_get_current_framebuffer, hw_d3d11_get_proc_address};

use windows::core::Interface;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11Texture2D, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};

const DEFAULT_FRAMEBUFFER_W: u32 = 1920;
const DEFAULT_FRAMEBUFFER_H: u32 = 1080;

pub(crate) struct D3d11Renderer {
    pub(crate) device: D3d11Device,
    framebuffer: ID3D11Texture2D,
    framebuffer_ptr: usize,
    framebuffer_size: (u32, u32),
    bottom_left_origin: bool,
    context_reset_cb: Option<unsafe extern "C" fn()>,
    staging: Option<ID3D11Texture2D>,
    staging_size: (u32, u32),
    frame_count: u32,
}

// SAFETY: `D3d11Renderer` holds `ID3D11Device`, `ID3D11DeviceContext`,
// and two `ID3D11Texture2D` handles, all of which are `!Send` by
// default in the `windows` crate. All access is serialized on the
// worker's core thread (the thread that runs `retro_run`,
// `context_reset`, and `video_callback`), and the renderer is itself
// behind `Mutex<Renderer>` in `SharedState.hw.renderer`. Send is
// required only so the renderer can live inside that mutex.
unsafe impl Send for D3d11Renderer {}

impl D3d11Renderer {
    pub(crate) fn new(
        device: D3d11Device,
        bottom_left_origin: bool,
        context_reset_cb: Option<unsafe extern "C" fn()>,
    ) -> Option<Self> {
        let framebuffer =
            create_framebuffer(&device.device, DEFAULT_FRAMEBUFFER_W, DEFAULT_FRAMEBUFFER_H)?;
        let framebuffer_ptr = framebuffer.as_raw() as usize;

        log::info!(
            "d3d11: framebuffer created at {}x{} (ptr={:#x})",
            DEFAULT_FRAMEBUFFER_W,
            DEFAULT_FRAMEBUFFER_H,
            framebuffer_ptr,
        );

        Some(Self {
            device,
            framebuffer,
            framebuffer_ptr,
            framebuffer_size: (DEFAULT_FRAMEBUFFER_W, DEFAULT_FRAMEBUFFER_H),
            bottom_left_origin,
            context_reset_cb,
            staging: None,
            staging_size: (0, 0),
            frame_count: 0,
        })
    }

    pub(crate) fn framebuffer_ptr(&self) -> usize {
        self.framebuffer_ptr
    }

    pub(crate) fn prepare_for_reset(
        &mut self,
        max_w: u32,
        max_h: u32,
        base_w: u32,
        base_h: u32,
    ) -> Option<unsafe extern "C" fn()> {
        log::info!(
            "d3d11: core reports max {}x{}, base {}x{} (framebuffer {}x{})",
            max_w,
            max_h,
            base_w,
            base_h,
            self.framebuffer_size.0,
            self.framebuffer_size.1,
        );
        if max_w > self.framebuffer_size.0 || max_h > self.framebuffer_size.1 {
            log::warn!(
                "d3d11: core max {}x{} exceeds framebuffer {}x{}; frames will be clipped",
                max_w,
                max_h,
                self.framebuffer_size.0,
                self.framebuffer_size.1,
            );
        }
        self.context_reset_cb.take()
    }

    pub(crate) fn update_for_reload(
        &mut self,
        bottom_left_origin: bool,
        context_reset_cb: Option<unsafe extern "C" fn()>,
    ) {
        self.bottom_left_origin = bottom_left_origin;
        self.context_reset_cb = context_reset_cb;
    }
}

fn create_framebuffer(device: &ID3D11Device, width: u32, height: u32) -> Option<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut tex: Option<ID3D11Texture2D> = None;
    // SAFETY: `desc` is a well-formed stack-local descriptor; `device`
    // is a live `ID3D11Device` owned by the caller; `tex` is a valid
    // out-parameter.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex as *mut _)) }
        .map_err(|e| log::error!("d3d11: CreateTexture2D {}x{} failed: {}", width, height, e))
        .ok()?;
    tex
}
