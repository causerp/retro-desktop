//! Binary `.rdstate` container.
//!
//! Header layout (little-endian):
//!
//! ```text
//! 0..4    magic "RDST"
//! 4..6    format version (u16)
//! 6       flags: bit 0 = compressed, bit 1 = screenshot present
//! 7       reserved
//! 8..10   core name length (u16)
//! 10..12  core version length (u16)
//! 12..16  screenshot PNG length (u32)
//! 16..20  state payload length (u32)
//! 20..    core name, core version, screenshot PNG, state payload
//! ```
//!
//! No legacy format is accepted: older zstd-only files fail the magic
//! check.

pub const MAGIC: [u8; 4] = *b"RDST";
pub const FORMAT_VERSION: u16 = 1;
/// State file extension. Index files use `.rdindex.json`.
pub const STATE_EXTENSION: &str = ".rdstate";
const HEADER_LEN: usize = 20;
const FLAG_COMPRESSED: u8 = 1 << 0;
const FLAG_SCREENSHOT: u8 = 1 << 1;
const MAX_CORE_LEN: usize = 255;
const MAX_SCREENSHOT_LEN: usize = 8 * 1024 * 1024;
const MAX_STATE_LEN: usize = 128 * 1024 * 1024;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFileMeta {
    pub core_name: String,
    pub core_version: String,
    pub screenshot_png: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct DecodedSave {
    pub meta: SaveFileMeta,
    pub state: Vec<u8>,
    pub compressed: bool,
}

/// Encode a save-state container. `state` is already compressed when
/// `compressed` is true.
pub fn encode(
    core_name: &str,
    core_version: &str,
    screenshot_png: Option<&[u8]>,
    state: &[u8],
    compressed: bool,
) -> Vec<u8> {
    let core_name = truncate_utf8(core_name, MAX_CORE_LEN);
    let core_version = truncate_utf8(core_version, MAX_CORE_LEN);
    let screenshot = screenshot_png.filter(|png| is_png(png));
    let screenshot_len = screenshot.map_or(0, <[u8]>::len);

    let mut flags = 0u8;
    if compressed {
        flags |= FLAG_COMPRESSED;
    }
    if screenshot.is_some() {
        flags |= FLAG_SCREENSHOT;
    }

    let mut out = Vec::with_capacity(
        HEADER_LEN + core_name.len() + core_version.len() + screenshot_len + state.len(),
    );
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.push(flags);
    out.push(0);
    out.extend_from_slice(&(core_name.len() as u16).to_le_bytes());
    out.extend_from_slice(&(core_version.len() as u16).to_le_bytes());
    out.extend_from_slice(&(screenshot_len as u32).to_le_bytes());
    out.extend_from_slice(&(state.len() as u32).to_le_bytes());
    out.extend_from_slice(core_name.as_bytes());
    out.extend_from_slice(core_version.as_bytes());
    if let Some(png) = screenshot {
        out.extend_from_slice(png);
    }
    out.extend_from_slice(state);
    out
}

/// Read only the header + screenshot, without copying the state payload.
#[cfg(test)]
pub fn read_meta(bytes: &[u8]) -> Result<SaveFileMeta, String> {
    let parsed = parse(bytes)?;
    Ok(parsed.meta)
}

pub fn decode(bytes: &[u8]) -> Result<DecodedSave, String> {
    let parsed = parse(bytes)?;
    Ok(DecodedSave {
        meta: parsed.meta,
        state: bytes[parsed.state_start..parsed.state_end].to_vec(),
        compressed: parsed.compressed,
    })
}

pub fn is_png(bytes: &[u8]) -> bool {
    bytes.len() >= PNG_SIGNATURE.len() && bytes[..PNG_SIGNATURE.len()] == PNG_SIGNATURE
}

struct Parsed {
    meta: SaveFileMeta,
    compressed: bool,
    state_start: usize,
    state_end: usize,
}

struct HeaderInfo {
    core_name_len: usize,
    core_version_len: usize,
    screenshot_len: usize,
    state_len: usize,
    compressed: bool,
}

fn parse_header(header: &[u8]) -> Result<HeaderInfo, String> {
    if header.len() < HEADER_LEN {
        return Err("save state file is too short".to_string());
    }
    if header[..4] != MAGIC {
        return Err("not a RDST save state (legacy format is not supported)".to_string());
    }
    let version = u16::from_le_bytes([header[4], header[5]]);
    if version != FORMAT_VERSION {
        return Err(format!(
            "unsupported save state format version {} (expected {})",
            version, FORMAT_VERSION
        ));
    }

    let flags = header[6];
    let compressed = flags & FLAG_COMPRESSED != 0;
    let has_screenshot = flags & FLAG_SCREENSHOT != 0;

    let core_name_len = usize::from(u16::from_le_bytes([header[8], header[9]]));
    let core_version_len = usize::from(u16::from_le_bytes([header[10], header[11]]));
    let screenshot_len =
        u32::from_le_bytes([header[12], header[13], header[14], header[15]]) as usize;
    let state_len = u32::from_le_bytes([header[16], header[17], header[18], header[19]]) as usize;

    if core_name_len > MAX_CORE_LEN || core_version_len > MAX_CORE_LEN {
        return Err("save state core metadata is too long".to_string());
    }
    if has_screenshot != (screenshot_len > 0) {
        return Err("save state screenshot flag/length mismatch".to_string());
    }
    if screenshot_len > MAX_SCREENSHOT_LEN {
        return Err("save state screenshot is too large".to_string());
    }
    if state_len > MAX_STATE_LEN {
        return Err("save state payload is too large".to_string());
    }

    Ok(HeaderInfo {
        core_name_len,
        core_version_len,
        screenshot_len,
        state_len,
        compressed,
    })
}

fn expected_len(h: &HeaderInfo) -> usize {
    HEADER_LEN + h.core_name_len + h.core_version_len + h.screenshot_len + h.state_len
}

fn parse(bytes: &[u8]) -> Result<Parsed, String> {
    let h = parse_header(bytes)?;
    let expected = expected_len(&h);
    if bytes.len() != expected {
        return Err(format!(
            "save state size mismatch: file {} bytes, header says {}",
            bytes.len(),
            expected
        ));
    }

    let mut pos = HEADER_LEN;
    let core_name = std::str::from_utf8(&bytes[pos..pos + h.core_name_len])
        .map_err(|_| "core name is not UTF-8".to_string())?
        .to_string();
    pos += h.core_name_len;
    let core_version = std::str::from_utf8(&bytes[pos..pos + h.core_version_len])
        .map_err(|_| "core version is not UTF-8".to_string())?
        .to_string();
    pos += h.core_version_len;

    let screenshot_png = if h.screenshot_len > 0 {
        let png = &bytes[pos..pos + h.screenshot_len];
        if !is_png(png) {
            return Err("embedded screenshot is not a PNG".to_string());
        }
        pos += h.screenshot_len;
        Some(png.to_vec())
    } else {
        None
    };

    Ok(Parsed {
        meta: SaveFileMeta {
            core_name,
            core_version,
            screenshot_png,
        },
        compressed: h.compressed,
        state_start: pos,
        state_end: pos + h.state_len,
    })
}

/// Read header + screenshot from a file without loading the state
/// payload. Used by the OSD card list.
pub fn read_meta_from_path(path: &std::path::Path) -> Result<SaveFileMeta, String> {
    use std::io::Read;

    let mut file =
        std::fs::File::open(path).map_err(|e| format!("open {}: {}", path.display(), e))?;
    let file_len = file
        .metadata()
        .map_err(|e| format!("stat {}: {}", path.display(), e))?
        .len() as usize;

    let mut header = [0u8; HEADER_LEN];
    file.read_exact(&mut header)
        .map_err(|e| format!("read {} header: {}", path.display(), e))?;
    let h = parse_header(&header)?;
    if file_len != expected_len(&h) {
        return Err(format!(
            "{}: size mismatch (file {}, header {})",
            path.display(),
            file_len,
            expected_len(&h)
        ));
    }

    let mut core_name_buf = vec![0u8; h.core_name_len];
    file.read_exact(&mut core_name_buf)
        .map_err(|e| format!("read {} core name: {}", path.display(), e))?;
    let mut core_version_buf = vec![0u8; h.core_version_len];
    file.read_exact(&mut core_version_buf)
        .map_err(|e| format!("read {} core version: {}", path.display(), e))?;
    let core_name =
        String::from_utf8(core_name_buf).map_err(|_| "core name is not UTF-8".to_string())?;
    let core_version =
        String::from_utf8(core_version_buf).map_err(|_| "core version is not UTF-8".to_string())?;

    let screenshot_png = if h.screenshot_len > 0 {
        let mut png = vec![0u8; h.screenshot_len];
        file.read_exact(&mut png)
            .map_err(|e| format!("read {} screenshot: {}", path.display(), e))?;
        if !is_png(&png) {
            return Err("embedded screenshot is not a PNG".to_string());
        }
        Some(png)
    } else {
        None
    };

    Ok(SaveFileMeta {
        core_name,
        core_version,
        screenshot_png,
    })
}

fn truncate_utf8(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0, b'I', b'H', b'D', b'R',
    ];

    #[test]
    fn roundtrip_with_screenshot_and_compression() {
        let bytes = encode("Snes9x", "1.62", Some(PNG), &[1, 2, 3], true);
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded.meta.core_name, "Snes9x");
        assert_eq!(decoded.meta.core_version, "1.62");
        assert_eq!(decoded.meta.screenshot_png.as_deref(), Some(PNG));
        assert_eq!(decoded.state, vec![1, 2, 3]);
        assert!(decoded.compressed);
        assert_eq!(read_meta(&bytes).unwrap(), decoded.meta);
    }

    #[test]
    fn roundtrip_without_screenshot_uncompressed() {
        let bytes = encode("mGBA", "0.10", None, &[9, 8], false);
        let decoded = decode(&bytes).unwrap();
        assert!(decoded.meta.screenshot_png.is_none());
        assert!(!decoded.compressed);
        assert_eq!(decoded.state, vec![9, 8]);
    }

    #[test]
    fn rejects_legacy_zstd_blob() {
        let zstd = [0x28, 0xB5, 0x2F, 0xFD, 0, 0, 0, 0];
        assert!(decode(&zstd).is_err());
    }

    #[test]
    fn rejects_version_mismatch_and_truncation() {
        let mut bytes = encode("core", "1", None, &[0], true);
        bytes[4] = 99;
        assert!(decode(&bytes).unwrap_err().contains("version"));
        let bytes = encode("core", "1", None, &[0], true);
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn reads_meta_from_path_without_touching_state() {
        let dir = std::env::temp_dir().join(format!("retro-rdstate-meta-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("x.rdstate");
        std::fs::write(
            &path,
            encode("Snes9x", "1.62", Some(PNG), &[0xFF; 4096], true),
        )
        .unwrap();
        let meta = read_meta_from_path(&path).unwrap();
        assert_eq!(meta.core_name, "Snes9x");
        assert_eq!(meta.core_version, "1.62");
        assert_eq!(meta.screenshot_png.as_deref(), Some(PNG));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn truncates_long_core_strings_on_char_boundary() {
        let long = "x".repeat(MAX_CORE_LEN + 20);
        let bytes = encode(&long, "v", None, &[], false);
        let meta = read_meta(&bytes).unwrap();
        assert_eq!(meta.core_name.len(), MAX_CORE_LEN);
    }
}
