//! wgpu-owned emulator frame texture.

use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use retro_frontend::HwHandle;

pub(crate) struct OwnedWgpuFrame {
    render_state: RenderState,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    pub(crate) egui_id: egui::TextureId,
    pub(crate) size: [u32; 2],
    pub(crate) filter: &'static str,
}

impl OwnedWgpuFrame {
    pub(crate) fn new(
        render_state: RenderState,
        width: u32,
        height: u32,
        filter: &'static str,
    ) -> Self {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let frame_format = match render_state.target_format {
            wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Bgra8UnormSrgb => {
                wgpu::TextureFormat::Rgba8UnormSrgb
            }
            _ => wgpu::TextureFormat::Rgba8Unorm,
        };
        let texture = render_state
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("frame_tex"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: frame_format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let filter_mode = match filter {
            "bilinear" => wgpu::FilterMode::Linear,
            _ => wgpu::FilterMode::Nearest,
        };
        let egui_id = render_state.renderer.write().register_native_texture(
            &render_state.device,
            &view,
            filter_mode,
        );
        Self {
            render_state,
            texture,
            view,
            egui_id,
            size: [width, height],
            filter,
        }
    }

    pub(crate) fn upload(&self, rgba: &[u8]) {
        let [w, h] = self.size;
        let expected_len = (w as usize) * (h as usize) * 4;
        if rgba.len() != expected_len {
            log::warn!(
                "OwnedWgpuFrame::upload: expected {} bytes for {}x{}, got {}",
                expected_len,
                w,
                h,
                rgba.len()
            );
            return;
        }

        let unpadded_bpr = (w as usize) * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;

        let extent = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let tex_info = wgpu::TexelCopyTextureInfo {
            texture: &self.texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        };

        if padded_bpr == unpadded_bpr {
            self.render_state.queue.write_texture(
                tex_info,
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(unpadded_bpr as u32),
                    rows_per_image: Some(h),
                },
                extent,
            );
        } else {
            let mut padded = vec![0u8; padded_bpr * (h as usize)];
            for row in 0..(h as usize) {
                let src = &rgba[row * unpadded_bpr..(row + 1) * unpadded_bpr];
                let dst_start = row * padded_bpr;
                padded[dst_start..dst_start + unpadded_bpr].copy_from_slice(src);
            }
            self.render_state.queue.write_texture(
                tex_info,
                &padded,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr as u32),
                    rows_per_image: Some(h),
                },
                extent,
            );
        }
    }
}

impl Drop for OwnedWgpuFrame {
    fn drop(&mut self) {
        self.render_state
            .renderer
            .write()
            .free_texture(&self.egui_id);
    }
}

pub(crate) struct BorrowedWgpuFrame {
    render_state: RenderState,
    #[allow(dead_code)]
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    pub(crate) egui_id: egui::TextureId,
    pub(crate) size: [u32; 2],
    /// The DMA-BUF the texture was imported from. Compared against
    /// incoming `PendingHwReady` handles so the parent does not
    /// re-import the same buffer at 60 Hz. `HwHandle` includes a
    /// `generation` field that bumps on every fresh export, so a
    /// resize is distinguishable from a repeat frame even if the fd
    /// number was reused.
    source: HwHandle,
}

impl BorrowedWgpuFrame {
    pub(crate) fn new(
        render_state: RenderState,
        handle: &HwHandle,
        size: [u32; 2],
        format: u32,
    ) -> Option<Self> {
        let wgpu_format = match format {
            0 => wgpu::TextureFormat::Rgba8Unorm,
            1 => wgpu::TextureFormat::Rgba8UnormSrgb,
            _ => {
                log::warn!(
                    "BorrowedWgpuFrame::new: unsupported format discriminant {}; staying on CPU path",
                    format
                );
                return None;
            }
        };

        let texture = retro_frontend::import_dmabuf_texture(
            &render_state.device,
            &render_state.queue,
            handle,
            size,
            wgpu_format,
        )?;

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let egui_id = render_state.renderer.write().register_native_texture(
            &render_state.device,
            &view,
            wgpu::FilterMode::Nearest,
        );

        Some(Self {
            render_state,
            texture,
            view,
            egui_id,
            size,
            source: handle.clone(),
        })
    }

    /// The `HwHandle` this texture was imported from. Used by
    /// `render_gameplay` to skip re-import when the incoming pending
    /// handle is the same allocation.
    pub(crate) fn source_handle(&self) -> &HwHandle {
        &self.source
    }

    pub(crate) fn size(&self) -> [f32; 2] {
        [self.size[0] as f32, self.size[1] as f32]
    }
}

impl Drop for BorrowedWgpuFrame {
    fn drop(&mut self) {
        self.render_state
            .renderer
            .write()
            .free_texture(&self.egui_id);
    }
}

pub(crate) enum FrameTex {
    Wgpu(Box<OwnedWgpuFrame>),
    Egui(egui::TextureHandle),
    Hw(Box<BorrowedWgpuFrame>),
}

impl FrameTex {
    pub(crate) fn texture_id(&self) -> egui::TextureId {
        match self {
            FrameTex::Wgpu(f) => f.egui_id,
            FrameTex::Egui(t) => t.id(),
            FrameTex::Hw(f) => f.egui_id,
        }
    }

    pub(crate) fn view(&self) -> Option<&wgpu::TextureView> {
        match self {
            FrameTex::Wgpu(f) => Some(&f.view),
            FrameTex::Hw(f) => Some(&f.view),
            FrameTex::Egui(_) => None,
        }
    }

    pub(crate) fn size(&self) -> [f32; 2] {
        match self {
            FrameTex::Wgpu(f) => [f.size[0] as f32, f.size[1] as f32],
            FrameTex::Egui(t) => t.size_vec2().into(),
            FrameTex::Hw(f) => f.size(),
        }
    }
}
