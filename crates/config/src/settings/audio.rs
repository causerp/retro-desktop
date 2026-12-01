//! Audio settings not covered by `GlobalSettings::audio_latency`.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AudioSettings {
    /// Use the high-quality sinc resampler for rate conversion between
    /// the emulated console and the audio device. When disabled, the
    /// frontend falls back to linear interpolation. Disabled by default;
    /// enable only if the sinc path is preferred on the user's hardware.
    #[serde(default = "default_hq_resampler")]
    pub hq_resampler: bool,
    /// Use WSOLA time-stretching to keep audio at its normal pitch
    /// while fast-forwarding. When disabled, fast-forward pitch rises
    /// with the playback speed (classic tape-recorder effect). Enabled
    /// by default.
    #[serde(default = "crate::settings::default_true")]
    pub ff_pitch_preserved: bool,
}

fn default_hq_resampler() -> bool {
    false
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            hq_resampler: false,
            ff_pitch_preserved: true,
        }
    }
}
