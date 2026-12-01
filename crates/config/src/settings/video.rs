//! Video viewport, aspect ratio, and hardware rendering.

use crate::settings::default_true;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VideoSettings {
    /// `"core"` uses the core's reported display aspect; `"4:3"` /
    /// `"16:9"` force TV aspect; `"square"` = raw pixel aspect;
    /// `"stretch"` fills without integer snapping.
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: String,

    /// Honor `aspect_ratio`. When false, uses raw pixel aspect for
    /// Core/4:3/16:9/Square, or distorts for Stretch.
    #[serde(default = "default_true")]
    pub keep_aspect: bool,

    /// Snap non-stretch scaling to whole vertical multiples of the
    /// core's frame height. Off allows fractional scaling to fill one
    /// axis and letterbox only the other.
    #[serde(default = "default_true")]
    pub integer_scale: bool,

    /// `"auto"` = platform default (Vulkan on Linux, D3D12 on
    /// Windows; Wine is glow, HW refused). `"disabled"` forces the
    /// SW SHM path. `"vulkan"` / `"d3d12"` / `"d3d11"` request a
    /// specific backend. Inert until §15 Phase 2.
    #[serde(default = "default_hw_render")]
    pub hw_render: String,

    /// `true` (default): a HW core on an unavailable backend renders
    /// in software rather than failing to load. `false` surfaces the
    /// failure explicitly. Inert until §15 Phase 2.
    #[serde(default = "default_true")]
    pub hw_fallback_to_software: bool,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            aspect_ratio: default_aspect_ratio(),
            keep_aspect: true,
            integer_scale: false,
            hw_render: default_hw_render(),
            hw_fallback_to_software: true,
        }
    }
}

fn default_aspect_ratio() -> String {
    "square".to_string()
}

fn default_hw_render() -> String {
    "auto".to_string()
}
