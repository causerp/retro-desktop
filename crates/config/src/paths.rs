//! Data and core path resolution.

use crate::cores::DEFAULT_CORE_STEM;
use std::path::{Path, PathBuf};

pub fn core_library_extension() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "dll"
    }
    #[cfg(target_os = "macos")]
    {
        "dylib"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "so"
    }
}

/// Filename of the default core, derived from `cores.dev.json / cores.release.json`'s
/// `"default": true` entry. `None` when no entry is marked default.
///
/// Because `DEFAULT_CORE_STEM` is a `const`, a `None` value makes the
/// `Some` arm dead code that the release profile's `lto = "fat"`
/// eliminates from the binary entirely — "no default core" means "no
/// default-core codepath", not "a runtime branch that always takes
/// `None`".
pub fn default_core_filename() -> Option<String> {
    let stem = DEFAULT_CORE_STEM?;
    Some(format!("{}.{}", stem, core_library_extension()))
}

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub base_dir: PathBuf,
    pub portable: bool,
    pub exe_dir: PathBuf,
    pub default_cores_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));

        let portable_dir = exe_dir.join("portable");
        if portable_dir.is_dir() {
            let candidate = Self {
                base_dir: portable_dir.clone(),
                portable: true,
                exe_dir: exe_dir.clone(),
                default_cores_dir: exe_dir.join("cores"),
            };
            if candidate.ensure_dirs().is_ok() {
                return candidate;
            }
            eprintln!("Portable folder detected but not writable; falling back to user config.");
        }

        let base_dir = directories::ProjectDirs::from("com", "retro-desktop", "RetroDesktop")
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_else(|| exe_dir.join("data"));

        Self {
            base_dir,
            portable: false,
            exe_dir: exe_dir.clone(),
            default_cores_dir: exe_dir.join("cores"),
        }
    }

    pub fn find_core(&self, filename: &str) -> Option<PathBuf> {
        let candidates = [
            self.default_cores_dir.join(filename),
            self.exe_dir.join("portable").join("cores").join(filename),
        ];
        candidates.into_iter().find(|p| p.is_file())
    }

    /// Look for the core named by `cores.dev.json / cores.release.json`'s `"default": true`
    /// entry. `None` covers both "no default configured" and "default
    /// configured but not on disk"; callers do not distinguish. §2.1.
    pub fn find_default_core(&self) -> Option<PathBuf> {
        let filename = default_core_filename()?;
        self.find_core(&filename)
    }

    pub fn core_search_paths(&self) -> Vec<PathBuf> {
        vec![
            self.default_cores_dir.clone(),
            self.exe_dir.join("portable").join("cores"),
        ]
    }

    pub fn config_file(&self) -> PathBuf {
        self.base_dir.join("config.json")
    }

    pub fn locales_dir(&self) -> PathBuf {
        self.base_dir.join("locales")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.base_dir.join("logs")
    }

    pub fn saves_dir(&self) -> PathBuf {
        self.base_dir.join("saves")
    }

    pub fn states_dir(&self) -> PathBuf {
        self.base_dir.join("states")
    }

    pub fn system_dir(&self) -> PathBuf {
        self.base_dir.join("system")
    }

    pub fn library_dir(&self) -> PathBuf {
        self.base_dir.join("library")
    }

    pub fn library_databases_dir(&self) -> PathBuf {
        self.library_dir().join("databases")
    }

    pub fn library_cache_dir(&self) -> PathBuf {
        self.library_dir().join("cache")
    }

    pub fn cheats_dir(&self) -> PathBuf {
        self.base_dir.join("cheats")
    }

    pub fn cheat_index_cache_path(&self) -> PathBuf {
        self.library_cache_dir().join("cheats.json")
    }

    /// Search paths for the compile-time database loader, highest
    /// priority first: user override, bundled (next to exe), dev
    /// convenience (`cargo run` from the workspace root).
    pub fn database_search_paths(&self) -> Vec<PathBuf> {
        let mut paths = vec![self.library_databases_dir(), self.exe_dir.join("databases")];
        if let Ok(cwd) = std::env::current_dir() {
            paths.push(cwd.join("assets").join("databases"));
        }
        paths
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.base_dir)?;
        std::fs::create_dir_all(self.locales_dir())?;
        std::fs::create_dir_all(self.logs_dir())?;
        std::fs::create_dir_all(self.saves_dir())?;
        std::fs::create_dir_all(self.states_dir())?;
        std::fs::create_dir_all(self.system_dir())?;
        std::fs::create_dir_all(self.library_dir())?;
        std::fs::create_dir_all(self.library_databases_dir())?;
        std::fs::create_dir_all(self.library_cache_dir())?;
        std::fs::create_dir_all(self.cheats_dir())?;
        Ok(())
    }
}
