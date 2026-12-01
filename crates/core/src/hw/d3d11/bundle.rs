//! Process-wide `retro_hw_render_interface_d3d11` handed to the core
//! via `GET_HW_RENDER_INTERFACE`. Populated once from the renderer's
//! `ID3D11Device` / `ID3D11DeviceContext`, cached in `INTERFACE`.
//!
//! The `SET_HW_RENDER` duplicate-request guard is load-bearing: a
//! second accept would return stale handles. This mirrors the
//! `VulkanInterfaceBundle` in `hw/vulkan/bundle.rs`.

use crate::bindings_hw::*;
use std::ffi::c_void;
use std::sync::OnceLock;
use windows::core::Interface;

use super::D3d11Renderer;

pub(crate) struct D3d11InterfaceBundle {
    pub(crate) interface: retro_hw_render_interface_d3d11,
    _pin: std::marker::PhantomData<*mut ()>,
}

// SAFETY: The struct holds raw COM handles as `*mut c_void` (nominally
// !Send because raw pointers are not Send). All access is serialized
// on the worker's core thread; the `OnceLock` publishes the box once
// and it is then read-only.
unsafe impl Send for D3d11InterfaceBundle {}
// SAFETY: See the Send impl above; the same reasoning applies to
// concurrent reads.
unsafe impl Sync for D3d11InterfaceBundle {}

static INTERFACE: OnceLock<Box<D3d11InterfaceBundle>> = OnceLock::new();

impl D3d11Renderer {
    pub(crate) fn interface_bundle(&self) -> Option<&'static D3d11InterfaceBundle> {
        let device_raw = self.device.device.as_raw();
        let context_raw = self.device.context.as_raw();
        let feature_level = self.device.feature_level;

        let bundle = INTERFACE.get_or_init(|| {
            let mut b = Box::new(D3d11InterfaceBundle {
                interface: retro_hw_render_interface_d3d11 {
                    interface_type: retro_hw_render_interface_type::RETRO_HW_RENDER_INTERFACE_D3D11,
                    interface_version: RETRO_HW_RENDER_INTERFACE_D3D11_VERSION,
                    handle: std::ptr::null_mut(),
                    device: device_raw,
                    context: context_raw,
                    feature_level,
                },
                _pin: std::marker::PhantomData,
            });
            // `handle` is opaque per libretro; point it at the
            // interface struct so a core that uses it as a key gets a
            // stable, unique-per-process identifier. `b` is a `Box`,
            // so the address is stable across the move into
            // `INTERFACE`.
            let iface_ptr: *mut retro_hw_render_interface_d3d11 = &mut b.interface;
            b.interface.handle = iface_ptr as *mut c_void;
            b
        });
        Some(bundle.as_ref())
    }
}
