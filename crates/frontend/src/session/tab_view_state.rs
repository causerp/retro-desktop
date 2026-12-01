//! Per-session UI-view state: which console / player is selected in
//! the settings tabs, keyed by session id.

use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct TabViewState {
    pub input_tab_console: HashMap<u64, String>,
    pub input_tab_player: HashMap<u64, u8>,
}

impl TabViewState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn retain(&mut self, live: &HashSet<u64>) {
        self.input_tab_console.retain(|id, _| live.contains(id));
        self.input_tab_player.retain(|id, _| live.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retain_drops_dead_sessions() {
        let mut s = TabViewState::new();
        s.input_tab_console.insert(1, "genesis".into());
        s.input_tab_console.insert(2, "snes".into());
        s.input_tab_player.insert(1, 0);
        s.input_tab_player.insert(2, 1);

        let live: HashSet<u64> = [2u64].into_iter().collect();
        s.retain(&live);

        assert!(!s.input_tab_console.contains_key(&1));
        assert!(s.input_tab_console.contains_key(&2));
        assert!(!s.input_tab_player.contains_key(&1));
        assert!(s.input_tab_player.contains_key(&2));
    }
}
