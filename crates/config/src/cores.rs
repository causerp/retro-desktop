//! Compile-time core database from `cores.dev.json / cores.release.json`, keyed by file stem.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compatibility {
    Stable,
    Experimental,
    Broken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioLatency {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoFilter {
    Nearest,
    Bilinear,
}

#[derive(Debug, Clone, Copy)]
pub struct RecommendedSettings {
    pub audio_latency: Option<AudioLatency>,
    pub video_filter: Option<VideoFilter>,
    pub rewind_enabled: bool,
    pub estimated_state_kb: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct BiosInfo {
    pub path: &'static str,
    pub description: &'static str,
    pub size: u64,
    /// Accepted MD5 hashes, most preferred first.
    pub md5: &'static [&'static str],
    /// Required for the core's primary functionality.
    pub required: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct CoreInfo {
    pub display_name: &'static str,
    pub systems: &'static [&'static str],
    pub compatibility: Compatibility,
    pub needs_mouse: bool,
    pub keyboard_passthrough: bool,
    pub core_compresses_saves: bool,
    /// True if this core can boot without content
    /// (`retro_load_game(NULL)`). The library synthesizes a playable
    /// row for every available core whose entry sets this flag.
    pub standalone: bool,
    /// True if this core is enabled out of the box. Cores with
    /// `enabled_by_default: false` are still listed in Core Management
    /// but start unchecked.
    pub enabled_by_default: bool,
    /// Archive extensions this core parses itself (Flycast, DOSBox Pure).
    /// When empty, the frontend introspects the archive and passes a
    /// single matching file.
    pub forwards_archives: &'static [&'static str],
    /// BIOS/firmware files this core expects, relative to the system dir.
    pub bios: &'static [BiosInfo],
    pub recommended: RecommendedSettings,
    pub known_issues: &'static [&'static str],
    pub notes: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/cores_gen.rs"));

/// Release builds hide and reject cores outside the generated DB.
///
/// The DB itself is selected by `build.rs`: `cores.dev.json` in debug,
/// `cores.release.json` in release. Dev builds still enumerate every
/// library found in the cores directory.
pub const SUPPORTED_ONLY: bool = !cfg!(debug_assertions);

impl CoreInfo {
    pub fn lookup(stem: &str) -> Option<&'static CoreInfo> {
        CORE_DB
            .iter()
            .find_map(|(k, v)| if *k == stem { Some(v) } else { None })
    }

    pub fn lookup_path(path: &Path) -> Option<&'static CoreInfo> {
        let stem = path.file_stem().and_then(|s| s.to_str())?;
        Self::lookup(stem)
    }

    /// True when this build may load/list a core with this stem.
    pub fn is_supported_stem(stem: &str) -> bool {
        !SUPPORTED_ONLY || Self::lookup(stem).is_some()
    }

    pub fn is_supported_path(path: &Path) -> bool {
        !SUPPORTED_ONLY
            || path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(Self::is_supported_stem)
    }
}

/// Iterate every entry in `cores.dev.json / cores.release.json` as `(stem, info)`.
pub fn iter() -> impl Iterator<Item = (&'static str, &'static CoreInfo)> {
    CORE_DB.iter().map(|(k, v)| (*k, v))
}

pub fn core_count() -> usize {
    CORE_DB.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_core_defaults_to_not_precompressed() {
        for (stem, info) in CORE_DB {
            assert!(
                !info.core_compresses_saves,
                "core {:?} should default to core_compresses_saves=false; \
                 flip to true only after verifying the on-disk file does not start \
                 with zstd magic",
                stem
            );
        }
    }

    #[test]
    fn lookup_default_core_present() {
        let info = CoreInfo::lookup("genesis_plus_gx_libretro")
            .expect("genesis_plus_gx_libretro present in cores.dev.json / cores.release.json");
        assert!(!info.standalone);
        assert!(info.enabled_by_default);
        assert_eq!(
            info.systems,
            &["genesis", "mastersystem", "gamegear", "sg1000", "segacd"]
        );
    }

    #[test]
    fn lookup_standalone_core_present() {
        let info = CoreInfo::lookup("2048_libretro").expect("2048_libretro present");
        assert!(info.standalone);
        assert!(info.enabled_by_default);
        assert!(info.systems.is_empty());
    }

    #[test]
    fn optimal_cores_are_default_enabled() {
        for stem in [
            "genesis_plus_gx_libretro",
            "snes9x_libretro",
            "fceumm_libretro",
            "mesen_libretro",
            "mgba_libretro",
            "dosbox_pure_libretro",
            "2048_libretro",
        ] {
            let info = CoreInfo::lookup(stem).unwrap_or_else(|| panic!("{} missing", stem));
            assert!(
                info.enabled_by_default,
                "{} should be enabled_by_default",
                stem
            );
        }
    }

    #[test]
    fn alternative_cores_are_not_default_enabled() {
        for stem in [
            "bsnes_libretro",
            "dosbox_core_libretro",
            "mednafen_psx_hw_libretro",
            "swanstation_libretro",
            "picodrive_libretro",
            "kronos_libretro",
            "mednafen_saturn_libretro",
            "flycast_libretro",
        ] {
            let info = CoreInfo::lookup(stem).unwrap_or_else(|| panic!("{} missing", stem));
            assert!(
                !info.enabled_by_default,
                "{} should NOT be enabled_by_default",
                stem
            );
        }
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn release_bios_manifest_includes_fds() {
        let info = CoreInfo::lookup("mesen_libretro").unwrap();
        assert_eq!(info.bios.len(), 1);
        assert_eq!(info.bios[0].path, "disksys.rom");
        assert_eq!(info.bios[0].size, 8_192);
        assert_eq!(info.bios[0].md5, &["ca30b50f880eb660a320674ed365ef7a"]);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn release_bios_manifest_is_sega_cd() {
        for stem in ["genesis_plus_gx_libretro", "picodrive_libretro"] {
            let info = CoreInfo::lookup(stem).unwrap();
            assert_eq!(info.bios.len(), 3);
            assert_eq!(info.bios[0].path, "bios_CD_U.bin");
            assert_eq!(info.bios[0].size, 131_072);
            assert_eq!(
                info.bios[0].md5,
                &[
                    "2efd74e3232ff260e371b99f84024f7f",
                    "854b9150240a198070150e4566ae1290"
                ]
            );
            assert_eq!(info.bios[1].path, "bios_CD_E.bin");
            assert_eq!(info.bios[2].path, "bios_CD_J.bin");
        }
    }

    #[test]
    fn iter_yields_all_cores() {
        let count = iter().count();
        assert_eq!(count, CORE_DB.len());
        let stems: std::collections::HashSet<&str> = iter().map(|(stem, _)| stem).collect();
        assert_eq!(stems.len(), count, "stems must be unique");
    }

    #[test]
    fn forwarding_cores_declare_zip_and_7z() {
        for stem in [
            "flycast_libretro",
            "dosbox_pure_libretro",
            "dosbox_core_libretro",
        ] {
            let info = CoreInfo::lookup(stem).unwrap_or_else(|| panic!("{} missing", stem));
            assert!(
                info.forwards_archives
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case("zip")),
                "{} should forward zip",
                stem
            );
            assert!(
                info.forwards_archives
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case("7z")),
                "{} should forward 7z",
                stem
            );
        }
    }

    #[test]
    fn non_forwarding_cores_have_empty_list() {
        for stem in [
            "genesis_plus_gx_libretro",
            "snes9x_libretro",
            "fceumm_libretro",
            "mesen_libretro",
            "mgba_libretro",
        ] {
            let info = CoreInfo::lookup(stem).unwrap();
            assert!(
                info.forwards_archives.is_empty(),
                "{} should not forward any archive type",
                stem
            );
        }
    }
}
