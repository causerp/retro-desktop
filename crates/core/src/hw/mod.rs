//! Worker-side hardware-render support.

pub use self::import::import_dmabuf_texture;

mod import;
mod renderer;
mod sw;

#[cfg(windows)]
pub(crate) mod d3d11;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
mod device;
#[cfg(target_os = "linux")]
mod export;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub(crate) mod opengl;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub(crate) mod vulkan;

#[cfg(windows)]
pub(crate) use self::d3d11::{
    create_d3d11_device, hw_d3d11_get_current_framebuffer, hw_d3d11_get_proc_address, D3d11Renderer,
};
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub use self::device::{create_hw_device, HwDevice};
#[cfg(target_os = "linux")]
pub use self::export::ExportableTexture;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub(crate) use self::opengl::{EgContext, GlRenderer};
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub(crate) use self::vulkan::{hw_get_proc_address, VulkanRenderer};

pub(crate) use self::renderer::{finish_setup, FrameSource, PresentOutcome, Renderer};
