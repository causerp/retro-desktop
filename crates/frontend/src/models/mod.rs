//! Model layer: cheap per-frame descriptions of what a UI should
//! render. Each model's `build()` takes shared `Runtime`/session data
//! and returns data; the UI maps it onto its own widget tree and
//! dispatches commands through `SessionApi`. No ui.

pub mod menu_items;
