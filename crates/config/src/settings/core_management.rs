//! Core enable/disable state.
//!
//! Bundled cores with `enabled_by_default: true` in `cores.dev.json / cores.release.json` start
//! enabled; the user disables them by appending to `disabled_bundled`.
//! Bundled cores with `enabled_by_default: false` start disabled; the
//! user enables them by appending to `enabled_bundled` (no load test
//! required — the file ships with the app).
//!
//! Discovered cores (`.so` on disk, no JSON entry) start disabled and
//! must pass a load test before their stem is appended to
//! `enabled_discovered`.

use crate::CoreInfo;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct CoreManagementSettings {
    /// Bundled, `enabled_by_default: true` cores the user has turned off.
    #[serde(default)]
    pub disabled_bundled: Vec<String>,
    /// Bundled, `enabled_by_default: false` cores the user has turned on.
    #[serde(default)]
    pub enabled_bundled: Vec<String>,
    /// Discovered cores the user has enabled after a successful load test.
    #[serde(default)]
    pub enabled_discovered: Vec<String>,
}

impl CoreManagementSettings {
    /// Is `stem` enabled according to this config section? `CoreInfo`
    /// is consulted to distinguish bundled (default-on or default-off)
    /// from discovered.
    pub fn is_enabled(&self, stem: &str) -> bool {
        if let Some(info) = CoreInfo::lookup(stem) {
            if info.enabled_by_default {
                !self.disabled_bundled.iter().any(|s| s == stem)
            } else {
                self.enabled_bundled.iter().any(|s| s == stem)
            }
        } else {
            self.enabled_discovered.iter().any(|s| s == stem)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_has_no_overrides() {
        let s = CoreManagementSettings::default();
        assert!(s.disabled_bundled.is_empty());
        assert!(s.enabled_bundled.is_empty());
        assert!(s.enabled_discovered.is_empty());
    }

    #[test]
    fn default_core_enabled_by_default() {
        let s = CoreManagementSettings::default();
        assert!(s.is_enabled("genesis_plus_gx_libretro"));
        assert!(s.is_enabled("snes9x_libretro"));
        assert!(s.is_enabled("fceumm_libretro"));
        assert!(s.is_enabled("mesen_libretro"));
        assert!(s.is_enabled("mgba_libretro"));
        assert!(s.is_enabled("dosbox_pure_libretro"));
        assert!(s.is_enabled("2048_libretro"));
    }

    #[test]
    fn alternative_cores_disabled_by_default() {
        let s = CoreManagementSettings::default();
        assert!(!s.is_enabled("bsnes_libretro"));
        assert!(!s.is_enabled("swanstation_libretro"));
        assert!(!s.is_enabled("mednafen_psx_hw_libretro"));
    }

    #[test]
    fn disabled_bundled_overrides_default() {
        let mut s = CoreManagementSettings::default();
        s.disabled_bundled
            .push("genesis_plus_gx_libretro".to_string());
        assert!(!s.is_enabled("genesis_plus_gx_libretro"));
    }

    #[test]
    fn enabled_bundled_overrides_off() {
        let mut s = CoreManagementSettings::default();
        assert!(!s.is_enabled("bsnes_libretro"));
        s.enabled_bundled.push("bsnes_libretro".to_string());
        assert!(s.is_enabled("bsnes_libretro"));
    }

    #[test]
    fn discovered_requires_explicit_enable() {
        let mut s = CoreManagementSettings::default();
        assert!(!s.is_enabled("anarch_libretro"));
        s.enabled_discovered.push("anarch_libretro".to_string());
        assert!(s.is_enabled("anarch_libretro"));
    }

    #[test]
    fn roundtrip() {
        let s = CoreManagementSettings {
            disabled_bundled: vec!["a".into()],
            enabled_bundled: vec!["b".into()],
            enabled_discovered: vec!["c".into()],
        };
        let text = serde_json::to_string(&s).unwrap();
        let back: CoreManagementSettings = serde_json::from_str(&text).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn missing_fields_parse_as_empty() {
        let s: CoreManagementSettings = serde_json::from_str("{}").unwrap();
        assert!(s.disabled_bundled.is_empty());
        assert!(s.enabled_bundled.is_empty());
        assert!(s.enabled_discovered.is_empty());
    }
}
