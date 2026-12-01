//! Map RetroArch `.rdb` filename stems to console keys.
//!
//! RARCHDB files carry no console identity. Each console in
//! `consoles.dev.json / consoles.release.json` declares an `rdb_names` array of stems that belong
//! to it; matching is by filename, matching RetroArch's own behavior.

use crate::ConsoleDb;

/// Return the console key whose `rdb_names` array contains
/// `filename_stem`. Matching is exact and case-sensitive.
pub fn console_for_rdb_filename(filename_stem: &str) -> Option<&'static str> {
    ConsoleDb::iter().find_map(|console| {
        if console.rdb_names.contains(&filename_stem) {
            Some(console.key)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_names_map() {
        assert_eq!(
            console_for_rdb_filename("Sega - Mega Drive - Genesis"),
            Some("genesis")
        );
        assert_eq!(
            console_for_rdb_filename("Sega - Master System - Mark III"),
            Some("mastersystem")
        );
        assert_eq!(
            console_for_rdb_filename("Sega - Game Gear"),
            Some("gamegear")
        );
        assert_eq!(console_for_rdb_filename("Sega - SG-1000"), Some("sg1000"));
        assert_eq!(
            console_for_rdb_filename("Nintendo - Super Nintendo Entertainment System"),
            Some("snes")
        );
        assert_eq!(
            console_for_rdb_filename("Nintendo - Nintendo Entertainment System"),
            Some("nes")
        );
        assert_eq!(console_for_rdb_filename("Nintendo - Game Boy"), Some("gb"));
        assert_eq!(
            console_for_rdb_filename("Nintendo - Game Boy Color"),
            Some("gbc")
        );
        assert_eq!(
            console_for_rdb_filename("Nintendo - Game Boy Advance"),
            Some("gba")
        );
    }

    #[test]
    fn alternate_names_map() {
        assert_eq!(console_for_rdb_filename("Sega - Genesis"), Some("genesis"));
        assert_eq!(
            console_for_rdb_filename("Sega - Master System"),
            Some("mastersystem")
        );
        assert_eq!(console_for_rdb_filename("Nintendo - SNES"), Some("snes"));
        assert_eq!(console_for_rdb_filename("Nintendo - NES"), Some("nes"));
    }

    #[test]
    fn sega_extras_map() {
        assert_eq!(console_for_rdb_filename("Sega - 32X"), Some("sega32x"));
        assert_eq!(
            console_for_rdb_filename("Sega - Mega-CD - Sega CD"),
            Some("segacd")
        );
        assert_eq!(console_for_rdb_filename("Sega - Saturn"), Some("saturn"));
        assert_eq!(
            console_for_rdb_filename("Sega - Dreamcast"),
            Some("dreamcast")
        );
    }

    #[test]
    fn unknown_name_returns_none() {
        assert_eq!(console_for_rdb_filename("Unknown - Fake System"), None);
        assert_eq!(console_for_rdb_filename("Whatever"), None);
        assert_eq!(console_for_rdb_filename(""), None);
    }

    #[test]
    fn case_sensitive() {
        assert_eq!(
            console_for_rdb_filename("sega - mega drive - genesis"),
            None
        );
    }

    #[test]
    fn dos_has_no_rdb_names() {
        let dos = ConsoleDb::lookup("dos").expect("dos console present");
        assert!(dos.rdb_names.is_empty());
    }
}
