//! Firefox-style hover-freeze state.

pub(crate) struct TabBarState {
    pub(super) committed_count: usize,
    pub(super) scroll_x: f32,
    pub(super) last_active_id: u64,
    pub(super) last_active_idx: Option<usize>,
    pub(super) wheel_accum: f32,
}

impl TabBarState {
    pub(crate) fn new() -> Self {
        Self {
            committed_count: 0,
            scroll_x: 0.0,
            last_active_id: 0,
            last_active_idx: None,
            wheel_accum: 0.0,
        }
    }

    pub(super) fn sync(&mut self, current_count: usize, is_hovering: bool, settle_on_blank: bool) {
        if !is_hovering || current_count > self.committed_count || settle_on_blank {
            self.committed_count = current_count;
        }
    }

    pub(super) fn layout_count(&self, actual: usize) -> usize {
        self.committed_count.max(actual)
    }
}
