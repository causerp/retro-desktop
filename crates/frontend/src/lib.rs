//! UI-agnostic application logic: startup, core introspection cache,
//! session view types, library cache, settings model types, and menu
//! item catalogue. Depends only on `config`, `core`, `ipc`; no ui.

pub mod actions;
pub mod app;
pub mod bootstrap;
pub mod core_cache;
pub mod core_scan;
pub use gilrs;
pub mod input;
pub mod library;
pub mod models;
pub mod runtime;
pub mod session;
pub mod settings;
pub mod types;

pub use core_scan::CoreCacheEntry;
pub use runtime::{start, Runtime};

// Backend types a UI may name. Re-exported so UI crates never depend on
// `retro-core` directly; a backend move does not churn UI imports.
pub use retro_core::hw::import_dmabuf_texture;
pub use retro_core::ipc::{CheatCode, ControlMsg, HwHandle, KeyboardEvent, MultiExtract};
pub use retro_core::logs::{LogBuffer, LogEntry};
pub use retro_core::options::{CoreOption, CoreOptionValue, CoreOptions};
pub use retro_core::savestate::{SaveCard, SaveGroupInfo, SaveStateResult};
pub use retro_core::DiskImage;
pub use retro_core::{SharedState, WorkerConfig};
