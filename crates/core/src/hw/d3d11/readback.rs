//! D3D11 readback: copy the core's framebuffer to a staging texture,
//! map it, convert BGRA8 -> RGBA8, optionally flip, and emit a
//! `VideoFrame` for the existing SHM transport.

use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11Texture2D, D3D11_CPU_ACCESS_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};

use super::D3d11Renderer;
use crate::video::VideoFrame;
use crate::SharedState;

impl D3d11Renderer {
    pub(crate) fn present_hw(
        &mut self,
        state: &SharedState,
        width: u32,
        height: u32,
    ) -> Option<VideoFrame> {
        let n = self.frame_count;
        self.frame_count = self.frame_count.wrapping_add(1);
        let log_at_info = n < 5;

        if width == 0
            || height == 0
            || width > self.framebuffer_size.0
            || height > self.framebuffer_size.1
        {
            log::warn!(
                "d3d11: present_hw frame {}: frame {}x{} outside framebuffer {}x{}",
                n,
                width,
                height,
                self.framebuffer_size.0,
                self.framebuffer_size.1,
            );
            return None;
        }

        if self.staging.is_none() || self.staging_size != (width, height) {
            match create_staging(&self.device.device, width, height) {
                Some(s) => {
                    self.staging = Some(s);
                    self.staging_size = (width, height);
                }
                None => {
                    log::warn!(
                        "d3d11: present_hw frame {}: create_staging {}x{} failed",
                        n,
                        width,
                        height
                    );
                    return None;
                }
            }
        }

        let staging = self.staging.as_ref().unwrap();
        let needed = (width as usize) * (height as usize) * 4;

        let mut buf = {
            let mut pool = state.video_buffer_pool.lock().unwrap();
            pool.pop().unwrap_or_default()
        };
        buf.clear();
        buf.resize(needed, 0);

        // SAFETY: All resources (`self.framebuffer`, `staging`) are
        // owned by `self.device.device`; all calls run on the worker's
        // core thread, which is the only thread that touches this
        // `ID3D11DeviceContext`. The core has returned from
        // `retro_run`'s render pass before `video_callback` is
        // invoked, so the framebuffer is not being written during
        // this copy. `mapped` is a stack local out-parameter valid
        // for the duration of the `Map`/`Unmap` pair. `buf` is
        // exactly `width * height * 4` bytes and is written only
        // inside the loop below.
        let ok = unsafe {
            self.device.context.CopyResource(staging, &self.framebuffer);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            match self.device.context.Map(
                staging,
                0,
                D3D11_MAP_READ,
                0,
                Some(&mut mapped as *mut _),
            ) {
                Err(e) => {
                    log::warn!("d3d11: present_hw frame {}: Map failed: {}", n, e);
                    false
                }
                Ok(()) => {
                    let row_pitch = mapped.RowPitch as usize;
                    let src = mapped.pData as *const u8;
                    let flip = self.bottom_left_origin;
                    let dst = buf.as_mut_ptr();
                    for y in 0..height as usize {
                        let src_row = src.add(y * row_pitch) as *const u32;
                        let dst_y = if flip { (height as usize - 1) - y } else { y };
                        let dst_row = dst.add(dst_y * width as usize * 4) as *mut u32;
                        for x in 0..width as usize {
                            let bgra = *src_row.add(x);
                            let rgba = (bgra & 0xFF00_FF00)
                                | ((bgra & 0x00FF_0000) >> 16)
                                | ((bgra & 0x0000_00FF) << 16);
                            *dst_row.add(x) = rgba;
                        }
                    }
                    self.device.context.Unmap(staging, 0);
                    true
                }
            }
        };

        if !ok {
            let mut pool = state.video_buffer_pool.lock().unwrap();
            if pool.len() < 4 {
                buf.clear();
                pool.push(buf);
            }
            return None;
        }

        if log_at_info {
            log::info!(
                "d3d11: present_hw frame {} readback {}x{} (flip={})",
                n,
                width,
                height,
                self.bottom_left_origin,
            );
        } else {
            log::debug!(
                "d3d11: present_hw frame {} readback {}x{}",
                n,
                width,
                height,
            );
        }

        Some(VideoFrame {
            width: width as usize,
            height: height as usize,
            rgba_data: buf,
        })
    }
}

fn create_staging(device: &ID3D11Device, width: u32, height: u32) -> Option<ID3D11Texture2D> {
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
        Usage: D3D11_USAGE_STAGING,
        BindFlags: 0,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        MiscFlags: 0,
    };
    let mut tex: Option<ID3D11Texture2D> = None;
    // SAFETY: `desc` is a well-formed stack-local descriptor; `device`
    // is a live `ID3D11Device`; `tex` is a valid out-parameter.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex as *mut _)) }
        .map_err(|e| {
            log::error!(
                "d3d11: CreateTexture2D staging {}x{} failed: {}",
                width,
                height,
                e
            )
        })
        .ok()?;
    tex
}
