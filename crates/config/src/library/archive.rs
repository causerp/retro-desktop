//! In-memory ZIP/7z reading. Dispatch by magic bytes, not extension.
//! `archive.zip|ENTRY` pseudo-path — change `|` everywhere (§2.4).

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const ZIP_MAGIC: [u8; 4] = [0x50, 0x4B, 0x03, 0x04];
const SEVENZ_MAGIC: [u8; 6] = [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];

pub const ARCHIVE_SEPARATOR: char = '|';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    Zip,
    SevenZ,
}

pub struct Archive {
    kind: ArchiveKind,
    path: PathBuf,
}

impl Archive {
    pub fn open(path: &Path) -> Option<Self> {
        let kind = sniff(path)?;
        Some(Self {
            kind,
            path: path.to_path_buf(),
        })
    }

    pub fn kind(&self) -> ArchiveKind {
        self.kind
    }

    pub fn list(&self) -> Vec<String> {
        match self.kind {
            ArchiveKind::Zip => list_zip(&self.path),
            ArchiveKind::SevenZ => list_sevenz(&self.path),
        }
    }

    pub fn crc_selected(&self, names: &[&str]) -> Vec<(String, u32)> {
        match self.kind {
            ArchiveKind::Zip => crc_selected_zip(&self.path, names),
            ArchiveKind::SevenZ => crc_selected_sevenz(&self.path, names),
        }
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        match self.kind {
            ArchiveKind::Zip => read_zip(&self.path, name),
            ArchiveKind::SevenZ => read_sevenz(&self.path, name),
        }
    }
}

fn sniff(path: &Path) -> Option<ArchiveKind> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = [0u8; 6];
    let n = f.read(&mut buf).ok()?;
    if n >= 4 && buf[..4] == ZIP_MAGIC {
        return Some(ArchiveKind::Zip);
    }
    if n >= 6 && buf[..6] == SEVENZ_MAGIC {
        return Some(ArchiveKind::SevenZ);
    }
    None
}

fn is_root_file(name: &str) -> bool {
    !name.is_empty() && !name.ends_with('/') && !name.contains('/') && !name.contains('\\')
}

fn list_zip(path: &Path) -> Vec<String> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };
    let mut archive = match zip::ZipArchive::new(file) {
        Ok(a) => a,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            if let Ok(name) = entry.name() {
                if is_root_file(&name) {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

fn list_sevenz(path: &Path) -> Vec<String> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };
    let mut reader = match sevenz_rust2::ArchiveReader::new(file, sevenz_rust2::Password::empty()) {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    let _ = reader.for_each_entries(|entry, _reader| {
        if !entry.is_directory() {
            let name = entry.name();
            if is_root_file(name) {
                out.push(name.to_string());
            }
        }
        Ok(true)
    });
    out
}

fn crc_selected_zip(path: &Path, names: &[&str]) -> Vec<(String, u32)> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };
    let mut archive = match zip::ZipArchive::new(file) {
        Ok(a) => a,
        Err(_) => return Vec::new(),
    };
    let mut result = Vec::with_capacity(names.len());
    let mut buf = [0u8; 8192];
    for name in names {
        let mut entry = match archive.by_name(name) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let mut hasher = crc32fast::Hasher::new();
        loop {
            match entry.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => hasher.update(&buf[..n]),
                Err(_) => break,
            }
        }
        result.push((name.to_string(), hasher.finalize()));
    }
    result
}

fn crc_selected_sevenz(path: &Path, names: &[&str]) -> Vec<(String, u32)> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };
    let mut reader = match sevenz_rust2::ArchiveReader::new(file, sevenz_rust2::Password::empty()) {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };
    let target: HashSet<&str> = names.iter().copied().collect();
    let mut result = Vec::with_capacity(names.len());
    let mut buf = [0u8; 8192];
    let _ = reader.for_each_entries(|entry, reader| {
        if entry.is_directory() {
            return Ok(true);
        }
        let name = entry.name();
        if !target.contains(name) {
            return Ok(true);
        }
        let mut hasher = crc32fast::Hasher::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => hasher.update(&buf[..n]),
                Err(_) => return Ok(true),
            }
        }
        result.push((name.to_string(), hasher.finalize()));
        Ok(true)
    });
    result
}

fn read_zip(path: &Path, name: &str) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut entry = archive.by_name(name).ok()?;
    let size = usize::try_from(entry.size()).ok()?;
    let mut buf = Vec::with_capacity(size);
    std::io::copy(&mut entry, &mut buf).ok()?;
    Some(buf)
}

fn read_sevenz(path: &Path, name: &str) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader =
        sevenz_rust2::ArchiveReader::new(file, sevenz_rust2::Password::empty()).ok()?;
    let mut result: Option<Vec<u8>> = None;
    let _ = reader.for_each_entries(|entry, reader| {
        if !entry.is_directory() && entry.name() == name {
            let mut buf = Vec::new();
            reader.read_to_end(&mut buf)?;
            result = Some(buf);
            return Ok(false);
        }
        Ok(true)
    });
    result
}

/// Read a ROM's bytes, transparently handling `archive.zip|SONIC.MD`.
/// For a plain path this is a normal `std::fs::read`.
pub fn read_rom_bytes(rom_path: &str) -> std::io::Result<Vec<u8>> {
    if let Some((archive_path, entry_name)) = rom_path.split_once(ARCHIVE_SEPARATOR) {
        let archive = Archive::open(Path::new(archive_path)).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("not a recognized archive: {}", archive_path),
            )
        })?;
        archive.read(entry_name).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("entry not found in archive: {}", entry_name),
            )
        })
    } else {
        std::fs::read(rom_path)
    }
}

/// Human-readable name for a ROM path. `archive.zip|SONIC.MD` ->
/// `SONIC`; `/roms/SONIC.MD` -> `SONIC`. Used for tab titles and the
/// worker's cpal `media.name`.
pub fn display_name(rom_path: &Path) -> String {
    let s = rom_path.to_string_lossy();
    let name = if let Some((_, entry)) = s.split_once(ARCHIVE_SEPARATOR) {
        entry
    } else {
        &s
    };
    Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string()
}

/// Write `bytes` to a uniquely-named file under `std::env::temp_dir()`.
///
/// Used by the worker for `need_fullpath = true` cores when the ROM
/// came from an archive: those cores call `fopen(info->path)` during
/// `retro_load_game` and fail if the path does not exist on disk. The
/// pseudo-path `archive.zip|ENTRY.MD` is not a real filename, so we
/// materialize one. Cores with `need_fullpath = false` get the bytes
/// via `retro_game_info.data` and never touch disk.
///
/// The caller is responsible for deleting the returned path.
pub fn write_bytes_to_temp(original_name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let safe_name: String = original_name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' | '\r' | '\n' => '_',
            _ => c,
        })
        .collect();
    let safe_name = safe_name.trim_matches(|c: char| c.is_whitespace() || c == '.');
    let safe_name: String = if safe_name.is_empty() {
        "rom".to_string()
    } else if safe_name.chars().count() > 200 {
        safe_name.chars().take(200).collect()
    } else {
        safe_name.to_string()
    };
    let path = std::env::temp_dir().join(format!("retro-rom-{}-{}-{}", pid, n, safe_name));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Reject absolute paths and `..` components so a malicious archive
/// cannot write outside the temp dir.
fn sanitize_member_path(member: &str) -> Option<PathBuf> {
    if member.is_empty() {
        return None;
    }
    let p = PathBuf::from(member);
    for comp in p.components() {
        match comp {
            std::path::Component::Normal(_) => {}
            _ => return None,
        }
    }
    Some(p)
}

fn unique_temp_dir() -> std::io::Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("retro-multi-{}-{}", std::process::id(), n));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Extract every member of `archive_path` into a unique temp directory
/// and return that directory. `primary` is the entry the caller will
/// load; it is not used here (it lives at `dir/primary` for the caller
/// to compute). `members` must include `primary`.
///
/// The caller is responsible for cleaning up the returned directory
/// (see `cleanup_temp_rom`).
pub fn extract_members_to_temp_dir(
    archive_path: &Path,
    primary: &str,
    members: &[String],
) -> std::io::Result<PathBuf> {
    let archive = Archive::open(archive_path).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("not a recognized archive: {}", archive_path.display()),
        )
    })?;

    let dir = unique_temp_dir()?;
    for member in members {
        let bytes = match archive.read(member) {
            Some(b) => b,
            None => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("entry {:?} not found in archive", member),
                ));
            }
        };
        let safe = match sanitize_member_path(member) {
            Some(p) => p,
            None => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("unsafe entry name: {:?}", member),
                ));
            }
        };
        let dst = dir.join(&safe);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&dst, bytes)?;
    }

    // `primary` is written by `members`; if it isn't, the caller will
    // fail when it tries to open it. Check defensively:
    if !dir.join(primary).exists() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("primary entry {:?} missing from members list", primary),
        ));
    }

    Ok(dir)
}

/// Remove a temp ROM path that may be either a single file
/// (`write_bytes_to_temp` output) or a directory
/// (`extract_members_to_temp_dir` output).
pub fn cleanup_temp_rom(path: &Path) {
    if path.is_dir() {
        let _ = std::fs::remove_dir_all(path);
    } else {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("retro-archive-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sniff_zip() {
        let dir = temp_dir("sniff-zip");
        let path = dir.join("test.zip");
        std::fs::write(&path, [ZIP_MAGIC, [0u8; 4]].concat()).unwrap();
        assert_eq!(sniff(&path), Some(ArchiveKind::Zip));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sniff_sevenz() {
        let dir = temp_dir("sniff-7z");
        let path = dir.join("test.7z");
        std::fs::write(&path, SEVENZ_MAGIC).unwrap();
        assert_eq!(sniff(&path), Some(ArchiveKind::SevenZ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sniff_unknown() {
        let dir = temp_dir("sniff-unknown");
        let path = dir.join("test.bin");
        std::fs::write(&path, b"not an archive").unwrap();
        assert_eq!(sniff(&path), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sniff_short_file_returns_none() {
        let dir = temp_dir("sniff-short");
        let path = dir.join("short.zip");
        std::fs::write(&path, [0x50u8, 0x4B]).unwrap();
        assert_eq!(sniff(&path), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_root_file_excludes_subfolders() {
        assert!(is_root_file("SONIC.MD"));
        assert!(is_root_file("README"));
        assert!(!is_root_file(""));
        assert!(!is_root_file("folder/"));
        assert!(!is_root_file("folder/SONIC.MD"));
        assert!(!is_root_file("sub\\SONIC.MD"));
    }

    #[test]
    fn display_name_plain() {
        assert_eq!(display_name(Path::new("/roms/SONIC.MD")), "SONIC");
        assert_eq!(display_name(Path::new("Game.GBA")), "Game");
    }

    #[test]
    fn display_name_archive_entry() {
        assert_eq!(
            display_name(Path::new("/roms/collection.zip|SONIC.MD")),
            "SONIC"
        );
        assert_eq!(display_name(Path::new("dos-games.zip|DOOM.EXE")), "DOOM");
    }

    #[test]
    fn display_name_no_extension() {
        assert_eq!(display_name(Path::new("/roms/README")), "README");
    }

    #[test]
    fn read_rom_bytes_plain() {
        let dir = temp_dir("read-plain");
        let path = dir.join("Game.MD");
        std::fs::write(&path, b"hello").unwrap();
        assert_eq!(read_rom_bytes(path.to_str().unwrap()).unwrap(), b"hello");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_rom_bytes_missing_file_is_err() {
        let dir = temp_dir("read-missing");
        let path = dir.join("Nope.MD");
        assert!(read_rom_bytes(path.to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_rom_bytes_unrecognized_archive_is_err() {
        let dir = temp_dir("read-badarch");
        let archive = dir.join("bad.zip");
        std::fs::write(&archive, b"not an archive").unwrap();
        let pseudo = format!("{}|SONIC.MD", archive.display());
        let err = read_rom_bytes(&pseudo).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_bytes_to_temp_creates_file() {
        let path = write_bytes_to_temp("Sonic.MD", b"rom data").unwrap();
        assert!(path.exists());
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with("Sonic.MD"), "name: {}", name);
        assert_eq!(std::fs::read(&path).unwrap(), b"rom data");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    #[allow(clippy::case_sensitive_file_extension_comparisons)]
    fn write_bytes_to_temp_sanitizes_reserved_chars() {
        let path = write_bytes_to_temp("game:name/with|weird*chars.md", b"x").unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(!name.contains('/'), "name: {}", name);
        assert!(!name.contains(':'), "name: {}", name);
        assert!(!name.contains('|'), "name: {}", name);
        assert!(!name.contains('*'), "name: {}", name);
        assert!(name.ends_with(".md"), "name: {}", name);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn write_bytes_to_temp_unique_paths() {
        let p1 = write_bytes_to_temp("Same.MD", b"one").unwrap();
        let p2 = write_bytes_to_temp("Same.MD", b"two").unwrap();
        assert_ne!(p1, p2, "counter should make paths unique");
        let _ = std::fs::remove_file(p1);
        let _ = std::fs::remove_file(p2);
    }

    #[test]
    fn write_bytes_to_temp_empty_name_uses_rom() {
        let path = write_bytes_to_temp("", b"x").unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with("rom"), "name: {}", name);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sanitize_member_path_rejects_traversal() {
        assert!(sanitize_member_path("../evil").is_none());
        assert!(sanitize_member_path("/abs/path").is_none());
        assert!(sanitize_member_path("").is_none());
        assert!(sanitize_member_path("ok/file.bin").is_some());
        assert!(sanitize_member_path("ok.bin").is_some());
    }

    #[test]
    fn cleanup_temp_rom_handles_file_and_dir() {
        let file = write_bytes_to_temp("cleanup.txt", b"x").unwrap();
        assert!(file.exists());
        cleanup_temp_rom(&file);
        assert!(!file.exists());

        let dir = unique_temp_dir().unwrap();
        std::fs::write(dir.join("x"), b"y").unwrap();
        assert!(dir.exists());
        cleanup_temp_rom(&dir);
        assert!(!dir.exists());
    }

    #[test]
    fn extract_members_to_temp_dir_writes_all_files() {
        let src = temp_dir("extract-src");
        let zip_path = src.join("game.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("game.cue", opts).unwrap();
            zw.write_all(b"cue data").unwrap();
            zw.start_file("game.bin", opts).unwrap();
            zw.write_all(b"bin data").unwrap();
            zw.finish().unwrap();
        }

        let members = vec!["game.cue".to_string(), "game.bin".to_string()];
        let dir = extract_members_to_temp_dir(&zip_path, "game.cue", &members).unwrap();
        assert_eq!(std::fs::read(dir.join("game.cue")).unwrap(), b"cue data");
        assert_eq!(std::fs::read(dir.join("game.bin")).unwrap(), b"bin data");

        cleanup_temp_rom(&dir);
        let _ = std::fs::remove_dir_all(&src);
    }

    #[test]
    fn extract_members_to_temp_dir_rejects_missing_member() {
        let src = temp_dir("extract-missing");
        let zip_path = src.join("game.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            zw.start_file("game.cue", zip::write::SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"data").unwrap();
            zw.finish().unwrap();
        }
        let members = vec!["game.cue".to_string(), "missing.bin".to_string()];
        assert!(extract_members_to_temp_dir(&zip_path, "game.cue", &members).is_err());
        let _ = std::fs::remove_dir_all(&src);
    }
}
