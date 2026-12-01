//! Profile lifecycle helpers: display name resolution, suggested copy
//! names, name validation, and create/copy/rename/delete operations
//! against `ConsoleInput.user_pads`.

use app_config::{Console, ConsoleDb, ConsoleInput, UserPad};
use std::collections::HashMap;

fn pad_display_name(console: &Console, key: &str) -> String {
    console
        .pads
        .iter()
        .find(|p| p.key == key)
        .map(|p| p.display_name.to_string())
        .unwrap_or_else(|| key.to_string())
}

pub fn current_profile_display(console: &Console, cfg: Option<&ConsoleInput>) -> String {
    let active = cfg.and_then(|c| c.active_pad.as_deref());
    let resolved = active.unwrap_or(console.default_pad);
    let user_pad = cfg.and_then(|c| c.user_pads.get(resolved));
    let has_overrides = user_pad.map(|p| !p.overrides.is_empty()).unwrap_or(false);
    let is_default = active.is_none();

    let display_name = if user_pad.is_some() && ConsoleDb::pad(console, resolved).is_none() {
        resolved.to_string()
    } else {
        pad_display_name(console, resolved)
    };

    if is_default && !has_overrides {
        format!("{} (default)", display_name)
    } else {
        display_name
    }
}

pub fn suggested_copy_name(console: &Console, cfg: Option<&ConsoleInput>) -> String {
    let resolved = cfg
        .and_then(|c| c.active_pad.clone())
        .unwrap_or_else(|| console.default_pad.to_string());
    for i in 1..100 {
        let candidate = if i == 1 {
            format!("{} copy", resolved)
        } else {
            format!("{} copy {}", resolved, i)
        };
        let collides_shipped = console.pads.iter().any(|p| p.key == candidate);
        let collides_user = cfg.is_some_and(|c| c.user_pads.contains_key(&candidate));
        if !collides_shipped && !collides_user {
            return candidate;
        }
    }
    format!("{} copy {}", resolved, std::process::id())
}

fn validate_new_name(console: &Console, cfg: &ConsoleInput, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Name cannot be empty".into());
    }
    if console.pads.iter().any(|p| p.key == name) {
        return Err("Name conflicts with a shipped pad".into());
    }
    if cfg.user_pads.contains_key(name) {
        return Err("A profile with this name already exists".into());
    }
    Ok(())
}

pub fn create_profile_from(
    console: &Console,
    cfg: &mut ConsoleInput,
    base_key: &str,
    name: String,
) -> Result<(), String> {
    validate_new_name(console, cfg, &name)?;
    let (base, overrides) = match cfg.user_pads.get(base_key) {
        Some(existing) => (existing.base.clone(), existing.overrides.clone()),
        None => (base_key.to_string(), HashMap::new()),
    };
    cfg.user_pads.insert(name, UserPad { base, overrides });
    Ok(())
}

pub fn create_profile(
    console: &Console,
    cfg: &mut ConsoleInput,
    effective_key: &str,
    name: String,
) -> Result<(), String> {
    create_profile_from(console, cfg, effective_key, name.clone())?;
    cfg.active_pad = Some(name);
    Ok(())
}

pub fn rename_profile(cfg: &mut ConsoleInput, old: &str, new: &str) -> Result<(), String> {
    if new.trim().is_empty() {
        return Err("Name cannot be empty".into());
    }
    if old == new {
        return Ok(());
    }
    if !cfg.user_pads.contains_key(old) {
        return Err("Not a user profile".into());
    }
    if cfg.user_pads.contains_key(new) {
        return Err("A profile with this name already exists".into());
    }
    let pad = cfg.user_pads.remove(old).unwrap();
    cfg.user_pads.insert(new.to_string(), pad);
    if cfg.active_pad.as_deref() == Some(old) {
        cfg.active_pad = Some(new.to_string());
    }
    Ok(())
}

pub fn delete_profile(
    cfg: &mut ConsoleInput,
    name: &str,
    _base_dir: Option<&std::path::Path>,
) -> Result<usize, String> {
    if cfg.user_pads.remove(name).is_none() {
        return Err("Not a user profile".into());
    }
    if cfg.active_pad.as_deref() == Some(name) {
        cfg.active_pad = None;
    }
    Ok(0)
}
