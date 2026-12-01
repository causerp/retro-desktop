//! egui design system: theme, fonts, icons, and Win32-aligned widgets.
//!
//! This crate is egui-specific. It depends on no other project crate so
//! the gallery example can build and run without the emulator backend,
//! audio, or a worker process:
//!
//! ```sh
//! cargo run -p retro-egui-kit --example gallery
//! ```
//!
//! Widgets keep the same public API as egui for the default path. See
//! `docs/agents/16-widgets.md` for the behaviour contract.

pub mod font;
pub mod icons;
pub mod theme;
pub mod widgets;

pub use egui_extras::install_image_loaders;
pub use font::setup_fonts;
pub use theme::{apply, bold, panel_frame_no_right, warning_color, Theme, ThemePalette};
