//! C-ABI callbacks handed to the core via `retro_hw_render_callback`
//! (`get_proc_address`, `get_current_framebuffer`) plus the per-thread
//! FBO ring.
//!
//! ## Why the ring exists
//!
//! FBO container objects are not shared between GL contexts, so the
//! FBO the core renders into must be created on the thread the core
//! renders on. `get_current_framebuffer` creates the ring lazily on
//! its first call per thread; `present_hw` reads the current FBO back
//! to CPU via `glReadPixels` and publishes the buffer.
//!
//! ## Arm
//!
//! `arm()` is called from `set_hw_render_opengl` before
//! `retro_load_game` returns, because cores like mupen64plus-next
//! begin rendering during load. `ensure_armed` is a safety net: if
//! `get_current_framebuffer` fires before `arm`, it arms at the
//! default size and warns.
//!
//! ## Symbol resolution
//!
//! GL symbols come from `EgContext::proc_address`, which delegates to
//! glutin's `GlDisplay::get_proc_address`. glutin implements it per
//! platform (EGL, WGL, CGL). No `dlsym` / `dlopen` here.

use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

const RING_SIZE: usize = 3;
const DEFAULT_W: u32 = 1920;
const DEFAULT_H: u32 = 1080;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DepthMode {
    None,
    Depth,
    DepthStencil,
}

type GenObjectsFn = unsafe extern "system" fn(i32, *mut u32);
type BindTargetFn = unsafe extern "system" fn(u32, u32);
type RenderbufferStorageFn = unsafe extern "system" fn(u32, u32, i32, i32);
type FramebufferRenderbufferFn = unsafe extern "system" fn(u32, u32, u32, u32);

thread_local! {
    static FBO_RING: RefCell<Option<[u32; RING_SIZE]>> = const { RefCell::new(None) };
    static NEXT: RefCell<usize> = const { RefCell::new(0) };
}

static TEX_RING: Mutex<[u32; RING_SIZE]> = Mutex::new([0; RING_SIZE]);
static LAST_TEX_IDX: AtomicUsize = AtomicUsize::new(0);

static TEX_W: AtomicU32 = AtomicU32::new(DEFAULT_W);
static TEX_H: AtomicU32 = AtomicU32::new(DEFAULT_H);

static ARMED: AtomicUsize = AtomicUsize::new(0);
static DEPTH_MODE: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn arm(width: u32, height: u32, depth: bool, stencil: bool) {
    TEX_W.store(width, Ordering::Release);
    TEX_H.store(height, Ordering::Release);
    let mode = if stencil {
        DepthMode::DepthStencil
    } else if depth {
        DepthMode::Depth
    } else {
        DepthMode::None
    };
    DEPTH_MODE.store(mode as usize, Ordering::Release);
    ARMED.store(1, Ordering::Release);
    log::info!(
        "opengl: FBO ring armed at {}x{} (depth={}, stencil={})",
        width,
        height,
        depth,
        stencil
    );
}

fn ensure_armed() {
    if ARMED.load(Ordering::Acquire) == 0 {
        log::warn!(
            "opengl: get_current_framebuffer called with ARMED=0; \
             auto-arming at default {}x{}",
            DEFAULT_W,
            DEFAULT_H
        );
        arm(DEFAULT_W, DEFAULT_H, false, false);
    }
}

/// FBO the core most recently rendered into (updated by
/// `get_current_framebuffer`).
pub(crate) fn current_ring_fbo() -> Option<u32> {
    let idx = LAST_TEX_IDX.load(Ordering::Acquire);
    FBO_RING.with(|cell| cell.borrow().as_ref().map(|r| r[idx]))
}

pub(crate) unsafe extern "C" fn hw_gl_get_proc_address(name: *const c_char) -> *mut c_void {
    if name.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: libretro guarantees a NUL-terminated C string here.
    let cstr = unsafe { CStr::from_ptr(name) };
    let state = match crate::SHARED_STATE.get() {
        Some(s) => s,
        None => return std::ptr::null_mut(),
    };
    let guard = match state.hw.renderer.lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    match &*guard {
        crate::hw::Renderer::Opengl(g) => g.egl.proc_address(cstr),
        _ => std::ptr::null_mut(),
    }
}

pub(crate) unsafe extern "C" fn hw_gl_get_current_framebuffer() -> usize {
    ensure_armed();

    let fbo = FBO_RING.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = create_ring();
        }
        (*slot).unwrap_or([0; RING_SIZE])
    });

    let idx = NEXT.with(|n| {
        let mut n = n.borrow_mut();
        let cur = *n;
        *n = (cur + 1) % RING_SIZE;
        cur
    });
    LAST_TEX_IDX.store(idx, Ordering::Release);

    fbo[idx] as usize
}

fn resolve_gl_ptr(name: &str) -> Option<*mut c_void> {
    let c = CString::new(name).ok()?;
    if let Some(state) = crate::SHARED_STATE.get() {
        if let Ok(guard) = state.hw.renderer.lock() {
            if let crate::hw::Renderer::Opengl(g) = &*guard {
                let p = g.egl.proc_address(&c);
                if !p.is_null() {
                    return Some(p);
                }
            }
        }
    }
    log::error!("opengl: create_ring: {} not resolvable", name);
    None
}

/// Resolve `name` and reinterpret the raw pointer as `T`. `T` must
/// be the C-ABI function type matching `name`; the pointer comes from
/// glutin's `get_proc_address`, which returns a correctly typed
/// address for the queried symbol.
fn resolve_typed<T: Copy>(name: &str) -> Option<T> {
    let p = resolve_gl_ptr(name)?;
    // SAFETY: Caller-supplied `T` must match `name`'s C ABI. `p` is
    // non-null and a valid function pointer for that symbol.
    Some(unsafe { std::mem::transmute_copy(&p) })
}

fn create_ring() -> Option<[u32; RING_SIZE]> {
    let mut fbo_ring = [0u32; RING_SIZE];
    let mut tex_ring = [0u32; RING_SIZE];
    let w = TEX_W.load(Ordering::Acquire) as i32;
    let h = TEX_H.load(Ordering::Acquire) as i32;
    let depth_mode = match DEPTH_MODE.load(Ordering::Acquire) {
        1 => DepthMode::Depth,
        2 => DepthMode::DepthStencil,
        _ => DepthMode::None,
    };

    let gen_tex: unsafe extern "system" fn(i32, *mut u32) = resolve_typed("glGenTextures")?;
    let gen_fb: unsafe extern "system" fn(i32, *mut u32) = resolve_typed("glGenFramebuffers")?;
    let bind_tex: unsafe extern "system" fn(u32, u32) = resolve_typed("glBindTexture")?;
    let bind_fb: unsafe extern "system" fn(u32, u32) = resolve_typed("glBindFramebuffer")?;
    let tex_image: unsafe extern "system" fn(
        u32,
        i32,
        i32,
        i32,
        i32,
        i32,
        u32,
        u32,
        *const c_void,
    ) = resolve_typed("glTexImage2D")?;
    let tex_param: unsafe extern "system" fn(u32, u32, i32) = resolve_typed("glTexParameteri")?;
    let fb_tex: unsafe extern "system" fn(u32, u32, u32, u32, i32) =
        resolve_typed("glFramebufferTexture2D")?;
    let check_fb: unsafe extern "system" fn(u32) -> u32 =
        resolve_typed("glCheckFramebufferStatus")?;

    let (gen_rb, bind_rb, rb_storage, fb_rb): (
        Option<GenObjectsFn>,
        Option<BindTargetFn>,
        Option<RenderbufferStorageFn>,
        Option<FramebufferRenderbufferFn>,
    ) = if depth_mode != DepthMode::None {
        (
            resolve_typed("glGenRenderbuffers"),
            resolve_typed("glBindRenderbuffer"),
            resolve_typed("glRenderbufferStorage"),
            resolve_typed("glFramebufferRenderbuffer"),
        )
    } else {
        (None, None, None, None)
    };

    // SAFETY: All function pointers were resolved above and non-null;
    // the calling thread has a valid GL context current (either our
    // context via `present_hw` / `context_reset`, or the core's own
    // shared context if it spawned one). Each call operates on
    // freshly-created GL objects owned by this ring.
    unsafe {
        for i in 0..RING_SIZE {
            gen_tex(1, &mut tex_ring[i]);
            bind_tex(0x0DE1 /* GL_TEXTURE_2D */, tex_ring[i]);
            tex_param(
                0x0DE1, 0x2801, /* GL_TEXTURE_MIN_FILTER */
                0x2601, /* GL_LINEAR */
            );
            tex_param(
                0x0DE1, 0x2800, /* GL_TEXTURE_MAG_FILTER */
                0x2601, /* GL_LINEAR */
            );
            tex_param(
                0x0DE1, 0x2802, /* GL_TEXTURE_WRAP_S */
                0x812F, /* GL_CLAMP_TO_EDGE */
            );
            tex_param(
                0x0DE1, 0x2803, /* GL_TEXTURE_WRAP_T */
                0x812F, /* GL_CLAMP_TO_EDGE */
            );
            tex_image(
                0x0DE1,
                0,
                0x8058, /* GL_RGBA8 */
                w,
                h,
                0,
                0x1908, /* GL_RGBA */
                0x1401, /* GL_UNSIGNED_BYTE */
                std::ptr::null(),
            );

            gen_fb(1, &mut fbo_ring[i]);
            bind_fb(0x8D40 /* GL_FRAMEBUFFER */, fbo_ring[i]);
            fb_tex(
                0x8D40,
                0x8CE0, /* GL_COLOR_ATTACHMENT0 */
                0x0DE1,
                tex_ring[i],
                0,
            );

            if let (Some(gen_rb), Some(bind_rb), Some(rb_storage), Some(fb_rb)) =
                (gen_rb, bind_rb, rb_storage, fb_rb)
            {
                let mut rb = 0u32;
                gen_rb(1, &mut rb);
                bind_rb(0x8D41 /* GL_RENDERBUFFER */, rb);
                // 24-bit depth matches every working frontend
                // (sdlarch, minir, RetroArch gl2.c). 16-bit is too
                // low for gliden64's N64 Z-buffer.
                let (internal, attachment) = match depth_mode {
                    DepthMode::Depth => (
                        0x81A6, /* GL_DEPTH_COMPONENT24 */
                        0x8D00, /* GL_DEPTH_ATTACHMENT */
                    ),
                    DepthMode::DepthStencil => (
                        0x88F0, /* GL_DEPTH24_STENCIL8 */
                        0x821A, /* GL_DEPTH_STENCIL_ATTACHMENT */
                    ),
                    DepthMode::None => unreachable!(),
                };
                rb_storage(0x8D41, internal, w, h);
                fb_rb(0x8D40, attachment, 0x8D41, rb);
                bind_rb(0x8D41, 0);
            }

            let status = check_fb(0x8D40);
            if status != 0x8CD5
            /* GL_FRAMEBUFFER_COMPLETE */
            {
                log::error!(
                    "opengl: FBO {} incomplete: 0x{:x} ({}x{}, depth={:?})",
                    i,
                    status,
                    w,
                    h,
                    depth_mode
                );
            }

            bind_fb(0x8D40, 0);
        }
    }

    if let Ok(mut t) = TEX_RING.lock() {
        *t = tex_ring;
    }

    log::info!(
        "opengl: created per-thread FBO ring {:?} with textures {:?} ({}x{}, depth={:?}) on {:?}",
        fbo_ring,
        tex_ring,
        w,
        h,
        depth_mode,
        std::thread::current().name().unwrap_or("<unnamed>")
    );
    Some(fbo_ring)
}
