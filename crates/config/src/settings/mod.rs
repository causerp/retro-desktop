//! Per-section config structs.

pub mod audio;
pub mod core_management;
pub mod emulation;
pub mod global;
pub mod input;
pub mod library;
pub mod logging;
pub mod menu_bar;
pub mod paths;
pub mod save_states;
pub mod shortcuts;
pub mod tab_bar;
pub mod ui;
pub mod video;
pub mod window;

pub use audio::AudioSettings;
pub use core_management::CoreManagementSettings;
pub use emulation::EmulationSettings;
pub use global::GlobalSettings;
pub use input::{ConsoleInput, InputSettings, KeyBinding, PlayerOverrides, UserPad};
pub use library::LibrarySettings;
pub use logging::LoggingSettings;
pub use menu_bar::MenuBarSettings;
pub use paths::PathsSettings;
pub use save_states::SaveStatesSettings;
pub use shortcuts::{KeyCombo, ShortcutsSettings};
pub use tab_bar::TabBarSettings;
pub use ui::{UiSettings, WindowGeometry};
pub use video::VideoSettings;
pub use window::WindowSettings;

pub(crate) fn default_true() -> bool {
    true
}
