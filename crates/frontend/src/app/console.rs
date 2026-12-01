//! Console resolution from a session and ROM.

use crate::session::SessionView;
use app_config::{console_for_rom, AppConfig, Console, ConsoleDb};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

pub fn console_has_enabled_core(
    config: &AppConfig,
    available_cores: &[(String, PathBuf)],
    console_key: &str,
) -> bool {
    if console_key == "standalone" {
        return available_cores.iter().any(|(stem, _)| {
            config.core_management.is_enabled(stem)
                && app_config::CoreInfo::lookup(stem).is_some_and(|info| info.standalone)
        });
    }
    available_cores.iter().any(|(stem, _)| {
        config.core_management.is_enabled(stem)
            && app_config::CoreInfo::lookup(stem)
                .is_some_and(|info| info.systems.contains(&console_key))
    })
}

pub fn enabled_consoles_sorted(
    config: &AppConfig,
    available_cores: &[(String, PathBuf)],
) -> Vec<&'static Console> {
    let mut v: Vec<&'static Console> = ConsoleDb::iter()
        .filter(|c| console_has_enabled_core(config, available_cores, c.key))
        .collect();
    v.sort_by_key(|c| c.display_name.to_lowercase());
    v
}

/// `input_tab_console` is the per-tab console picker state (id -> key).
pub fn resolve_tab_console(
    input_tab_console: &HashMap<u64, String>,
    session: Option<&Arc<SessionView>>,
) -> Option<&'static Console> {
    let session_id = session.map(|s| s.id).unwrap_or(0);

    if let Some(key) = input_tab_console.get(&session_id) {
        if let Some(c) = ConsoleDb::lookup(key) {
            return Some(c);
        }
    }

    if let Some(s) = session {
        if s.last_standalone_stem.lock().unwrap().is_some() {
            if let Some(c) = ConsoleDb::lookup("standalone") {
                return Some(c);
            }
        }
        let systems = s.core_systems();
        let rom = s.last_rom.lock().unwrap().clone();
        let detected = match rom {
            Some(p) => console_for_rom(&systems, &p),
            None => systems.first().and_then(|k| ConsoleDb::lookup(k)),
        };
        if let Some(c) = detected {
            return Some(c);
        }
    }

    ConsoleDb::iter().next()
}

pub fn resolve_runtime_console(session: Option<&Arc<SessionView>>) -> Option<&'static Console> {
    if let Some(s) = session {
        if s.last_standalone_stem.lock().unwrap().is_some() {
            if let Some(c) = ConsoleDb::lookup("standalone") {
                return Some(c);
            }
        }
        let systems = s.core_systems();
        let rom = s.last_rom.lock().unwrap().clone();
        let detected = match rom {
            Some(p) => console_for_rom(&systems, &p),
            None => systems.first().and_then(|k| ConsoleDb::lookup(k)),
        };
        if let Some(c) = detected {
            return Some(c);
        }
    }

    ConsoleDb::iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn config() -> AppConfig {
        serde_json::from_str(include_str!("../../../../config.json")).unwrap()
    }

    fn cores(stems: &[&str]) -> Vec<(String, PathBuf)> {
        stems
            .iter()
            .map(|s| (s.to_string(), PathBuf::from(format!("/cores/{}.so", s))))
            .collect()
    }

    #[test]
    fn console_has_enabled_core_true_for_default_enabled_core() {
        let cfg = config();
        let available = cores(&["genesis_plus_gx_libretro"]);
        assert!(console_has_enabled_core(&cfg, &available, "genesis"));
    }

    #[test]
    fn console_has_enabled_core_false_when_core_missing() {
        let cfg = config();
        let available: Vec<(String, PathBuf)> = vec![];
        assert!(!console_has_enabled_core(&cfg, &available, "genesis"));
    }

    #[test]
    fn console_has_enabled_core_false_when_core_disabled() {
        let mut cfg = config();
        cfg.core_management
            .disabled_bundled
            .push("genesis_plus_gx_libretro".to_string());
        let available = cores(&["genesis_plus_gx_libretro"]);
        assert!(!console_has_enabled_core(&cfg, &available, "genesis"));
    }

    #[test]
    fn console_has_enabled_core_standalone_requires_standalone_core() {
        let cfg = config();
        let available = cores(&["2048_libretro"]);
        assert!(console_has_enabled_core(&cfg, &available, "standalone"));
        let available = cores(&["genesis_plus_gx_libretro"]);
        assert!(!console_has_enabled_core(&cfg, &available, "standalone"));
    }

    #[test]
    fn enabled_consoles_sorted_empty_with_no_cores() {
        let cfg = config();
        let v = enabled_consoles_sorted(&cfg, &[]);
        assert!(v.is_empty());
    }

    #[test]
    fn enabled_consoles_sorted_alphabetical() {
        let cfg = config();
        let available = cores(&[
            "genesis_plus_gx_libretro",
            "snes9x_libretro",
            "fceumm_libretro",
        ]);
        let v = enabled_consoles_sorted(&cfg, &available);
        assert!(v.len() >= 3);
        let names: Vec<&str> = v.iter().map(|c| c.display_name).collect();
        let mut sorted = names.clone();
        sorted.sort_by_key(|s| s.to_lowercase());
        assert_eq!(names, sorted);
    }

    #[test]
    fn resolve_tab_console_falls_back_to_first_when_no_session() {
        let map = HashMap::new();
        let c = resolve_tab_console(&map, None).expect("fallback console");
        assert_eq!(c.key, "dos");
    }

    #[test]
    fn resolve_tab_console_uses_picker_override() {
        let mut map = HashMap::new();
        map.insert(0u64, "snes".to_string());
        let c = resolve_tab_console(&map, None).expect("override console");
        assert_eq!(c.key, "snes");
    }

    #[test]
    fn resolve_runtime_console_falls_back_when_nothing_known() {
        let c = resolve_runtime_console(None).expect("fallback");
        assert_eq!(c.key, "dos");
    }
}
