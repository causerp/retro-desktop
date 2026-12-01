//! Per-console scan cache. Entries keyed by absolute path; freshness
//! is `size + mtime`. Writes are atomic and PID-suffixed so two
//! instances cannot truncate each other's partial writes (§11.39).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// One cache entry. Three mutually-exclusive shapes; `classify_cache`
/// decides which one applies from the populated optional fields.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct CachedEntry {
    pub(super) size: u64,
    pub(super) mtime: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) crc32: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) entry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) files: Option<HashMap<String, u32>>,
}

impl CachedEntry {
    pub(super) fn direct(size: u64, mtime: u64, crc32: u32) -> Self {
        Self {
            size,
            mtime,
            crc32: Some(crc32),
            entry: None,
            files: None,
        }
    }

    pub(super) fn single(size: u64, mtime: u64, entry: String, crc32: u32) -> Self {
        Self {
            size,
            mtime,
            crc32: Some(crc32),
            entry: Some(entry),
            files: None,
        }
    }

    pub(super) fn multi(size: u64, mtime: u64, files: HashMap<String, u32>) -> Self {
        Self {
            size,
            mtime,
            crc32: None,
            entry: None,
            files: Some(files),
        }
    }

    pub(super) fn is_fresh(&self, size: u64, mtime: u64) -> bool {
        mtime != 0 && self.size == size && self.mtime == mtime
    }
}

pub(super) enum CachedKind<'a> {
    Direct(u32),
    Single(u32, &'a str),
    Multi(&'a HashMap<String, u32>),
    Malformed,
}

pub(super) fn classify_cache(ce: &CachedEntry) -> CachedKind<'_> {
    if let Some(files) = &ce.files {
        return CachedKind::Multi(files);
    }
    match (ce.crc32, ce.entry.as_deref()) {
        (Some(_), Some("")) => CachedKind::Malformed,
        (Some(crc), Some(entry)) => CachedKind::Single(crc, entry),
        (Some(crc), None) => CachedKind::Direct(crc),
        (None, _) => CachedKind::Malformed,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct CachedBios {
    pub(super) size: u64,
    pub(super) mtime: u64,
    pub(super) md5: String,
}

impl CachedBios {
    pub(super) fn is_fresh(&self, size: u64, mtime: u64) -> bool {
        mtime != 0 && self.size == size && self.mtime == mtime
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(super) struct ConsoleCache {
    #[serde(default)]
    pub(super) entries: HashMap<String, CachedEntry>,
    /// MD5 hashes for files whose size matches a known BIOS file.
    #[serde(default)]
    pub(super) bios: HashMap<String, CachedBios>,
}

/// Serialize and atomically replace `path` via a PID-suffixed temp
/// file.
pub(super) fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let mut tmp_os = path.as_os_str().to_owned();
    tmp_os.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp_os);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub(super) fn checkpoint_cache(
    old: &ConsoleCache,
    new: &ConsoleCache,
    cache_path: &Path,
    warnings: &mut Vec<String>,
) {
    let mut merged = old.clone();
    for (k, v) in &new.entries {
        merged.entries.insert(k.clone(), v.clone());
    }
    for (k, v) in &new.bios {
        merged.bios.insert(k.clone(), v.clone());
    }
    if let Err(e) = atomic_write_json(cache_path, &merged) {
        warnings.push(format!("checkpoint {}: {}", cache_path.display(), e));
    }
}
