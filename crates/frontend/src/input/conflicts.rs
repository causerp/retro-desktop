//! Conflict detection for the Shortcuts and Input settings tabs.
//!
//! Conflicts are advisory: the app never blocks a conflicting binding.
//! Shipped defaults are exempt (they are curated to be non-overlapping).
//! Cross-domain comparison only flags unmodified shortcuts: `Ctrl+O`
//! and pad `O` are different inputs.

use crate::input::binding::types::BindingRow;
use crate::input::helpers;
use crate::input::shortcuts::{ShortcutGate, SHORTCUTS};
use app_config::{AppConfig, Console, KeyCombo, Translations};
use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct Report {
    pub shortcut_conflicts: HashMap<String, String>,
    pub pad_conflicts: HashMap<String, String>,
}

impl Report {
    pub fn shortcut_count(&self) -> usize {
        self.shortcut_conflicts.len()
    }

    pub fn pad_count(&self) -> usize {
        self.pad_conflicts.len()
    }

    pub fn has_shortcut_conflicts(&self) -> bool {
        !self.shortcut_conflicts.is_empty()
    }

    pub fn has_pad_conflicts(&self) -> bool {
        !self.pad_conflicts.is_empty()
    }
}

struct ShortcutSnapshot {
    label_key: &'static str,
    combo: KeyCombo,
    is_user: bool,
    translated_label: String,
}

struct PadSnapshot {
    id: String,
    keys: Vec<String>,
    is_user: bool,
    label: String,
}

fn snapshot_shortcuts(config: &AppConfig, t: &Translations) -> Vec<ShortcutSnapshot> {
    let mut out = Vec::new();
    for s in SHORTCUTS.iter() {
        if s.gate == ShortcutGate::Essential {
            continue;
        }
        let is_user = config.shortcuts.bindings.contains_key(s.label_key);
        let combo = if is_user {
            config.shortcuts.bindings[s.label_key].first().cloned()
        } else {
            s.default_binding.clone()
        };
        let Some(combo) = combo else { continue };
        out.push(ShortcutSnapshot {
            label_key: s.label_key,
            combo,
            is_user,
            translated_label: t.get_ui(s.label_key).to_string(),
        });
    }
    out
}

fn snapshot_pad(console: &Console, config: &AppConfig) -> Vec<PadSnapshot> {
    let cfg = config.input.consoles.get(console.key);
    let Some((base, overrides)) = helpers::effective_pad_for_game(console, cfg) else {
        return Vec::new();
    };
    base.buttons
        .iter()
        .map(|b| {
            let (keys, is_user) = match overrides.and_then(|o| o.get(b.id)) {
                Some(kb) => (kb.keys.clone(), true),
                None => (
                    b.keys.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                    false,
                ),
            };
            PadSnapshot {
                id: b.id.to_string(),
                keys,
                is_user,
                label: b.label.to_string(),
            }
        })
        .collect()
}

fn same_combo(a: &KeyCombo, b: &KeyCombo) -> bool {
    a.key == b.key && a.ctrl == b.ctrl && a.shift == b.shift && a.alt == b.alt
}

fn shared_physical_key(shortcut: &KeyCombo, pad_keys: &[String]) -> Option<String> {
    if shortcut.ctrl || shortcut.shift || shortcut.alt {
        return None;
    }
    pad_keys
        .iter()
        .find(|k| k.as_str() == shortcut.key)
        .cloned()
}

fn append(map: &mut HashMap<String, String>, key: &str, value: String) {
    map.entry(key.to_string())
        .and_modify(|e| {
            if !e.is_empty() {
                e.push('\n');
            }
            e.push_str(&value);
        })
        .or_insert(value);
}

pub fn detect(
    config: &AppConfig,
    console: Option<&Console>,
    translations: &Translations,
) -> Report {
    let mut report = Report::default();
    let shortcuts = snapshot_shortcuts(config, translations);
    let pads: Vec<PadSnapshot> = match console {
        Some(c) => snapshot_pad(c, config),
        None => Vec::new(),
    };

    for i in 0..shortcuts.len() {
        for j in (i + 1)..shortcuts.len() {
            let a = &shortcuts[i];
            let b = &shortcuts[j];
            if !same_combo(&a.combo, &b.combo) {
                continue;
            }
            if !a.is_user && !b.is_user {
                continue;
            }
            let a_desc = format!(
                "Also bound to '{}' ({})",
                b.translated_label,
                b.combo.label()
            );
            let b_desc = format!(
                "Also bound to '{}' ({})",
                a.translated_label,
                a.combo.label()
            );
            append(&mut report.shortcut_conflicts, a.label_key, a_desc);
            append(&mut report.shortcut_conflicts, b.label_key, b_desc);
        }
    }

    for i in 0..pads.len() {
        for j in (i + 1)..pads.len() {
            let a = &pads[i];
            let b = &pads[j];
            let shared: Vec<String> = a
                .keys
                .iter()
                .filter(|k| b.keys.iter().any(|k2| k2 == *k))
                .cloned()
                .collect();
            if shared.is_empty() {
                continue;
            }
            if !a.is_user && !b.is_user {
                continue;
            }
            let key_list = shared.join(", ");
            let a_desc = format!("Also bound to '{}' ({})", b.label, key_list);
            let b_desc = format!("Also bound to '{}' ({})", a.label, key_list);
            append(&mut report.pad_conflicts, &a.id, a_desc);
            append(&mut report.pad_conflicts, &b.id, b_desc);
        }
    }

    for s in &shortcuts {
        for p in &pads {
            let Some(shared_key) = shared_physical_key(&s.combo, &p.keys) else {
                continue;
            };
            let shortcut_desc = format!("Also bound to pad button '{}' ({})", p.label, shared_key);
            let pad_desc = format!(
                "Also bound to '{}' ({})",
                s.translated_label,
                s.combo.label()
            );
            append(&mut report.shortcut_conflicts, s.label_key, shortcut_desc);
            append(&mut report.pad_conflicts, &p.id, pad_desc);
        }
    }

    report
}

pub fn apply_shortcut_conflicts(rows: &mut [BindingRow], report: &Report) {
    for row in rows.iter_mut() {
        row.conflict = report.shortcut_conflicts.get(&row.id).cloned();
    }
}

pub fn apply_pad_conflicts(rows: &mut [BindingRow], report: &Report) {
    for row in rows.iter_mut() {
        row.conflict = report.pad_conflicts.get(&row.id).cloned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_config::KeyBinding;
    use std::collections::HashMap;

    fn t() -> Translations {
        Translations::load("en-US")
    }

    fn empty_config() -> AppConfig {
        serde_json::from_str(include_str!("../../../../config.json")).unwrap()
    }

    fn genesis() -> &'static Console {
        app_config::ConsoleDb::lookup("genesis").unwrap()
    }

    #[test]
    fn no_conflicts_on_fresh_config() {
        let report = detect(&empty_config(), Some(genesis()), &t());
        assert!(!report.has_shortcut_conflicts());
        assert!(!report.has_pad_conflicts());
    }

    #[test]
    fn shortcut_duplicate_user_modified_flags() {
        let mut config = empty_config();
        config
            .shortcuts
            .bindings
            .insert("file_new_tab".into(), vec![KeyCombo::with_ctrl("O")]);
        let report = detect(&config, Some(genesis()), &t());
        assert!(report.shortcut_conflicts.contains_key("file_new_tab"));
        assert!(report.shortcut_conflicts.contains_key("toolbar_open_rom"));
    }

    #[test]
    fn cross_domain_only_flags_unmodified_shortcuts() {
        let mut config = empty_config();
        config
            .shortcuts
            .bindings
            .insert("file_new_tab".into(), vec![KeyCombo::with_ctrl("J")]);
        let report = detect(&config, Some(genesis()), &t());
        assert!(!report.shortcut_conflicts.contains_key("file_new_tab"));
        assert!(!report.pad_conflicts.contains_key("a"));

        config
            .shortcuts
            .bindings
            .insert("file_new_tab".into(), vec![KeyCombo::plain("J")]);
        let report = detect(&config, Some(genesis()), &t());
        assert!(report.shortcut_conflicts.contains_key("file_new_tab"));
        assert!(report.pad_conflicts.contains_key("a"));
    }

    #[test]
    fn shipped_defaults_never_flag_alone() {
        let report = detect(&empty_config(), Some(genesis()), &t());
        assert_eq!(report.shortcut_count(), 0);
        assert_eq!(report.pad_count(), 0);
    }

    #[test]
    fn pad_pad_duplicate_flags() {
        let mut config = empty_config();
        let ci = config.input.consoles.entry("genesis".into()).or_default();
        ci.active_pad = Some("6button".into());
        let mut overrides = HashMap::new();
        overrides.insert(
            "b".to_string(),
            KeyBinding {
                keys: vec!["J".into()],
                buttons: vec!["East".into()],
            },
        );
        ci.user_pads.insert(
            "6button".into(),
            app_config::UserPad {
                base: "6button".into(),
                overrides,
            },
        );
        let report = detect(&config, Some(genesis()), &t());
        assert!(report.pad_conflicts.contains_key("a"));
        assert!(report.pad_conflicts.contains_key("b"));
    }
}
