//! IPC protocol and shared-memory layout.

mod hw;
mod shm;
mod wire;

pub use hw::HwHandle;
pub use shm::{FrameReader, FrameWriter, VideoHeader, HEADER_SIZE, MAX_PIXELS, SHM_SIZE};
pub use wire::{
    read_msg, write_msg, CheatCode, ControlMsg, CoreOptionValues, DiskImage, KeyboardEvent,
    MouseInput, MultiExtract, ParentMsg, WireCoreCategory, WireCoreOption, WireCoreOptionValue,
    WireCoreOptions, WorkerMsg,
};

#[cfg(test)]
mod tests;
