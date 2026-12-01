//! Display-rect math and the status-bar template substitution that
//! depends on it.

use crate::AppUi;
use egui::{vec2, Rect};
use retro_frontend::types::AppState;
use std::sync::atomic::Ordering;

pub(crate) fn integer_scale_active(_filter: &str, requested: bool) -> bool {
    requested
}

fn resolve_display_aspect(
    aspect_setting: &str,
    frame_w: u32,
    frame_h: u32,
    base_w: u32,
    base_h: u32,
    core_aspect: f32,
) -> f32 {
    let fw = frame_w as f32;
    let fh = frame_h as f32;

    match aspect_setting {
        "4:3" => 4.0 / 3.0,
        "16:9" => 16.0 / 9.0,
        "square" => fw / fh,
        _ => {
            if core_aspect > 0.01 {
                core_aspect
            } else if base_w > 0 && base_h > 0 {
                base_w as f32 / base_h as f32
            } else {
                fw / fh
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compute_display_rect(
    avail: Rect,
    frame_w: u32,
    frame_h: u32,
    base_w: u32,
    base_h: u32,
    core_aspect: f32,
    aspect_setting: &str,
    keep_aspect: bool,
    integer_scale: bool,
) -> Rect {
    if frame_w == 0 || frame_h == 0 || avail.width() <= 0.0 || avail.height() <= 0.0 {
        return avail;
    }
    let fh = frame_h as f32;

    if aspect_setting == "stretch" && !keep_aspect {
        return avail;
    }

    let disp_aspect = resolve_display_aspect(
        aspect_setting,
        frame_w,
        frame_h,
        base_w,
        base_h,
        core_aspect,
    );

    // Scale to fit the available area, preserving the display aspect.
    // Integer mode snaps to whole vertical multiples and can leave
    // borders on all four sides for non-matching aspects; fractional
    // mode fills one axis and letterboxes only the other.
    let by_h = avail.height() / fh;
    let by_w = avail.width() / (fh * disp_aspect);
    let fit = by_h.min(by_w).max(0.01);
    let scale = if integer_scale && aspect_setting != "stretch" {
        if fit >= 1.0 {
            fit.floor().max(1.0)
        } else {
            fit
        }
    } else {
        fit
    };

    let disp_w = scale * fh * disp_aspect;
    let disp_h = scale * fh;
    Rect::from_center_size(avail.center(), vec2(disp_w, disp_h))
}

impl AppUi {
    pub(crate) fn gameplay_status_text(&self) -> Option<String> {
        let session = self.active_session()?;
        if !matches!(*session.app_state.lock().unwrap(), AppState::RunningGame) {
            return None;
        }

        let base_w = session.shared_state.base_width.load(Ordering::Relaxed);
        let base_h = session.shared_state.base_height.load(Ordering::Relaxed);
        if base_w == 0 || base_h == 0 {
            return None;
        }

        let template = &self.config.ui.status_bar_format;
        if template.trim().is_empty() {
            return None;
        }

        let core_name = {
            let path = session.core_path.lock().unwrap().clone();
            app_config::CoreInfo::lookup_path(&path)
                .map(|info| info.display_name.to_string())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Unknown")
                        .to_string()
                })
        };

        let filter_label = if self.config.global.video_filter == "bilinear" {
            self.translations
                .get_ui("status_filter_bilinear")
                .to_string()
        } else {
            self.translations
                .get_ui("status_filter_nearest")
                .to_string()
        };
        let shader_label = if retro_frontend::bootstrap::is_running_under_wine()
            && self.config.global.video_shader != "none"
        {
            self.translations
                .get_settings("video_shader_wine_status")
                .to_string()
        } else {
            match self.config.global.video_shader.as_str() {
                "super_eagle" => self
                    .translations
                    .get_settings("video_shader_super_eagle")
                    .to_string(),
                "mmpx" => self
                    .translations
                    .get_settings("video_shader_mmpx")
                    .to_string(),
                "2xsai" => self
                    .translations
                    .get_settings("video_shader_2xsai")
                    .to_string(),
                "bicubic" => self
                    .translations
                    .get_settings("video_shader_bicubic")
                    .to_string(),
                "xbrz" => self
                    .translations
                    .get_settings("video_shader_xbrz")
                    .to_string(),
                _ => self
                    .translations
                    .get_settings("video_shader_none")
                    .to_string(),
            }
        };

        let aspect_label = match self.config.video.aspect_ratio.as_str() {
            "4:3" => "4:3".to_string(),
            "16:9" => "16:9".to_string(),
            "square" => self.translations.get_ui("status_aspect_square").to_string(),
            "stretch" => self
                .translations
                .get_ui("status_aspect_stretch")
                .to_string(),
            _ => self.translations.get_ui("status_aspect_core").to_string(),
        };

        let internal_str = format!("{}x{}", base_w, base_h);

        let draw_str = self
            .last_central_rect
            .map(|r| format!("{}x{}", r.width().round() as u32, r.height().round() as u32))
            .unwrap_or_else(|| "-".to_string());

        let frame_size = self
            .frame_texes
            .lock()
            .unwrap()
            .get(&session.id)
            .and_then(|(_, t)| t.as_ref())
            .map(|t| {
                let s = t.size();
                (s[0].round() as u32, s[1].round() as u32)
            });

        let (display_str, scale_str) = match (frame_size, self.last_central_rect) {
            (Some((fw, fh)), Some(avail)) if fw > 0 && fh > 0 && avail.width() > 0.0 => {
                let aspect_bits = session
                    .shared_state
                    .aspect_ratio_bits
                    .load(Ordering::Relaxed);
                let core_aspect = f32::from_bits(aspect_bits);
                let disp_rect = compute_display_rect(
                    avail,
                    fw,
                    fh,
                    base_w,
                    base_h,
                    core_aspect,
                    &self.config.video.aspect_ratio,
                    self.config.video.keep_aspect,
                    integer_scale_active(
                        &self.config.global.video_filter,
                        self.config.video.integer_scale,
                    ),
                );
                let dw = disp_rect.width().round() as u32;
                let dh = disp_rect.height().round() as u32;
                let s = if self.config.video.aspect_ratio == "stretch" {
                    "stretch".to_string()
                } else {
                    let ratio = dh as f32 / fh as f32;
                    let rounded = ratio.round();
                    if (ratio - rounded).abs() < 0.01 {
                        format!("{}x", rounded.max(1.0) as u32)
                    } else {
                        format!("{ratio:.2}x")
                    }
                };
                (format!("{}x{}", dw, dh), s)
            }
            _ => ("-".to_string(), "-".to_string()),
        };

        let rewind_str = {
            let gran = session
                .shared_state
                .rewind_granularity
                .load(Ordering::Relaxed);
            if gran == 0 {
                "off".to_string()
            } else {
                let bits = session
                    .shared_state
                    .rewind_history_secs_bits
                    .load(Ordering::Relaxed);
                format!("{:.1}s/{}f", f32::from_bits(bits), gran)
            }
        };

        let vars: [(&str, &str); 9] = [
            ("core", core_name.as_str()),
            ("internal", internal_str.as_str()),
            ("draw", draw_str.as_str()),
            ("display", display_str.as_str()),
            ("scale", scale_str.as_str()),
            ("filter", filter_label.as_str()),
            ("shader", shader_label.as_str()),
            ("aspect", aspect_label.as_str()),
            ("rewind", rewind_str.as_str()),
        ];

        let mut result = template.clone();
        for (name, value) in vars {
            result = result.replace(&format!("{{{}}}", name), value);
        }

        Some(result)
    }
}
