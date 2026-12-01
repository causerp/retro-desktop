//! Settings model types shared by every UI adapter. Rendering — the
//! row widgets, the info panel, the nav strip — lives in the UI crate.

pub mod core_options_apply;
pub mod core_options_nav;
pub mod input_apply;
pub mod profile_dialog;
pub mod section_info;
pub mod types;

pub use core_options_nav::CoreOptionsNav;
pub use section_info::section_info;
pub use types::{CoreSettingsScope, OptionMeta};
