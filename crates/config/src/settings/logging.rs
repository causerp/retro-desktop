//! Logging configuration.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct LoggingSettings {
    #[serde(default)]
    pub save_to_disk: bool,
    #[serde(default = "default_log_max")]
    pub max_entries: usize,
    #[serde(default = "default_log_path")]
    pub path: String,
    #[serde(default = "default_log_level")]
    pub level: String,
}

impl Default for LoggingSettings {
    fn default() -> Self {
        Self {
            save_to_disk: false,
            max_entries: default_log_max(),
            path: default_log_path(),
            level: default_log_level(),
        }
    }
}

fn default_log_max() -> usize {
    5000
}

fn default_log_path() -> String {
    "logs/retro.log".to_string()
}

fn default_log_level() -> String {
    "info".to_string()
}
