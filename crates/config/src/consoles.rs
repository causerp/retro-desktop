//! Compile-time console database from `consoles.dev.json / consoles.release.json`. `rdb_names`
//! maps RDB filenames to consoles (globally unique, §2.2);
//! `crc_scan: false` for large ISO consoles (§11.61).

use std::path::Path;

pub const MAX_PLAYERS: u8 = 4;

#[derive(Debug, Clone, Copy)]
pub struct PadButton {
    pub id: &'static str,
    pub label: &'static str,
    pub libretro: u32,
    pub keys: &'static [&'static str],
    pub buttons: &'static [&'static str],
}

#[derive(Debug, Clone, Copy)]
pub struct Pad {
    pub key: &'static str,
    pub display_name: &'static str,
    pub buttons: &'static [PadButton],
}

#[derive(Debug, Clone, Copy)]
pub struct Console {
    pub key: &'static str,
    pub display_name: &'static str,
    pub rom_extensions: &'static [&'static str],
    pub default_pad: &'static str,
    pub players: u8,
    /// `false` for large ISO-based consoles (PSX, Saturn, Sega CD) -
    /// files listed by stem, no CRC or RDB lookup. §2.2, §11.61.
    pub crc_scan: bool,
    /// True for CD-class consoles whose archives legitimately contain
    /// multiple files (cue + bin tracks). The picker extracts every
    /// matching entry to a temp dir instead of refusing on >1 entry.
    pub multi_file_archives: bool,
    /// Core stem (from `cores.dev.json / cores.release.json`) that gives the smoothest out-of-box
    /// experience for this console. Used by the frontend to pick a core
    /// when opening a ROM whose extension is not in the running core's
    /// `systems`. `None` = rely on the core the app was launched with.
    pub preferred_core: Option<&'static str>,
    /// RetroArch `.rdb` filename stems that map to this console. Empty
    /// for consoles with no standard database (e.g. DOS, standalone).
    pub rdb_names: &'static [&'static str],
    pub pads: &'static [Pad],
}

include!(concat!(env!("OUT_DIR"), "/consoles_gen.rs"));

pub struct ConsoleDb;

impl ConsoleDb {
    pub fn lookup(key: &str) -> Option<&'static Console> {
        CONSOLE_DB
            .iter()
            .find_map(|(k, v)| if *k == key { Some(v) } else { None })
    }

    pub fn iter() -> impl Iterator<Item = &'static Console> {
        CONSOLE_DB.iter().map(|(_, v)| v)
    }

    pub fn default_pad(console: &Console) -> Option<&'static Pad> {
        console.pads.iter().find(|p| p.key == console.default_pad)
    }

    pub fn pad(console: &Console, key: &str) -> Option<&'static Pad> {
        console.pads.iter().find(|p| p.key == key)
    }
}

pub fn console_for_rom<S: AsRef<str>>(systems: &[S], rom_path: &Path) -> Option<&'static Console> {
    let ext = rom_path
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_lowercase();

    for sys in systems {
        let Some(console) = ConsoleDb::lookup(sys.as_ref()) else {
            continue;
        };
        if console.rom_extensions.iter().any(|e| *e == ext) {
            return Some(console);
        }
    }

    systems.first().and_then(|s| ConsoleDb::lookup(s.as_ref()))
}

/// Match `rom_path` against every console's `rom_extensions`,
/// ignoring the running core's `systems`. Strips the
/// `archive.zip|ENTRY` prefix. `None` on unknown extension.
///
/// This is a fallback used when no console hint is available (ROM
/// picker, CLI). For shared extensions (`.cue`, `.chd`, `.iso`,
/// `.bin`) it returns whichever console iterates first
/// (alphabetical). Library-driven loads pass the console hint
/// explicitly and skip this path.
pub fn console_for_rom_path(rom_path: &Path) -> Option<&'static Console> {
    let lossy = rom_path.to_string_lossy();
    let entry: &str = match lossy.split_once('|') {
        Some((_, entry)) => entry,
        None => &lossy,
    };
    let ext = Path::new(entry)
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_lowercase();
    ConsoleDb::iter().find(|c| {
        c.rom_extensions
            .iter()
            .any(|e| e.eq_ignore_ascii_case(&ext))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_genesis() {
        let c = ConsoleDb::lookup("genesis").expect("genesis console present");
        assert_eq!(c.default_pad, "6button");
        assert_eq!(c.pads.len(), 2);
        assert_eq!(c.players, 2);
        assert_eq!(c.preferred_core, Some("genesis_plus_gx_libretro"));
    }

    #[test]
    fn lookup_mastersystem() {
        let c = ConsoleDb::lookup("mastersystem").expect("sms console present");
        assert_eq!(c.default_pad, "standard");
        assert_eq!(c.pads.len(), 1);
        assert_eq!(c.players, 2);
        assert_eq!(c.preferred_core, Some("genesis_plus_gx_libretro"));
    }

    #[test]
    fn lookup_dos() {
        let c = ConsoleDb::lookup("dos").expect("dos console present");
        assert_eq!(c.default_pad, "standard");
        assert_eq!(c.players, 1);
        assert_eq!(c.preferred_core, Some("dosbox_pure_libretro"));
        assert!(c.rom_extensions.contains(&"exe"));
        assert!(c.rom_extensions.contains(&"com"));
        assert!(c.rom_extensions.contains(&"bat"));
    }

    #[test]
    fn lookup_psx() {
        let c = ConsoleDb::lookup("psx").expect("psx console present");
        assert_eq!(c.display_name, "Sony PlayStation");
        assert_eq!(c.default_pad, "standard");
        assert_eq!(c.players, 2);
        assert_eq!(c.preferred_core, Some("swanstation_libretro"));
        assert!(!c.crc_scan, "psx has crc_scan disabled (large ISO files)");
        assert!(
            c.multi_file_archives,
            "psx archives legitimately contain cue + bin"
        );
    }

    #[test]
    fn lookup_dreamcast() {
        let c = ConsoleDb::lookup("dreamcast").expect("dreamcast console present");
        assert_eq!(c.display_name, "Sega Dreamcast");
        assert_eq!(c.preferred_core, Some("flycast_libretro"));
        assert_eq!(c.players, 4);
        assert!(c.rom_extensions.contains(&"gdi"));
        assert!(c.rom_extensions.contains(&"cdi"));
        assert!(c.multi_file_archives);
    }

    #[test]
    fn lookup_saturn() {
        let c = ConsoleDb::lookup("saturn").expect("saturn console present");
        assert_eq!(c.display_name, "Sega Saturn");
        assert_eq!(c.preferred_core, Some("kronos_libretro"));
        assert!(c.multi_file_archives);
    }

    #[test]
    fn lookup_sega32x() {
        let c = ConsoleDb::lookup("sega32x").expect("sega32x console present");
        assert_eq!(c.display_name, "Sega 32X");
        assert_eq!(c.preferred_core, Some("picodrive_libretro"));
        assert!(c.rom_extensions.contains(&"32x"));
    }

    #[test]
    fn lookup_segacd() {
        let c = ConsoleDb::lookup("segacd").expect("segacd console present");
        assert_eq!(c.display_name, "Sega CD");
        assert_eq!(c.preferred_core, Some("genesis_plus_gx_libretro"));
        assert!(c.multi_file_archives);
    }

    #[test]
    fn lookup_standalone() {
        let c = ConsoleDb::lookup("standalone").expect("standalone console present");
        assert_eq!(c.display_name, "Standalone");
        assert_eq!(c.default_pad, "standard");
        assert_eq!(c.players, 2);
        assert_eq!(c.preferred_core, None);
        assert!(c.rom_extensions.is_empty());
        assert!(c.rdb_names.is_empty());
        let pad = ConsoleDb::default_pad(c).unwrap();
        assert_eq!(pad.display_name, "RetroPad");
        assert_eq!(pad.buttons.len(), 14);
    }

    #[test]
    fn cart_consoles_are_not_multi_file() {
        for key in [
            "genesis",
            "snes",
            "nes",
            "gb",
            "gbc",
            "gba",
            "mastersystem",
            "gamegear",
            "sg1000",
            "sega32x",
            "dos",
            "standalone",
        ] {
            let c = ConsoleDb::lookup(key).unwrap_or_else(|| panic!("{} missing", key));
            assert!(
                !c.multi_file_archives,
                "{} should not have multi_file_archives",
                key
            );
        }
    }

    #[test]
    fn dos_pad_has_no_keyboard_defaults() {
        let c = ConsoleDb::lookup("dos").unwrap();
        let pad = ConsoleDb::default_pad(c).unwrap();
        for b in pad.buttons {
            assert!(
                b.keys.is_empty(),
                "DOS button {:?} should have no default keys (keyboard is passthrough)",
                b.id
            );
        }
    }

    #[test]
    fn standalone_pad_has_keyboard_defaults() {
        let c = ConsoleDb::lookup("standalone").unwrap();
        let pad = ConsoleDb::default_pad(c).unwrap();
        for b in pad.buttons {
            assert!(
                !b.keys.is_empty(),
                "standalone button {:?} should have default keyboard keys",
                b.id
            );
        }
    }

    #[test]
    fn players_within_max() {
        for console in ConsoleDb::iter() {
            assert!(
                console.players >= 1 && console.players <= MAX_PLAYERS,
                "console {:?} players={} out of range",
                console.key,
                console.players
            );
        }
    }

    #[test]
    fn every_console_default_pad_exists() {
        for console in ConsoleDb::iter() {
            assert!(
                ConsoleDb::default_pad(console).is_some(),
                "console {:?} has no default pad",
                console.key
            );
        }
    }

    #[test]
    fn crc_scan_defaults_to_true_except_psx() {
        for console in ConsoleDb::iter() {
            if console.key == "psx" {
                assert!(!console.crc_scan, "psx should have crc_scan disabled");
            } else {
                assert!(
                    console.crc_scan,
                    "{}: crc_scan should default to true",
                    console.key
                );
            }
        }
    }

    #[test]
    fn preferred_cores_exist_in_core_db() {
        for console in ConsoleDb::iter() {
            if let Some(stem) = console.preferred_core {
                assert!(
                    crate::CoreInfo::lookup(stem).is_some(),
                    "console {:?} preferred_core {:?} is not in the selected core JSON",
                    console.key,
                    stem
                );
            }
        }
    }

    #[test]
    fn rdb_names_are_unique_across_consoles() {
        use std::collections::HashSet;
        let mut seen: HashSet<&'static str> = HashSet::new();
        for console in ConsoleDb::iter() {
            for name in console.rdb_names {
                assert!(
                    seen.insert(name),
                    "rdb name {:?} is claimed by more than one console \
                     (second claim from {:?}); the mapping is ambiguous",
                    name,
                    console.key
                );
            }
        }
    }

    #[test]
    fn every_rdb_console_has_rdb_names() {
        for console in ConsoleDb::iter() {
            if console.key == "dos" || console.key == "standalone" {
                assert!(
                    console.rdb_names.is_empty(),
                    "{} should not declare rdb_names",
                    console.key
                );
                continue;
            }
            assert!(
                !console.rdb_names.is_empty(),
                "console {:?} has no rdb_names; add the standard libretro \
                 database filename stem(s) to its entry in crates/config/consoles.dev.json \
                 (e.g. \"Sega - Genesis\") so its RDB files can be loaded",
                console.key
            );
        }
    }

    #[test]
    fn dos_exe_detected_under_dosbox() {
        let systems = &["dos"];
        let c = console_for_rom(systems, Path::new("DOOM.EXE")).expect("dos for .exe");
        assert_eq!(c.key, "dos");
    }

    #[test]
    fn extension_wins_over_system_order() {
        let systems = &["genesis", "mastersystem"];
        let sms = console_for_rom(systems, Path::new("Sonic.sms")).expect("match");
        assert_eq!(sms.key, "mastersystem");
    }

    #[test]
    fn falls_back_to_first_system_when_extension_unknown() {
        let systems = &["genesis", "mastersystem"];
        let c = console_for_rom(systems, Path::new("Unknown.xyz")).expect("fallback");
        assert_eq!(c.key, "genesis");
    }

    #[test]
    fn no_match_when_systems_empty() {
        let systems: &[&str] = &[];
        assert!(console_for_rom(systems, Path::new("Sonic.md")).is_none());
    }

    #[test]
    fn console_for_rom_accepts_strings() {
        let systems = vec!["genesis".to_string(), "mastersystem".to_string()];
        let c = console_for_rom(&systems, Path::new("Sonic.sms")).expect("match");
        assert_eq!(c.key, "mastersystem");
    }

    #[test]
    fn psx_chd_detected() {
        let systems = &["psx"];
        let c = console_for_rom(systems, Path::new("Final Fantasy VII (Disc 1).chd"))
            .expect("psx for .chd");
        assert_eq!(c.key, "psx");
    }

    #[test]
    fn psx_cue_detected() {
        let systems = &["psx"];
        let c = console_for_rom(systems, Path::new("Tekken 3.cue")).expect("psx for .cue");
        assert_eq!(c.key, "psx");
    }

    #[test]
    fn console_for_rom_path_plain_extension() {
        let c = console_for_rom_path(Path::new("/roms/Sonic.md")).expect("genesis for .md");
        assert_eq!(c.key, "genesis");
    }

    #[test]
    fn console_for_rom_path_archive_entry() {
        let c = console_for_rom_path(Path::new("/roms/collection.zip|SONIC.MD"))
            .expect("genesis for archive entry");
        assert_eq!(c.key, "genesis");
    }

    #[test]
    fn console_for_rom_path_unknown_extension_returns_none() {
        assert!(console_for_rom_path(Path::new("/roms/README.txt")).is_none());
    }

    #[test]
    fn console_for_rom_path_pbp_is_psx() {
        let c = console_for_rom_path(Path::new("/roms/FF7.pbp")).expect("psx for .pbp");
        assert_eq!(c.key, "psx");
    }

    #[test]
    fn console_for_rom_path_chd_is_alphabetically_first() {
        let c = console_for_rom_path(Path::new("/roms/FF7.chd")).expect(".chd matches something");
        assert_eq!(
            c.key, "dreamcast",
            "shared .chd resolves to alphabetical first (dreamcast)"
        );
    }

    #[test]
    fn console_for_rom_path_no_extension_returns_none() {
        assert!(console_for_rom_path(Path::new("/roms/README")).is_none());
    }
}
