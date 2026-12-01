//! UI settings: toolbar, OSD, fonts, and window geometry.

use crate::settings::default_true;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct UiSettings {
    #[serde(default = "default_true")]
    pub toolbar_enabled: bool,
    #[serde(default)]
    pub toolbar_labels: bool,
    #[serde(default = "default_true")]
    pub status_bar_enabled: bool,
    #[serde(default = "default_zoom_factor")]
    pub zoom_factor: f32,
    #[serde(default = "default_true")]
    pub osd_enabled: bool,
    /// Brief top-left messages for manual state/screenshot actions.
    #[serde(default = "default_true")]
    pub osd_notifications: bool,
    #[serde(default = "default_ui_font")]
    pub ui_font: String,
    /// Template for the gameplay status bar. Placeholders: `{core}`,
    /// `{internal}`, `{draw}`, `{display}`, `{scale}`, `{filter}`,
    /// `{aspect}`, `{shader}`. Empty hides the gameplay status (§5.8.6).
    #[serde(default = "default_status_bar_format")]
    pub status_bar_format: String,
    /// Persisted manually on close (`AppUi::capture_geometry`) so
    /// the only serialization format in the process is `serde_json`
    /// (no `ron`).
    #[serde(default = "default_main_window_geometry")]
    pub main_window: WindowGeometry,
    #[serde(default)]
    pub settings_window: WindowGeometry,
    #[serde(default)]
    pub logs_window: WindowGeometry,
    #[serde(default)]
    pub shortcuts_window: WindowGeometry,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct WindowGeometry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f32; 2]>,
    /// `Some(true)` means `size`/`position` are the *restore* values
    /// captured before maximizing. Main window only; child viewports
    /// ignore it (§11.15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximized: Option<bool>,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            toolbar_enabled: true,
            toolbar_labels: true,
            status_bar_enabled: true,
            zoom_factor: 1.0,
            osd_enabled: true,
            osd_notifications: true,
            ui_font: default_ui_font(),
            status_bar_format: default_status_bar_format(),
            main_window: default_main_window_geometry(),
            settings_window: WindowGeometry::default(),
            logs_window: WindowGeometry::default(),
            shortcuts_window: WindowGeometry::default(),
        }
    }
}

fn default_main_window_geometry() -> WindowGeometry {
    WindowGeometry {
        size: Some([640.0, 602.0]),
        position: None,
        maximized: Some(false),
    }
}

fn default_zoom_factor() -> f32 {
    1.0
}

fn default_ui_font() -> String {
    "embedded".to_string()
}

fn default_status_bar_format() -> String {
    "{core} | {internal} -> {draw} ({scale}) | {aspect} | {filter} / {shader}".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_main_window_is_640x602() {
        let ui = UiSettings::default();
        assert_eq!(ui.main_window.size, Some([640.0, 602.0]));
        assert!(ui.main_window.position.is_none());
        assert_eq!(ui.main_window.maximized, Some(false));
    }

    #[test]
    fn main_window_round_trip() {
        let mut ui = UiSettings::default();
        ui.main_window.size = Some([1280.0, 720.0]);
        ui.main_window.position = Some([100.0, 50.0]);
        ui.main_window.maximized = Some(false);

        let json = serde_json::to_string(&ui).expect("serialize");
        let back: UiSettings = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(back.main_window.size, Some([1280.0, 720.0]));
        assert_eq!(back.main_window.position, Some([100.0, 50.0]));
        assert_eq!(back.main_window.maximized, Some(false));
    }

    #[test]
    fn missing_main_window_field_parses_with_default() {
        let json = r#"{
            "toolbar_enabled": true,
            "toolbar_labels": true,
            "status_bar_enabled": true,
            "zoom_factor": 1.0,
            "osd_enabled": true,
            "osd_notifications": true,
            "ui_font": "embedded",
            "status_bar_format": ""
        }"#;
        let ui: UiSettings = serde_json::from_str(json).expect("deserialize defaults");
        assert_eq!(ui.main_window.size, Some([640.0, 602.0]));
        assert!(ui.main_window.position.is_none());
        assert_eq!(ui.main_window.maximized, Some(false));
    }

    #[test]
    fn missing_maximized_field_parses_as_none() {
        let json = r#"{
            "size": [800.0, 600.0],
            "position": [10.0, 20.0]
        }"#;
        let geom: WindowGeometry = serde_json::from_str(json).expect("deserialize defaults");
        assert_eq!(geom.size, Some([800.0, 600.0]));
        assert_eq!(geom.position, Some([10.0, 20.0]));
        assert_eq!(geom.maximized, None);
    }

    #[test]
    fn none_fields_are_omitted_from_json() {
        let geom = WindowGeometry::default();
        let json = serde_json::to_string(&geom).expect("serialize");
        assert_eq!(json, "{}");
    }
}
