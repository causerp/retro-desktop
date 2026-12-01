//! Tab cycling.

use crate::session::{SessionApi, SessionView};
use std::sync::Arc;

/// Send a `SwitchTo` for the tab `direction` steps from `active_id`
/// (wraps around). No-op with fewer than two tabs.
pub fn cycle_tab(sessions: &[Arc<SessionView>], active_id: u64, api: &SessionApi, direction: i32) {
    if sessions.len() < 2 {
        return;
    }
    let active_idx = sessions.iter().position(|s| s.id == active_id).unwrap_or(0);
    let len = sessions.len() as i32;
    let next_idx = ((active_idx as i32 + direction).rem_euclid(len)) as usize;
    let next_id = sessions[next_idx].id;
    api.switch_to(next_id);
}
