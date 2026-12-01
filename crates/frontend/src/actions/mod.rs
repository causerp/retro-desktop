//! Shared action functions: config writes and worker IPC that every
//! UI needs. One submodule per domain. Each function takes explicit
//! parameters (`&mut AppConfig`, `&Path`, `&SessionApi`,
//! `session_id: u64`); no `&self` receiver, no `AppUi` type, no
//! `egui` imports.

pub mod audio;
pub mod core_management;
pub mod navigation;
pub mod options;
pub mod shortcuts;
