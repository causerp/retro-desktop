//! BIOS/firmware discovery in the system directory.
//!
//! Files are matched by size and MD5, then renamed to the filename the
//! core expects.

use crate::cores;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BiosStatus {
    pub path: String,
    pub description: String,
    pub required: bool,
    pub installed: bool,
    pub found: bool,
    pub source: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BiosReport {
    pub entries: Vec<BiosStatus>,
    pub installed: usize,
    pub warnings: Vec<String>,
}

#[derive(Clone)]
struct Known {
    path: &'static str,
    description: &'static str,
    size: u64,
    md5: Vec<&'static str>,
    required: bool,
}

fn catalog() -> Vec<Known> {
    let mut out: Vec<Known> = Vec::new();
    for (_, info) in cores::iter() {
        for b in info.bios {
            if let Some(k) = out.iter_mut().find(|k| k.path == b.path) {
                for h in b.md5 {
                    if !k.md5.iter().any(|x| x.eq_ignore_ascii_case(h)) {
                        k.md5.push(h);
                    }
                }
            } else {
                out.push(Known {
                    path: b.path,
                    description: b.description,
                    size: b.size,
                    md5: b.md5.to_vec(),
                    required: b.required,
                });
            }
        }
    }
    out
}

fn md5(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut h = Md5::new();
    h.update(bytes);
    let mut out = String::with_capacity(32);
    for b in h.finalize() {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn mtime_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let p = e.path();
        if ft.is_dir() {
            walk(&p, out);
        } else if ft.is_file() {
            out.push(p);
        }
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct HashCache {
    files: HashMap<String, (u64, u64, String)>,
}

fn rename_into_place(source: &Path, target: &Path) -> Result<(), String> {
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if target.exists() {
        let bak = target.with_extension("bak");
        let _ = std::fs::remove_file(&bak);
        std::fs::rename(target, &bak).map_err(|e| e.to_string())?;
    }
    std::fs::rename(source, target).map_err(|e| e.to_string())
}

/// Cheap directory fingerprint: names, sizes, and mtimes only. No file
/// contents are read.
pub fn system_fingerprint(dir: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut files = Vec::new();
    walk(dir, &mut files);
    files.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for path in files {
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        path.file_name().hash(&mut h);
        meta.len().hash(&mut h);
        mtime_secs(&meta).hash(&mut h);
    }
    h.finish()
}

/// Scan the system directory, verify known BIOS, and rename matches to
/// their expected filenames. `cache_path` stores MD5s for unchanged files.
pub fn scan_system(system_dir: &Path, cache_path: &Path) -> BiosReport {
    let known = catalog();
    let sizes: std::collections::HashSet<u64> = known.iter().map(|k| k.size).collect();
    let mut hash_cache: HashCache = std::fs::read_to_string(cache_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let mut report = BiosReport::default();
    let mut candidates: HashMap<&'static str, (PathBuf, usize)> = HashMap::new();

    let mut files = Vec::new();
    walk(system_dir, &mut files);
    for file in files {
        let Ok(meta) = std::fs::metadata(&file) else {
            continue;
        };
        if !sizes.contains(&meta.len()) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        let cache_key = file.to_string_lossy().into_owned();
        let md5 = match hash_cache.files.get(&cache_key) {
            Some((size, mtime, md5)) if *size == meta.len() && *mtime == mtime_secs(&meta) => {
                md5.clone()
            }
            _ => {
                let md5 = md5(&bytes);
                hash_cache
                    .files
                    .insert(cache_key, (meta.len(), mtime_secs(&meta), md5.clone()));
                md5
            }
        };
        for k in &known {
            if k.md5.iter().any(|h| h.eq_ignore_ascii_case(&md5)) {
                let priority = k
                    .md5
                    .iter()
                    .position(|h| h.eq_ignore_ascii_case(&md5))
                    .unwrap_or(0);
                let replace = candidates.get(k.path).is_none_or(|(_, p)| priority < *p);
                if replace {
                    candidates.insert(k.path, (file.clone(), priority));
                }
            }
        }
    }

    for k in &known {
        let target = system_dir.join(k.path);
        let valid_target = match std::fs::read(&target) {
            Ok(b) => k.md5.iter().any(|h| h.eq_ignore_ascii_case(&md5(&b))),
            Err(_) => false,
        };
        let mut status = BiosStatus {
            path: k.path.to_string(),
            description: k.description.to_string(),
            required: k.required,
            installed: valid_target,
            found: candidates.contains_key(k.path),
            source: candidates.get(k.path).map(|(p, _)| p.display().to_string()),
            error: None,
        };
        if !valid_target {
            if let Some((source, _)) = candidates.get(k.path) {
                if source != &target {
                    match rename_into_place(source, &target) {
                        Ok(()) => {
                            status.installed = true;
                            status.source = Some(target.display().to_string());
                            report.installed += 1;
                        }
                        Err(e) => status.error = Some(e),
                    }
                }
            }
        }
        if !status.found && !status.installed {
            status.error = Some("not found".to_string());
        }
        report.entries.push(status);
    }

    if let Some(dir) = cache_path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(bytes) = serde_json::to_vec(&hash_cache) {
        let _ = std::fs::write(cache_path, bytes);
    }
    report
}
