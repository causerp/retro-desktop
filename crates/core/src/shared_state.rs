//! `SharedState`: per-process state shared between the frontend and
//! the core, plus `WorkerAudio` which owns the cpal stream and sink.

use crate::audio::{AudioSink, AudioStream};
use crate::bindings::retro_keyboard_event_t;
use crate::callbacks::disk::DiskControl;
use crate::cheats::QueuedCheat;
use crate::hw::Renderer;
use crate::ipc::MultiExtract;
use crate::logs::LogBuffer;
use crate::options::CoreOptions;
use crate::savestate::{SaveRequest, SaveStateResult};
use crate::video::{PixelFormat, Thumbnail, VideoFrame};
use std::collections::{HashMap, VecDeque};
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicU8, AtomicUsize};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeKind {
    Save,
    Load,
}

#[derive(Debug, Clone)]
pub struct ResumeRequest {
    pub kind: ResumeKind,
    pub path: PathBuf,
}

pub enum DiskCommand {
    List {
        dirs: Vec<PathBuf>,
        files: Vec<PathBuf>,
    },
    Set(u32),
    SetPath(PathBuf),
}

pub struct WorkerAudio {
    #[allow(dead_code)]
    pub stream: AudioStream,
    pub sink: AudioSink,
    pub name: String,
}

pub struct HwState {
    pub(crate) renderer: Mutex<Renderer>,
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    pub(crate) pending_negotiation: Mutex<Option<usize>>,
}

impl Default for HwState {
    fn default() -> Self {
        Self {
            renderer: Mutex::new(Renderer::install_default_sw()),
            #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
            pending_negotiation: Mutex::new(None),
        }
    }
}

/// Message a core sent via `SET_MESSAGE` / `SET_MESSAGE_EXT`.
/// `duration_ms == 0` means "until replaced".
#[derive(Debug, Clone)]
pub struct CoreMessage {
    pub text: String,
    pub duration_ms: u32,
    pub priority: u32,
    pub target: u8,
    pub msg_type: u8,
    pub level: u8,
    pub progress: i8,
    pub received_at: Instant,
}

pub struct SharedState {
    pub options: Mutex<CoreOptions>,
    pub video_frame: Mutex<Option<VideoFrame>>,
    pub video_frame_cv: Condvar,
    pub video_buffer_pool: Mutex<Vec<Vec<u8>>>,
    /// Latest downscaled frame (<= 480p) for save-state screenshots.
    pub screenshot: Mutex<Option<Thumbnail>>,
    pub screenshot_request: AtomicBool,
    pub frame_counter: AtomicU32,
    pub pixel_format: Mutex<PixelFormat>,
    pub running: AtomicBool,
    pub paused: AtomicBool,
    pub active: AtomicBool,
    pub user_paused: AtomicBool,
    /// Paused specifically because an auto-resume state was applied.
    pub resume_paused: AtomicBool,
    /// Paused because the main window lost focus; tab switching must
    /// not auto-resume this pause.
    pub focus_paused: AtomicBool,
    /// Mute the new audio stream until an auto-resume state is applied.
    pub resume_mute: AtomicBool,
    pub rom_path: Mutex<Option<PathBuf>>,
    pub joypad_ports: [AtomicU32; 4],
    pub gamepad_joypad: AtomicU32,
    pub reset_requested: AtomicBool,
    pub audio: Mutex<Option<WorkerAudio>>,
    pub audio_buffer: Mutex<Vec<i16>>,
    pub mouse_dx: AtomicI32,
    pub mouse_dy: AtomicI32,
    pub mouse_buttons: AtomicU8,
    pub needs_mouse: AtomicBool,
    pub keyboard_cb: Mutex<Option<retro_keyboard_event_t>>,
    /// Set by the core via `SET_SUPPORT_NO_GAME` during
    /// `retro_set_environment`.
    pub supports_no_game: AtomicBool,
    /// Set by `ControlMsg::LoadStandalone`; consumed by `core_loop`
    /// to call `retro_load_game(NULL)`.
    pub standalone_pending: AtomicBool,
    /// Set by `ControlMsg::LoadGame` when the archive needs multi-file
    /// extraction (cue + bin tracks for CD-class consoles). Consumed
    /// by `core_loop`, which extracts every member to a temp dir and
    /// loads `primary`.
    pub pending_multi_extract: Mutex<Option<MultiExtract>>,
    pub core_option_values: Mutex<HashMap<String, String>>,
    pub core_options_update: AtomicBool,
    pub core_option_last_cstring: Mutex<Option<CString>>,
    pub core_options_version: AtomicU64,
    pub crashed: Mutex<Option<String>>,
    pub restart_requested: AtomicBool,
    pub force_crash: AtomicBool,
    pub logs: LogBuffer,
    /// Core library name/version reported by `retro_get_system_info`.
    pub core_name: Mutex<String>,
    pub core_version: Mutex<String>,
    /// Bumped when a save/load result is delivered, so the UI can react.
    pub result_version: AtomicU64,
    /// Bumped only when a load result is delivered (quick-load warnings).
    pub load_result_version: AtomicU64,

    /// Zero-copy hardware frame ready to hand to the parent. Written
    /// by `video_callback` when the active renderer is HW and produced
    /// a DMA-BUF. Consumed by the worker's `retro-hw-frame-writer`
    /// thread, which turns it into `WorkerMsg::HwFrame`.
    pub hw_frame: Mutex<Option<(crate::ipc::HwHandle, [u32; 2])>>,
    pub hw_frame_cv: Condvar,

    pub save_dir: PathBuf,
    pub state_dir: PathBuf,
    pub system_dir: PathBuf,
    pub current_save_dir: Mutex<PathBuf>,
    pub current_state_dir: Mutex<PathBuf>,
    pub save_limit: AtomicU32,
    pub audio_frames: AtomicUsize,
    pub hq_resampler: AtomicBool,
    /// True if the core's `retro_serialize` output is already
    /// compressed; `do_save` skips our zstd when set.
    pub core_compresses_saves: AtomicBool,
    /// Save-state stem. Set on load to either the ROM display name
    /// (content mode) or the core stem (standalone mode).
    pub loaded_stem: Mutex<Option<String>>,
    /// Resolved battery-save path for the currently loaded game.
    pub sram_path: Mutex<Option<PathBuf>>,
    /// SRAM image last written to disk; avoids rewriting unchanged saves.
    pub sram_last_written: Mutex<Option<Vec<u8>>>,
    pub loaded_rom: Mutex<Option<PathBuf>>,
    pub pending_saves: Mutex<VecDeque<SaveRequest>>,
    pub pending_cheats: Mutex<VecDeque<QueuedCheat>>,
    /// Next free core cheat slot. Reset by `QueuedCheat::Reset`.
    pub cheat_slot: AtomicU32,
    pub pending_disk: Mutex<VecDeque<DiskCommand>>,
    pub pending_resume: Mutex<VecDeque<ResumeRequest>>,
    pub screenshot_save_request: AtomicBool,
    pub(crate) disk_control: Mutex<Option<DiskControl>>,
    /// Index in the frontend-discovered disc list, for cores that do not
    /// expose a native multi-disc list.
    pub disk_selection: Mutex<Option<u32>>,
    /// Library folders supplied by the frontend for disc discovery.
    pub disk_dirs: Mutex<Vec<PathBuf>>,
    /// Explicit disc-image paths supplied by the frontend library cache.
    pub disk_files: Mutex<Vec<PathBuf>>,
    pub last_save_state: Mutex<Option<SaveStateResult>>,
    pub last_load_state: Mutex<Option<SaveStateResult>>,

    pub fast_forward: AtomicBool,
    pub ff_ratio_bits: AtomicU32,
    pub speed_bits: AtomicU32,
    pub rewind_active: AtomicBool,
    pub audio_effects_muted: AtomicBool,
    pub rewind_audio_accum: Mutex<Vec<i16>>,
    pub rewind_granularity: AtomicU32,
    pub rewind_granularity_target: AtomicU32,
    pub rewind_frames_target: AtomicU32,
    pub rewind_state_bytes: AtomicUsize,
    pub rewind_history_secs_bits: AtomicU32,
    pub rewind_buffer_full: AtomicBool,

    pub ff_pitch_preserved: AtomicBool,

    pub core_message: Mutex<Option<CoreMessage>>,
    pub core_message_version: AtomicU64,
    pub language: AtomicU8,

    pub shutdown_requested: AtomicBool,
    pub core_loop_done: AtomicBool,
    pub temp_rom_path: Mutex<Option<PathBuf>>,
    pub base_width: AtomicU32,
    pub base_height: AtomicU32,
    /// The core's reported maximum surface size (`retro_game_geometry`
    /// `max_width` / `max_height`). The GL backend sizes its FBO to
    /// these before `context_reset`; gliden64 caches the framebuffer
    /// dimensions it sees at init and reads out of bounds if the FBO
    /// later grows. Updated on every `get_system_av_info` call.
    pub max_width: AtomicU32,
    pub max_height: AtomicU32,
    pub aspect_ratio_bits: AtomicU32,
    pub game_fps_bits: AtomicU64,
    pub game_sample_rate_bits: AtomicU64,
    pub hw: HwState,
}

impl SharedState {
    /// Build a `SharedState` from the worker launch config.
    ///
    /// The parent mirror, the real worker, and the introspection
    /// subprocess all use this constructor; `active` and `needs_mouse`
    /// are the only caller-specific fields.
    pub fn new(
        cfg: &crate::worker::WorkerConfig,
        logs: LogBuffer,
        active: bool,
        needs_mouse: bool,
    ) -> Self {
        let save_dir = cfg.save_dir.clone();
        let state_dir = cfg.state_dir.clone();
        Self {
            options: Mutex::new(CoreOptions::default()),
            video_frame: Mutex::new(None),
            video_frame_cv: Condvar::new(),
            video_buffer_pool: Mutex::new(Vec::new()),
            screenshot: Mutex::new(None),
            screenshot_request: AtomicBool::new(false),
            frame_counter: AtomicU32::new(0),
            pixel_format: Mutex::new(PixelFormat::FormatRGB565),
            running: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            active: AtomicBool::new(active),
            user_paused: AtomicBool::new(false),
            resume_paused: AtomicBool::new(false),
            focus_paused: AtomicBool::new(false),
            resume_mute: AtomicBool::new(false),
            rom_path: Mutex::new(None),
            joypad_ports: std::array::from_fn(|_| AtomicU32::new(0)),
            gamepad_joypad: AtomicU32::new(0),
            reset_requested: AtomicBool::new(false),
            audio: Mutex::new(None),
            audio_buffer: Mutex::new(Vec::new()),
            mouse_dx: AtomicI32::new(0),
            mouse_dy: AtomicI32::new(0),
            mouse_buttons: AtomicU8::new(0),
            needs_mouse: AtomicBool::new(needs_mouse),
            keyboard_cb: Mutex::new(None),
            supports_no_game: AtomicBool::new(false),
            standalone_pending: AtomicBool::new(false),
            pending_multi_extract: Mutex::new(None),
            core_option_values: Mutex::new(HashMap::new()),
            core_options_update: AtomicBool::new(false),
            core_option_last_cstring: Mutex::new(None),
            core_options_version: AtomicU64::new(0),
            crashed: Mutex::new(None),
            restart_requested: AtomicBool::new(false),
            force_crash: AtomicBool::new(false),
            logs,
            core_name: Mutex::new(String::new()),
            core_version: Mutex::new(String::new()),
            result_version: AtomicU64::new(0),
            load_result_version: AtomicU64::new(0),
            hw_frame: Mutex::new(None),
            hw_frame_cv: Condvar::new(),
            save_dir: save_dir.clone(),
            state_dir: state_dir.clone(),
            system_dir: cfg.system_dir.clone(),
            current_save_dir: Mutex::new(save_dir),
            current_state_dir: Mutex::new(state_dir),
            save_limit: AtomicU32::new(cfg.save_limit),
            audio_frames: AtomicUsize::new(cfg.audio_frames),
            hq_resampler: AtomicBool::new(cfg.hq_resampler),
            core_compresses_saves: AtomicBool::new(cfg.core_compresses_saves),
            loaded_stem: Mutex::new(None),
            sram_path: Mutex::new(None),
            sram_last_written: Mutex::new(None),
            loaded_rom: Mutex::new(None),
            pending_saves: Mutex::new(VecDeque::new()),
            pending_cheats: Mutex::new(VecDeque::new()),
            cheat_slot: AtomicU32::new(0),
            pending_disk: Mutex::new(VecDeque::new()),
            pending_resume: Mutex::new(VecDeque::new()),
            screenshot_save_request: AtomicBool::new(false),
            disk_control: Mutex::new(None),
            disk_selection: Mutex::new(None),
            disk_dirs: Mutex::new(Vec::new()),
            disk_files: Mutex::new(Vec::new()),
            last_save_state: Mutex::new(None),
            last_load_state: Mutex::new(None),
            fast_forward: AtomicBool::new(false),
            ff_ratio_bits: AtomicU32::new(cfg.fast_forward_ratio.to_bits()),
            speed_bits: AtomicU32::new(cfg.speed.to_bits()),
            rewind_active: AtomicBool::new(false),
            audio_effects_muted: AtomicBool::new(cfg.audio_effects_muted),
            rewind_audio_accum: Mutex::new(Vec::new()),
            rewind_granularity: AtomicU32::new(0),
            rewind_granularity_target: AtomicU32::new(cfg.rewind_granularity.max(1)),
            rewind_frames_target: AtomicU32::new(cfg.rewind_frames),
            rewind_state_bytes: AtomicUsize::new(0),
            rewind_history_secs_bits: AtomicU32::new(0),
            rewind_buffer_full: AtomicBool::new(false),
            ff_pitch_preserved: AtomicBool::new(cfg.ff_pitch_preserved),
            core_message: Mutex::new(None),
            core_message_version: AtomicU64::new(0),
            language: AtomicU8::new(crate::lang::from_tag(&cfg.language)),
            shutdown_requested: AtomicBool::new(false),
            core_loop_done: AtomicBool::new(false),
            temp_rom_path: Mutex::new(None),
            base_width: AtomicU32::new(0),
            base_height: AtomicU32::new(0),
            max_width: AtomicU32::new(0),
            max_height: AtomicU32::new(0),
            aspect_ratio_bits: AtomicU32::new(0),
            game_fps_bits: AtomicU64::new(0),
            game_sample_rate_bits: AtomicU64::new(0),
            hw: HwState::default(),
        }
    }

    pub fn fire_keyboard_event(
        &self,
        down: bool,
        keycode: u32,
        character: u32,
        modifiers: u16,
    ) -> bool {
        let Ok(guard) = self.keyboard_cb.lock() else {
            return false;
        };
        let Some(cb) = guard.as_ref() else {
            return false;
        };
        // SAFETY: cb was registered by the core via SET_KEYBOARD_CALLBACK.
        unsafe { cb(down, keycode, character, modifiers) };
        true
    }

    pub fn fire_hw_context_reset(&self) -> bool {
        crate::hw::finish_setup(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn new_uses_worker_config() {
        let cfg = crate::worker::WorkerConfig::for_introspect(
            PathBuf::from("/tmp/retro-sys"),
            PathBuf::from("/tmp/retro-state"),
        );
        let logs = LogBuffer::new(8, std::env::temp_dir().join("retro-shared-state-test.log"));
        let state = SharedState::new(&cfg, logs, true, true);
        assert!(state.active.load(Ordering::Relaxed));
        assert!(state.needs_mouse.load(Ordering::Relaxed));
        assert_eq!(state.save_limit.load(Ordering::Relaxed), 0);
        assert_eq!(state.state_dir, PathBuf::from("/tmp/retro-state"));
        assert_eq!(state.save_dir, PathBuf::from("/tmp/retro-state"));
        assert_eq!(state.system_dir, PathBuf::from("/tmp/retro-sys"));
    }
}
