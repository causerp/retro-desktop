//! Write-back handlers for the Input tab: binding changes, profile
//! lifecycle actions, the pad-reset button, and the profile dialog
//! state machine.

use super::profile_dialog::{DialogAction, ProfileDialog, ProfileDialogKind};
use crate::input::binding::types::{BindingChange, BindingRow};
use crate::input::helpers;
use app_config::{AppConfig, Console};
use std::path::Path;

pub fn apply_binding_changes(
    config: &mut AppConfig,
    console: &Console,
    effective_key: &str,
    current_player: u8,
    rows: &[BindingRow],
    changes: Vec<BindingChange>,
) {
    for change in changes {
        let cfg = config
            .input
            .consoles
            .entry(console.key.to_string())
            .or_default();
        match change {
            BindingChange::Changed {
                index,
                keys,
                buttons,
            } => {
                if let Some(row) = rows.get(index) {
                    if let Some(k) = keys {
                        let key_strings: Vec<String> = k.into_iter().map(|c| c.key).collect();
                        helpers::apply_keys_change(
                            console,
                            cfg,
                            effective_key,
                            current_player,
                            &row.id,
                            key_strings,
                        );
                    }
                    if let Some(b) = buttons {
                        helpers::apply_buttons_change(
                            console,
                            cfg,
                            effective_key,
                            current_player,
                            &row.id,
                            b,
                        );
                    }
                }
            }
            BindingChange::Reset { index } => {
                if let Some(row) = rows.get(index) {
                    helpers::apply_reset(cfg, effective_key, current_player, &row.id);
                }
            }
        }
    }
}

pub fn apply_reset_pad(
    config: &mut AppConfig,
    console_key: &str,
    base_dir: Option<&Path>,
) -> Option<String> {
    let cfg = config
        .input
        .consoles
        .entry(console_key.to_string())
        .or_default();
    let old = cfg.active_pad.take()?;
    cfg.user_pads.remove(&old);
    let _ = base_dir;
    Some(old)
}

/// Which profile operation to perform. Mirrors the UI-side
/// `ProfileDialogKind` without holding UI state.
pub enum ProfileAction {
    New,
    Copy,
    Rename { old: String },
    Delete { target: String },
}

/// Perform a profile operation against `config.input.consoles`.
///
/// Returns `Ok(Some(name))` when a profile was deleted (`name` is the
/// deleted profile); `Ok(None)` for new / copy / rename.
pub fn apply_profile_action(
    config: &mut AppConfig,
    console: &Console,
    effective_key: &str,
    base_dir: Option<&Path>,
    action: &ProfileAction,
    name: &str,
) -> Result<Option<String>, String> {
    let cfg = config
        .input
        .consoles
        .entry(console.key.to_string())
        .or_default();
    match action {
        ProfileAction::New | ProfileAction::Copy => {
            helpers::create_profile(console, cfg, effective_key, name.to_string())?;
            Ok(None)
        }
        ProfileAction::Rename { old } => {
            helpers::rename_profile(cfg, old, name)?;
            Ok(None)
        }
        ProfileAction::Delete { target } => {
            helpers::delete_profile(cfg, target, base_dir)?;
            Ok(Some(target.clone()))
        }
    }
}

/// Resolve a dialog result into a config mutation.
///
/// `profile_dialog` is the UI's current dialog state. On success the
/// state is cleared; on error it stays open with `error` set. On
pub fn apply_dialog_action(
    profile_dialog: &mut Option<ProfileDialog>,
    config: &mut AppConfig,
    config_path: &Path,
    console: &Console,
    effective_key: &str,
    action: Option<DialogAction>,
) {
    match action {
        Some(DialogAction::Cancel) => {
            *profile_dialog = None;
        }
        Some(DialogAction::Ok) => {
            let Some(d) = profile_dialog.take() else {
                return;
            };
            let base_dir = config_path.parent().map(|p| p.to_path_buf());
            let profile_action = match &d.kind {
                ProfileDialogKind::New => ProfileAction::New,
                ProfileDialogKind::Copy => ProfileAction::Copy,
                ProfileDialogKind::Rename { old } => ProfileAction::Rename { old: old.clone() },
                ProfileDialogKind::Delete { target } => ProfileAction::Delete {
                    target: target.clone(),
                },
            };
            let result = apply_profile_action(
                config,
                console,
                effective_key,
                base_dir.as_deref(),
                &profile_action,
                &d.name,
            );
            match result {
                Ok(_) => {
                    *profile_dialog = None;
                }
                Err(e) => {
                    *profile_dialog = Some(ProfileDialog {
                        kind: d.kind,
                        name: d.name,
                        error: Some(e),
                    });
                }
            }
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::binding::types::BindingRow;
    use app_config::{ConsoleDb, KeyCombo, UserPad};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn config() -> AppConfig {
        serde_json::from_str(include_str!("../../../../config.json")).unwrap()
    }

    fn genesis() -> &'static Console {
        ConsoleDb::lookup("genesis").unwrap()
    }

    fn tmp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "retro-frontend-inputapply-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    fn empty_row(id: &str) -> BindingRow {
        BindingRow {
            id: id.into(),
            label: id.to_uppercase(),
            keys: vec![],
            buttons: vec![],
            default_keys: vec![],
            default_buttons: vec![],
            conflict: None,
        }
    }

    #[test]
    fn apply_binding_changed_writes_keys_and_buttons() {
        let mut cfg = config();
        let console = genesis();
        let row = empty_row("a");
        let changes = vec![BindingChange::Changed {
            index: 0,
            keys: Some(vec![KeyCombo::plain("M")]),
            buttons: Some(vec!["South".to_string()]),
        }];
        apply_binding_changes(&mut cfg, console, "6button", 0, &[row], changes);
        let pad = cfg
            .input
            .consoles
            .get("genesis")
            .unwrap()
            .user_pads
            .get("6button")
            .expect("user pad created");
        assert_eq!(pad.overrides["a"].keys, vec!["M".to_string()]);
        assert_eq!(pad.overrides["a"].buttons, vec!["South".to_string()]);
    }

    #[test]
    fn apply_binding_reset_removes_override() {
        let mut cfg = config();
        let console = genesis();
        let row = empty_row("a");
        cfg.input
            .consoles
            .entry("genesis".to_string())
            .or_default()
            .user_pads
            .entry("6button".to_string())
            .or_insert_with(|| UserPad {
                base: "6button".into(),
                overrides: HashMap::new(),
            })
            .overrides
            .insert(
                "a".to_string(),
                app_config::KeyBinding {
                    keys: vec!["M".into()],
                    buttons: vec!["South".into()],
                },
            );
        let changes = vec![BindingChange::Reset { index: 0 }];
        apply_binding_changes(&mut cfg, console, "6button", 0, &[row], changes);
        let pad = cfg
            .input
            .consoles
            .get("genesis")
            .unwrap()
            .user_pads
            .get("6button")
            .unwrap();
        assert!(!pad.overrides.contains_key("a"));
    }

    #[test]
    fn apply_binding_changes_out_of_range_index_is_noop() {
        let mut cfg = config();
        let console = genesis();
        let changes = vec![BindingChange::Reset { index: 99 }];
        apply_binding_changes(&mut cfg, console, "6button", 0, &[], changes);
        let pad = cfg
            .input
            .consoles
            .get("genesis")
            .and_then(|c| c.user_pads.get("6button"));
        assert!(pad.is_none());
    }

    #[test]
    fn apply_reset_pad_clears_active_and_removes_user_pad() {
        let dir = tmp_dir("reset-pad");
        let mut cfg = config();
        let ci = cfg.input.consoles.entry("genesis".into()).or_default();
        ci.active_pad = Some("my_profile".into());
        ci.user_pads.insert(
            "my_profile".into(),
            UserPad {
                base: "6button".into(),
                overrides: HashMap::new(),
            },
        );
        let removed = apply_reset_pad(&mut cfg, "genesis", Some(&dir));
        assert_eq!(removed, Some("my_profile".to_string()));
        let ci = cfg.input.consoles.get("genesis").unwrap();
        assert!(ci.active_pad.is_none());
        assert!(!ci.user_pads.contains_key("my_profile"));
        cleanup(&dir);
    }

    #[test]
    fn apply_reset_pad_with_no_active_pad_returns_none() {
        let mut cfg = config();
        let removed = apply_reset_pad(&mut cfg, "genesis", None);
        assert!(removed.is_none());
    }

    #[test]
    fn apply_reset_pad_without_base_dir_still_resets_active_pad() {
        let mut cfg = config();
        let ci = cfg.input.consoles.entry("genesis".into()).or_default();
        ci.active_pad = Some("p".into());
        ci.user_pads.insert(
            "p".into(),
            UserPad {
                base: "6button".into(),
                overrides: HashMap::new(),
            },
        );
        let removed = apply_reset_pad(&mut cfg, "genesis", None);
        assert!(removed.is_some());
        assert!(cfg
            .input
            .consoles
            .get("genesis")
            .unwrap()
            .active_pad
            .is_none());
    }

    #[test]
    fn apply_profile_action_new_creates_profile() {
        let mut cfg = config();
        let result = apply_profile_action(
            &mut cfg,
            genesis(),
            "6button",
            None,
            &ProfileAction::New,
            "speedrun",
        );
        assert!(result.is_ok());
        assert_eq!(
            cfg.input
                .consoles
                .get("genesis")
                .unwrap()
                .active_pad
                .as_deref(),
            Some("speedrun")
        );
    }

    #[test]
    fn apply_profile_action_copy_creates_from_current() {
        let mut cfg = config();
        apply_profile_action(
            &mut cfg,
            genesis(),
            "6button",
            None,
            &ProfileAction::New,
            "a",
        )
        .unwrap();
        apply_profile_action(&mut cfg, genesis(), "a", None, &ProfileAction::Copy, "b").unwrap();
        let ci = cfg.input.consoles.get("genesis").unwrap();
        assert!(ci.user_pads.contains_key("a"));
        assert!(ci.user_pads.contains_key("b"));
        assert_eq!(ci.active_pad.as_deref(), Some("b"));
    }

    #[test]
    fn apply_profile_action_rename_updates_active_pad() {
        let mut cfg = config();
        apply_profile_action(
            &mut cfg,
            genesis(),
            "6button",
            None,
            &ProfileAction::New,
            "old",
        )
        .unwrap();
        apply_profile_action(
            &mut cfg,
            genesis(),
            "6button",
            None,
            &ProfileAction::Rename { old: "old".into() },
            "new",
        )
        .unwrap();
        let ci = cfg.input.consoles.get("genesis").unwrap();
        assert!(!ci.user_pads.contains_key("old"));
        assert!(ci.user_pads.contains_key("new"));
        assert_eq!(ci.active_pad.as_deref(), Some("new"));
    }

    #[test]
    fn apply_profile_action_delete_removes_profile() {
        let mut cfg = config();
        apply_profile_action(
            &mut cfg,
            genesis(),
            "6button",
            None,
            &ProfileAction::New,
            "doomed",
        )
        .unwrap();
        let result = apply_profile_action(
            &mut cfg,
            genesis(),
            "6button",
            None,
            &ProfileAction::Delete {
                target: "doomed".into(),
            },
            "",
        )
        .unwrap();
        assert_eq!(result, Some("doomed".to_string()));
        let ci = cfg.input.consoles.get("genesis").unwrap();
        assert!(!ci.user_pads.contains_key("doomed"));
        assert!(ci.active_pad.is_none());
    }

    #[test]
    fn apply_profile_action_rename_nonexistent_errors() {
        let mut cfg = config();
        let result = apply_profile_action(
            &mut cfg,
            genesis(),
            "6button",
            None,
            &ProfileAction::Rename {
                old: "nonexistent".into(),
            },
            "new",
        );
        assert!(result.is_err());
    }

    #[test]
    fn apply_dialog_cancel_clears_state() {
        let mut cfg = config();
        let mut pd = Some(super::super::profile_dialog::dialog_for_new());
        let dir = tmp_dir("dialog-cancel");
        let cfg_path = dir.join("config.json");

        apply_dialog_action(
            &mut pd,
            &mut cfg,
            &cfg_path,
            genesis(),
            "6button",
            Some(DialogAction::Cancel),
        );
        assert!(pd.is_none());
        cleanup(&dir);
    }

    #[test]
    fn apply_dialog_ok_with_no_dialog_is_noop() {
        let mut cfg = config();
        let mut pd: Option<ProfileDialog> = None;
        let dir = tmp_dir("dialog-nodialog");
        let cfg_path = dir.join("config.json");

        apply_dialog_action(
            &mut pd,
            &mut cfg,
            &cfg_path,
            genesis(),
            "6button",
            Some(DialogAction::Ok),
        );
        assert!(pd.is_none());
        cleanup(&dir);
    }

    #[test]
    fn apply_dialog_ok_new_creates_profile_and_clears_state() {
        let mut cfg = config();
        let mut pd = Some(super::super::profile_dialog::ProfileDialog {
            kind: ProfileDialogKind::New,
            name: "speedrun".into(),
            error: None,
        });
        let dir = tmp_dir("dialog-new");
        let cfg_path = dir.join("config.json");

        apply_dialog_action(
            &mut pd,
            &mut cfg,
            &cfg_path,
            genesis(),
            "6button",
            Some(DialogAction::Ok),
        );
        assert!(pd.is_none());
        assert_eq!(
            cfg.input
                .consoles
                .get("genesis")
                .unwrap()
                .active_pad
                .as_deref(),
            Some("speedrun")
        );
        cleanup(&dir);
    }

    #[test]
    fn apply_dialog_ok_rename_nonexistent_keeps_state_with_error() {
        let mut cfg = config();
        let mut pd = Some(super::super::profile_dialog::ProfileDialog {
            kind: ProfileDialogKind::Rename {
                old: "does-not-exist".into(),
            },
            name: "new".into(),
            error: None,
        });
        let dir = tmp_dir("dialog-err");
        let cfg_path = dir.join("config.json");

        apply_dialog_action(
            &mut pd,
            &mut cfg,
            &cfg_path,
            genesis(),
            "6button",
            Some(DialogAction::Ok),
        );
        let kept = pd.expect("dialog kept");
        assert!(kept.error.is_some());
        assert_eq!(kept.name, "new");
        cleanup(&dir);
    }
}
