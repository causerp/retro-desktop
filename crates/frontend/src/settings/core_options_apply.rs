//! Write-back handlers for core-option edits. Core options are global
//! per core; there is no per-game scope.

use crate::session::SessionApi;
use crate::settings::CoreSettingsScope;
use app_config::AppConfig;
use retro_core::introspect::IntrospectOutput;
use retro_core::options::{CoreCategory, CoreOption, CoreOptionValue, CoreOptions};
use std::path::Path;

/// The running session id, when a worker should receive the update.
#[derive(Clone, Debug)]
pub struct SessionContext {
    pub id: u64,
}

/// Persist one option edit and forward it to the running worker.
#[allow(clippy::too_many_arguments)]
pub fn apply_set_core_option(
    config: &mut AppConfig,
    config_path: &Path,
    api: &SessionApi,
    session: Option<SessionContext>,
    core_stem: &str,
    scope: CoreSettingsScope,
    key: &str,
    value: String,
) -> Result<(), String> {
    match scope {
        CoreSettingsScope::Core => {}
    }
    config
        .core_options
        .entry(core_stem.to_string())
        .or_default()
        .insert(key.to_string(), value.clone());
    config.save(config_path);
    if let Some(s) = session {
        api.set_core_options(s.id, vec![(key.to_string(), value)]);
    }
    Ok(())
}

/// Remove one override, falling back to the option's declared default.
#[allow(clippy::too_many_arguments)]
pub fn apply_reset_core_option(
    config: &mut AppConfig,
    config_path: &Path,
    api: &SessionApi,
    session: Option<SessionContext>,
    core_stem: &str,
    scope: CoreSettingsScope,
    key: &str,
    default: &str,
) -> Result<(), String> {
    match scope {
        CoreSettingsScope::Core => {}
    }
    if let Some(map) = config.core_options.get_mut(core_stem) {
        map.remove(key);
        if map.is_empty() {
            config.core_options.remove(core_stem);
        }
    }
    config.save(config_path);
    if let Some(s) = session {
        api.set_core_options(s.id, vec![(key.to_string(), default.to_string())]);
    }
    Ok(())
}

/// Reset all core-option overrides, optionally limited to a category.
#[allow(clippy::too_many_arguments)]
pub fn apply_reset_all_core_options(
    config: &mut AppConfig,
    config_path: &Path,
    api: &SessionApi,
    session: Option<SessionContext>,
    core_stem: &str,
    scope: CoreSettingsScope,
    category_filter: Option<&str>,
    declared: Option<&CoreOptions>,
) -> Result<(), String> {
    match scope {
        CoreSettingsScope::Core => {}
    }
    let mut resolved_pairs: Vec<(String, String)> = Vec::new();
    if let Some(map) = config.core_options.get_mut(core_stem) {
        let keys_to_remove: Vec<String> = map
            .keys()
            .filter(|k| matches_category(declared, k, category_filter))
            .cloned()
            .collect();
        if let Some(opts) = declared {
            for key in &keys_to_remove {
                if let Some(opt) = opts.options.iter().find(|o| &o.key == key) {
                    resolved_pairs.push((key.clone(), opt.default_value.clone()));
                }
            }
        }
        for key in keys_to_remove {
            map.remove(&key);
        }
        if map.is_empty() {
            config.core_options.remove(core_stem);
        }
    }
    config.save(config_path);
    if let Some(s) = session {
        if !resolved_pairs.is_empty() {
            api.set_core_options(s.id, resolved_pairs);
        }
    }
    Ok(())
}

pub fn introspect_to_core_options(out: &IntrospectOutput) -> CoreOptions {
    CoreOptions {
        categories: out
            .categories
            .iter()
            .map(|c| CoreCategory {
                key: c.key.clone(),
                desc: c.desc.clone(),
            })
            .collect(),
        options: out
            .options
            .iter()
            .map(|o| CoreOption {
                key: o.key.clone(),
                desc: o.desc.clone(),
                info: o.info.clone(),
                default_value: o.default_value.clone(),
                category: o.category.clone(),
                values: o
                    .values
                    .iter()
                    .map(|v| CoreOptionValue {
                        value: v.value.clone(),
                        label: v.label.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn matches_category(
    declared: Option<&CoreOptions>,
    key: &str,
    category_filter: Option<&str>,
) -> bool {
    match category_filter {
        None => true,
        Some("__general__") => declared
            .and_then(|o| o.options.iter().find(|opt| opt.key == key))
            .is_some_and(|opt| opt.category.is_none()),
        Some(cat) => {
            declared
                .and_then(|o| o.options.iter().find(|opt| opt.key == key))
                .and_then(|opt| opt.category.as_deref())
                == Some(cat)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionCmd;
    use retro_core::ipc::ControlMsg;
    use std::path::PathBuf;

    fn config() -> AppConfig {
        serde_json::from_str(include_str!("../../../../config.json")).unwrap()
    }

    fn tmp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "retro-frontend-coreopt-{}-{}",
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

    fn ctx() -> SessionContext {
        SessionContext { id: 42 }
    }

    fn declared_defaults() -> CoreOptions {
        CoreOptions {
            categories: vec![CoreCategory {
                key: "video".into(),
                desc: "Video".into(),
            }],
            options: vec![
                CoreOption {
                    key: "region".into(),
                    desc: "Region".into(),
                    info: String::new(),
                    default_value: "usa".into(),
                    values: vec![],
                    category: None,
                },
                CoreOption {
                    key: "scale".into(),
                    desc: "Scale".into(),
                    info: String::new(),
                    default_value: "1x".into(),
                    values: vec![],
                    category: Some("video".into()),
                },
            ],
        }
    }

    #[test]
    fn set_core_scope_writes_config_without_ipc_when_no_session() {
        let dir = tmp_dir("set-core-nosession");
        let cfg_path = dir.join("config.json");
        let mut cfg = config();
        let (api, rx) = SessionApi::channel();

        apply_set_core_option(
            &mut cfg,
            &cfg_path,
            &api,
            None,
            "genesis_plus_gx_libretro",
            CoreSettingsScope::Core,
            "region",
            "eur".into(),
        )
        .unwrap();

        assert_eq!(
            cfg.core_options
                .get("genesis_plus_gx_libretro")
                .and_then(|m| m.get("region")),
            Some(&"eur".to_string())
        );
        let on_disk: AppConfig =
            serde_json::from_str(&std::fs::read_to_string(&cfg_path).unwrap()).unwrap();
        assert_eq!(
            on_disk
                .core_options
                .get("genesis_plus_gx_libretro")
                .and_then(|m| m.get("region")),
            Some(&"eur".to_string())
        );
        assert!(rx.try_recv().is_err(), "no session -> no IPC");
        cleanup(&dir);
    }

    #[test]
    fn set_core_scope_with_session_sends_ipc() {
        let dir = tmp_dir("set-core-ipc");
        let cfg_path = dir.join("config.json");
        let mut cfg = config();
        let (api, rx) = SessionApi::channel();

        apply_set_core_option(
            &mut cfg,
            &cfg_path,
            &api,
            Some(ctx()),
            "genesis_plus_gx_libretro",
            CoreSettingsScope::Core,
            "region",
            "eur".into(),
        )
        .unwrap();

        match rx.try_recv().unwrap() {
            SessionCmd::Control {
                id: 42,
                msg: ControlMsg::SetCoreOptions { values },
            } => assert_eq!(values, vec![("region".to_string(), "eur".to_string())]),
            other => panic!("unexpected: {}", other.label()),
        }
        cleanup(&dir);
    }

    #[test]
    fn reset_core_scope_removes_key_and_sends_default() {
        let dir = tmp_dir("reset-core");
        let cfg_path = dir.join("config.json");
        let mut cfg = config();
        cfg.core_options
            .entry("genesis_plus_gx_libretro".to_string())
            .or_default()
            .insert("region".to_string(), "eur".to_string());
        let (api, rx) = SessionApi::channel();

        apply_reset_core_option(
            &mut cfg,
            &cfg_path,
            &api,
            Some(ctx()),
            "genesis_plus_gx_libretro",
            CoreSettingsScope::Core,
            "region",
            "usa",
        )
        .unwrap();

        assert!(!cfg.core_options.contains_key("genesis_plus_gx_libretro"));
        match rx.try_recv().unwrap() {
            SessionCmd::Control {
                id: 42,
                msg: ControlMsg::SetCoreOptions { values },
            } => assert_eq!(values, vec![("region".to_string(), "usa".to_string())]),
            other => panic!("unexpected: {}", other.label()),
        }
        cleanup(&dir);
    }

    #[test]
    fn reset_core_scope_with_no_prior_still_sends_default() {
        let dir = tmp_dir("reset-core-noprior");
        let cfg_path = dir.join("config.json");
        let mut cfg = config();
        let (api, rx) = SessionApi::channel();

        apply_reset_core_option(
            &mut cfg,
            &cfg_path,
            &api,
            Some(ctx()),
            "genesis_plus_gx_libretro",
            CoreSettingsScope::Core,
            "region",
            "usa",
        )
        .unwrap();

        match rx.try_recv().unwrap() {
            SessionCmd::Control {
                msg: ControlMsg::SetCoreOptions { values },
                ..
            } => assert_eq!(values, vec![("region".to_string(), "usa".to_string())]),
            other => panic!("unexpected: {}", other.label()),
        }
        cleanup(&dir);
    }

    #[test]
    fn reset_all_core_scope_no_filter_wipes_everything() {
        let dir = tmp_dir("resetall-core");
        let cfg_path = dir.join("config.json");
        let mut cfg = config();
        let m = cfg
            .core_options
            .entry("genesis_plus_gx_libretro".to_string())
            .or_default();
        m.insert("region".to_string(), "eur".to_string());
        m.insert("overscan".to_string(), "on".to_string());
        let (api, rx) = SessionApi::channel();

        apply_reset_all_core_options(
            &mut cfg,
            &cfg_path,
            &api,
            Some(ctx()),
            "genesis_plus_gx_libretro",
            CoreSettingsScope::Core,
            None,
            None,
        )
        .unwrap();

        assert!(!cfg.core_options.contains_key("genesis_plus_gx_libretro"));
        assert!(
            rx.try_recv().is_err(),
            "no declared -> nothing to resolve -> no IPC"
        );
        cleanup(&dir);
    }

    #[test]
    fn reset_all_core_scope_with_declared_sends_ipc_per_key() {
        let dir = tmp_dir("resetall-core-declared");
        let cfg_path = dir.join("config.json");
        let mut cfg = config();
        let m = cfg
            .core_options
            .entry("genesis_plus_gx_libretro".to_string())
            .or_default();
        m.insert("region".to_string(), "eur".to_string());
        m.insert("scale".to_string(), "4x".to_string());
        let declared = declared_defaults();
        let (api, rx) = SessionApi::channel();

        apply_reset_all_core_options(
            &mut cfg,
            &cfg_path,
            &api,
            Some(ctx()),
            "genesis_plus_gx_libretro",
            CoreSettingsScope::Core,
            None,
            Some(&declared),
        )
        .unwrap();

        match rx.try_recv().unwrap() {
            SessionCmd::Control {
                id,
                msg: ControlMsg::SetCoreOptions { mut values },
            } => {
                assert_eq!(id, 42);
                values.sort();
                assert_eq!(
                    values,
                    vec![
                        ("region".to_string(), "usa".to_string()),
                        ("scale".to_string(), "1x".to_string()),
                    ]
                );
            }
            other => panic!("unexpected: {}", other.label()),
        }
        cleanup(&dir);
    }

    #[test]
    fn reset_all_core_scope_category_filter_only_touches_that_category() {
        let dir = tmp_dir("resetall-core-cat");
        let cfg_path = dir.join("config.json");
        let mut cfg = config();
        let m = cfg
            .core_options
            .entry("genesis_plus_gx_libretro".to_string())
            .or_default();
        m.insert("region".to_string(), "eur".to_string());
        m.insert("scale".to_string(), "4x".to_string());
        let declared = declared_defaults();
        let (api, rx) = SessionApi::channel();

        apply_reset_all_core_options(
            &mut cfg,
            &cfg_path,
            &api,
            Some(ctx()),
            "genesis_plus_gx_libretro",
            CoreSettingsScope::Core,
            Some("video"),
            Some(&declared),
        )
        .unwrap();

        let remaining = cfg
            .core_options
            .get("genesis_plus_gx_libretro")
            .expect("stem still has region override");
        assert!(remaining.contains_key("region"));
        assert!(!remaining.contains_key("scale"));

        match rx.try_recv().unwrap() {
            SessionCmd::Control {
                msg: ControlMsg::SetCoreOptions { values },
                ..
            } => assert_eq!(values, vec![("scale".to_string(), "1x".to_string())]),
            other => panic!("unexpected: {}", other.label()),
        }
        cleanup(&dir);
    }

    #[test]
    fn reset_all_core_scope_general_filter_matches_only_uncategorized() {
        let dir = tmp_dir("resetall-general");
        let cfg_path = dir.join("config.json");
        let mut cfg = config();
        let m = cfg
            .core_options
            .entry("genesis_plus_gx_libretro".to_string())
            .or_default();
        m.insert("region".to_string(), "eur".to_string());
        m.insert("scale".to_string(), "4x".to_string());
        let declared = declared_defaults();
        let (api, _rx) = SessionApi::channel();

        apply_reset_all_core_options(
            &mut cfg,
            &cfg_path,
            &api,
            Some(ctx()),
            "genesis_plus_gx_libretro",
            CoreSettingsScope::Core,
            Some("__general__"),
            Some(&declared),
        )
        .unwrap();

        let remaining = cfg.core_options.get("genesis_plus_gx_libretro").unwrap();
        assert!(!remaining.contains_key("region"));
        assert!(remaining.contains_key("scale"));
        cleanup(&dir);
    }

    #[test]
    fn introspect_to_core_options_roundtrips() {
        use retro_core::introspect::{IntrospectCategory, IntrospectOption, IntrospectOptionValue};
        let out = IntrospectOutput {
            api_version: 1,
            library_name: "Test".into(),
            library_version: "1.0".into(),
            supports_no_game: false,
            categories: vec![IntrospectCategory {
                key: "video".into(),
                desc: "Video".into(),
            }],
            options: vec![IntrospectOption {
                key: "res".into(),
                desc: "Resolution".into(),
                info: String::new(),
                default_value: "1x".into(),
                category: Some("video".into()),
                values: vec![
                    IntrospectOptionValue {
                        value: "1x".into(),
                        label: "1x".into(),
                    },
                    IntrospectOptionValue {
                        value: "2x".into(),
                        label: "2x".into(),
                    },
                ],
            }],
        };
        let opts = introspect_to_core_options(&out);
        assert_eq!(opts.categories.len(), 1);
        assert_eq!(opts.categories[0].key, "video");
        assert_eq!(opts.options.len(), 1);
        assert_eq!(opts.options[0].values.len(), 2);
    }
}
