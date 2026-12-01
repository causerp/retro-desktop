//! Runtime core dispatch decision. Reads `SessionRegistry.available_cores`
//! and `enabled_cores`; never sends IPC or mutates `SessionView`.

use super::SessionRegistry;
use std::path::{Path, PathBuf};

impl SessionRegistry {
    /// Resolve the core path to run for `rom_path`.
    ///
    /// `console_hint` is `Some(key)` when the caller knows which console
    /// the ROM belongs to (library click -> console of the folder).
    /// `None` means the caller has no context (Open ROM... picker, CLI)
    /// and extension matching is the only signal available.
    ///
    /// Extension matching iterates `ConsoleDb::iter()` (alphabetical),
    /// so for shared extensions like `.cue` / `.chd` / `.iso` /
    /// `.bin` the first console wins - that's why the console hint
    /// path exists.
    ///
    /// Returns `None` when the console is known but no enabled core on
    /// disk can run it. Callers must refuse the load rather than fall
    /// back to an unrelated core.
    pub(super) fn resolve_core_for_rom(
        &self,
        rom_path: &Path,
        console_hint: Option<&str>,
        current_core: &Path,
    ) -> Option<PathBuf> {
        let target_console = match console_hint {
            Some(key) => match app_config::ConsoleDb::lookup(key) {
                Some(c) => Some(c),
                None => {
                    log::warn!(
                        "Console hint {:?} is not in ConsoleDb; falling back to extension matching for {}",
                        key,
                        rom_path.display()
                    );
                    None
                }
            },
            None => None,
        };

        let target_console = match target_console {
            Some(c) => Some(c),
            None => {
                let ext = rom_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase());
                let Some(ext) = ext else {
                    return Some(current_core.to_path_buf());
                };
                app_config::ConsoleDb::iter().find(|c| c.rom_extensions.iter().any(|e| *e == ext))
            }
        };

        let Some(console) = target_console else {
            return Some(current_core.to_path_buf());
        };

        let preferred = console.preferred_core;
        let current_stem = current_core.file_stem().and_then(|s| s.to_str());

        if let Some(pref) = preferred {
            // A disabled preferred core must never be kept merely because
            // it is already the session's current core.
            if current_stem == Some(pref) && self.is_core_enabled(pref) {
                return Some(current_core.to_path_buf());
            }

            if self.is_core_enabled(pref) {
                if let Some(path) = self.available_cores.get(pref) {
                    log::info!(
                        "ROM {} (console {:?}, source {:?}) prefers core {:?}; will swap from {:?}",
                        rom_path.display(),
                        console.key,
                        console_hint.map(|_| "hint").unwrap_or("extension"),
                        pref,
                        current_stem
                    );
                    return Some(path.clone());
                }
                log::warn!(
                    "Preferred core {:?} for console {:?} is enabled but not present on disk",
                    pref,
                    console.key
                );
            } else {
                log::warn!(
                    "Preferred core {:?} for console {:?} is disabled in Core Management",
                    pref,
                    console.key
                );
            }
        }

        // Preferred is missing or disabled. Keep the current core only if
        // it is itself enabled and declares support for this console.
        if let Some(stem) = current_stem {
            if self.is_core_enabled(stem) {
                if let Some(info) = app_config::CoreInfo::lookup(stem) {
                    if info.systems.contains(&console.key) {
                        log::info!(
                            "ROM {} (console {:?}): preferred core unavailable; keeping current core {:?}",
                            rom_path.display(),
                            console.key,
                            stem
                        );
                        return Some(current_core.to_path_buf());
                    }
                }
            }
        }

        // Otherwise, pick any enabled core that declares the console.
        let mut alternatives: Vec<&String> = self
            .available_cores
            .keys()
            .filter(|stem| self.is_core_enabled(stem))
            .filter(|stem| {
                app_config::CoreInfo::lookup(stem)
                    .map(|info| info.systems.contains(&console.key))
                    .unwrap_or(false)
            })
            .collect();
        alternatives.sort();

        if let Some(stem) = alternatives.first() {
            let path = self.available_cores.get(*stem).cloned();
            if let Some(path) = path {
                log::info!(
                    "ROM {} (console {:?}): preferred core unavailable; using alternative {:?}",
                    rom_path.display(),
                    console.key,
                    stem
                );
                return Some(path);
            }
        }

        log::error!(
            "ROM {} (console {:?}): no enabled core can run this console; refusing to load",
            rom_path.display(),
            console.key
        );
        None
    }
}
