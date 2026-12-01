//! libretro FFI bindings, core loading, and SharedState.

pub mod audio;
pub mod bindings;
pub mod bindings_hw;
mod callbacks;
mod callbacks_hw;
pub mod cheats;
mod core;
pub mod hw;
pub mod introspect;
pub mod ipc;
pub mod lang;
pub mod logs;
pub mod options;
pub mod savestate;
mod shared_state;
pub mod video;
pub mod worker;

pub use callbacks::*;
pub use cheats::QueuedCheat;
pub use core::LibretroCore;
pub use ipc::{
    CheatCode, ControlMsg, DiskImage, HwHandle, KeyboardEvent, MultiExtract, ParentMsg, WorkerMsg,
};
pub use savestate::{SaveCard, SaveGroupInfo, SaveRequest, SaveRequestKind, SaveStateResult};
pub use shared_state::{CoreMessage, HwState, SharedState, WorkerAudio};
pub use worker::WorkerConfig;

use std::sync::OnceLock;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CoreError {
    #[error("Failed to load library: {0}")]
    LoadError(#[from] libloading::Error),
    #[error("Core missing required symbol: {0}")]
    MissingSymbol(String),
    #[error("Core is not supported by this build: {0}")]
    Unsupported(String),
}

pub(crate) static SHARED_STATE: OnceLock<std::sync::Arc<SharedState>> = OnceLock::new();
