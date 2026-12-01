//! Firefox-style tab bar configuration.
//!
//! The tab strip and the classic menu bar are independent preferences.
//! Both can be enabled at once; the tab strip takes the top slot and
//! the menu bar renders directly below it. See `docs/agents/05-ui.md`
//! §5.6.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct TabBarSettings {
    #[serde(default)]
    pub enabled: bool,
}
