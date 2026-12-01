//! Application-level window state not tracked by eframe's own persistence.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WindowSettings {
    #[serde(default)]
    pub gameplay_fullscreen: bool,
}
