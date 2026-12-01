//! Keyboard shortcut configuration.

use crate::settings::default_true;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct KeyCombo {
    /// `egui::Key::name()` value, e.g. "F11", "T", "ArrowUp", "Comma".
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

impl KeyCombo {
    pub fn new(key: impl Into<String>, ctrl: bool, shift: bool, alt: bool) -> Self {
        Self {
            key: key.into(),
            ctrl,
            shift,
            alt,
        }
    }

    pub fn plain(key: impl Into<String>) -> Self {
        Self::new(key, false, false, false)
    }

    pub fn with_ctrl(key: impl Into<String>) -> Self {
        Self::new(key, true, false, false)
    }

    pub fn with_ctrl_shift(key: impl Into<String>) -> Self {
        Self::new(key, true, true, false)
    }

    /// Case-insensitive key comparison plus exact modifier match.
    /// Used by both UI crates to dispatch a keyboard event against a
    /// configured binding; `text` is the backend's key name (egui:
    /// `Key::name()`; a non-egui UI maps its own event text after F-key
    /// normalization).
    pub fn matches(&self, text: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        self.ctrl == ctrl
            && self.shift == shift
            && self.alt == alt
            && self.key.eq_ignore_ascii_case(text)
    }

    pub fn label(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.ctrl {
            if cfg!(target_os = "macos") {
                parts.push("Cmd");
            } else {
                parts.push("Ctrl");
            }
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        let key = pretty_key(&self.key);
        let mut out = parts.join("+");
        if !out.is_empty() {
            out.push('+');
        }
        out.push_str(key);
        out
    }
}

fn pretty_key(key: &str) -> &str {
    match key {
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "Escape" => "Esc",
        "Delete" => "Del",
        "Insert" => "Ins",
        "PageUp" => "PgUp",
        "PageDown" => "PgDn",
        "Backslash" => "\\",
        "Comma" => ",",
        "Period" => ".",
        "Semicolon" => ";",
        "Colon" => ":",
        "Quote" => "'",
        "Slash" => "/",
        "Backtick" => "`",
        "Minus" => "-",
        "Equals" => "=",
        "Plus" => "+",
        "OpenBracket" => "[",
        "CloseBracket" => "]",
        other => other,
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ShortcutsSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub egui_zoom_enabled: bool,
    #[serde(default)]
    pub egui_quit_enabled: bool,
    /// Map from label_key (e.g. `"file_new_tab"`) to bound combos.
    /// Absent key = use `SHORTCUTS` default. Present-but-empty = the
    /// user explicitly unbound this shortcut.
    #[serde(default)]
    pub bindings: HashMap<String, Vec<KeyCombo>>,
}

impl Default for ShortcutsSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            egui_zoom_enabled: true,
            egui_quit_enabled: false,
            bindings: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_plain() {
        assert_eq!(KeyCombo::plain("F11").label(), "F11");
    }

    #[test]
    fn label_ctrl() {
        let c = KeyCombo::with_ctrl("T");
        #[cfg(not(target_os = "macos"))]
        assert_eq!(c.label(), "Ctrl+T");
        #[cfg(target_os = "macos")]
        assert_eq!(c.label(), "Cmd+T");
    }

    #[test]
    fn label_ctrl_shift() {
        let c = KeyCombo::with_ctrl_shift("Tab");
        #[cfg(not(target_os = "macos"))]
        assert_eq!(c.label(), "Ctrl+Shift+Tab");
        #[cfg(target_os = "macos")]
        assert_eq!(c.label(), "Cmd+Shift+Tab");
    }

    #[test]
    fn label_punctuation_uses_symbols() {
        assert_eq!(KeyCombo::plain("Backslash").label(), "\\");
        #[cfg(not(target_os = "macos"))]
        assert_eq!(KeyCombo::with_ctrl("Comma").label(), "Ctrl+,");
        #[cfg(target_os = "macos")]
        assert_eq!(KeyCombo::with_ctrl("Comma").label(), "Cmd+,");
        assert_eq!(KeyCombo::plain("Period").label(), ".");
    }

    #[test]
    fn label_pretty_arrow() {
        assert_eq!(KeyCombo::plain("ArrowUp").label(), "Up");
    }

    #[test]
    fn roundtrip() {
        let c = KeyCombo::with_ctrl_shift("Tab");
        let s = serde_json::to_string(&c).unwrap();
        let back: KeyCombo = serde_json::from_str(&s).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn matches_exact() {
        let c = KeyCombo::with_ctrl("O");
        assert!(c.matches("o", true, false, false));
        assert!(c.matches("O", true, false, false));
        assert!(!c.matches("o", false, false, false), "ctrl missing");
        assert!(!c.matches("o", true, true, false), "shift unexpected");
    }

    #[test]
    fn matches_plain_f11() {
        let c = KeyCombo::plain("F11");
        assert!(c.matches("F11", false, false, false));
        assert!(!c.matches("F11", true, false, false));
    }

    #[test]
    fn matches_case_insensitive() {
        let c = KeyCombo::with_ctrl_shift("Tab");
        assert!(c.matches("tab", true, true, false));
        assert!(c.matches("TAB", true, true, false));
    }

    #[test]
    fn matches_rejects_different_key() {
        let c = KeyCombo::with_ctrl("O");
        assert!(!c.matches("p", true, false, false));
    }
}
