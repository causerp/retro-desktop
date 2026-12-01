//! GUI-level keyboard shortcuts inventory.

use app_config::{AppConfig, KeyCombo};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutGate {
    Always,
    Osd,
    App,
    EguiZoom,
    EguiQuit,
    Essential,
}

pub struct GuiShortcut {
    pub label_key: &'static str,
    pub default_binding: Option<KeyCombo>,
    pub combo: &'static str,
    pub gate: ShortcutGate,
}

pub static SHORTCUTS: LazyLock<Vec<GuiShortcut>> = LazyLock::new(|| {
    vec![
        GuiShortcut {
            label_key: "shortcut_in_game_osd",
            default_binding: None,
            combo: "Esc",
            gate: ShortcutGate::Osd,
        },
        GuiShortcut {
            label_key: "file_new_tab",
            default_binding: Some(KeyCombo::with_ctrl("T")),
            combo: "Ctrl+T",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "file_close_tab",
            default_binding: Some(KeyCombo::with_ctrl("W")),
            combo: "Ctrl+W",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_next_tab",
            default_binding: Some(KeyCombo::with_ctrl("Tab")),
            combo: "Ctrl+Tab",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_prev_tab",
            default_binding: Some(KeyCombo::with_ctrl_shift("Tab")),
            combo: "Ctrl+Shift+Tab",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_toggle_fullscreen",
            default_binding: Some(KeyCombo::plain("F11")),
            combo: "F11",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_fast_forward",
            default_binding: Some(KeyCombo::plain("Tab")),
            combo: "Tab (hold)",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_rewind",
            default_binding: Some(KeyCombo::plain("Backslash")),
            combo: "\\ (hold)",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_save_screenshot",
            default_binding: None,
            combo: "",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_quicksave",
            default_binding: Some(KeyCombo::plain("F5")),
            combo: "F5",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_quickload",
            default_binding: Some(KeyCombo::plain("F8")),
            combo: "F8",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_release_mouse",
            default_binding: None,
            combo: "Ctrl+Alt",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "shortcut_close_window",
            default_binding: None,
            combo: "Alt+F4",
            gate: ShortcutGate::Always,
        },
        GuiShortcut {
            label_key: "toolbar_open_rom",
            default_binding: Some(KeyCombo::with_ctrl("O")),
            combo: "Ctrl+O",
            gate: ShortcutGate::App,
        },
        GuiShortcut {
            label_key: "shortcut_reset_game",
            default_binding: Some(KeyCombo::with_ctrl("R")),
            combo: "Ctrl+R",
            gate: ShortcutGate::App,
        },
        GuiShortcut {
            label_key: "shortcut_show_logs",
            default_binding: Some(KeyCombo::with_ctrl("L")),
            combo: "Ctrl+L",
            gate: ShortcutGate::App,
        },
        GuiShortcut {
            label_key: "settings",
            default_binding: Some(KeyCombo::with_ctrl("Comma")),
            combo: "Ctrl+,",
            gate: ShortcutGate::App,
        },
        GuiShortcut {
            label_key: "view_zoom_in",
            default_binding: None,
            combo: "Ctrl+=",
            gate: ShortcutGate::EguiZoom,
        },
        GuiShortcut {
            label_key: "view_zoom_out",
            default_binding: None,
            combo: "Ctrl+-",
            gate: ShortcutGate::EguiZoom,
        },
        GuiShortcut {
            label_key: "view_zoom_reset",
            default_binding: None,
            combo: "Ctrl+0",
            gate: ShortcutGate::EguiZoom,
        },
        GuiShortcut {
            label_key: "file_quit",
            default_binding: None,
            combo: "Ctrl+Q",
            gate: ShortcutGate::EguiQuit,
        },
        GuiShortcut {
            label_key: "shortcut_cut_copy_paste",
            default_binding: None,
            combo: "Ctrl+X / C / V",
            gate: ShortcutGate::Essential,
        },
        GuiShortcut {
            label_key: "shortcut_undo_redo",
            default_binding: None,
            combo: "Ctrl+Z / Ctrl+Shift+Z",
            gate: ShortcutGate::Essential,
        },
        GuiShortcut {
            label_key: "shortcut_select_all",
            default_binding: None,
            combo: "Ctrl+A",
            gate: ShortcutGate::Essential,
        },
        GuiShortcut {
            label_key: "shortcut_delete_word",
            default_binding: None,
            combo: "Ctrl+Backspace / Ctrl+Delete",
            gate: ShortcutGate::Essential,
        },
        GuiShortcut {
            label_key: "shortcut_focus_next_prev",
            default_binding: None,
            combo: "Tab / Shift+Tab",
            gate: ShortcutGate::Essential,
        },
        GuiShortcut {
            label_key: "shortcut_activate_dismiss",
            default_binding: None,
            combo: "Space / Enter / Escape",
            gate: ShortcutGate::Essential,
        },
    ]
});

/// Resolve the effective binding for `label_key`: explicit config
/// binding if any, else `SHORTCUTS` default. `None` when the shortcut
/// has no default and the user has not bound one.
pub fn current_binding(config: &AppConfig, label_key: &str) -> Option<KeyCombo> {
    if let Some(v) = config.shortcuts.bindings.get(label_key) {
        return v.first().cloned();
    }
    SHORTCUTS
        .iter()
        .find(|s| s.label_key == label_key)
        .and_then(|s| s.default_binding.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> AppConfig {
        serde_json::from_str(include_str!("../../../../config.json")).unwrap()
    }

    #[test]
    fn default_binding_when_no_override() {
        let cfg = config();
        let b = current_binding(&cfg, "toolbar_open_rom").expect("default");
        assert_eq!(b.key, "O");
        assert!(b.ctrl);
    }

    #[test]
    fn override_wins_over_default() {
        let mut cfg = config();
        cfg.shortcuts
            .bindings
            .insert("toolbar_open_rom".into(), vec![KeyCombo::with_ctrl("N")]);
        let b = current_binding(&cfg, "toolbar_open_rom").expect("override");
        assert_eq!(b.key, "N");
    }

    #[test]
    fn empty_override_unbinds() {
        let mut cfg = config();
        cfg.shortcuts
            .bindings
            .insert("toolbar_open_rom".into(), vec![]);
        assert!(current_binding(&cfg, "toolbar_open_rom").is_none());
    }

    #[test]
    fn no_default_no_override_returns_none() {
        let cfg = config();
        assert!(current_binding(&cfg, "file_quit").is_none());
    }
}
