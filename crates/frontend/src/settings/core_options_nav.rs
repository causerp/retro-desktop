//! Core Options nav state: which core is being inspected, which
//! category is open, and which cores have already been auto-scanned.
//! Not keyed by session — the settings nav has one "current core".

use std::collections::HashSet;

#[derive(Default)]
pub struct CoreOptionsNav {
    pub selected_stem: Option<String>,
    pub selected_category: Option<String>,
    pub auto_scan_fired: HashSet<String>,
    /// Last running core seen by the settings tab. When it changes, the
    /// selector follows the core that is actually running.
    pub last_running_stem: Option<String>,
}

impl CoreOptionsNav {
    pub fn new() -> Self {
        Self::default()
    }
}
