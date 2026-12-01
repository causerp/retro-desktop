//! Hardware-render `env_callback` entry points.
//!
//! - Linux: Vulkan (Vulkan renderer) and OpenGL Core (glutin/EGL).
//! - Windows: Vulkan (Vulkan renderer), OpenGL Core (glutin/WGL), and
//!   D3D11 (frontend-owned device, `retro_hw_render_interface_d3d11`).
//! - macOS: OpenGL Core (glutin/CGL, capped at 4.1) and Vulkan via
//!   MoltenVK. `GET_PREFERRED_HW_RENDER` probes for a Vulkan loader at
//!   first call; if it is missing, it answers `OPENGL_CORE` so cores
//!   that support both backends prefer the working one.

use crate::bindings_hw::*;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
use crate::hw::Renderer;
use crate::SharedState;
use std::ffi::c_void;
use std::sync::Arc;

const RING_DEFAULT_W: u32 = 1920;
const RING_DEFAULT_H: u32 = 1080;

// ----- get_preferred_hw_render -----

#[cfg(any(target_os = "linux", windows))]
pub(crate) fn get_preferred_hw_render(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` validated non-null above.
    unsafe {
        *(data as *mut retro_hw_context_type) = retro_hw_context_type::RETRO_HW_CONTEXT_VULKAN;
    }
    log::info!("GET_PREFERRED_HW_RENDER: answered Vulkan");
    true
}

#[cfg(target_os = "macos")]
pub(crate) fn get_preferred_hw_render(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    let available = vulkan_loader_available();
    let choice = if available {
        retro_hw_context_type::RETRO_HW_CONTEXT_VULKAN
    } else {
        retro_hw_context_type::RETRO_HW_CONTEXT_OPENGL_CORE
    };
    // SAFETY: `data` validated non-null above.
    unsafe {
        *(data as *mut retro_hw_context_type) = choice;
    }
    log::info!(
        "GET_PREFERRED_HW_RENDER: answered {} (loader_available={})",
        choice.name(),
        available
    );
    true
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub(crate) fn get_preferred_hw_render(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` validated non-null above.
    unsafe {
        *(data as *mut retro_hw_context_type) = retro_hw_context_type::RETRO_HW_CONTEXT_NONE;
    }
    log::info!("GET_PREFERRED_HW_RENDER: answered None (unsupported platform)");
    true
}

#[cfg(target_os = "macos")]
fn vulkan_loader_available() -> bool {
    use std::sync::OnceLock;
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        // SAFETY: Loading the Vulkan loader is a normal initialization
        // step; failure is expected on macOS without MoltenVK or the
        // LunarG Vulkan SDK installed.
        let ok = unsafe { ash::Entry::load() }.is_ok();
        if ok {
            log::info!("vulkan: loader probe succeeded (MoltenVK or Vulkan SDK present)");
        } else {
            log::info!(
                "vulkan: loader probe failed (MoltenVK or Vulkan SDK not installed); \
                 GET_PREFERRED_HW_RENDER will answer OpenGL Core"
            );
        }
        ok
    })
}

// ----- set_context_negotiation_interface (Vulkan) -----

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub(crate) fn set_context_negotiation_interface(
    data: *mut c_void,
    state: &Arc<SharedState>,
) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` validated non-null above.
    let iface = unsafe { &*(data as *const retro_hw_render_context_negotiation_interface_vulkan) };
    if iface.interface_type != RETRO_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE_VULKAN {
        log::warn!(
            "SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE: refusing non-Vulkan interface type {}",
            iface.interface_type
        );
        return false;
    }
    let stored_on_renderer = {
        match state.hw.renderer.lock() {
            Ok(mut r) => match &mut *r {
                Renderer::Vulkan(v) => {
                    v.negotiation = Some(data as usize);
                    true
                }
                _ => false,
            },
            Err(_) => return false,
        }
    };
    if !stored_on_renderer {
        match state.hw.pending_negotiation.lock() {
            Ok(mut g) => *g = Some(data as usize),
            Err(_) => return false,
        }
    }
    true
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub(crate) fn set_context_negotiation_interface(
    _data: *mut c_void,
    _state: &Arc<SharedState>,
) -> bool {
    log::warn!("SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE: refused (Vulkan is unsupported here)");
    false
}

// ----- set_hw_render -----

#[cfg(any(target_os = "linux", windows))]
pub(crate) fn set_hw_render(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: Libretro hands us a live `&mut retro_hw_render_callback`.
    let cb = unsafe { &mut *(data as *mut retro_hw_render_callback) };

    match cb.context_type {
        retro_hw_context_type::RETRO_HW_CONTEXT_VULKAN => set_hw_render_vulkan(cb, state),
        retro_hw_context_type::RETRO_HW_CONTEXT_OPENGL_CORE => set_hw_render_opengl(cb, state),
        #[cfg(windows)]
        retro_hw_context_type::RETRO_HW_CONTEXT_D3D11 => set_hw_render_d3d11(cb, state),
        _ => {
            #[cfg(windows)]
            const ACCEPTED: &str = "Vulkan, OpenGL Core, and D3D11";
            #[cfg(not(windows))]
            const ACCEPTED: &str = "Vulkan and OpenGL Core";
            log::warn!(
                "SET_HW_RENDER: refusing {:?} (this platform accepts {})",
                cb.context_type,
                ACCEPTED
            );
            false
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn set_hw_render(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: Libretro hands us a live `&mut retro_hw_render_callback`.
    let cb = unsafe { &mut *(data as *mut retro_hw_render_callback) };

    match cb.context_type {
        retro_hw_context_type::RETRO_HW_CONTEXT_VULKAN => set_hw_render_vulkan(cb, state),
        retro_hw_context_type::RETRO_HW_CONTEXT_OPENGL_CORE => set_hw_render_opengl(cb, state),
        _ => {
            log::warn!(
                "SET_HW_RENDER: refusing {:?} (macOS accepts Vulkan and OpenGL Core)",
                cb.context_type
            );
            false
        }
    }
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub(crate) fn set_hw_render(data: *mut c_void, _state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` validated non-null above.
    let cb = unsafe { &*(data as *const retro_hw_render_callback) };
    log::warn!(
        "SET_HW_RENDER: refusing {:?} (hardware render is not implemented on this platform)",
        cb.context_type
    );
    false
}

// ----- Vulkan accept path (all three platforms) -----

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
fn set_hw_render_vulkan(cb: &mut retro_hw_render_callback, state: &Arc<SharedState>) -> bool {
    cb.get_proc_address = Some(crate::hw::hw_get_proc_address);
    cb.get_current_framebuffer = None;

    let already_vulkan = {
        let renderer = match state.hw.renderer.lock() {
            Ok(r) => r,
            Err(_) => return false,
        };
        matches!(*renderer, Renderer::Vulkan(_))
    };
    if already_vulkan {
        if let Ok(mut renderer) = state.hw.renderer.lock() {
            if let Renderer::Vulkan(v) = &mut *renderer {
                v.context_reset_cb = cb.context_reset;
            }
        }
        log::info!(
            "SET_HW_RENDER: renderer already Vulkan; reusing existing device \
             (refreshed context_reset callback)"
        );
        return true;
    }

    if !matches!(*state.hw.renderer.lock().unwrap(), Renderer::Sw(_)) {
        log::warn!("SET_HW_RENDER: refusing Vulkan — a different backend is already installed");
        return false;
    }

    let mut new_renderer = match crate::hw::create_hw_device() {
        Some(hw_dev) => {
            let context_reset_cb = cb.context_reset;
            crate::hw::VulkanRenderer::new(hw_dev, context_reset_cb)
        }
        None => {
            log::warn!(
                "SET_HW_RENDER: create_hw_device failed; refusing Vulkan \
                 (on macOS this means no Vulkan loader / MoltenVK was found)"
            );
            return false;
        }
    };

    if let Ok(mut g) = state.hw.pending_negotiation.lock() {
        new_renderer.negotiation = g.take();
    }

    match state.hw.renderer.lock() {
        Ok(mut r) => {
            *r = Renderer::Vulkan(Box::new(new_renderer));
        }
        Err(_) => return false,
    }

    log::info!("SET_HW_RENDER: accepted Vulkan (deferred context_reset)");
    true
}

// ----- D3D11 accept path (Windows only) -----

#[cfg(windows)]
fn set_hw_render_d3d11(cb: &mut retro_hw_render_callback, state: &Arc<SharedState>) -> bool {
    cb.get_proc_address = Some(crate::hw::hw_d3d11_get_proc_address);
    cb.get_current_framebuffer = Some(crate::hw::hw_d3d11_get_current_framebuffer);

    // The `depth` / `stencil` fields are GL-FBO hints. D3D11 cores
    // create their own depth-stencil resources and bind them against
    // the framebuffer texture we hand back. Note the request at debug
    // level and ignore it.
    if cb.depth || cb.stencil {
        log::debug!(
            "SET_HW_RENDER: D3D11 core requested depth={} stencil={} \
             (D3D11 cores create their own depth resources)",
            cb.depth,
            cb.stencil,
        );
    }

    let already_d3d11 = {
        let renderer = match state.hw.renderer.lock() {
            Ok(r) => r,
            Err(_) => return false,
        };
        matches!(*renderer, Renderer::D3d11(_))
    };
    if already_d3d11 {
        if let Ok(mut renderer) = state.hw.renderer.lock() {
            if let Renderer::D3d11(d) = &mut *renderer {
                d.update_for_reload(cb.bottom_left_origin, cb.context_reset);
            }
        }
        log::info!(
            "SET_HW_RENDER: renderer already D3D11; reusing existing device \
             (refreshed context_reset callback)"
        );
        return true;
    }

    if !matches!(*state.hw.renderer.lock().unwrap(), Renderer::Sw(_)) {
        log::warn!("SET_HW_RENDER: refusing D3D11 — a different backend is already installed");
        return false;
    }

    let device = match crate::hw::create_d3d11_device() {
        Some(d) => d,
        None => {
            log::warn!("SET_HW_RENDER: create_d3d11_device failed; refusing D3D11");
            return false;
        }
    };

    let renderer =
        match crate::hw::D3d11Renderer::new(device, cb.bottom_left_origin, cb.context_reset) {
            Some(r) => r,
            None => {
                log::warn!("SET_HW_RENDER: D3d11Renderer::new failed; refusing D3D11");
                return false;
            }
        };

    match state.hw.renderer.lock() {
        Ok(mut r) => {
            *r = Renderer::D3d11(Box::new(renderer));
        }
        Err(_) => return false,
    }

    log::info!("SET_HW_RENDER: accepted D3D11 (deferred context_reset)");
    true
}

// ----- OpenGL accept path (all three platforms) -----

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
fn set_hw_render_opengl(cb: &mut retro_hw_render_callback, state: &Arc<SharedState>) -> bool {
    let already_opengl = {
        let mut r = match state.hw.renderer.lock() {
            Ok(r) => r,
            Err(_) => return false,
        };
        match &mut *r {
            Renderer::Opengl(g) => {
                g.update_for_reload(cb.bottom_left_origin, cb.context_reset);
                true
            }
            _ => false,
        }
    };
    if already_opengl {
        cb.get_proc_address = Some(crate::hw::opengl::shims::hw_gl_get_proc_address);
        cb.get_current_framebuffer = Some(crate::hw::opengl::shims::hw_gl_get_current_framebuffer);
        log::info!(
            "SET_HW_RENDER: renderer already OpenGL; reusing existing context \
             (new context_reset stored)"
        );
        return true;
    }

    if !matches!(*state.hw.renderer.lock().unwrap(), Renderer::Sw(_)) {
        log::warn!("SET_HW_RENDER: refusing OpenGL — a different backend is already installed");
        return false;
    }

    let Some(egl) = crate::hw::EgContext::new(cb.version_major, cb.version_minor) else {
        log::warn!(
            "SET_HW_RENDER: OpenGL refused (context init failed for requested {}.{})",
            cb.version_major,
            cb.version_minor
        );
        return false;
    };

    crate::hw::opengl::shims::arm(RING_DEFAULT_W, RING_DEFAULT_H, cb.depth, cb.stencil);

    let Some(gl) = crate::hw::GlRenderer::new(egl, cb.bottom_left_origin, cb.context_reset) else {
        log::warn!("SET_HW_RENDER: OpenGL refused (renderer init failed)");
        return false;
    };

    cb.get_proc_address = Some(crate::hw::opengl::shims::hw_gl_get_proc_address);
    cb.get_current_framebuffer = Some(crate::hw::opengl::shims::hw_gl_get_current_framebuffer);

    {
        let mut r = match state.hw.renderer.lock() {
            Ok(r) => r,
            Err(_) => return false,
        };
        *r = Renderer::Opengl(Box::new(gl));
    }

    log::info!(
        "SET_HW_RENDER: accepted OpenGL Core {}.{} \
         (ring armed at {}x{}, context_reset deferred)",
        cb.version_major,
        cb.version_minor,
        RING_DEFAULT_W,
        RING_DEFAULT_H
    );
    true
}

// ----- get_hw_render_interface -----

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub(crate) fn get_hw_render_interface(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    let out = data as *mut *const retro_hw_render_interface;

    let renderer = match state.hw.renderer.lock() {
        Ok(r) => r,
        Err(_) => return false,
    };

    #[cfg(windows)]
    if let Renderer::D3d11(d) = &*renderer {
        return match d.interface_bundle() {
            Some(b) => {
                // SAFETY: `data` validated non-null above; `b` is
                // `&'static` (cached in `bundle::INTERFACE` for the
                // process lifetime).
                unsafe {
                    *out = &b.interface as *const retro_hw_render_interface_d3d11
                        as *const retro_hw_render_interface;
                }
                true
            }
            None => false,
        };
    }

    match &*renderer {
        Renderer::Vulkan(v) => match v.interface_bundle() {
            Some(b) => {
                // SAFETY: `data` validated non-null above; `b` is
                // `&'static`.
                unsafe {
                    *out = &b.interface as *const retro_hw_render_interface_vulkan
                        as *const retro_hw_render_interface;
                }
                true
            }
            None => false,
        },
        _ => false,
    }
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub(crate) fn get_hw_render_interface(_data: *mut c_void, _state: &Arc<SharedState>) -> bool {
    log::warn!("GET_HW_RENDER_INTERFACE: refused (Vulkan/D3D11 are unsupported here)");
    false
}

// ----- get_context_negotiation_support (Vulkan) -----

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub(crate) fn get_context_negotiation_support(data: *mut c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` validated non-null above.
    unsafe {
        let iface = data as *mut retro_hw_render_interface;
        (*iface).interface_version = RETRO_HW_RENDER_INTERFACE_VULKAN_VERSION;
    }
    true
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub(crate) fn get_context_negotiation_support(_data: *mut c_void) -> bool {
    false
}
