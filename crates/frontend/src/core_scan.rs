//! Types shared between the UI (displays cached core options) and the
//! introspection cache (owns the subprocess and disk persistence).
//! In-memory only; disk persistence is `crate::core_cache`.

use retro_core::introspect::IntrospectOutput;

/// One core's cached state, as seen by the UI.
#[derive(Debug, Clone)]
pub enum CoreCacheEntry {
    /// No probe has been attempted yet. Should not appear after startup
    /// completes, but kept for safety.
    NotScanned,
    /// Probe or introspection is currently in progress.
    Scanning,
    /// Full introspection completed: categories and options populated.
    Ok(IntrospectOutput),
    /// Probe or introspection failed. Shown in the Core Options panel
    /// as a `(failed)` badge with a tooltip.
    Failed(String),
}
