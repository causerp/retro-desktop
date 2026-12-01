//! App-wide knobs (language, theme, audio, etc).

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GlobalSettings {
    pub language: String,
    pub theme: String,
    /// `None`/empty means use the main theme for the OSD.
    #[serde(default)]
    pub osd_theme: Option<String>,
    pub fullscreen: bool,
    #[serde(default = "default_latency")]
    pub audio_latency: String,
    pub video_filter: String,
    /// GPU shader selected independently of texture sampling.
    #[serde(default = "default_video_shader")]
    pub video_shader: String,
    #[serde(default)]
    pub last_rom_dir: Option<String>,
}

fn default_latency() -> String {
    "medium".to_string()
}

fn default_video_shader() -> String {
    "2xsai".to_string()
}
