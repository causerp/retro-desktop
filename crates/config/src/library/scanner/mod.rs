//! Recursive folder scanner. Per-console cache keyed by absolute path,
//! fresh on size+mtime, checkpointed every 5s (PID-suffixed writes).
//! `crc_scan: false` consoles skip hashing entirely (§2.2, §11.61).
//! `zip`/`7z` handling is driven by `CoreInfo::forwards_archives` on
//! the console's `preferred_core`, not by `rom_extensions`.

mod cache;

#[cfg(test)]
mod tests;

use self::cache::{
    atomic_write_json, checkpoint_cache, classify_cache, CachedBios, CachedEntry, CachedKind,
    ConsoleCache,
};
use super::archive::Archive;
use super::db::LibraryDb;
use super::entry::GameEntry;
use crate::Console;
use md5::{Digest, Md5};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

const BUF_SIZE: usize = 64 * 1024;
const CHECKPOINT_INTERVAL: Duration = Duration::from_secs(5);

/// One file found in a console folder, after matching against the
/// database.
#[derive(Debug, Clone)]
pub struct ScanEntry {
    pub path: PathBuf,
    pub console: String,
    pub name: String,
    pub crc32: u32,
    pub size: u64,
    pub mtime: u64,
    pub metadata: Option<GameEntry>,
    /// True for a synthesized standalone-core entry (no ROM, no CRC).
    pub standalone: bool,
}

impl ScanEntry {
    pub fn matched(&self) -> bool {
        self.metadata.is_some()
    }
}

/// Emitted by `spawn_scan`.
pub enum ScanProgress {
    ConsoleStarted {
        console: String,
    },
    ConsoleFinished {
        console: String,
        entries: Vec<ScanEntry>,
        warnings: Vec<String>,
    },
    SourceFinished {
        console: String,
        entries: Vec<ScanEntry>,
        warnings: Vec<String>,
    },
    AllFinished,
}

fn mtime_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn walk_files(
    dir: &Path,
    exts: &[&'static str],
    bios_sizes: &[u64],
    out: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();

        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name.starts_with('.') {
                continue;
            }
        }

        if ft.is_dir() {
            walk_files(&path, exts, bios_sizes, out)?;
        } else if ft.is_file() {
            let ext_ok = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| exts.iter().copied().any(|e| e.eq_ignore_ascii_case(ext)));
            let size_ok = !bios_sizes.is_empty()
                && entry
                    .metadata()
                    .map(|m| bios_sizes.contains(&m.len()))
                    .unwrap_or(false);
            if ext_ok || size_ok {
                out.push(path);
            }
        }
    }
    Ok(())
}

fn compute_crc32(path: &Path) -> std::io::Result<u32> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = crc32fast::Hasher::new();
    let mut buf = vec![0u8; BUF_SIZE];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize())
}

fn compute_md5(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; BUF_SIZE];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

struct BiosTarget {
    path: &'static str,
    hashes: Vec<&'static str>,
}

struct BiosCatalog {
    targets: Vec<BiosTarget>,
    sizes: Vec<u64>,
}

impl BiosCatalog {
    fn from_db() -> Self {
        let mut targets: Vec<BiosTarget> = Vec::new();
        let mut sizes = Vec::new();
        for (_, info) in crate::cores::iter() {
            for bios in info.bios {
                if !sizes.contains(&bios.size) {
                    sizes.push(bios.size);
                }
                if let Some(target) = targets.iter_mut().find(|t| t.path == bios.path) {
                    for hash in bios.md5 {
                        if !target.hashes.iter().any(|h| h.eq_ignore_ascii_case(hash)) {
                            target.hashes.push(hash);
                        }
                    }
                } else {
                    targets.push(BiosTarget {
                        path: bios.path,
                        hashes: bios.md5.to_vec(),
                    });
                }
            }
        }
        Self { targets, sizes }
    }

    fn is_bios_size(&self, size: u64) -> bool {
        self.sizes.contains(&size)
    }

    fn matches(&self, md5: &str) -> Vec<(&'static str, usize)> {
        let mut out = Vec::new();
        for target in &self.targets {
            for (priority, hash) in target.hashes.iter().enumerate() {
                if hash.eq_ignore_ascii_case(md5) {
                    out.push((target.path, priority));
                }
            }
        }
        out
    }
}

#[allow(dead_code)]
struct BiosCandidate {
    path: &'static str,
    priority: usize,
    source: PathBuf,
}

#[allow(clippy::too_many_arguments)]
fn push_entry(
    console: &'static Console,
    db: &LibraryDb,
    entries: &mut Vec<ScanEntry>,
    path: PathBuf,
    name_hint: &str,
    crc32: u32,
    size: u64,
    mtime: u64,
) {
    let stem = Path::new(name_hint)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("?")
        .to_string();
    let (name, metadata) = match db.lookup(console.key, crc32) {
        Some(game) => {
            let n = if game.name.is_empty() {
                stem
            } else {
                game.name.clone()
            };
            (n, Some(game.clone()))
        }
        None => (stem, None),
    };
    entries.push(ScanEntry {
        path,
        console: console.key.to_string(),
        name,
        crc32,
        size,
        mtime,
        metadata,
        standalone: false,
    });
}

#[allow(clippy::too_many_arguments)]
fn scan_direct(
    path: &Path,
    size: u64,
    mtime: u64,
    cache_key: &str,
    console: &'static Console,
    db: &LibraryDb,
    cache: &ConsoleCache,
    new_cache: &mut ConsoleCache,
    entries: &mut Vec<ScanEntry>,
    warnings: &mut Vec<String>,
) {
    // `crc_scan: false` consoles skip hashing (§2.2, §11.61).
    if !console.crc_scan {
        let hint = path.file_name().and_then(|s| s.to_str()).unwrap_or("?");
        let stem = Path::new(hint)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("?")
            .to_string();
        entries.push(ScanEntry {
            path: path.to_path_buf(),
            console: console.key.to_string(),
            name: stem,
            crc32: 0,
            size,
            mtime,
            metadata: None,
            standalone: false,
        });
        return;
    }

    if let Some(ce) = cache.entries.get(cache_key) {
        if ce.is_fresh(size, mtime) {
            if let CachedKind::Direct(crc32) = classify_cache(ce) {
                new_cache.entries.insert(cache_key.to_string(), ce.clone());
                let hint = path.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                push_entry(
                    console,
                    db,
                    entries,
                    path.to_path_buf(),
                    hint,
                    crc32,
                    size,
                    mtime,
                );
                return;
            }
        }
    }

    let crc32 = match compute_crc32(path) {
        Ok(c) => c,
        Err(e) => {
            warnings.push(format!("crc {}: {}", path.display(), e));
            return;
        }
    };
    new_cache.entries.insert(
        cache_key.to_string(),
        CachedEntry::direct(size, mtime, crc32),
    );
    let hint = path.file_name().and_then(|s| s.to_str()).unwrap_or("?");
    push_entry(
        console,
        db,
        entries,
        path.to_path_buf(),
        hint,
        crc32,
        size,
        mtime,
    );
}

#[allow(clippy::too_many_arguments)]
fn scan_archive(
    path: &Path,
    size: u64,
    mtime: u64,
    cache_key: &str,
    console: &'static Console,
    db: &LibraryDb,
    cache: &ConsoleCache,
    new_cache: &mut ConsoleCache,
    entries: &mut Vec<ScanEntry>,
    warnings: &mut Vec<String>,
) {
    // Archives skipped for `crc_scan: false` (§2.2).
    if !console.crc_scan {
        return;
    }

    if let Some(ce) = cache.entries.get(cache_key) {
        if ce.is_fresh(size, mtime) {
            match classify_cache(ce) {
                CachedKind::Single(crc32, entry_name) => {
                    let pseudo = format!("{}|{}", path.display(), entry_name);
                    push_entry(
                        console,
                        db,
                        entries,
                        PathBuf::from(pseudo),
                        entry_name,
                        crc32,
                        size,
                        mtime,
                    );
                    new_cache.entries.insert(cache_key.to_string(), ce.clone());
                    return;
                }
                CachedKind::Multi(files) => {
                    for (name, crc32) in files {
                        let pseudo = format!("{}|{}", path.display(), name);
                        push_entry(
                            console,
                            db,
                            entries,
                            PathBuf::from(pseudo),
                            name,
                            *crc32,
                            size,
                            mtime,
                        );
                    }
                    new_cache.entries.insert(cache_key.to_string(), ce.clone());
                    return;
                }
                CachedKind::Direct(_) | CachedKind::Malformed => {
                    // Fall through: re-introspect.
                }
            }
        }
    }

    let Some(archive) = Archive::open(path) else {
        warnings.push(format!(
            "archive {}: not a recognized ZIP or 7z; skipped",
            path.display()
        ));
        return;
    };
    let matching: Vec<String> = archive
        .list()
        .into_iter()
        .filter(|name| {
            Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| {
                    console
                        .rom_extensions
                        .iter()
                        .copied()
                        .any(|ce| ce.eq_ignore_ascii_case(e))
                })
                .unwrap_or(false)
        })
        .collect();
    if matching.is_empty() {
        return;
    }

    let to_compute: Vec<&str> = matching.iter().map(|s| s.as_str()).collect();
    let crcs = archive.crc_selected(&to_compute);
    if crcs.is_empty() {
        warnings.push(format!(
            "archive {}: could not CRC any matching entry",
            path.display()
        ));
        return;
    }
    if crcs.len() < matching.len() {
        let failed: Vec<&str> = matching
            .iter()
            .map(|s| s.as_str())
            .filter(|name| !crcs.iter().any(|(n, _)| n == name))
            .collect();
        warnings.push(format!(
            "archive {}: could not CRC {}",
            path.display(),
            failed.join(", ")
        ));
    }

    if matching.len() == 1 && crcs.len() == 1 {
        let (name, crc32) = &crcs[0];
        new_cache.entries.insert(
            cache_key.to_string(),
            CachedEntry::single(size, mtime, name.clone(), *crc32),
        );
        let pseudo = format!("{}|{}", path.display(), name);
        push_entry(
            console,
            db,
            entries,
            PathBuf::from(pseudo),
            name,
            *crc32,
            size,
            mtime,
        );
    } else {
        let files: HashMap<String, u32> = crcs.into_iter().collect();
        new_cache.entries.insert(
            cache_key.to_string(),
            CachedEntry::multi(size, mtime, files.clone()),
        );
        for (name, crc32) in &files {
            let pseudo = format!("{}|{}", path.display(), name);
            push_entry(
                console,
                db,
                entries,
                PathBuf::from(pseudo),
                name,
                *crc32,
                size,
                mtime,
            );
        }
    }
}

/// True when the console's preferred core parses this archive type
/// itself; the scanner then skips introspection and lists the archive
/// as a single file. Falls back to `false` when the console has no
/// `preferred_core`.
fn console_forwards_archive_ext(console: &Console, ext: &str) -> bool {
    console
        .preferred_core
        .and_then(crate::CoreInfo::lookup)
        .is_some_and(|info| {
            info.forwards_archives
                .iter()
                .any(|f| f.eq_ignore_ascii_case(ext))
        })
}

pub fn scan_console(
    console: &'static Console,
    folders: &[PathBuf],
    db: &LibraryDb,
    cache_path: &Path,
) -> (Vec<ScanEntry>, Vec<String>) {
    let (entries, warnings, _) =
        scan_console_collect(console, folders, db, cache_path, CHECKPOINT_INTERVAL);
    (entries, warnings)
}

fn scan_console_collect(
    console: &'static Console,
    folders: &[PathBuf],
    db: &LibraryDb,
    cache_path: &Path,
    checkpoint_interval: Duration,
) -> (Vec<ScanEntry>, Vec<String>, Vec<BiosCandidate>) {
    let catalog = BiosCatalog::from_db();
    scan_console_collect_with_catalog(
        console,
        folders,
        db,
        cache_path,
        checkpoint_interval,
        &catalog,
    )
}

fn scan_console_collect_with_catalog(
    console: &'static Console,
    folders: &[PathBuf],
    db: &LibraryDb,
    cache_path: &Path,
    checkpoint_interval: Duration,
    catalog: &BiosCatalog,
) -> (Vec<ScanEntry>, Vec<String>, Vec<BiosCandidate>) {
    let mut warnings = Vec::new();

    let cache: ConsoleCache = if cache_path.exists() {
        match std::fs::read_to_string(cache_path) {
            Ok(s) => match serde_json::from_str(&s) {
                Ok(c) => c,
                Err(e) => {
                    warnings.push(format!("cache parse {}: {}", cache_path.display(), e));
                    ConsoleCache::default()
                }
            },
            Err(e) => {
                warnings.push(format!("cache read {}: {}", cache_path.display(), e));
                ConsoleCache::default()
            }
        }
    } else {
        ConsoleCache::default()
    };

    let mut walk_exts: Vec<&'static str> = console.rom_extensions.to_vec();
    for archive_ext in ["zip", "7z"] {
        if !walk_exts
            .iter()
            .copied()
            .any(|e| e.eq_ignore_ascii_case(archive_ext))
        {
            walk_exts.push(archive_ext);
        }
    }

    let mut files: Vec<PathBuf> = Vec::new();
    for folder in folders {
        if folder.is_file() {
            let ext = folder
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            if ext.as_deref().is_some_and(|e| matches!(e, "zip" | "7z")) {
                files.push(folder.clone());
            }
            continue;
        }
        let before = files.len();
        if let Err(e) = walk_files(folder, &walk_exts, &catalog.sizes, &mut files) {
            warnings.push(format!("walk {}: {}", folder.display(), e));
            files.truncate(before);
        }
    }

    let mut seen: HashSet<PathBuf> = HashSet::with_capacity(files.len());
    files.retain(|f| {
        let key = std::fs::canonicalize(f).unwrap_or_else(|_| f.clone());
        seen.insert(key)
    });

    let mut new_cache = ConsoleCache::default();
    let mut entries = Vec::with_capacity(files.len());
    let mut bios_candidates = Vec::new();
    let mut last_checkpoint = Instant::now();

    for path in files {
        let meta = match std::fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                warnings.push(format!("stat {}: {}", path.display(), e));
                continue;
            }
        };
        let size = meta.len();
        let mtime = mtime_secs(&meta);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase());
        let is_archive_ext = ext.as_deref().is_some_and(|e| matches!(e, "zip" | "7z"));
        let is_rom_ext = ext.as_deref().is_some_and(|e| {
            console
                .rom_extensions
                .iter()
                .copied()
                .any(|ce| ce.eq_ignore_ascii_case(e))
        });
        let cache_key = path.to_string_lossy().into_owned();

        // Reuse the per-console scan cache for BIOS-sized files. A file
        // with an arbitrary name still matches by size + MD5.
        let mut handled_as_bios = false;
        if !is_archive_ext && catalog.is_bios_size(size) {
            let md5 = if let Some(cached) = cache
                .bios
                .get(&cache_key)
                .filter(|c| c.is_fresh(size, mtime))
            {
                cached.md5.clone()
            } else {
                match compute_md5(&path) {
                    Ok(md5) => md5,
                    Err(e) => {
                        warnings.push(format!("md5 {}: {}", path.display(), e));
                        continue;
                    }
                }
            };
            new_cache.bios.insert(
                cache_key.clone(),
                CachedBios {
                    size,
                    mtime,
                    md5: md5.clone(),
                },
            );
            let matches = catalog.matches(&md5);
            if !matches.is_empty() {
                for (target_path, priority) in matches {
                    bios_candidates.push(BiosCandidate {
                        path: target_path,
                        priority,
                        source: path.clone(),
                    });
                }
                handled_as_bios = true;
            }
        }

        if handled_as_bios || (!is_rom_ext && !is_archive_ext) {
            if last_checkpoint.elapsed() >= checkpoint_interval {
                checkpoint_cache(&cache, &new_cache, cache_path, &mut warnings);
                last_checkpoint = Instant::now();
            }
            continue;
        }

        let forwards = ext
            .as_deref()
            .is_some_and(|e| console_forwards_archive_ext(console, e));
        let should_introspect = is_archive_ext && !forwards;

        if should_introspect {
            scan_archive(
                &path,
                size,
                mtime,
                &cache_key,
                console,
                db,
                &cache,
                &mut new_cache,
                &mut entries,
                &mut warnings,
            );
        } else {
            scan_direct(
                &path,
                size,
                mtime,
                &cache_key,
                console,
                db,
                &cache,
                &mut new_cache,
                &mut entries,
                &mut warnings,
            );
        }

        if last_checkpoint.elapsed() >= checkpoint_interval {
            checkpoint_cache(&cache, &new_cache, cache_path, &mut warnings);
            last_checkpoint = Instant::now();
        }
    }

    entries.sort_by(|a, b| match (a.matched(), b.matched()) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    if let Err(e) = atomic_write_json(cache_path, &new_cache) {
        warnings.push(format!("cache write {}: {}", cache_path.display(), e));
    }

    (entries, warnings, bios_candidates)
}

#[cfg(test)]
fn scan_console_with_checkpoint(
    console: &'static Console,
    folders: &[PathBuf],
    db: &LibraryDb,
    cache_path: &Path,
    checkpoint_interval: Duration,
) -> (Vec<ScanEntry>, Vec<String>) {
    let (entries, warnings, _) =
        scan_console_collect(console, folders, db, cache_path, checkpoint_interval);
    (entries, warnings)
}

#[allow(dead_code)]
fn install_bios(candidates: &[BiosCandidate], system_dir: &Path) {
    let catalog = BiosCatalog::from_db();
    install_bios_with_catalog(candidates, &catalog, system_dir);
}

#[allow(dead_code)]
fn install_bios_with_catalog(
    candidates: &[BiosCandidate],
    catalog: &BiosCatalog,
    system_dir: &Path,
) {
    if candidates.is_empty() {
        return;
    }
    let mut best: HashMap<&'static str, BiosCandidate> = HashMap::new();
    for candidate in candidates {
        let replace = match best.get(candidate.path) {
            None => true,
            Some(current) => {
                candidate.priority < current.priority
                    || (candidate.priority == current.priority && candidate.source < current.source)
            }
        };
        if replace {
            best.insert(
                candidate.path,
                BiosCandidate {
                    path: candidate.path,
                    priority: candidate.priority,
                    source: candidate.source.clone(),
                },
            );
        }
    }

    let mut installed = 0usize;
    let mut existing = 0usize;
    let mut failed = 0usize;
    for (path, candidate) in &best {
        let Some(target_def) = catalog.targets.iter().find(|t| t.path == *path) else {
            log::warn!("BIOS: no target definition for {:?}", path);
            failed += 1;
            continue;
        };
        let target = system_dir.join(path);
        if target == candidate.source {
            log::info!("BIOS: {} is already the system-dir copy", path);
            existing += 1;
            continue;
        }
        if target.exists() {
            match compute_md5(&target) {
                Ok(md5)
                    if target_def
                        .hashes
                        .iter()
                        .any(|h| h.eq_ignore_ascii_case(&md5)) =>
                {
                    log::info!("BIOS: {} already present", path);
                    existing += 1;
                    continue;
                }
                Ok(_) => {
                    let mut bak_os = target.as_os_str().to_owned();
                    bak_os.push(".bak");
                    let bak = PathBuf::from(bak_os);
                    let _ = std::fs::remove_file(&bak);
                    match std::fs::rename(&target, &bak) {
                        Ok(()) => {
                            log::info!("BIOS: backed up {} to {}", target.display(), bak.display());
                        }
                        Err(e) => {
                            log::warn!("BIOS: could not back up {}: {}", target.display(), e);
                            failed += 1;
                            continue;
                        }
                    }
                }
                Err(e) => {
                    log::warn!("BIOS: could not hash {}: {}", target.display(), e);
                    failed += 1;
                    continue;
                }
            }
        }
        if let Some(parent) = target.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                log::warn!("BIOS: could not create {}: {}", parent.display(), e);
                failed += 1;
                continue;
            }
        }
        match std::fs::copy(&candidate.source, &target) {
            Ok(_) => {
                installed += 1;
                log::info!(
                    "BIOS: installed {} from {}",
                    target.display(),
                    candidate.source.display()
                );
            }
            Err(e) => {
                failed += 1;
                log::warn!(
                    "BIOS: could not copy {} to {}: {}",
                    candidate.source.display(),
                    target.display(),
                    e
                );
            }
        }
    }
    log::info!(
        "BIOS: {} known file(s) found; {} installed, {} already present, {} failed",
        best.len(),
        installed,
        existing,
        failed
    );
}

/// Scan one newly added source without rescanning every folder for the
/// console. Results are merged into the caller's existing cache.
pub fn spawn_source_scan(
    console_key: String,
    source: PathBuf,
    db: std::sync::Arc<LibraryDb>,
    cache_dir: PathBuf,
) -> mpsc::Receiver<ScanProgress> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let Some(console) = crate::ConsoleDb::lookup(&console_key) else {
            let _ = tx.send(ScanProgress::AllFinished);
            return;
        };
        let console_cache_path = cache_dir.join(format!("{console_key}.json"));
        let mut existing_cache: ConsoleCache = std::fs::read_to_string(&console_cache_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let cache_path = cache_dir.join(format!(
            "source-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        if let Ok(bytes) = serde_json::to_vec(&existing_cache) {
            let _ = std::fs::write(&cache_path, bytes);
        }
        let (entries, warnings, _) = scan_console_collect_with_catalog(
            console,
            std::slice::from_ref(&source),
            &db,
            &cache_path,
            CHECKPOINT_INTERVAL,
            &BiosCatalog::from_db(),
        );
        if let Ok(text) = std::fs::read_to_string(&cache_path) {
            if let Ok(scanned) = serde_json::from_str::<ConsoleCache>(&text) {
                // Drop stale cache entries for the source being rescanned;
                // otherwise deleted archives reappear from the old cache.
                let source_prefix = format!("{}|", source.display());
                existing_cache.entries.retain(|key, _| {
                    !(Path::new(key).starts_with(&source) || key.starts_with(&source_prefix))
                });
                existing_cache.entries.extend(scanned.entries);
                let _ = atomic_write_json(&console_cache_path, &existing_cache);
            }
        }
        let _ = std::fs::remove_file(cache_path);
        let _ = tx.send(ScanProgress::SourceFinished {
            console: console_key,
            entries,
            warnings,
        });
        let _ = tx.send(ScanProgress::AllFinished);
    });
    rx
}

pub fn spawn_scan(
    consoles: Vec<(String, Vec<PathBuf>)>,
    db: Arc<LibraryDb>,
    cache_dir: PathBuf,
    _system_dir: PathBuf,
) -> mpsc::Receiver<ScanProgress> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for (console_key, folders) in consoles {
            let _ = tx.send(ScanProgress::ConsoleStarted {
                console: console_key.clone(),
            });
            let Some(console) = crate::ConsoleDb::lookup(&console_key) else {
                let msg = format!("unknown console {:?}", console_key);
                let _ = tx.send(ScanProgress::ConsoleFinished {
                    console: console_key,
                    entries: Vec::new(),
                    warnings: vec![msg],
                });
                continue;
            };
            if folders.is_empty() {
                let _ = tx.send(ScanProgress::ConsoleFinished {
                    console: console_key,
                    entries: Vec::new(),
                    warnings: Vec::new(),
                });
                continue;
            }
            let cache_path = cache_dir.join(format!("{}.json", console_key));
            let (entries, warnings, _bios) =
                scan_console_collect(console, &folders, &db, &cache_path, CHECKPOINT_INTERVAL);
            let _ = tx.send(ScanProgress::ConsoleFinished {
                console: console_key,
                entries,
                warnings,
            });
        }
        let _ = tx.send(ScanProgress::AllFinished);
    });
    rx
}
