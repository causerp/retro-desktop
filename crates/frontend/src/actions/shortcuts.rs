//! Shortcut binding rows and write-back, shared by every UI adapter.

use crate::input::binding::types::BindingRow;
use crate::input::shortcuts::{ShortcutGate, SHORTCUTS};
use app_config::{AppConfig, KeyCombo, Translations};
use std::path::Path;

pub fn current_keys(config: &AppConfig, label_key: &str) -> Vec<KeyCombo> {
    if let Some(v) = config.shortcuts.bindings.get(label_key) {
        return v.clone();
    }
    SHORTCUTS
        .iter()
        .find(|s| s.label_key == label_key)
        .and_then(|s| s.default_binding.clone())
        .map(|b| vec![b])
        .unwrap_or_default()
}

pub fn build_rows(
    config: &AppConfig,
    translations: &Translations,
    gate: ShortcutGate,
) -> Vec<BindingRow> {
    SHORTCUTS
        .iter()
        .filter(|s| s.gate == gate && s.default_binding.is_some())
        .map(|s| {
            let default = s.default_binding.clone().unwrap();
            BindingRow {
                id: s.label_key.to_string(),
                label: translations.get_ui(s.label_key).to_string(),
                keys: current_keys(config, s.label_key),
                buttons: vec![],
                default_keys: vec![default],
                default_buttons: vec![],
                conflict: None,
            }
        })
        .collect()
}

pub fn set_binding(config: &mut AppConfig, config_path: &Path, id: &str, combo: KeyCombo) {
    let new = vec![combo];
    if config.shortcuts.bindings.get(id) == Some(&new) {
        return;
    }
    config.shortcuts.bindings.insert(id.to_string(), new);
    config.save(config_path);
}

pub fn clear_binding(config: &mut AppConfig, config_path: &Path, id: &str) {
    if matches!(config.shortcuts.bindings.get(id), Some(v) if v.is_empty()) {
        return;
    }
    config.shortcuts.bindings.insert(id.to_string(), Vec::new());
    config.save(config_path);
}

pub fn reset_binding(config: &mut AppConfig, config_path: &Path, id: &str) {
    if config.shortcuts.bindings.remove(id).is_some() {
        config.save(config_path);
    }
}
