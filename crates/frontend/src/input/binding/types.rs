//! Type surface for the binding list: kinds, rows, deltas, capture
//! targets, and the per-row binding cap.

use app_config::KeyCombo;

pub enum BindingKind {
    Shortcut,
    Pad,
}

pub struct BindingRow {
    pub id: String,
    pub label: String,
    pub keys: Vec<KeyCombo>,
    pub buttons: Vec<String>,
    pub default_keys: Vec<KeyCombo>,
    pub default_buttons: Vec<String>,
    pub conflict: Option<String>,
}

impl BindingRow {
    pub fn has_changes(&self) -> bool {
        self.keys != self.default_keys || self.buttons != self.default_buttons
    }
}

pub enum BindingChange {
    Changed {
        index: usize,
        keys: Option<Vec<KeyCombo>>,
        buttons: Option<Vec<String>>,
    },
    Reset {
        index: usize,
    },
}

#[derive(Clone, Copy)]
pub enum CaptureTarget {
    Shortcut { row_index: usize },
    PadAppend { row_index: usize },
}

impl CaptureTarget {
    pub fn row_index(self) -> usize {
        match self {
            CaptureTarget::Shortcut { row_index } => row_index,
            CaptureTarget::PadAppend { row_index } => row_index,
        }
    }

    pub fn is_shortcut(self) -> bool {
        matches!(self, CaptureTarget::Shortcut { .. })
    }

    pub fn accepts_buttons(self) -> bool {
        matches!(self, CaptureTarget::PadAppend { .. })
    }
}

/// Max bindings (keys + gamepad) per row. Gates the `+` button;
/// existing bindings are never truncated.
pub const MAX_BINDINGS_PER_ROW: usize = 5;
