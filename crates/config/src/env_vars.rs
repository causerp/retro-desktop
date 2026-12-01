//! User-facing environment variables.
//!
//! Settings-backed values are passed to workers as a serialized
//! `WorkerConfig` argument, not environment variables. Keep this list
//! limited to switches that have no settings UI equivalent.

/// One user-visible environment variable.
pub struct EnvVar {
    pub name: &'static str,
    pub default: &'static str,
    pub description: &'static str,
}

pub const RETRO_CORE_PATH: &str = "RETRO_CORE_PATH";
pub const RETRO_SKIP_CACHE_HASH: &str = "RETRO_SKIP_CACHE_HASH";
pub const RETRO_HW_TEST_PATTERN: &str = "RETRO_HW_TEST_PATTERN";

pub const USER_ENV_VARS: &[EnvVar] = &[
    EnvVar {
        name: RETRO_CORE_PATH,
        default: "(unset)",
        description: "Override the core library path (CLI core argument wins).",
    },
    EnvVar {
        name: RETRO_SKIP_CACHE_HASH,
        default: "0",
        description: "1 = skip the core file hash when validating the cache.",
    },
    EnvVar {
        name: RETRO_HW_TEST_PATTERN,
        default: "0",
        description: "1 = run the hardware DMA-BUF test pattern instead of a core (debug).",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_defaults_are_present() {
        let mut seen = std::collections::HashSet::new();
        for var in USER_ENV_VARS {
            assert!(!var.name.is_empty());
            assert!(!var.default.is_empty());
            assert!(!var.description.is_empty());
            assert!(seen.insert(var.name), "duplicate env var {}", var.name);
        }
    }
}
