//! Types for save-state requests and results.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveRequestKind {
    Save,
    Load,
}

#[derive(Debug, Clone)]
pub struct SaveRequest {
    pub kind: SaveRequestKind,
    pub name: String,
    /// Save only: destination JSON group. `None` = general.
    pub group_id: Option<String>,
    pub group_name: Option<String>,
    /// Load only: exact file to load. `None` = latest quicksave.
    pub file: Option<String>,
    pub retries: u32,
    pub screenshot_retries: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, bincode_next::Encode, bincode_next::Decode)]
pub struct SaveStateResult {
    pub file: Option<String>,
    pub ok: bool,
    pub error: Option<String>,
    /// Set when the state was written by a different core. The state is
    /// still loaded; the UI decides how visible to make this.
    pub warning: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, bincode_next::Encode, bincode_next::Decode)]
pub struct SaveGroupInfo {
    pub id: String,
    pub name: String,
}

/// One card in the load/save OSD grid.
#[derive(Clone, Debug, PartialEq, Eq, bincode_next::Encode, bincode_next::Decode)]
pub struct SaveCard {
    pub file: String,
    pub group_id: String,
    pub group_name: String,
    pub name: String,
    pub timestamp: String,
    pub core_name: String,
    pub core_version: String,
    /// True when the state's core name equals the running core's name.
    pub core_matches: bool,
    /// True when both core name and version match.
    pub version_matches: bool,
    pub pinned: bool,
    pub screenshot_png: Option<Vec<u8>>,
}

/// Defensive cap on `retro_serialize_size()`.
pub const MAX_SERIALIZE_SIZE: usize = 64 * 1024 * 1024;

/// Retries while `retro_serialize_size()` returns 0. ~1s at 60fps.
pub const INIT_RETRY_LIMIT: u32 = 60;
