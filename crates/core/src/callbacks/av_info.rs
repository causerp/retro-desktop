//! `SET_SYSTEM_AV_INFO` / `SET_GEOMETRY`.
//!
//! Cores that change resolution, refresh rate, or audio sample rate
//! mid-game call these. We write the new values into `SharedState` so
//! the worker's pacing loop and audio sink pick them up on the next
//! iteration, and the parent's drain thread (via `WorkerMsg::
//! AvInfoChanged`) updates its own render state.

use crate::bindings::*;
use crate::SharedState;
use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub(super) fn set_system_av_info(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` points to a `retro_system_av_info` per the ABI;
    // valid only during this call, so we copy everything out.
    let info = unsafe { &*(data as *const retro_system_av_info) };
    apply_geometry(&info.geometry, state);
    apply_timing(&info.timing, state);
    true
}

pub(super) fn set_geometry(data: *mut c_void, state: &Arc<SharedState>) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` points to a `retro_game_geometry` per the ABI.
    let geom = unsafe { &*(data as *const retro_game_geometry) };
    apply_geometry(geom, state);
    true
}

fn apply_geometry(g: &retro_game_geometry, state: &Arc<SharedState>) {
    // max_width / max_height are ignored: we don't track them. The
    // renderer computes integer scale from the current frame size
    // (which the worker always has up to date via video_callback).
    state.base_width.store(g.base_width, Ordering::Relaxed);
    state.base_height.store(g.base_height, Ordering::Relaxed);
    state
        .aspect_ratio_bits
        .store(g.aspect_ratio.to_bits(), Ordering::Relaxed);
}

fn apply_timing(t: &retro_system_timing, state: &Arc<SharedState>) {
    if t.fps > 0.0 && t.fps.is_finite() {
        state
            .game_fps_bits
            .store(t.fps.to_bits(), Ordering::Relaxed);
    }
    if t.sample_rate > 0.0 && t.sample_rate.is_finite() {
        state
            .game_sample_rate_bits
            .store(t.sample_rate.to_bits(), Ordering::Relaxed);
    }
}
