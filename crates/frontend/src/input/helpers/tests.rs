//! Tests for the `input_helpers` module. Split out so the top-level
//! module file stays focused on production code.

use super::*;

fn genesis() -> &'static Console {
    ConsoleDb::lookup("genesis").unwrap()
}

fn genesis_cfg() -> ConsoleInput {
    ConsoleInput::default()
}

#[test]
fn pad_key_uses_default_when_none() {
    let cfg = genesis_cfg();
    assert_eq!(effective_pad_key_for_game(genesis(), Some(&cfg)), "6button");
}

#[test]
fn apply_keys_preserves_buttons() {
    let mut cfg = genesis_cfg();
    apply_keys_change(genesis(), &mut cfg, "3button", 0, "a", vec!["M".into()]);
    let pad = cfg.user_pads.get("3button").unwrap();
    assert_eq!(pad.overrides["a"].buttons, vec!["South".to_string()]);
}

#[test]
fn apply_buttons_preserves_keys() {
    let mut cfg = genesis_cfg();
    apply_buttons_change(genesis(), &mut cfg, "3button", 0, "a", vec!["West".into()]);
    let pad = cfg.user_pads.get("3button").unwrap();
    assert_eq!(pad.overrides["a"].keys, vec!["J", "U", "1"]);
    assert_eq!(pad.overrides["a"].buttons, vec!["West".to_string()]);
}

#[test]
fn apply_reset_keeps_user_pad() {
    let mut cfg = genesis_cfg();
    apply_keys_change(genesis(), &mut cfg, "6button", 0, "a", vec!["M".into()]);
    assert!(cfg.user_pads.contains_key("6button"));
    apply_reset(&mut cfg, "6button", 0, "a");
    let pad = cfg.user_pads.get("6button").unwrap();
    assert!(pad.overrides.is_empty());
}

#[test]
fn p2_defaults_have_no_keyboard() {
    let cfg = genesis_cfg();
    let rows = effective_rows_for_game_and_player(genesis(), &cfg, 1);
    assert_eq!(rows.len(), 11);
    let a = rows.iter().find(|r| r.id == "a").unwrap();
    assert!(a.keys.is_empty());
    assert!(a.default_keys.is_empty());
    assert_eq!(a.buttons, vec!["South".to_string()]);
    assert_eq!(a.default_buttons, vec!["South".to_string()]);
}

#[test]
fn p2_fresh_row_has_no_changes() {
    let cfg = genesis_cfg();
    let rows = effective_rows_for_game_and_player(genesis(), &cfg, 1);
    let a = rows.iter().find(|r| r.id == "a").unwrap();
    assert!(!a.has_changes(), "fresh P2 row should not report changes");
}

#[test]
fn p2_after_override_reports_changes() {
    let mut cfg = genesis_cfg();
    apply_keys_change(genesis(), &mut cfg, "6button", 1, "a", vec!["M".into()]);
    let rows = effective_rows_for_game_and_player(genesis(), &cfg, 1);
    let a = rows.iter().find(|r| r.id == "a").unwrap();
    assert!(a.has_changes());
    assert_eq!(a.keys[0].key, "M");
    assert!(a.default_keys.is_empty());
}

#[test]
fn p2_override_applies_to_p2_only() {
    let mut cfg = genesis_cfg();
    apply_keys_change(genesis(), &mut cfg, "6button", 1, "a", vec!["M".into()]);
    let rows_p1 = effective_rows_for_game_and_player(genesis(), &cfg, 0);
    let rows_p2 = effective_rows_for_game_and_player(genesis(), &cfg, 1);
    let a_p1 = rows_p1.iter().find(|r| r.id == "a").unwrap();
    let a_p2 = rows_p2.iter().find(|r| r.id == "a").unwrap();
    assert_eq!(a_p1.keys[0].key, "J");
    assert_eq!(a_p2.keys[0].key, "M");
}

#[test]
fn p2_override_preserves_shipped_button() {
    let mut cfg = genesis_cfg();
    apply_keys_change(genesis(), &mut cfg, "6button", 1, "a", vec!["M".into()]);
    let p2 = cfg.player_overrides.get(1).unwrap();
    assert_eq!(p2.overrides["a"].buttons, vec!["South".to_string()]);
}

#[test]
fn p1_fresh_row_unchanged() {
    let cfg = genesis_cfg();
    let rows = effective_rows_for_game_and_player(genesis(), &cfg, 0);
    let a = rows.iter().find(|r| r.id == "a").unwrap();
    assert!(!a.has_changes());
    let keys: Vec<&str> = a.default_keys.iter().map(|k| k.key.as_str()).collect();
    assert_eq!(keys, vec!["J", "1"]);
    assert_eq!(a.default_buttons, vec!["South".to_string()]);
}
