//! Libretro C callbacks for environment, video, input, and audio.

mod av_info;
pub(crate) mod disk;
mod input;
mod language;
mod logging;
mod messages;
mod options;
mod paths;
mod savestate;

use crate::bindings::*;
use crate::bindings_hw::RETRO_HW_FRAME_BUFFER_VALID;
use crate::callbacks_hw;
use crate::hw::{FrameSource, PresentOutcome};
use crate::video::PixelFormat;
use crate::SHARED_STATE;
use std::ffi::{c_uint, c_void};
use std::sync::atomic::Ordering;

/// # Safety
/// `data` must be valid for the `cmd` or null.
pub unsafe extern "C" fn env_callback(cmd: c_uint, data: *mut c_void) -> bool {
    log::trace!(target: "libretro", "env cmd={} data={:?}", cmd, data);

    let state = match SHARED_STATE.get() {
        Some(s) => s,
        None => return false,
    };

    match cmd {
        RETRO_ENVIRONMENT_GET_DISK_CONTROL_INTERFACE_VERSION => disk::get_interface_version(data),
        RETRO_ENVIRONMENT_SET_DISK_CONTROL_INTERFACE => disk::set_interface(data, state),
        RETRO_ENVIRONMENT_SET_DISK_CONTROL_EXT_INTERFACE => disk::set_ext_interface(data, state),
        RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION => options::get_core_options_version(data),
        RETRO_ENVIRONMENT_SET_CONTENT_INFO_OVERRIDE => true,
        RETRO_ENVIRONMENT_GET_GAME_INFO_EXT => paths::get_game_info_ext(data, state),
        RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2 => options::set_core_options_v2(data, state),
        RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2_INTL => {
            options::set_core_options_v2_intl(data, state)
        }
        RETRO_ENVIRONMENT_SET_CORE_OPTIONS => options::set_core_options(data, state),
        RETRO_ENVIRONMENT_SET_CORE_OPTIONS_INTL => options::set_core_options_intl(data, state),
        RETRO_ENVIRONMENT_SET_VARIABLES => options::set_variables(data, state),
        RETRO_ENVIRONMENT_GET_VARIABLE => options::get_variable(data, state),
        RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE => options::get_variable_update(data, state),
        RETRO_ENVIRONMENT_SET_PIXEL_FORMAT => {
            if data.is_null() {
                return false;
            }
            // SAFETY: `data` is non-null and points to a `u32` per
            // the ABI (the format is transmitted as an integer
            // discriminant).
            let format = unsafe { *(data as *const u32) };
            let pixel_format = match format {
                0 => PixelFormat::Format0RGB1555,
                1 => PixelFormat::FormatXRGB8888,
                2 => PixelFormat::FormatRGB565,
                _ => PixelFormat::FormatRGB565,
            };
            *state.pixel_format.lock().unwrap() = pixel_format;
            true
        }
        RETRO_ENVIRONMENT_SET_KEYBOARD_CALLBACK => input::set_keyboard_callback(data, state),
        RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY => paths::get_system_directory(data, state),
        RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY => paths::get_save_directory(data, state),
        RETRO_ENVIRONMENT_GET_CAN_DUPE => {
            if data.is_null() {
                return false;
            }
            // SAFETY: `data` is non-null and points to a `bool`
            // out-parameter per the ABI.
            unsafe {
                *(data as *mut bool) = true;
            }
            true
        }
        RETRO_ENVIRONMENT_GET_INPUT_BITMASKS => true,
        RETRO_ENVIRONMENT_GET_TARGET_REFRESH_RATE => {
            if data.is_null() {
                return false;
            }
            // SAFETY: `data` is non-null and points to an `f32`
            // out-parameter per the ABI.
            unsafe {
                *(data as *mut f32) = 60.0;
            }
            true
        }
        RETRO_ENVIRONMENT_GET_INPUT_DEVICE_CAPABILITIES => {
            input::get_input_device_capabilities(data, state)
        }
        RETRO_ENVIRONMENT_SET_PROC_ADDRESS_CALLBACK => false,
        RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME => {
            if data.is_null() {
                return false;
            }
            // SAFETY: `data` is non-null and points to a `bool`
            // per the ABI.
            let flag = unsafe { *(data as *const bool) };
            state.supports_no_game.store(flag, Ordering::Relaxed);
            log::info!("SET_SUPPORT_NO_GAME: {}", flag);
            true
        }
        RETRO_ENVIRONMENT_SET_MESSAGE => messages::set_message_legacy(data, state),
        RETRO_ENVIRONMENT_SET_MESSAGE_EXT => messages::set_message_ext(data, state),
        RETRO_ENVIRONMENT_GET_MESSAGE_INTERFACE_VERSION => {
            messages::get_message_interface_version(data)
        }
        RETRO_ENVIRONMENT_GET_USERNAME => language::get_username(data),
        RETRO_ENVIRONMENT_GET_LANGUAGE => language::get_language(data, state),
        RETRO_ENVIRONMENT_SET_SYSTEM_AV_INFO => av_info::set_system_av_info(data, state),
        RETRO_ENVIRONMENT_SET_GEOMETRY => av_info::set_geometry(data, state),
        RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER => callbacks_hw::get_preferred_hw_render(data),
        RETRO_ENVIRONMENT_SET_HW_RENDER => callbacks_hw::set_hw_render(data, state),
        RETRO_ENVIRONMENT_SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE => {
            callbacks_hw::set_context_negotiation_interface(data, state)
        }
        RETRO_ENVIRONMENT_GET_HW_RENDER_INTERFACE => {
            callbacks_hw::get_hw_render_interface(data, state)
        }
        RETRO_ENVIRONMENT_GET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE_SUPPORT => {
            callbacks_hw::get_context_negotiation_support(data)
        }
        RETRO_ENVIRONMENT_SET_HW_SHARED_CONTEXT => {
            // Returning true would force the core to render on its own
            // thread with a separate GL context. FBOs are not shared
            // between contexts, so the FBO ring created on the frontend
            // thread would be invisible there, causing
            // GL_INVALID_FRAMEBUFFER_OPERATION and a segfault. Returning
            // false tells the core to render on the frontend thread.
            log::info!("SET_HW_SHARED_CONTEXT: answering false (core renders on frontend thread)");
            false
        }
        RETRO_ENVIRONMENT_GET_LOG_INTERFACE => logging::get_log_interface(data),
        RETRO_ENVIRONMENT_GET_SAVESTATE_CONTEXT => savestate::get_savestate_context(data),
        _ => false,
    }
}

/// # Safety
/// `data` must be null or point to a pixel buffer of at least
/// `height * pitch` bytes.
pub unsafe extern "C" fn video_callback(
    data: *const c_void,
    width: c_uint,
    height: c_uint,
    pitch: usize,
) {
    let Some(state) = SHARED_STATE.get() else {
        return;
    };

    let is_hw_sentinel = data as usize == RETRO_HW_FRAME_BUFFER_VALID;
    if !is_hw_sentinel && data.is_null() {
        return;
    }
    if width == 0 || height == 0 {
        return;
    }

    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    let src = if is_hw_sentinel {
        FrameSource::HwImage { width, height }
    } else {
        let format = *state.pixel_format.lock().unwrap();
        FrameSource::Raw {
            data,
            width,
            height,
            pitch,
            format,
        }
    };

    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    let src = {
        if is_hw_sentinel {
            // No GL backend on this platform; drop the frame.
            return;
        }
        let format = *state.pixel_format.lock().unwrap();
        FrameSource::Raw {
            data,
            width,
            height,
            pitch,
            format,
        }
    };

    let outcome = {
        let mut renderer = match state.hw.renderer.lock() {
            Ok(r) => r,
            Err(_) => return,
        };
        // SAFETY: `data` validated above; caller contract of
        // `video_callback` guarantees `height * pitch` valid bytes.
        unsafe { renderer.present(state, src) }
    };

    match outcome {
        PresentOutcome::Cpu(frame) => {
            let force = state
                .screenshot_request
                .load(std::sync::atomic::Ordering::Relaxed);
            let frame_no = state
                .frame_counter
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                .wrapping_add(1);
            if force || frame_no % 30 == 0 {
                if let Some(thumb) = crate::video::make_save_thumbnail(&frame) {
                    *state.screenshot.lock().unwrap() = Some(thumb);
                    if force {
                        state
                            .screenshot_request
                            .store(false, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            }
            *state.video_frame.lock().unwrap() = Some(frame);
            state.video_frame_cv.notify_one();
        }
        PresentOutcome::HwFrame(handle, size) => {
            *state.hw_frame.lock().unwrap() = Some((handle, size));
            state.hw_frame_cv.notify_one();
        }
        PresentOutcome::Handled => {}
    }
}

/// # Safety
/// Valid libretro input identifiers.
pub unsafe extern "C" fn input_state_callback(
    port: c_uint,
    device: c_uint,
    _index: c_uint,
    id: c_uint,
) -> i16 {
    if let Some(state) = SHARED_STATE.get() {
        if device == RETRO_DEVICE_JOYPAD {
            let slot = port as usize;
            if slot < 4 {
                let joy = state.joypad_ports[slot].load(Ordering::Relaxed);
                if id == RETRO_DEVICE_ID_JOYPAD_MASK {
                    return (joy & 0xFFFF) as u16 as i16;
                }
                if id < 32 && (joy & (1u32 << id)) != 0 {
                    return 1;
                }
            }
        } else if device == RETRO_DEVICE_MOUSE {
            match id {
                RETRO_DEVICE_ID_MOUSE_X => return state.mouse_dx.swap(0, Ordering::Relaxed) as i16,
                RETRO_DEVICE_ID_MOUSE_Y => return state.mouse_dy.swap(0, Ordering::Relaxed) as i16,
                RETRO_DEVICE_ID_MOUSE_LEFT => {
                    if state.mouse_buttons.load(Ordering::Relaxed) & 0x01 != 0 {
                        return 1;
                    }
                }
                RETRO_DEVICE_ID_MOUSE_RIGHT => {
                    if state.mouse_buttons.load(Ordering::Relaxed) & 0x02 != 0 {
                        return 1;
                    }
                }
                RETRO_DEVICE_ID_MOUSE_MIDDLE => {
                    if state.mouse_buttons.load(Ordering::Relaxed) & 0x04 != 0 {
                        return 1;
                    }
                }
                RETRO_DEVICE_ID_MOUSE_WHEELUP => {
                    if state.mouse_buttons.load(Ordering::Relaxed) & 0x08 != 0 {
                        state.mouse_buttons.fetch_and(!0x08, Ordering::Relaxed);
                        return 1;
                    }
                }
                RETRO_DEVICE_ID_MOUSE_WHEELDOWN
                    if state.mouse_buttons.load(Ordering::Relaxed) & 0x10 != 0 =>
                {
                    state.mouse_buttons.fetch_and(!0x10, Ordering::Relaxed);
                    return 1;
                }
                _ => {}
            }
        }
    }
    0
}

/// # Safety
/// Matches libretro retro_audio_sample_t.
pub unsafe extern "C" fn audio_callback(_left: i16, _right: i16) {}

/// # Safety
/// `data` must be null or point to `frames * 2` i16 samples.
pub unsafe extern "C" fn audio_batch_callback(data: *const i16, frames: usize) -> usize {
    if let Some(state) = SHARED_STATE.get() {
        if !data.is_null() && frames > 0 {
            // SAFETY: `data` is non-null and points to `frames * 2`
            // i16 samples per the libretro callback contract.
            let slice = std::slice::from_raw_parts(data, frames * 2);

            if state.rewind_active.load(Ordering::Relaxed) {
                if !state.audio_effects_muted.load(Ordering::Relaxed) {
                    if let Ok(mut accum) = state.rewind_audio_accum.lock() {
                        accum.extend_from_slice(slice);
                    }
                }
                return frames;
            }

            if let Ok(guard) = state.audio.lock() {
                if let Some(audio) = guard.as_ref() {
                    audio.sink.push_samples(slice);
                    return frames;
                }
            }
            if let Ok(mut buf) = state.audio_buffer.lock() {
                if buf.len() < 64_000 {
                    buf.extend_from_slice(slice);
                }
            }
        }
    }
    frames
}

/// # Safety
/// Matches libretro retro_input_poll_t.
pub unsafe extern "C" fn input_poll_callback() {}
