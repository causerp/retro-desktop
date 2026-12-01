//! Binding edit helpers: create-or-fetch a `UserPad`, apply key and
//! button changes while preserving the "other half" of a binding, and
//! reset a single row.

use super::button_field_for_port;
use app_config::{Console, ConsoleDb, ConsoleInput, KeyBinding, UserPad};
use std::collections::HashMap;

pub fn ensure_user_pad_for_edit<'a>(
    console: &Console,
    cfg: &'a mut ConsoleInput,
    effective_key: &str,
) -> &'a mut UserPad {
    let base = if let Some(existing) = cfg.user_pads.get(effective_key) {
        existing.base.clone()
    } else if ConsoleDb::pad(console, effective_key).is_some() {
        effective_key.to_string()
    } else {
        console.default_pad.to_string()
    };
    cfg.user_pads
        .entry(effective_key.to_string())
        .or_insert_with(|| UserPad {
            base,
            overrides: HashMap::new(),
        })
}

pub fn apply_keys_change(
    console: &Console,
    cfg: &mut ConsoleInput,
    effective_key: &str,
    port: u8,
    id: &str,
    new_keys: Vec<String>,
) {
    let current_buttons = button_field_for_port(console, cfg, effective_key, id, port)
        .map(|kb| kb.buttons)
        .unwrap_or_default();
    let overrides = if port == 0 {
        &mut ensure_user_pad_for_edit(console, cfg, effective_key).overrides
    } else {
        cfg.player_overrides_mut(port)
    };
    overrides.insert(
        id.to_string(),
        KeyBinding {
            keys: new_keys,
            buttons: current_buttons,
        },
    );
}

pub fn apply_buttons_change(
    console: &Console,
    cfg: &mut ConsoleInput,
    effective_key: &str,
    port: u8,
    id: &str,
    new_buttons: Vec<String>,
) {
    let current_keys = button_field_for_port(console, cfg, effective_key, id, port)
        .map(|kb| kb.keys)
        .unwrap_or_default();
    let overrides = if port == 0 {
        &mut ensure_user_pad_for_edit(console, cfg, effective_key).overrides
    } else {
        cfg.player_overrides_mut(port)
    };
    overrides.insert(
        id.to_string(),
        KeyBinding {
            keys: current_keys,
            buttons: new_buttons,
        },
    );
}

pub fn apply_reset(cfg: &mut ConsoleInput, effective_key: &str, port: u8, id: &str) {
    let overrides = if port == 0 {
        cfg.user_pads
            .get_mut(effective_key)
            .map(|p| &mut p.overrides)
    } else {
        cfg.player_overrides
            .get_mut(port as usize)
            .map(|p| &mut p.overrides)
    };
    if let Some(o) = overrides {
        o.remove(id);
    }
}
