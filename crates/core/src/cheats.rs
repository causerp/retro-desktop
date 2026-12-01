//! Queued cheat commands for the worker core loop.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueuedCheat {
    Reset,
    Set {
        index: u32,
        enabled: bool,
        code: String,
    },
}
