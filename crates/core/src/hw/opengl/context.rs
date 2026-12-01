//! Cross-platform OpenGL context via glutin.
//!
//! - **Linux**: EGL (`DisplayApiPreference::Egl`). Null Xlib handle
//!   makes EGL use `EGL_DEFAULT_DISPLAY`, which resolves to X11 or
//!   Wayland from the environment. No window created.
//! - **Windows**: WGL (`DisplayApiPreference::Wgl(None)`). glutin
//!   creates a hidden bootstrap window internally for extension loading;
//!   no visible window is shown.
//! - **macOS**: CGL (`DisplayApiPreference::Cgl`). macOS caps desktop
//!   GL at 4.1; version negotiation refuses 4.2+ requests.
//!
//! ## glutin pin
//!
//! Pinned to git commit `d9a59b0` (main, post-0.32.3). The WGL
//! `make_current_surfaceless` method is in glutin's "Unreleased"
//! changelog — it is not in 0.32.3. All three targets pin the same
//! rev so the API is consistent.
//!
//! ## Version negotiation
//!
//! The core's `version_major` / `version_minor` is a **minimum**. A
//! request for 3.3 on a 4.5 driver is granted 4.5. A request for 4.3
//! on a 3.3 driver (or on macOS where 4.1 is the ceiling) fails, and
//! the core falls back to software. `(0, 0)` defaults to 3.3; anything
//! below 3.2 for Core profile is clamped up to 3.3.
//!
//! ## Symbol resolution
//!
//! `Display::get_proc_address` delegates per platform (EGL on Linux,
//! WGL on Windows, CGL on macOS). No `dlsym` / `dlopen` anywhere.

use glow::HasContext;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{
    ContextApi, ContextAttributesBuilder, NotCurrentContext, PossiblyCurrentContext, Version,
};
use glutin::display::{Display, DisplayApiPreference};
use glutin::prelude::*;
use raw_window_handle::RawDisplayHandle;
use std::ffi::{c_void, CStr};

pub(crate) struct EgContext {
    display: Display,
    context: PossiblyCurrentContext,
    pub(crate) glow: glow::Context,
    pub(crate) gl_finish: Option<unsafe extern "system" fn()>,
    pub(crate) gl_get_error: Option<unsafe extern "system" fn() -> u32>,
}

// SAFETY: `Display` and `PossiblyCurrentContext` are `Send` in glutin.
// Access is serialized by `Mutex<Renderer>` in `SharedState`.
unsafe impl Send for EgContext {}

impl EgContext {
    pub(crate) fn new(requested_major: u32, requested_minor: u32) -> Option<Self> {
        let (major, minor) = clamp_version(requested_major, requested_minor);
        log::info!("opengl: requesting GL Core {}.{}", major, minor);

        let (raw_display, preference) = display_preference();
        // SAFETY: `raw_display` is the platform default handle
        // (`XlibDisplayHandle::new(None, 0)` on Linux resolves to
        // `EGL_DEFAULT_DISPLAY`; `WindowsDisplayHandle::new()` on
        // Windows is the null display, which glutin handles by
        // creating its hidden WGL bootstrap; `AppKitDisplayHandle::new()`
        // on macOS is the null display). No visible window.
        let display = match unsafe { Display::new(raw_display, preference) } {
            Ok(d) => d,
            Err(e) => {
                log::warn!("opengl: Display::new failed: {}", e);
                return None;
            }
        };

        let template = ConfigTemplateBuilder::new().with_alpha_size(8).build();
        // SAFETY: `find_configs` queries the platform display; the
        // handle is valid for the lifetime of `display`.
        let config = match unsafe { display.find_configs(template) } {
            Ok(mut iter) => match iter.next() {
                Some(c) => c,
                None => {
                    log::warn!("opengl: no matching GL config");
                    return None;
                }
            },
            Err(e) => {
                log::warn!("opengl: find_configs failed: {}", e);
                return None;
            }
        };

        let attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(Some(Version::new(
                major as u8,
                minor as u8,
            ))))
            .build(None);
        // SAFETY: `config` belongs to `display`; `attrs` requests a
        // core-profile context at `major.minor`.
        let not_current: NotCurrentContext =
            match unsafe { display.create_context(&config, &attrs) } {
                Ok(c) => c,
                Err(e) => {
                    log::warn!(
                        "opengl: create_context(GL {}.{}) failed: {}",
                        major,
                        minor,
                        e
                    );
                    return None;
                }
            };
        let context = match not_current.make_current_surfaceless() {
            Ok(c) => c,
            Err(e) => {
                log::warn!("opengl: make_current_surfaceless failed: {}", e);
                return None;
            }
        };

        // SAFETY: The context is current on this thread; every symbol
        // returned by `get_proc_address` is valid for it.
        let glow = unsafe {
            glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name))
        };

        let gl_finish = resolve_raw_fn::<unsafe extern "system" fn()>(&display, c"glFinish");
        let gl_get_error =
            resolve_raw_fn::<unsafe extern "system" fn() -> u32>(&display, c"glGetError");
        if gl_finish.is_none() {
            log::warn!("opengl: glFinish not resolvable; frame sync will be skipped");
        }
        if gl_get_error.is_none() {
            log::warn!("opengl: glGetError not resolvable; error check disabled");
        }

        // SAFETY: context current.
        let granted = unsafe { glow.get_parameter_string(glow::VERSION) };
        log::info!(
            "opengl: context created (requested {}.{}, granted GL_VERSION=\"{}\")",
            major,
            minor,
            granted
        );

        Some(Self {
            display,
            context,
            glow,
            gl_finish,
            gl_get_error,
        })
    }

    /// Re-bind the context to the calling thread. Called from
    /// `present_hw` on whatever thread the core is rendering on.
    /// `make_current_surfaceless` is implemented by all three glutin
    /// backends in the pinned rev (EGL, WGL, CGL).
    pub(crate) fn make_current(&self) -> bool {
        match self.context.make_current_surfaceless() {
            Ok(()) => true,
            Err(e) => {
                log::error!(
                    "opengl: make_current_surfaceless failed on {:?}: {}",
                    std::thread::current().name().unwrap_or("<unnamed>"),
                    e
                );
                false
            }
        }
    }

    pub(crate) fn proc_address(&self, name: &CStr) -> *mut c_void {
        self.display.get_proc_address(name) as *mut c_void
    }
}

fn clamp_version(major: u32, minor: u32) -> (u32, u32) {
    if major == 0 && minor == 0 {
        log::info!("opengl: core did not request a GL version; defaulting to 3.3");
        (3, 3)
    } else if major < 3 || (major == 3 && minor < 2) {
        log::warn!(
            "opengl: clamping requested {}.{} to 3.3 (Core profile requires 3.2+)",
            major,
            minor
        );
        (3, 3)
    } else {
        (major, minor)
    }
}

#[cfg(target_os = "linux")]
fn display_preference() -> (RawDisplayHandle, DisplayApiPreference) {
    use raw_window_handle::XlibDisplayHandle;
    (
        // Null Xlib display → EGL_DEFAULT_DISPLAY, which resolves to
        // X11 or Wayland from the environment. No window is created.
        RawDisplayHandle::Xlib(XlibDisplayHandle::new(None, 0)),
        DisplayApiPreference::Egl,
    )
}

#[cfg(windows)]
fn display_preference() -> (RawDisplayHandle, DisplayApiPreference) {
    use raw_window_handle::WindowsDisplayHandle;
    (
        // Null Windows display. glutin's WGL backend creates its
        // hidden bootstrap window internally; no visible window.
        RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
        DisplayApiPreference::Wgl(None),
    )
}

#[cfg(target_os = "macos")]
fn display_preference() -> (RawDisplayHandle, DisplayApiPreference) {
    use raw_window_handle::AppKitDisplayHandle;
    (
        // Null AppKit display. glutin's CGL backend uses it directly.
        RawDisplayHandle::AppKit(AppKitDisplayHandle::new()),
        DisplayApiPreference::Cgl,
    )
}

fn resolve_raw_fn<T: Copy>(display: &Display, name: &CStr) -> Option<T> {
    let p = display.get_proc_address(name);
    if p.is_null() {
        return None;
    }
    // SAFETY: Caller-supplied `T` matches `name`'s C ABI; `p` is a
    // non-null function pointer for that symbol.
    Some(unsafe { std::mem::transmute_copy(&p) })
}
