//! Player input bindings.
//!
//! Bindings are keyed per console. Shipped pads live in
//! `consoles.dev.json / consoles.release.json` and are read-only; `user_pads` holds editable
//! profiles layered on top. Players 2..N inherit the P1 profile's
//! pad type with per-player overrides, and ship with no default
//! keyboard bindings so two gamepads work out of the box.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyBinding {
    #[serde(default)]
    pub keys: Vec<String>,
    #[serde(default)]
    pub buttons: Vec<String>,
}

impl KeyBinding {
    pub fn new(keys: &[&str], buttons: &[&str]) -> Self {
        Self {
            keys: keys.iter().map(|s| s.to_string()).collect(),
            buttons: buttons.iter().map(|s| s.to_string()).collect(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UserPad {
    /// Shipped pad key this profile is based on.
    pub base: String,
    /// Per-button overrides keyed by `PadButton::id`.
    #[serde(default)]
    pub overrides: HashMap<String, KeyBinding>,
}

/// Per-player overrides layered on the P1 profile.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PlayerOverrides {
    #[serde(default)]
    pub overrides: HashMap<String, KeyBinding>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ConsoleInput {
    /// `None` = shipped `default_pad`; `Some(name)` = the user pad
    /// stored under `user_pads[name]`.
    #[serde(default)]
    pub active_pad: Option<String>,
    #[serde(default)]
    pub user_pads: HashMap<String, UserPad>,
    /// Per-player overrides, indexed by port (0 = P1). Sparse.
    #[serde(default)]
    pub player_overrides: Vec<PlayerOverrides>,
}

impl ConsoleInput {
    /// Get or grow the override map for `port`.
    pub fn player_overrides_mut(&mut self, port: u8) -> &mut HashMap<String, KeyBinding> {
        let idx = port as usize;
        if self.player_overrides.len() <= idx {
            self.player_overrides
                .resize_with(idx + 1, PlayerOverrides::default);
        }
        &mut self.player_overrides[idx].overrides
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct InputSettings {
    #[serde(default)]
    pub consoles: HashMap<String, ConsoleInput>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_input_default_is_empty() {
        let c = ConsoleInput::default();
        assert!(c.active_pad.is_none());
        assert!(c.user_pads.is_empty());
        assert!(c.player_overrides.is_empty());
    }

    #[test]
    fn user_pad_roundtrip() {
        let mut overrides = HashMap::new();
        overrides.insert("a".to_string(), KeyBinding::new(&["Space"], &["South"]));
        let pad = UserPad {
            base: "6button".to_string(),
            overrides,
        };
        let s = serde_json::to_string(&pad).unwrap();
        let back: UserPad = serde_json::from_str(&s).unwrap();
        assert_eq!(back.base, "6button");
        assert_eq!(back.overrides.len(), 1);
        assert_eq!(back.overrides["a"].keys, vec!["Space".to_string()]);
    }

    #[test]
    fn console_input_roundtrip() {
        let mut user_pads = HashMap::new();
        user_pads.insert(
            "default".to_string(),
            UserPad {
                base: "6button".to_string(),
                overrides: HashMap::new(),
            },
        );
        let ci = ConsoleInput {
            active_pad: Some("default".to_string()),
            user_pads,
            player_overrides: Vec::new(),
        };
        let s = serde_json::to_string(&ci).unwrap();
        let back: ConsoleInput = serde_json::from_str(&s).unwrap();
        assert_eq!(back.active_pad.as_deref(), Some("default"));
        assert_eq!(back.user_pads.len(), 1);
        assert!(back.player_overrides.is_empty());
    }

    #[test]
    fn player_overrides_mut_grows_vec() {
        let mut ci = ConsoleInput::default();
        let p2 = ci.player_overrides_mut(1);
        p2.insert("a".to_string(), KeyBinding::new(&["M"], &["South"]));
        assert_eq!(ci.player_overrides.len(), 2);
        assert!(ci.player_overrides[0].overrides.is_empty());
        assert_eq!(
            ci.player_overrides[1].overrides["a"].keys,
            vec!["M".to_string()]
        );
    }

    #[test]
    fn player_overrides_roundtrip() {
        let mut ci = ConsoleInput::default();
        ci.player_overrides_mut(2)
            .insert("a".to_string(), KeyBinding::new(&["N"], &["South"]));
        let s = serde_json::to_string(&ci).unwrap();
        let back: ConsoleInput = serde_json::from_str(&s).unwrap();
        assert_eq!(back.player_overrides.len(), 3);
        assert_eq!(
            back.player_overrides[2].overrides["a"].keys,
            vec!["N".to_string()]
        );
    }

    #[test]
    fn empty_input_settings_roundtrip() {
        let settings = InputSettings::default();
        let s = serde_json::to_string(&settings).unwrap();
        let back: InputSettings = serde_json::from_str(&s).unwrap();
        assert!(back.consoles.is_empty());
    }
}
