//! Config crate entry point.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub mod bios;
pub mod branding;
pub mod cheats;
pub mod consoles;
pub mod cores;
pub mod env_vars;
pub mod library;
pub mod paths;
pub mod settings;
pub mod translations;

pub use branding::*;
pub use cheats::{
    cheat_key, load_game_cheats, load_or_scan, parse_cht, scan, Cheat, CheatIndex, CheatOverrides,
    CheatSource, LoadedCheats,
};
pub use consoles::{
    console_for_rom, console_for_rom_path, Console, ConsoleDb, Pad, PadButton, MAX_PLAYERS,
};
pub use cores::{
    AudioLatency, BiosInfo, Compatibility, CoreInfo, RecommendedSettings, VideoFilter,
};
pub use library::{
    cleanup_temp_rom, display_name, extract_members_to_temp_dir, read_rom_bytes, scan_console,
    spawn_scan, spawn_source_scan, write_bytes_to_temp, Archive, ConsoleDb as GameConsoleDb,
    GameEntry, LibraryDb, ScanEntry, ScanProgress,
};
pub use paths::{core_library_extension, default_core_filename, AppPaths};
pub use settings::{
    AudioSettings, ConsoleInput, CoreManagementSettings, EmulationSettings, GlobalSettings,
    InputSettings, KeyBinding, KeyCombo, LibrarySettings, LoggingSettings, MenuBarSettings,
    PathsSettings, PlayerOverrides, SaveStatesSettings, ShortcutsSettings, TabBarSettings,
    UiSettings, UserPad, VideoSettings, WindowGeometry, WindowSettings,
};
pub use translations::Translations;

const DEFAULT_CONFIG_JSON: &str = include_str!("../../../config.json");

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AppConfig {
    pub global: GlobalSettings,
    #[serde(default)]
    pub audio: AudioSettings,
    #[serde(default)]
    pub logging: LoggingSettings,
    #[serde(default)]
    pub paths: PathsSettings,
    #[serde(default)]
    pub save_states: SaveStatesSettings,
    #[serde(default)]
    pub window: WindowSettings,
    #[serde(default)]
    pub tab_bar: TabBarSettings,
    #[serde(default)]
    pub menu_bar: MenuBarSettings,
    #[serde(default)]
    pub emulation: EmulationSettings,
    #[serde(default)]
    pub input: InputSettings,
    #[serde(default)]
    pub library: LibrarySettings,
    #[serde(default)]
    pub shortcuts: ShortcutsSettings,
    #[serde(default)]
    pub ui: UiSettings,
    #[serde(default)]
    pub video: VideoSettings,
    #[serde(default)]
    pub core_options: HashMap<String, HashMap<String, String>>,
    #[serde(default)]
    pub core_management: CoreManagementSettings,
}

impl AppConfig {
    pub fn load(path: &Path) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            match serde_json::from_str::<AppConfig>(&content) {
                Ok(mut config) => {
                    config.emulation.normalize();
                    return config;
                }
                Err(e) => {
                    eprintln!("config.json failed to parse ({}); backing up to .broken", e);
                    let backup = path.with_extension("json.broken");
                    let _ = fs::write(&backup, &content);
                }
            }
        }

        let mut config: AppConfig =
            serde_json::from_str(DEFAULT_CONFIG_JSON).expect("Invalid default config");
        config.emulation.normalize();
        config.save(path);
        config
    }

    pub fn save(&self, path: &Path) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text);
        }
    }
}
