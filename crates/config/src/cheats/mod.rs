//! RetroArch-style cheat collection support.
//!
//! Exact matching only. No fuzzy fallback and no guessing.

pub mod cht;
pub mod index;
pub mod overrides;

pub use cht::{parse_cht, Cheat};
pub use index::{load_or_scan, scan, CheatIndex, CheatSource};
pub use overrides::{cheat_key, CheatOverrides};

use crate::library::Archive;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct LoadedCheats {
    pub source: CheatSource,
    pub cheats: Vec<Cheat>,
}

/// Load and parse one exact cheat match.
///
/// `rdb_name` must match a cheat folder or archive name exactly.
/// `game_name` must match the `.cht` stem exactly.
pub fn load_game_cheats(
    cheats_dir: &Path,
    index: &CheatIndex,
    rdb_name: &str,
    game_name: &str,
) -> Option<LoadedCheats> {
    let source = index.source(cheats_dir, rdb_name, game_name)?;
    let bytes = match &source {
        CheatSource::Folder(path) => std::fs::read(path).ok()?,
        CheatSource::Archive { path, entry } => {
            let archive = Archive::open(path)?;
            archive.read(entry)?
        }
    };
    Some(LoadedCheats {
        source,
        cheats: parse_cht(&bytes),
    })
}
