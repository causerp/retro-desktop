//! Save-state and rewind settings.
//!
//! `limit` caps the number of unpinned saves in the "general" group
//! (0 = unlimited). `rewind_*` controls the in-memory rewind buffer.

use serde::{Deserialize, Serialize};

pub const DEFAULT_SAVE_LIMIT: u32 = 25;
pub const MAX_SAVE_LIMIT: u32 = 100;
pub const DEFAULT_REWIND_FRAMES: u32 = 300;
pub const DEFAULT_REWIND_GRANULARITY: u32 = 1;
pub const DEFAULT_REWIND_BUFFER_MB: u32 = 48;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SaveStatesSettings {
    #[serde(default = "default_limit")]
    pub limit: u32,
    /// Target number of stored rewind captures.
    #[serde(default = "default_rewind_frames")]
    pub rewind_frames: u32,
    /// Capture every N frames. `1` = one capture per frame.
    #[serde(default = "default_rewind_granularity")]
    pub rewind_granularity: u32,
    /// Hard cap on rewind memory, in MiB.
    #[serde(default = "default_rewind_buffer_mb")]
    pub rewind_buffer_mb: u32,
}

fn default_limit() -> u32 {
    DEFAULT_SAVE_LIMIT
}

fn default_rewind_frames() -> u32 {
    DEFAULT_REWIND_FRAMES
}

fn default_rewind_granularity() -> u32 {
    DEFAULT_REWIND_GRANULARITY
}

fn default_rewind_buffer_mb() -> u32 {
    DEFAULT_REWIND_BUFFER_MB
}

impl Default for SaveStatesSettings {
    fn default() -> Self {
        Self {
            limit: DEFAULT_SAVE_LIMIT,
            rewind_frames: DEFAULT_REWIND_FRAMES,
            rewind_granularity: DEFAULT_REWIND_GRANULARITY,
            rewind_buffer_mb: DEFAULT_REWIND_BUFFER_MB,
        }
    }
}

impl SaveStatesSettings {
    pub fn effective_limit(&self) -> u32 {
        self.limit.min(MAX_SAVE_LIMIT)
    }

    pub fn effective_rewind_granularity(&self) -> u32 {
        self.rewind_granularity.max(1)
    }
}
