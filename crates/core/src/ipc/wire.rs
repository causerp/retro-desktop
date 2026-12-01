//! Wire protocol: length-prefixed bincode messages over the worker's
//! stdin/stdout. Workers and parents run the same binary; do not
//! cross-version the encoding.

use crate::savestate::{SaveCard, SaveGroupInfo, SaveStateResult};
use bincode_next::{Decode, Encode};
use std::io::{self, Read, Write};

pub type CoreOptionValues = Vec<(String, String)>;

#[derive(Debug, Clone, Encode, Decode, PartialEq, Eq)]
pub struct DiskImage {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, Encode, Decode)]
pub struct CheatCode {
    pub index: u32,
    pub enabled: bool,
    pub code: String,
}

#[derive(Debug, Clone, Encode, Decode)]
pub struct WireCoreOptionValue {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Encode, Decode)]
pub struct WireCoreOption {
    pub key: String,
    pub desc: String,
    pub info: String,
    pub default_value: String,
    pub values: Vec<WireCoreOptionValue>,
    pub category: Option<String>,
}

#[derive(Debug, Clone, Encode, Decode)]
pub struct WireCoreCategory {
    pub key: String,
    pub desc: String,
}

#[derive(Debug, Clone, Encode, Decode)]
pub struct WireCoreOptions {
    pub categories: Vec<WireCoreCategory>,
    pub options: Vec<WireCoreOption>,
}

/// Multi-file archive extraction plan. Used by CD-class consoles whose
/// archives legitimately contain multiple files (`.cue` + `.bin` tracks
/// for PSX / Saturn / Sega CD). The picker builds this from the archive
/// contents; the worker extracts every member to a temp dir and loads
/// `primary`.
#[derive(Debug, Clone, Encode, Decode, PartialEq, Eq)]
pub struct MultiExtract {
    pub primary: String,
    pub members: Vec<String>,
}

#[derive(Debug, Clone, Copy, Encode, Decode)]
pub struct MouseInput {
    pub dx: i32,
    pub dy: i32,
    pub buttons: u8,
}

#[derive(Debug, Clone, Copy, Encode, Decode)]
pub struct KeyboardEvent {
    pub keycode: u32,
    pub character: u32,
    pub modifiers: u16,
    pub pressed: bool,
}

/// One parent-to-worker message. Each frame sends at most one payload,
/// so a sum type keeps impossible combinations out of the wire layer.
#[derive(Debug, Encode, Decode)]
pub enum ParentMsg {
    Input([u32; 4]),
    Mouse(MouseInput),
    Keyboard(Vec<KeyboardEvent>),
    Control(ControlMsg),
}

impl ParentMsg {
    pub fn input(ports: [u32; 4]) -> Self {
        Self::Input(ports)
    }

    pub fn mouse(input: MouseInput) -> Self {
        Self::Mouse(input)
    }

    pub fn keyboard(events: Vec<KeyboardEvent>) -> Self {
        Self::Keyboard(events)
    }

    pub fn control(msg: ControlMsg) -> Self {
        Self::Control(msg)
    }
}

#[derive(Debug, Encode, Decode)]
pub enum ControlMsg {
    LoadGame {
        path: String,
        core_options: CoreOptionValues,
        console: Option<String>,
        multi_extract: Option<MultiExtract>,
        cheats: Vec<CheatCode>,
    },
    LoadStandalone {
        core_stem: String,
    },
    UnloadGame,
    Reset,
    SetPaused {
        paused: bool,
    },
    SetCoreOptions {
        values: CoreOptionValues,
    },
    SetLanguage {
        tag: String,
    },
    Shutdown,
    ForceCrash,
    SaveState {
        name: String,
        group_id: Option<String>,
        group_name: Option<String>,
        file: Option<String>,
    },
    LoadState {
        file: Option<String>,
    },
    ListSaves,
    RenameSave {
        file: String,
        name: String,
    },
    SetSavePinned {
        file: String,
        pinned: bool,
    },
    CreateGroup {
        id: String,
        name: String,
    },
    RenameGroup {
        id: String,
        name: String,
    },
    DeleteGroup {
        id: String,
    },
    MoveSave {
        file: String,
        group_id: String,
        group_name: String,
    },
    DeleteSave {
        file: String,
    },
    SetFastForward {
        enabled: bool,
    },
    SetFastForwardRatio {
        ratio: f32,
    },
    SetSpeed {
        multiplier: f32,
    },
    SetRewind {
        active: bool,
    },
    SetRewindFrames {
        frames: u32,
    },
    SetRewindGranularity {
        granularity: u32,
    },
    SetSaveLimit {
        limit: u32,
    },
    SetAudioEffectsMuted {
        muted: bool,
    },
    SetFfPitchPreserved {
        preserved: bool,
    },
    SetHqResampler {
        enabled: bool,
    },
    SetCheat {
        index: u32,
        enabled: bool,
        code: String,
    },
    ResetCheats,
    SaveScreenshot,
    SaveResume {
        path: String,
    },
    LoadResume {
        path: String,
    },
    ListDisks {
        dirs: Vec<String>,
        files: Vec<String>,
    },
    ChangeDisk {
        index: u32,
    },
    ChangeDiskPath {
        path: String,
    },
}

impl ControlMsg {
    pub fn label(&self) -> &'static str {
        match self {
            ControlMsg::LoadGame { .. } => "LoadGame",
            ControlMsg::LoadStandalone { .. } => "LoadStandalone",
            ControlMsg::UnloadGame => "UnloadGame",
            ControlMsg::Reset => "Reset",
            ControlMsg::SetPaused { .. } => "SetPaused",
            ControlMsg::SetCoreOptions { .. } => "SetCoreOptions",
            ControlMsg::SetLanguage { .. } => "SetLanguage",
            ControlMsg::Shutdown => "Shutdown",
            ControlMsg::ForceCrash => "ForceCrash",
            ControlMsg::SaveState { .. } => "SaveState",
            ControlMsg::LoadState { .. } => "LoadState",
            ControlMsg::ListSaves => "ListSaves",
            ControlMsg::RenameSave { .. } => "RenameSave",
            ControlMsg::SetSavePinned { .. } => "SetSavePinned",
            ControlMsg::CreateGroup { .. } => "CreateGroup",
            ControlMsg::RenameGroup { .. } => "RenameGroup",
            ControlMsg::DeleteGroup { .. } => "DeleteGroup",
            ControlMsg::MoveSave { .. } => "MoveSave",
            ControlMsg::DeleteSave { .. } => "DeleteSave",
            ControlMsg::SetFastForward { .. } => "SetFastForward",
            ControlMsg::SetFastForwardRatio { .. } => "SetFastForwardRatio",
            ControlMsg::SetSpeed { .. } => "SetSpeed",
            ControlMsg::SetRewind { .. } => "SetRewind",
            ControlMsg::SetRewindFrames { .. } => "SetRewindFrames",
            ControlMsg::SetRewindGranularity { .. } => "SetRewindGranularity",
            ControlMsg::SetSaveLimit { .. } => "SetSaveLimit",
            ControlMsg::SetAudioEffectsMuted { .. } => "SetAudioEffectsMuted",
            ControlMsg::SetFfPitchPreserved { .. } => "SetFfPitchPreserved",
            ControlMsg::SetHqResampler { .. } => "SetHqResampler",
            ControlMsg::SetCheat { .. } => "SetCheat",
            ControlMsg::ResetCheats => "ResetCheats",
            ControlMsg::SaveScreenshot => "SaveScreenshot",
            ControlMsg::SaveResume { .. } => "SaveResume",
            ControlMsg::LoadResume { .. } => "LoadResume",
            ControlMsg::ListDisks { .. } => "ListDisks",
            ControlMsg::ChangeDisk { .. } => "ChangeDisk",
            ControlMsg::ChangeDiskPath { .. } => "ChangeDiskPath",
        }
    }
}

#[derive(Debug, Encode, Decode)]
pub enum WorkerMsg {
    ShmReady {
        path: String,
        size: u64,
    },
    GameLoaded {
        fps: f64,
        sample_rate: f64,
        base_width: u32,
        base_height: u32,
        aspect_ratio: f32,
    },
    AvInfoChanged {
        fps: f64,
        sample_rate: f64,
        base_width: u32,
        base_height: u32,
        aspect_ratio: f32,
    },
    CoreOptions {
        data: WireCoreOptions,
    },
    CoreMessage {
        text: String,
        duration_ms: u32,
        priority: u32,
        target: u8,
        msg_type: u8,
        level: u8,
        progress: i8,
    },
    Error {
        msg: String,
    },
    Stopped,
    HwReady {
        handle: crate::HwHandle,
        size: [u32; 2],
        format: u32,
    },
    HwFrame {
        handle: crate::HwHandle,
        size: [u32; 2],
    },
    HwClosed,
    FrameReady,
    SaveStateDone {
        result: SaveStateResult,
    },
    LoadStateDone {
        result: SaveStateResult,
    },
    SaveList {
        cards: Vec<SaveCard>,
        groups: Vec<SaveGroupInfo>,
        error: Option<String>,
    },
    DiskList {
        images: Vec<DiskImage>,
        current: u32,
        error: Option<String>,
    },
}

pub fn write_msg<W: Write, T: Encode>(w: &mut W, msg: &T) -> io::Result<()> {
    let encoded = bincode_next::encode_to_vec(msg, bincode_next::config::standard())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let len = encoded.len() as u32;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(&encoded)?;
    w.flush()
}

pub fn read_msg<R: Read, T: Decode<()>>(r: &mut R) -> io::Result<T> {
    let mut len_buf = [0u8; 4];
    r.read_exact(&mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > 64 * 1024 * 1024 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "msg too large"));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    let (msg, _) = bincode_next::decode_from_slice(&buf, bincode_next::config::standard())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(msg)
}
