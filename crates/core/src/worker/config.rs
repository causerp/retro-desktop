//! Worker launch configuration.
//!
//! One struct carries every setting that affects a spawned worker. The
//! parent builds it from `AppConfig` and applies it as environment
//! variables; the worker rebuilds it from those variables. Keeping the
//! field list in one place lets persistent settings update the spawn
//! defaults as well as the live worker.

use crate::ipc::ControlMsg;
use app_config::settings::save_states::{
    DEFAULT_REWIND_BUFFER_MB, DEFAULT_REWIND_FRAMES, DEFAULT_REWIND_GRANULARITY,
    DEFAULT_SAVE_LIMIT, MAX_SAVE_LIMIT,
};
use app_config::AppPaths;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WorkerConfig {
    pub log_level: String,
    pub audio_frames: usize,
    pub hq_resampler: bool,
    pub save_dir: PathBuf,
    pub state_dir: PathBuf,
    pub system_dir: PathBuf,
    pub save_limit: u32,
    pub core_compresses_saves: bool,
    pub rewind_frames: u32,
    pub rewind_granularity: u32,
    pub rewind_buffer_mb: u32,
    pub fast_forward_ratio: f32,
    pub speed: f32,
    pub audio_effects_muted: bool,
    pub ff_pitch_preserved: bool,
    pub language: String,
}

impl WorkerConfig {
    /// Defaults used when a worker is launched without an explicit
    /// serialized config (for example `--worker CORE` by hand).
    pub fn defaults(paths: &AppPaths) -> Self {
        Self {
            log_level: "info".to_string(),
            audio_frames: 16_384,
            hq_resampler: false,
            save_dir: paths.saves_dir(),
            state_dir: paths.states_dir(),
            system_dir: paths.system_dir(),
            save_limit: DEFAULT_SAVE_LIMIT,
            core_compresses_saves: false,
            rewind_frames: DEFAULT_REWIND_FRAMES,
            rewind_granularity: DEFAULT_REWIND_GRANULARITY,
            rewind_buffer_mb: DEFAULT_REWIND_BUFFER_MB,
            fast_forward_ratio: 2.0,
            speed: 1.0,
            audio_effects_muted: false,
            ff_pitch_preserved: true,
            language: String::new(),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("serialize WorkerConfig")
    }

    pub fn from_json(json: &str) -> Option<Self> {
        serde_json::from_str(json).ok()
    }

    /// Configuration for the `--introspect-core` subprocess.
    pub fn for_introspect(system_dir: PathBuf, save_dir: PathBuf) -> Self {
        Self {
            log_level: "warn".to_string(),
            audio_frames: 16_384,
            hq_resampler: false,
            state_dir: save_dir.clone(),
            save_dir,
            system_dir,
            save_limit: 0,
            core_compresses_saves: false,
            rewind_frames: DEFAULT_REWIND_FRAMES,
            rewind_granularity: DEFAULT_REWIND_GRANULARITY,
            rewind_buffer_mb: DEFAULT_REWIND_BUFFER_MB,
            fast_forward_ratio: 2.0,
            speed: 1.0,
            audio_effects_muted: false,
            ff_pitch_preserved: false,
            language: String::new(),
        }
    }

    /// Fold a persistent control message into the spawn defaults.
    ///
    /// Transient commands (fast-forward while held, rewind while held)
    /// return `false`: they must not leak into the next worker.
    pub fn apply_control(&mut self, msg: &ControlMsg) -> bool {
        match msg {
            ControlMsg::SetSaveLimit { limit } => {
                self.save_limit = (*limit).min(MAX_SAVE_LIMIT);
            }
            ControlMsg::SetRewindFrames { frames } => self.rewind_frames = *frames,
            ControlMsg::SetRewindGranularity { granularity } => {
                self.rewind_granularity = (*granularity).max(1);
            }
            ControlMsg::SetFastForwardRatio { ratio } => {
                if ratio.is_finite() && *ratio > 0.0 {
                    self.fast_forward_ratio = *ratio;
                }
            }
            ControlMsg::SetSpeed { multiplier } => {
                if multiplier.is_finite() && *multiplier > 0.0 {
                    self.speed = multiplier.clamp(
                        app_config::settings::emulation::SPEED_MIN,
                        app_config::settings::emulation::SPEED_MAX,
                    );
                }
            }
            ControlMsg::SetAudioEffectsMuted { muted } => self.audio_effects_muted = *muted,
            ControlMsg::SetFfPitchPreserved { preserved } => self.ff_pitch_preserved = *preserved,
            ControlMsg::SetHqResampler { enabled } => self.hq_resampler = *enabled,
            ControlMsg::SetLanguage { tag } => self.language.clone_from(tag),
            _ => return false,
        }
        true
    }

    pub fn core_compresses_saves_for(mut self, core_path: &Path) -> Self {
        self.core_compresses_saves = app_config::CoreInfo::lookup_path(core_path)
            .map(|info| info.core_compresses_saves)
            .unwrap_or(false);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> WorkerConfig {
        let mut cfg = WorkerConfig::defaults(&AppPaths::resolve());
        cfg.save_limit = 7;
        cfg.rewind_frames = 120;
        cfg.fast_forward_ratio = 3.5;
        cfg.audio_effects_muted = true;
        cfg.save_dir = PathBuf::from("/env/saves");
        cfg.state_dir = PathBuf::from("/env/states");
        cfg.system_dir = PathBuf::from("/env/system");
        cfg
    }

    #[test]
    fn defaults_use_paths_and_built_in_values() {
        let cfg = config();
        assert_eq!(cfg.save_limit, 7);
        assert_eq!(cfg.rewind_frames, 120);
        assert!((cfg.fast_forward_ratio - 3.5).abs() < 1e-6);
        assert!(cfg.audio_effects_muted);
        assert!(cfg.ff_pitch_preserved);
        assert_eq!(cfg.save_dir, PathBuf::from("/env/saves"));
        assert_eq!(cfg.state_dir, PathBuf::from("/env/states"));
        assert_eq!(cfg.system_dir, PathBuf::from("/env/system"));
    }

    #[test]
    fn json_round_trip_preserves_fields() {
        let cfg = config();
        let back = WorkerConfig::from_json(&cfg.to_json()).unwrap();
        assert_eq!(back.save_limit, cfg.save_limit);
        assert_eq!(back.rewind_frames, cfg.rewind_frames);
        assert_eq!(back.save_dir, cfg.save_dir);
        assert_eq!(back.language, cfg.language);
    }

    #[test]
    fn apply_control_updates_persistent_settings_only() {
        let mut cfg = config();
        assert!(cfg.apply_control(&ControlMsg::SetSaveLimit { limit: 12 }));
        assert_eq!(cfg.save_limit, 12);

        assert!(cfg.apply_control(&ControlMsg::SetRewindGranularity { granularity: 0 }));
        assert_eq!(cfg.rewind_granularity, 1);

        assert!(cfg.apply_control(&ControlMsg::SetSpeed { multiplier: 99.0 }));
        assert!(cfg.speed <= app_config::settings::emulation::SPEED_MAX);

        assert!(!cfg.apply_control(&ControlMsg::SetFastForward { enabled: true }));
        assert!(!cfg.apply_control(&ControlMsg::SetRewind { active: true }));
        assert!(!cfg.apply_control(&ControlMsg::SetPaused { paused: true }));
    }

    #[test]
    fn introspect_config_has_zero_save_limit() {
        let cfg =
            WorkerConfig::for_introspect(PathBuf::from("/tmp/sys"), PathBuf::from("/tmp/save"));
        assert_eq!(cfg.save_limit, 0);
        assert_eq!(cfg.state_dir, PathBuf::from("/tmp/save"));
    }
}
