//! Profile dialog types and constructors.

use app_config::{Console, ConsoleInput};

#[derive(Debug, Clone)]
pub enum ProfileDialogKind {
    New,
    Copy,
    Rename { old: String },
    Delete { target: String },
}

#[derive(Debug, Clone)]
pub struct ProfileDialog {
    pub kind: ProfileDialogKind,
    pub name: String,
    pub error: Option<String>,
}

pub enum DialogAction {
    Ok,
    Cancel,
}

impl ProfileDialog {
    pub fn title_key(&self) -> &'static str {
        match self.kind {
            ProfileDialogKind::New => "profile_new_title",
            ProfileDialogKind::Copy => "profile_copy_title",
            ProfileDialogKind::Rename { .. } => "profile_rename_title",
            ProfileDialogKind::Delete { .. } => "profile_delete_title",
        }
    }
}

pub struct ReadState {
    pub active_key: String,
    pub is_default: bool,
    pub user_pads: Vec<String>,
    pub current_is_user: bool,
}

pub fn read_state(console: &Console, cfg: Option<&ConsoleInput>) -> ReadState {
    let active_pad = cfg.and_then(|c| c.active_pad.clone());
    let is_default = active_pad.is_none();
    let active_key = active_pad.unwrap_or_else(|| console.default_pad.to_string());
    let mut user_pads: Vec<String> = cfg
        .map(|c| c.user_pads.keys().cloned().collect())
        .unwrap_or_default();
    user_pads.sort();
    let current_is_user = cfg.is_some_and(|c| c.user_pads.contains_key(&active_key));
    ReadState {
        active_key,
        is_default,
        user_pads,
        current_is_user,
    }
}

pub fn dialog_for_new() -> ProfileDialog {
    ProfileDialog {
        kind: ProfileDialogKind::New,
        name: String::new(),
        error: None,
    }
}

pub fn dialog_for_copy(name: String) -> ProfileDialog {
    ProfileDialog {
        kind: ProfileDialogKind::Copy,
        name,
        error: None,
    }
}

pub fn dialog_for_rename(current: String) -> ProfileDialog {
    ProfileDialog {
        kind: ProfileDialogKind::Rename {
            old: current.clone(),
        },
        name: current,
        error: None,
    }
}

pub fn dialog_for_delete(current: String) -> ProfileDialog {
    ProfileDialog {
        kind: ProfileDialogKind::Delete { target: current },
        name: String::new(),
        error: None,
    }
}
