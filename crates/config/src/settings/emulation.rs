//! Emulation behavior not tied to a specific core.

use crate::settings::default_true;
use serde::{Deserialize, Serialize};

pub const SPEED_MIN: f32 = 0.1;
pub const SPEED_MAX: f32 = 4.0;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct EmulationSettings {
    /// Pause when the main game window loses focus to any window.
    #[serde(default)]
    pub pause_on_focus_loss: bool,
    /// Resume automatically when returning to a tab that was
    /// auto-paused by the tab switch.
    #[serde(default = "default_true")]
    pub auto_resume_on_tab_switch: bool,
    #[serde(default)]
    pub audio_effects_muted: bool,
    #[serde(default = "default_ff_ratio")]
    pub fast_forward_ratio: f32,
    /// Persistent playback speed multiplier. 1.0 = normal. Applied on
    /// top of the fast-forward ratio when FF is held. Rewind ignores
    /// it (rewind has its own tick rate).
    #[serde(default = "default_speed")]
    pub speed: f32,
    /// Interval for hidden tab resume-state saves. 0 disables periodic saves.
    #[serde(default = "default_resume_autosave")]
    pub resume_autosave_secs: u32,
}

fn default_ff_ratio() -> f32 {
    2.0
}

fn default_speed() -> f32 {
    1.0
}

fn default_resume_autosave() -> u32 {
    0
}

impl EmulationSettings {
    /// 0 means off. Any enabled interval below one minute is clamped so
    /// a hand-edited config cannot cause per-second resume-state writes.
    pub fn normalize(&mut self) {
        if self.resume_autosave_secs != 0 {
            self.resume_autosave_secs = self.resume_autosave_secs.max(60);
        }
    }
}

impl Default for EmulationSettings {
    fn default() -> Self {
        Self {
            pause_on_focus_loss: false,
            auto_resume_on_tab_switch: false,
            audio_effects_muted: false,
            fast_forward_ratio: default_ff_ratio(),
            speed: default_speed(),
            resume_autosave_secs: default_resume_autosave(),
        }
    }
}

impl EmulationSettings {
    /// Clamp a possibly-hand-edited `speed` to a safe range.
    /// Non-finite falls back to 1.0 (normal speed).
    pub fn effective_speed(&self) -> f32 {
        if !self.speed.is_finite() {
            return 1.0;
        }
        self.speed.clamp(SPEED_MIN, SPEED_MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::EmulationSettings;

    #[test]
    fn resume_autosave_clamps_enabled_intervals() {
        assert_eq!(EmulationSettings::default().resume_autosave_secs, 0);
        let mut e = EmulationSettings {
            resume_autosave_secs: 1,
            ..Default::default()
        };
        e.normalize();
        assert_eq!(e.resume_autosave_secs, 60);

        e.resume_autosave_secs = 120;
        e.normalize();
        assert_eq!(e.resume_autosave_secs, 120);

        e.resume_autosave_secs = 0;
        e.normalize();
        assert_eq!(e.resume_autosave_secs, 0);
    }
}
