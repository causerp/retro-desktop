//! Commands sent from a UI to the session dispatcher.
//!
//! UIs do not name this type; they use [`super::SessionApi`]. The
//! registry-only commands live here, everything that is a plain worker
//! mutation is the generic `Control` arm.

use retro_core::ipc::{CheatCode, ControlMsg, MultiExtract};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc;

pub(crate) enum SessionCmd {
    NewTab,
    Close {
        id: u64,
    },
    SwitchTo {
        id: u64,
    },
    LoadRom {
        id: u64,
        path: PathBuf,
        core_options: Vec<(String, String)>,
        console: Option<String>,
        multi_extract: Option<MultiExtract>,
        cheats: Vec<CheatCode>,
    },
    LoadStandalone {
        id: u64,
        core_stem: String,
    },
    CloseRom {
        id: u64,
    },
    Restart {
        id: u64,
        core_options: Vec<(String, String)>,
    },
    /// Updates the parent-side pause mirror before forwarding.
    SetPaused {
        id: u64,
        paused: bool,
    },
    /// Updates the OSD/pause mirror before forwarding.
    SetPausedInternal {
        id: u64,
        paused: bool,
    },
    /// Updates `last_cheats` before forwarding.
    SetCheat {
        id: u64,
        cheat: CheatCode,
    },
    ResetCheats {
        id: u64,
    },
    /// Applies to every session and updates future spawns.
    SetLanguage {
        tag: String,
    },
    SetEnabledCores {
        stems: HashSet<String>,
    },
    ShutdownAll {
        done: mpsc::Sender<()>,
    },
    /// Forward one worker control. `id == 0` updates spawn defaults
    /// only; persistent commands still reach `WorkerConfig`.
    Control {
        id: u64,
        msg: ControlMsg,
    },
}

#[cfg(test)]
impl SessionCmd {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            SessionCmd::NewTab => "NewTab",
            SessionCmd::Close { .. } => "Close",
            SessionCmd::SwitchTo { .. } => "SwitchTo",
            SessionCmd::LoadRom { .. } => "LoadRom",
            SessionCmd::LoadStandalone { .. } => "LoadStandalone",
            SessionCmd::CloseRom { .. } => "CloseRom",
            SessionCmd::Restart { .. } => "Restart",
            SessionCmd::SetPaused { .. } => "SetPaused",
            SessionCmd::SetPausedInternal { .. } => "SetPausedInternal",
            SessionCmd::SetCheat { .. } => "SetCheat",
            SessionCmd::ResetCheats { .. } => "ResetCheats",
            SessionCmd::SetLanguage { .. } => "SetLanguage",
            SessionCmd::SetEnabledCores { .. } => "SetEnabledCores",
            SessionCmd::ShutdownAll { .. } => "ShutdownAll",
            SessionCmd::Control { .. } => "Control",
        }
    }
}
