//! Hardware-render libretro FFI types. Isolated from `bindings.rs` so
//! backend churn lands in `hw/` files. Not `#[cfg]`-gated — only the
//! implementations are platform-specific. §15.5.

#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_void};

/// libretro's sentinel for `retro_video_refresh_t`'s `data` argument:
/// a hardware-rendered core has a frame ready. Not a pointer; compare
/// with `data as usize == RETRO_HW_FRAME_BUFFER_VALID`.
pub const RETRO_HW_FRAME_BUFFER_VALID: usize = usize::MAX;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum retro_hw_context_type {
    RETRO_HW_CONTEXT_NONE = 0,
    RETRO_HW_CONTEXT_OPENGL = 1,
    RETRO_HW_CONTEXT_OPENGLES2 = 2,
    RETRO_HW_CONTEXT_OPENGL_CORE = 3,
    RETRO_HW_CONTEXT_OPENGLES3 = 4,
    RETRO_HW_CONTEXT_OPENGLES_VERSION = 5,
    RETRO_HW_CONTEXT_VULKAN = 6,
    RETRO_HW_CONTEXT_D3D11 = 7,
    RETRO_HW_CONTEXT_D3D10 = 8,
    RETRO_HW_CONTEXT_D3D12 = 9,
    RETRO_HW_CONTEXT_D3D9 = 10,
}

impl retro_hw_context_type {
    pub fn name(self) -> &'static str {
        match self {
            retro_hw_context_type::RETRO_HW_CONTEXT_NONE => "none",
            retro_hw_context_type::RETRO_HW_CONTEXT_OPENGL => "OpenGL (obsolete)",
            retro_hw_context_type::RETRO_HW_CONTEXT_OPENGLES2 => "OpenGL ES 2.0",
            retro_hw_context_type::RETRO_HW_CONTEXT_OPENGL_CORE => "OpenGL Core",
            retro_hw_context_type::RETRO_HW_CONTEXT_OPENGLES3 => "OpenGL ES 3.0",
            retro_hw_context_type::RETRO_HW_CONTEXT_OPENGLES_VERSION => "OpenGL ES (versioned)",
            retro_hw_context_type::RETRO_HW_CONTEXT_VULKAN => "Vulkan",
            retro_hw_context_type::RETRO_HW_CONTEXT_D3D11 => "D3D11",
            retro_hw_context_type::RETRO_HW_CONTEXT_D3D10 => "D3D10",
            retro_hw_context_type::RETRO_HW_CONTEXT_D3D12 => "D3D12",
            retro_hw_context_type::RETRO_HW_CONTEXT_D3D9 => "D3D9",
        }
    }
}

pub type retro_hw_get_current_framebuffer_t = unsafe extern "C" fn() -> usize;
pub type retro_hw_get_proc_address_t = unsafe extern "C" fn(sym: *const c_char) -> *mut c_void;
pub type retro_hw_context_reset_t = unsafe extern "C" fn();

#[repr(C)]
pub struct retro_hw_render_callback {
    pub context_type: retro_hw_context_type,
    pub context_reset: Option<retro_hw_context_reset_t>,
    pub get_current_framebuffer: Option<retro_hw_get_current_framebuffer_t>,
    pub get_proc_address: Option<retro_hw_get_proc_address_t>,
    pub depth: bool,
    pub stencil: bool,
    pub bottom_left_origin: bool,
    pub version_major: u32,
    pub version_minor: u32,
    pub cache_context: bool,
    pub context_destroy: Option<retro_hw_context_reset_t>,
    pub debug_context: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum retro_hw_render_interface_type {
    RETRO_HW_RENDER_INTERFACE_VULKAN = 0,
    RETRO_HW_RENDER_INTERFACE_D3D9 = 1,
    RETRO_HW_RENDER_INTERFACE_D3D10 = 2,
    RETRO_HW_RENDER_INTERFACE_D3D11 = 3,
    RETRO_HW_RENDER_INTERFACE_D3D12 = 4,
    RETRO_HW_RENDER_INTERFACE_GSKIT_PS2 = 5,
}

#[repr(C)]
pub struct retro_hw_render_interface {
    pub interface_type: retro_hw_render_interface_type,
    pub interface_version: u32,
}

// ----- Vulkan hardware-render interface (Phase 2a) -----

pub const RETRO_HW_RENDER_INTERFACE_VULKAN_VERSION: u32 = 5;

/// `retro_vulkan_image`. Byte layout must match C exactly. `_pad`
/// exists because `VkImageViewCreateInfo` has 8-byte alignment
/// (`pNext`); without the pad, `create_info` lands at offset 12
/// instead of 16. §11.65.
#[repr(C)]
pub struct retro_vulkan_image {
    pub image_view: usize,     // offset 0
    pub image_layout: u32,     // offset 8
    pub _pad: u32,             // offset 12 (explicit pad for alignment)
    pub create_info: [u8; 80], // offset 16, matches VkImageViewCreateInfo
}

pub type retro_vulkan_set_image_t = unsafe extern "C" fn(
    handle: *mut c_void,
    image: *const retro_vulkan_image,
    num_semaphores: u32,
    semaphores: *const usize,
    src_queue_family: u32,
);

pub type retro_vulkan_get_sync_index_t = unsafe extern "C" fn(handle: *mut c_void) -> u32;

pub type retro_vulkan_get_sync_index_mask_t = unsafe extern "C" fn(handle: *mut c_void) -> u32;

pub type retro_vulkan_set_command_buffers_t =
    unsafe extern "C" fn(handle: *mut c_void, num_cmd: u32, cmd: *const usize);

pub type retro_vulkan_wait_sync_index_t = unsafe extern "C" fn(handle: *mut c_void);

pub type retro_vulkan_lock_queue_t = unsafe extern "C" fn(handle: *mut c_void);

pub type retro_vulkan_unlock_queue_t = unsafe extern "C" fn(handle: *mut c_void);

pub type retro_vulkan_set_signal_semaphore_t =
    unsafe extern "C" fn(handle: *mut c_void, semaphore: usize);

pub type PFN_vkGetInstanceProcAddr =
    unsafe extern "C" fn(instance: usize, name: *const c_char) -> *mut c_void;

pub type PFN_vkGetDeviceProcAddr =
    unsafe extern "C" fn(device: usize, name: *const c_char) -> *mut c_void;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct retro_vulkan_context {
    pub gpu: usize,
    pub device: usize,
    pub queue: usize,
    pub queue_family_index: u32,
    pub presentation_queue: usize,
    pub presentation_queue_family_index: u32,
}

#[repr(C)]
pub struct retro_hw_render_interface_vulkan {
    pub interface_type: retro_hw_render_interface_type,
    pub interface_version: u32,
    pub handle: *mut c_void,
    pub instance: usize,
    pub gpu: usize,
    pub device: usize,
    pub get_device_proc_addr: Option<PFN_vkGetDeviceProcAddr>,
    pub get_instance_proc_addr: Option<PFN_vkGetInstanceProcAddr>,
    pub queue: usize,
    pub queue_index: u32,
    pub set_image: Option<retro_vulkan_set_image_t>,
    pub get_sync_index: Option<retro_vulkan_get_sync_index_t>,
    pub get_sync_index_mask: Option<retro_vulkan_get_sync_index_mask_t>,
    pub set_command_buffers: Option<retro_vulkan_set_command_buffers_t>,
    pub wait_sync_index: Option<retro_vulkan_wait_sync_index_t>,
    pub lock_queue: Option<retro_vulkan_lock_queue_t>,
    pub unlock_queue: Option<retro_vulkan_unlock_queue_t>,
    pub set_signal_semaphore: Option<retro_vulkan_set_signal_semaphore_t>,
}

// ----- Vulkan context negotiation interface (Phase 2a) -----
//
// Cores that need custom device features call
// SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE. We store it, then
// invoke `create_device` from within SET_HW_RENDER; without it the
// core derefs a null `context` and SIGSEGVs (§11.64).

pub const RETRO_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE_VULKAN: u32 = 0;

pub type retro_vulkan_get_application_info_t = unsafe extern "C" fn() -> *const c_void;

pub type retro_vulkan_create_device_t = unsafe extern "C" fn(
    context: *mut retro_vulkan_context,
    instance: usize,
    gpu: usize,
    surface: usize,
    get_instance_proc_addr: Option<PFN_vkGetInstanceProcAddr>,
    required_device_extensions: *const *const c_char,
    num_required_device_extensions: u32,
    required_device_layers: *const *const c_char,
    num_required_device_layers: u32,
    required_features: *const c_void,
) -> bool;

#[repr(C)]
pub struct retro_hw_render_context_negotiation_interface_vulkan {
    pub interface_type: u32,
    pub interface_version: u32,
    pub get_application_info: Option<retro_vulkan_get_application_info_t>,
    pub create_device: Option<retro_vulkan_create_device_t>,
}

/// `retro_hw_render_interface_d3d11::interface_version` for the
/// libretro v1.22.2 ABI.
pub const RETRO_HW_RENDER_INTERFACE_D3D11_VERSION: u32 = 1;

/// Mirror of `struct retro_hw_render_interface_d3d11`. The core uses
/// this to obtain the frontend-owned `ID3D11Device` / `ID3D11DeviceContext`
/// and to render into the framebuffer `handle` pointed to by
/// `get_current_framebuffer`. `handle` is an opaque per-instance cookie;
/// we point it back at this struct (same convention as the Vulkan
/// bundle). `feature_level` reports the highest granted
/// `D3D_FEATURE_LEVEL_*` so the core can adapt its shaders.
#[repr(C)]
pub struct retro_hw_render_interface_d3d11 {
    pub interface_type: retro_hw_render_interface_type,
    pub interface_version: u32,
    pub handle: *mut c_void,
    pub device: *mut c_void,
    pub context: *mut c_void,
    pub feature_level: u32,
}
