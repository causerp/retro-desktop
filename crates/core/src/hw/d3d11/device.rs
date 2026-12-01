//! D3D11 device creation. Windows only.
//!
//! The frontend owns the device and immediate context; the core renders
//! into a frontend-provided framebuffer texture. The device is created
//! with BGRA support so cores that request a BGRA8 framebuffer are
//! satisfied. The D3D11 SDK debug layer is intentionally not requested:
//! it is an optional Windows SDK component, absent on many systems and
//! some Wine prefixes, and its absence makes `D3D11CreateDevice` fail
//! outright.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1,
    D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};

pub(crate) struct D3d11Device {
    pub(crate) device: ID3D11Device,
    pub(crate) context: ID3D11DeviceContext,
    pub(crate) feature_level: u32,
}

// SAFETY: `ID3D11Device` and `ID3D11DeviceContext` are COM handles that
// are `!Send` by default in the `windows` crate. The device is
// inherently thread-safe per the D3D11 spec; the immediate context is
// not, but all access to it (core rendering, `get_current_framebuffer`,
// `context_reset`, `video_callback`) is serialized on the worker's
// core thread, and the renderer that owns this struct is itself behind
// `Mutex<Renderer>` in `SharedState`. Send is required only so the
// renderer can live inside that mutex.
unsafe impl Send for D3d11Device {}

pub(crate) fn create_d3d11_device() -> Option<D3d11Device> {
    const FEATURE_LEVELS: &[D3D_FEATURE_LEVEL] = &[
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];

    let mut device: Option<ID3D11Device> = None;
    let mut context: Option<ID3D11DeviceContext> = None;
    let mut granted = D3D_FEATURE_LEVEL(0);

    // SAFETY: All out-parameters are valid stack locals owned by this
    // call; `FEATURE_LEVELS` is a non-empty slice of valid
    // `D3D_FEATURE_LEVEL` values; `HMODULE::default()` is the
    // documented "unused" value for `D3D_DRIVER_TYPE_HARDWARE`.
    let hr = unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(FEATURE_LEVELS),
            D3D11_SDK_VERSION,
            Some(&mut device as *mut _),
            Some(&mut granted as *mut _),
            Some(&mut context as *mut _),
        )
    };

    if let Err(e) = hr {
        log::error!("create_d3d11_device: D3D11CreateDevice failed: {}", e);
        return None;
    }

    let device = device?;
    let context = context?;
    let feature_level_raw = granted.0;

    if feature_level_raw < D3D_FEATURE_LEVEL_10_0.0 {
        log::error!(
            "create_d3d11_device: granted feature level 0x{:x} is below D3D_FEATURE_LEVEL_10_0",
            feature_level_raw
        );
        return None;
    }
    let feature_level = feature_level_raw as u32;

    log::info!(
        "d3d11: device created (feature_level=0x{:x}, bgra=true)",
        feature_level
    );

    Some(D3d11Device {
        device,
        context,
        feature_level,
    })
}
