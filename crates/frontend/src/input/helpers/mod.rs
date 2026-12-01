//! Pure helpers shared by the Input tab and by `handle_input`. No UI,
//! no state — everything here is deterministic string/map manipulation
//! over `Console` and `ConsoleInput`.

mod edit;
mod profile;

pub use edit::{apply_buttons_change, apply_keys_change, apply_reset};
pub use profile::{
    create_profile, current_profile_display, delete_profile, rename_profile, suggested_copy_name,
};

use crate::input::binding::types::BindingRow;
use app_config::{Console, ConsoleDb, ConsoleInput, KeyBinding, KeyCombo};
use std::collections::HashMap;

fn string_to_combo(s: &str) -> KeyCombo {
    KeyCombo {
        key: s.to_string(),
        ctrl: false,
        shift: false,
        alt: false,
    }
}

fn resolve_key(console: &Console, cfg: Option<&ConsoleInput>) -> String {
    cfg.and_then(|c| c.active_pad.clone())
        .unwrap_or_else(|| console.default_pad.to_string())
}

pub fn effective_pad_key_for_game(console: &Console, cfg: Option<&ConsoleInput>) -> String {
    resolve_key(console, cfg)
}

pub fn player_overrides_for_port<'a>(
    cfg: Option<&'a ConsoleInput>,
    effective_key: &str,
    port: u8,
) -> Option<&'a HashMap<String, KeyBinding>> {
    let cfg = cfg?;
    if port == 0 {
        cfg.user_pads.get(effective_key).map(|p| &p.overrides)
    } else {
        cfg.player_overrides
            .get(port as usize)
            .map(|p| &p.overrides)
    }
}

pub fn effective_pad_for_game_and_player<'a>(
    console: &Console,
    cfg: Option<&'a ConsoleInput>,
    port: u8,
) -> Option<(
    &'static app_config::Pad,
    Option<&'a HashMap<String, KeyBinding>>,
)> {
    let key = effective_pad_key_for_game(console, cfg);
    let user_pad = cfg.and_then(|c| c.user_pads.get(&key));
    let base = match user_pad {
        Some(up) => ConsoleDb::pad(console, &up.base)?,
        None => ConsoleDb::pad(console, &key)?,
    };
    let overrides = player_overrides_for_port(cfg, &key, port);
    Some((base, overrides))
}

pub fn effective_pad_for_game<'a>(
    console: &Console,
    cfg: Option<&'a ConsoleInput>,
) -> Option<(
    &'static app_config::Pad,
    Option<&'a HashMap<String, KeyBinding>>,
)> {
    effective_pad_for_game_and_player(console, cfg, 0)
}

pub fn effective_rows_for_game_and_player(
    console: &Console,
    cfg: &ConsoleInput,
    port: u8,
) -> Vec<BindingRow> {
    let Some((base, overrides)) = effective_pad_for_game_and_player(console, Some(cfg), port)
    else {
        return Vec::new();
    };

    // P1 uses the shipped keys; P2+ ship with no default keyboard
    // bindings (otherwise P2 would share P1's WASD/JKL by default,
    // which is never desired). Gamepad buttons ship for every port.
    base.buttons
        .iter()
        .map(|b| {
            let default_keys: Vec<KeyCombo> = if port == 0 {
                b.keys.iter().map(|s| string_to_combo(s)).collect()
            } else {
                Vec::new()
            };
            let default_buttons: Vec<String> = b.buttons.iter().map(|s| s.to_string()).collect();

            let (keys, buttons) = match overrides.and_then(|o| o.get(b.id)) {
                Some(kb) => (kb.keys.clone(), kb.buttons.clone()),
                None => {
                    let dk: Vec<String> = if port == 0 {
                        b.keys.iter().map(|s| s.to_string()).collect()
                    } else {
                        Vec::new()
                    };
                    (dk, default_buttons.clone())
                }
            };

            BindingRow {
                id: b.id.to_string(),
                label: b.label.to_string(),
                keys: keys.iter().map(|s| string_to_combo(s)).collect(),
                buttons,
                default_keys,
                default_buttons,
                conflict: None,
            }
        })
        .collect()
}

/// Resolve the effective `KeyBinding` for `id` at `port` on
/// `effective_key`. Used by `edit::apply_keys_change` and
/// `edit::apply_buttons_change` to preserve the "other half" of a
/// binding when only one side is being edited.
pub(crate) fn button_field_for_port(
    console: &Console,
    cfg: &ConsoleInput,
    effective_key: &str,
    id: &str,
    port: u8,
) -> Option<KeyBinding> {
    if let Some(kb) =
        player_overrides_for_port(Some(cfg), effective_key, port).and_then(|o| o.get(id))
    {
        return Some(kb.clone());
    }
    if port == 0 {
        if let Some(up) = cfg.user_pads.get(effective_key) {
            if let Some(base) = ConsoleDb::pad(console, &up.base) {
                if let Some(btn) = base.buttons.iter().find(|b| b.id == id) {
                    return Some(KeyBinding {
                        keys: btn.keys.iter().map(|s| s.to_string()).collect(),
                        buttons: btn.buttons.iter().map(|s| s.to_string()).collect(),
                    });
                }
            }
        }
        if let Some(base) = ConsoleDb::pad(console, effective_key) {
            if let Some(btn) = base.buttons.iter().find(|b| b.id == id) {
                return Some(KeyBinding {
                    keys: btn.keys.iter().map(|s| s.to_string()).collect(),
                    buttons: btn.buttons.iter().map(|s| s.to_string()).collect(),
                });
            }
        }
    }
    let pad_key = cfg
        .user_pads
        .get(effective_key)
        .map(|up| up.base.clone())
        .unwrap_or_else(|| effective_key.to_string());
    if let Some(base) = ConsoleDb::pad(console, &pad_key) {
        if let Some(btn) = base.buttons.iter().find(|b| b.id == id) {
            return Some(KeyBinding {
                keys: Vec::new(),
                buttons: btn.buttons.iter().map(|s| s.to_string()).collect(),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests;
