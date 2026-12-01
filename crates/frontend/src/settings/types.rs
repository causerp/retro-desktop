//! Shared types for the settings window. `OptionMeta` describes one
//! described row (label + description + default display). The UI
//! adapter renders an info-panel line when the row is hovered.
//! `CoreSettingsScope` selects which core-option store an edit writes.

#[derive(Clone, Debug)]
pub struct OptionMeta {
    pub label: String,
    pub description: String,
    pub default: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoreSettingsScope {
    #[default]
    Core,
}
