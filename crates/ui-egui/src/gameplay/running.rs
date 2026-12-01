//! The running-game viewport: top bar, central panel with texture
//! upload and integer-scale display rect. Hosts the hamburger button

use super::display::{compute_display_rect, integer_scale_active};
use super::gpu_texture::{FrameTex, OwnedWgpuFrame};

use crate::AppUi;
use eframe::egui_wgpu::RenderState;
use egui::{pos2, Color32, Rect, TextureOptions, Ui};
use retro_frontend::session::SessionView;
use std::sync::atomic::Ordering;
use std::sync::Arc;

fn filter_mode_str(s: &str) -> &'static str {
    match s {
        "nearest" => "nearest",
        _ => "bilinear",
    }
}

fn texture_options(filter: &str) -> TextureOptions {
    match filter {
        "nearest" => TextureOptions::NEAREST,
        _ => TextureOptions::LINEAR,
    }
}

impl AppUi {
    pub(super) fn render_gameplay(
        &mut self,
        ui: &mut Ui,
        session: &Arc<SessionView>,
        render_state: Option<&RenderState>,
        tex: &mut Option<FrameTex>,
    ) {
        let session_id = session.id;
        let needs_mouse = session.shared_state.needs_mouse.load(Ordering::Relaxed);

        if let Some(pending) = session.pending_hw.lock().unwrap().take() {
            let same_as_current = tex
                .as_ref()
                .and_then(|t| match t {
                    FrameTex::Hw(f) => Some(f.source_handle() == &pending.handle),
                    _ => None,
                })
                .unwrap_or(false);

            if !same_as_current {
                match render_state {
                    Some(rs) => {
                        match super::gpu_texture::BorrowedWgpuFrame::new(
                            rs.clone(),
                            &pending.handle,
                            pending.size,
                            pending.format,
                        ) {
                            Some(imported) => {
                                log::info!(
                                    "[tab {}] HwReady: imported {}x{}",
                                    session_id,
                                    pending.size[0],
                                    pending.size[1]
                                );
                                *tex = Some(FrameTex::Hw(Box::new(imported)));
                            }
                            None => {
                                log::info!(
                                    "[tab {}] HwReady: no importable texture (handle={:?}); staying on CPU path",
                                    session_id,
                                    pending.handle
                                );
                            }
                        }
                    }
                    None => {
                        log::warn!(
                            "[tab {}] HwReady: no RenderState (glow renderer?); ignoring",
                            session_id
                        );
                    }
                }
            }
        }

        let t_waiting = self.translations.get_ui("gameplay_waiting").to_string();
        let t_release_hint = self
            .translations
            .get_ui("gameplay_release_hint")
            .to_string();

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::BLACK))
            .show(ui, |ui| {
                let avail = ui.available_rect_before_wrap();
                self.last_central_rect = Some(avail);

                let response = ui.interact(
                    avail,
                    ui.scope_id().with("gameplay_interact"),
                    egui::Sense::click(),
                );

                if needs_mouse
                    && !self.mouse_grabbed
                    && !session.osd_open.load(Ordering::SeqCst)
                    && response.clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.grab_mouse(&ctx, session);
                }

                let pending_frame = session.shared_state.video_frame.lock().unwrap().take();
                if let Some(frame) = pending_frame {
                    let frame_w = frame.width as u32;
                    let frame_h = frame.height as u32;
                    let filter_key = self.config.global.video_filter.clone();
                    let filter_now = filter_mode_str(&filter_key);
                    let opts = texture_options(&filter_key);
                    let source = frame.rgba_data;
                    let upload: &[u8] = &source;

                    let tex_lock = &mut *tex;

                    let need_recreate = match (render_state.is_some(), tex_lock.as_ref()) {
                        (_, Some(FrameTex::Hw(_))) => false,
                        (_, None) => true,
                        (true, Some(FrameTex::Wgpu(f))) => {
                            f.size != [frame_w, frame_h] || f.filter != filter_now
                        }
                        (true, Some(FrameTex::Egui(_))) => true,
                        (false, Some(FrameTex::Egui(t))) => {
                            let s = t.size_vec2();
                            s.x as u32 != frame_w || s.y as u32 != frame_h
                        }
                        (false, Some(FrameTex::Wgpu(_))) => true,
                    };

                    if need_recreate {
                        *tex_lock = None;
                        let new_tex = match render_state {
                            Some(rs) => {
                                let f =
                                    OwnedWgpuFrame::new(rs.clone(), frame_w, frame_h, filter_now);
                                f.upload(upload);
                                FrameTex::Wgpu(Box::new(f))
                            }
                            None => {
                                let image = egui::ColorImage::from_rgba_unmultiplied(
                                    [frame_w as usize, frame_h as usize],
                                    upload,
                                );
                                let tex = ui.ctx().load_texture("game_frame", image, opts);
                                FrameTex::Egui(tex)
                            }
                        };
                        *tex_lock = Some(new_tex);
                    } else {
                        match tex_lock.as_mut().unwrap() {
                            FrameTex::Wgpu(f) => f.upload(upload),
                            FrameTex::Egui(t) => {
                                let image = egui::ColorImage::from_rgba_unmultiplied(
                                    [frame_w as usize, frame_h as usize],
                                    upload,
                                );
                                t.set(image, opts);
                            }
                            FrameTex::Hw(_) => {}
                        }
                    }

                    let mut buf = source;
                    if buf.capacity() > 0 {
                        let mut pool = session.shared_state.video_buffer_pool.lock().unwrap();
                        if pool.len() < 4 {
                            buf.clear();
                            pool.push(buf);
                        }
                    }

                    let tex = tex_lock.as_ref().unwrap();
                    paint_frame(self, ui, session, avail, tex, render_state);
                } else if let Some(t) = tex.as_ref() {
                    paint_frame(self, ui, session, avail, t, render_state);
                } else {
                    self.last_game_rect = Some(avail);
                    crate::osd::render_message(ui.ctx(), avail, &t_waiting, &self.osd_palette);
                }

                if self.mouse_grabbed {
                    let hint_pos = avail.left_top() + egui::vec2(8.0, 8.0);
                    ui.painter().text(
                        hint_pos,
                        egui::Align2::LEFT_TOP,
                        t_release_hint.as_str(),
                        egui::FontId::proportional(12.0),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 128),
                    );
                }

                // Poll for the next emulated frame, but do not spin while
                // paused. A paused game only needs repaints for input/UI.
                if !session.shared_state.paused.load(Ordering::Relaxed) {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(16));
                }
            });
    }
}

fn paint_frame(
    app: &mut AppUi,
    ui: &mut Ui,
    session: &Arc<SessionView>,
    avail: egui::Rect,
    tex: &FrameTex,
    render_state: Option<&RenderState>,
) {
    let size = tex.size();
    let frame_w = size[0].round().max(1.0) as u32;
    let frame_h = size[1].round().max(1.0) as u32;

    let base_w = session.shared_state.base_width.load(Ordering::Relaxed);
    let base_h = session.shared_state.base_height.load(Ordering::Relaxed);
    let aspect_bits = session
        .shared_state
        .aspect_ratio_bits
        .load(Ordering::Relaxed);
    let core_aspect = f32::from_bits(aspect_bits);

    let disp_rect = compute_display_rect(
        avail,
        frame_w,
        frame_h,
        base_w,
        base_h,
        core_aspect,
        &app.config.video.aspect_ratio,
        app.config.video.keep_aspect,
        integer_scale_active(
            &app.config.global.video_filter,
            app.config.video.integer_scale,
        ),
    );

    app.last_game_rect = Some(avail);

    if let Some(kind) = super::shader::ShaderKind::from_key(&app.config.global.video_shader) {
        if let (Some(rs), Some(view)) = (render_state, tex.view()) {
            let shader = app
                .game_shader
                .get_or_insert_with(super::shader::GameShader::default);
            let ppp = ui.ctx().pixels_per_point();
            let target_size = [
                (disp_rect.width() * ppp).round().max(1.0) as u32,
                (disp_rect.height() * ppp).round().max(1.0) as u32,
            ];
            shader.paint(
                ui,
                disp_rect,
                view.clone(),
                [frame_w, frame_h],
                rs.target_format,
                target_size,
                kind,
            );
            return;
        }
    }

    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter_at(avail)
        .image(tex.texture_id(), disp_rect, uv, Color32::WHITE);
}
