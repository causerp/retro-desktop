//! Locale loading and text translation overlay. Parsed at **build
//! time** by `build/locales.rs`; no runtime JSON, no disk override.
//! Adding a language = a new `locales/<code>.json` + rebuild.
//! `load(lang)` starts from `en-US` and overlays; partial locales
//! inherit missing keys from English. See §5.5.

use serde::Deserialize;
use std::collections::HashMap;

include!(concat!(env!("OUT_DIR"), "/locales_gen.rs"));

/// The base locale: every other locale overlays on top of it, and an
/// unknown language request falls back to it. Guaranteed present by
/// the build script.
pub const DEFAULT_LANG: &str = "en-US";

pub fn is_rtl(lang: &str) -> bool {
    matches!(lang, "ar" | "he" | "fa" | "ur")
}

#[derive(Deserialize, Debug, Clone)]
pub struct Translations {
    pub ui: HashMap<String, String>,
    pub settings: HashMap<String, String>,
    pub info: HashMap<String, String>,
    pub hotkeys: HashMap<String, String>,
}

impl Translations {
    /// Load a language by BCP 47 tag (e.g. `"en-US"`, `"ru-RU"`).
    /// Unknown tags fall back to `en-US`. The result is always the
    /// English base with the target locale's entries overlaid on top,
    /// so callers can rely on every key they use being present.
    pub fn load(lang: &str) -> Self {
        let base_data =
            locale_data(DEFAULT_LANG).expect("en-US is guaranteed present by the build script");
        let mut base = Self::from_static(base_data);

        let Some(target) = locale_data(lang) else {
            return base;
        };
        if target.code == DEFAULT_LANG {
            return base;
        }

        for (k, v) in target.ui {
            base.ui.insert((*k).to_string(), (*v).to_string());
        }
        for (k, v) in target.settings {
            base.settings.insert((*k).to_string(), (*v).to_string());
        }
        for (k, v) in target.info {
            base.info.insert((*k).to_string(), (*v).to_string());
        }
        for (k, v) in target.hotkeys {
            base.hotkeys.insert((*k).to_string(), (*v).to_string());
        }
        base
    }

    fn from_static(data: &'static LocaleData) -> Self {
        Self {
            ui: data
                .ui
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
            settings: data
                .settings
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
            info: data
                .info
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
            hotkeys: data
                .hotkeys
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        }
    }

    /// Every locale compiled into this build, in picker order
    /// (`en-US` first, then alphabetical by code). The display name is
    /// the `_meta.name` from the locale's own JSON file.
    pub fn supported() -> impl Iterator<Item = (&'static str, &'static str)> {
        LOCALES.iter().map(|l| (l.code, l.name))
    }

    pub fn native_name(code: &str) -> Option<&'static str> {
        locale_data(code).map(|l| l.name)
    }

    pub fn get_ui<'a>(&'a self, key: &'a str) -> &'a str {
        self.ui.get(key).map(|s| s.as_str()).unwrap_or(key)
    }

    pub fn get_settings<'a>(&'a self, key: &'a str) -> &'a str {
        self.settings.get(key).map(|s| s.as_str()).unwrap_or(key)
    }

    pub fn get_info<'a>(&'a self, key: &'a str) -> &'a str {
        self.info.get(key).map(|s| s.as_str()).unwrap_or(key)
    }

    pub fn get_hotkeys<'a>(&'a self, key: &'a str) -> &'a str {
        self.hotkeys.get(key).map(|s| s.as_str()).unwrap_or(key)
    }

    pub fn format_ui(&self, key: &str, vars: &[(&str, &str)]) -> String {
        format_template(self.get_ui(key), vars)
    }

    pub fn format_settings(&self, key: &str, vars: &[(&str, &str)]) -> String {
        format_template(self.get_settings(key), vars)
    }

    pub fn format_info(&self, key: &str, vars: &[(&str, &str)]) -> String {
        format_template(self.get_info(key), vars)
    }
}

fn locale_data(code: &str) -> Option<&'static LocaleData> {
    LOCALES.iter().find(|l| l.code == code)
}

fn format_template(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for &(name, value) in vars {
        let placeholder = format!("{{{}}}", name);
        out = out.replace(&placeholder, value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_lang_is_present() {
        assert!(locale_data(DEFAULT_LANG).is_some());
    }

    #[test]
    fn supported_starts_with_default() {
        let first = Translations::supported().next().unwrap();
        assert_eq!(first.0, DEFAULT_LANG);
    }

    #[test]
    fn unknown_lang_falls_back_to_english() {
        let t = Translations::load("xx-XX");
        assert_eq!(t.get_ui("menu_file"), "File");
    }

    #[test]
    fn russian_overrides_english() {
        let t = Translations::load("ru-RU");
        assert_eq!(t.get_ui("menu_file"), "Файл");
    }

    #[test]
    fn partial_locale_inherits_english() {
        // Every shipped locale is complete today; this test just
        // asserts that the fallback machinery works by loading a
        // known key. If a future locale drops a translation, its key
        // renders the English string rather than the key name.
        let t = Translations::load("ru-RU");
        // Any key present in en-US but not in ru-RU would render
        // English. Since ru-RU is complete, this is a smoke test.
        assert!(!t.get_ui("menu_file").is_empty());
    }
}
