//! Classic menu bar configuration.
//!
//! The menu bar and the tab strip are mutually exclusive; every UI
//! toggle enforces "exactly one of the two is on". The hamburger button is orthogonal: it is always present, but
//! never on the menu bar itself. See `docs/agents/05-ui.md` §5.6.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MenuBarSettings {
    #[serde(default = "crate::settings::default_true")]
    pub enabled: bool,
}

impl Default for MenuBarSettings {
    fn default() -> Self {
        Self { enabled: true }
    }
}
