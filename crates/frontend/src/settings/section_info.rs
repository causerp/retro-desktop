//! Per-tab title + description for the settings info panel.

use crate::types::SettingsTab;
use app_config::Translations;

pub fn section_info(tab: SettingsTab, t: &Translations) -> (String, String) {
    match tab {
        SettingsTab::Interface => (
            format!("{} Settings", t.get_ui("interface")),
            t.get_info("interface_intro").to_string(),
        ),
        SettingsTab::Emulation => (
            format!("{} Settings", t.get_ui("menu_emulation")),
            t.get_info("emulation_intro").to_string(),
        ),
        SettingsTab::Input => (
            format!("{} Settings", t.get_ui("input")),
            t.get_info("input_intro").to_string(),
        ),
        SettingsTab::Video => (
            format!("{} Settings", t.get_ui("video")),
            t.get_info("video_intro").to_string(),
        ),
        SettingsTab::Audio => (
            format!("{} Settings", t.get_ui("audio")),
            t.get_info("audio_note").to_string(),
        ),
        SettingsTab::Shortcuts => (
            format!("{} Settings", t.get_ui("shortcuts")),
            t.get_info("shortcuts_intro").to_string(),
        ),
        SettingsTab::CoreOptions => (
            format!("{} Settings", t.get_ui("core_options")),
            t.get_info("core_options_readonly").to_string(),
        ),
        SettingsTab::CoreManagement => (
            format!("{} Settings", t.get_ui("core_management")),
            t.get_info("core_management_intro").to_string(),
        ),
        SettingsTab::Library => (
            format!("{} Settings", t.get_ui("library")),
            t.get_info("library_intro").to_string(),
        ),
        SettingsTab::Bios => (
            format!("{} Settings", t.get_ui("bios")),
            t.get_info("bios_intro").to_string(),
        ),
    }
}
