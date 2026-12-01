//! Core-options resolution for a ROM about to be loaded.

use crate::session::SessionView;
use app_config::{AppConfig, ConsoleDb};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Merge `config.core_options[<stem>]` for the core that will run
/// after `LoadGame` (target if a swap is predicted, current otherwise).
///
/// `console_hint` is `Some(key)` when the caller knows the console
/// (library click) and `None` for the ROM picker.
pub fn resolve_core_options(
    config: &AppConfig,
    _config_path: &Path,
    session: &Arc<SessionView>,
    rom_path: &Path,
    console_hint: Option<&str>,
) -> Vec<(String, String)> {
    let current_stem = session
        .core_path
        .lock()
        .unwrap()
        .file_stem()
        .and_then(|s| s.to_str())
        .map(String::from)
        .unwrap_or_default();
    let predicted = predict_target_core_stem(rom_path, console_hint);

    let target_stem: Option<&str> = predicted
        .as_deref()
        .filter(|p| !p.is_empty() && *p != current_stem.as_str());
    let swap_happening = target_stem.is_some();
    let effective_stem = target_stem.unwrap_or(current_stem.as_str());

    let options_snapshot: Option<retro_core::options::CoreOptions> = if swap_happening {
        None
    } else {
        Some(session.shared_state.options.lock().unwrap().clone())
    };

    let mut out: HashMap<String, String> = HashMap::new();

    if let Some(cfg) = config.core_options.get(effective_stem) {
        for (k, v) in cfg {
            if let Some(opts) = &options_snapshot {
                if !should_forward_core_option(k, v, opts) {
                    continue;
                }
            }
            out.insert(k.clone(), v.clone());
        }
    }

    out.into_iter().collect()
}

fn predict_target_core_stem(rom_path: &Path, console_hint: Option<&str>) -> Option<String> {
    if let Some(key) = console_hint {
        if let Some(console) = ConsoleDb::lookup(key) {
            return console.preferred_core.map(String::from);
        }
    }
    let ext = rom_path.extension()?.to_str()?.to_ascii_lowercase();
    let console = ConsoleDb::iter().find(|c| {
        c.rom_extensions
            .iter()
            .any(|e| e.eq_ignore_ascii_case(&ext))
    })?;
    console.preferred_core.map(String::from)
}

fn should_forward_core_option(
    key: &str,
    value: &str,
    options: &retro_core::options::CoreOptions,
) -> bool {
    if options.options.is_empty() {
        return true;
    }
    let Some(option) = options.options.iter().find(|o| o.key == key) else {
        return false;
    };
    is_valid_core_option_value(value, option)
}

fn is_valid_core_option_value(value: &str, option: &retro_core::options::CoreOption) -> bool {
    if option.values.is_empty() {
        return true;
    }
    if option.values.iter().any(|v| v.value == value) {
        return true;
    }

    let mut min_f = f64::INFINITY;
    let mut max_f = f64::NEG_INFINITY;
    for v in &option.values {
        let Ok(f) = v.value.parse::<f64>() else {
            return false;
        };
        if !f.is_finite() {
            return false;
        }
        if f < min_f {
            min_f = f;
        }
        if f > max_f {
            max_f = f;
        }
    }

    let Ok(f) = value.parse::<f64>() else {
        return false;
    };
    if !f.is_finite() {
        return false;
    }
    f >= min_f && f <= max_f
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_core::options::{CoreOption, CoreOptionValue};

    fn opt(values: &[(&str, &str)]) -> CoreOption {
        CoreOption {
            key: "k".into(),
            desc: "d".into(),
            info: "i".into(),
            default_value: values.first().map(|(v, _)| *v).unwrap_or("").into(),
            values: values
                .iter()
                .map(|(v, l)| CoreOptionValue {
                    value: (*v).into(),
                    label: (*l).into(),
                })
                .collect(),
            category: None,
        }
    }

    #[test]
    fn predict_uses_console_hint() {
        let stem = predict_target_core_stem(Path::new("/roms/whatever.md"), Some("genesis"));
        assert_eq!(stem.as_deref(), Some("genesis_plus_gx_libretro"));
    }

    #[test]
    fn predict_falls_back_to_extension() {
        let stem = predict_target_core_stem(Path::new("/roms/Sonic.md"), None);
        assert_eq!(stem.as_deref(), Some("genesis_plus_gx_libretro"));
    }

    #[test]
    fn predict_unknown_extension_is_none() {
        let stem = predict_target_core_stem(Path::new("/roms/README.xyz"), None);
        assert!(stem.is_none());
    }

    #[test]
    fn predict_unknown_console_hint_falls_back_to_extension() {
        let stem = predict_target_core_stem(Path::new("/roms/Sonic.md"), Some("nonsense"));
        assert_eq!(stem.as_deref(), Some("genesis_plus_gx_libretro"));
    }

    #[test]
    fn is_valid_core_option_value_accepts_empty_values() {
        assert!(is_valid_core_option_value("anything", &opt(&[])));
    }

    #[test]
    fn is_valid_core_option_value_accepts_exact_match() {
        let o = opt(&[("a", "A"), ("b", "B")]);
        assert!(is_valid_core_option_value("a", &o));
        assert!(is_valid_core_option_value("b", &o));
        assert!(!is_valid_core_option_value("c", &o));
    }

    #[test]
    fn is_valid_core_option_value_accepts_numeric_in_range() {
        let o = opt(&[("1", "1x"), ("4", "4x")]);
        assert!(is_valid_core_option_value("1", &o));
        assert!(is_valid_core_option_value("2", &o));
        assert!(is_valid_core_option_value("3", &o));
        assert!(is_valid_core_option_value("4", &o));
        assert!(!is_valid_core_option_value("0", &o));
        assert!(!is_valid_core_option_value("5", &o));
    }

    #[test]
    fn is_valid_core_option_value_rejects_non_numeric_non_match() {
        let o = opt(&[("alpha", "A"), ("beta", "B")]);
        assert!(!is_valid_core_option_value("gamma", &o));
    }

    #[test]
    fn should_forward_accepts_empty_options_snapshot() {
        let empty = retro_core::options::CoreOptions::default();
        assert!(should_forward_core_option("k", "v", &empty));
    }

    #[test]
    fn should_forward_rejects_unknown_key_when_options_present() {
        let mut opts = retro_core::options::CoreOptions::default();
        opts.options.push(opt(&[("a", "A")]));
        assert!(should_forward_core_option("k", "a", &opts));
        assert!(!should_forward_core_option("unknown", "x", &opts));
    }
}
