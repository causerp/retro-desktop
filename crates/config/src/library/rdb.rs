//! Parser for RetroArch's `.rdb` (RARCHDB) MessagePack format.
//! Permissive: stops at first nil/malformed value. `crc` accepts
//! Binary BE-u32, hex String, or Integer. Console mapping is by
//! filename (`super::mapping`).

use std::collections::HashMap;

const HEADER_SIZE: usize = 16;
const MAGIC: &[u8; 8] = b"RARCHDB\0";

#[derive(Debug)]
pub enum RdbError {
    TooShort,
    BadMagic,
}

impl std::fmt::Display for RdbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RdbError::TooShort => write!(f, "file too short for RARCHDB header"),
            RdbError::BadMagic => write!(f, "bad magic number (not a RARCHDB file)"),
        }
    }
}

impl std::error::Error for RdbError {}

#[derive(Debug, Clone)]
pub struct RdbEntry {
    pub crc32: u32,
    pub name: String,
    pub info: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Rdb {
    pub entries: Vec<RdbEntry>,
}

pub fn parse_rdb(data: &[u8]) -> Result<Rdb, RdbError> {
    if data.len() < HEADER_SIZE {
        return Err(RdbError::TooShort);
    }
    if &data[..8] != MAGIC {
        return Err(RdbError::BadMagic);
    }

    // metadata_offset (bytes 8..16). Parsed for documentation value;
    // the parser uses the nil sentinel to find the end of records.
    let _metadata_offset = u64::from_be_bytes([
        data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15],
    ]);

    let mut cursor = std::io::Cursor::new(&data[HEADER_SIZE..]);
    let mut entries = Vec::new();

    loop {
        match rmpv::decode::read_value(&mut cursor) {
            Ok(rmpv::Value::Nil) => break,
            Ok(rmpv::Value::Map(pairs)) => {
                if let Some(entry) = parse_record(pairs) {
                    entries.push(entry);
                }
            }
            Ok(_) => break,
            Err(_) => break,
        }
    }

    Ok(Rdb { entries })
}

fn parse_record(pairs: Vec<(rmpv::Value, rmpv::Value)>) -> Option<RdbEntry> {
    let mut crc32: Option<u32> = None;
    let mut name: Option<String> = None;
    let mut info = HashMap::new();

    for (k, v) in pairs {
        let key = match &k {
            rmpv::Value::String(s) => match s.as_str() {
                Some(s) => s.to_string(),
                None => continue,
            },
            _ => continue,
        };
        match key.as_str() {
            "crc" => {
                crc32 = extract_crc(&v);
            }
            "name" => {
                name = value_to_string(&v);
            }
            _ => {
                if let Some(s) = value_to_string(&v) {
                    info.insert(key, s);
                }
            }
        }
    }

    Some(RdbEntry {
        crc32: crc32?,
        name: name?,
        info,
    })
}

fn extract_crc(v: &rmpv::Value) -> Option<u32> {
    match v {
        rmpv::Value::Integer(i) => i
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .or_else(|| i.as_i64().and_then(|n| u32::try_from(n).ok())),
        rmpv::Value::String(s) => {
            let text = s.as_str()?;
            u32::from_str_radix(text.trim(), 16).ok()
        }
        rmpv::Value::Binary(b) if b.len() >= 4 => {
            Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        }
        _ => None,
    }
}

fn value_to_string(v: &rmpv::Value) -> Option<String> {
    match v {
        rmpv::Value::String(s) => s.as_str().map(|s| s.to_string()),
        rmpv::Value::Integer(i) => {
            if let Some(n) = i.as_i64() {
                Some(n.to_string())
            } else {
                i.as_u64().map(|n| n.to_string())
            }
        }
        rmpv::Value::Boolean(b) => Some(b.to_string()),
        rmpv::Value::F32(f) => Some(f.to_string()),
        rmpv::Value::F64(f) => Some(f.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::cast_possible_wrap)]
    fn build_rdb(entries: &[(u32, &str)]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&[0u8; 8]);

        for (crc, name) in entries {
            let record = rmpv::Value::Map(vec![
                (
                    rmpv::Value::from("crc"),
                    rmpv::Value::Binary(crc.to_be_bytes().to_vec()),
                ),
                (rmpv::Value::from("name"), rmpv::Value::from(*name)),
            ]);
            rmpv::encode::write_value(&mut buf, &record).unwrap();
        }

        buf.push(0xc0);

        let metadata_offset = buf.len() as u64;
        let metadata = rmpv::Value::Map(vec![(
            rmpv::Value::from("count"),
            rmpv::Value::from(entries.len() as i64),
        )]);
        rmpv::encode::write_value(&mut buf, &metadata).unwrap();

        buf[8..16].copy_from_slice(&metadata_offset.to_be_bytes());
        buf
    }

    #[test]
    fn parses_one_entry() {
        let data = build_rdb(&[(0xDEADBEEF, "Test Game")]);
        let rdb = parse_rdb(&data).expect("parse");
        assert_eq!(rdb.entries.len(), 1);
        assert_eq!(rdb.entries[0].crc32, 0xDEADBEEF);
        assert_eq!(rdb.entries[0].name, "Test Game");
        assert!(rdb.entries[0].info.is_empty());
    }

    #[test]
    fn parses_multiple_entries() {
        let data = build_rdb(&[(0x11111111, "First"), (0x22222222, "Second")]);
        let rdb = parse_rdb(&data).expect("parse");
        assert_eq!(rdb.entries.len(), 2);
        assert_eq!(rdb.entries[0].name, "First");
        assert_eq!(rdb.entries[1].name, "Second");
    }

    #[test]
    fn parses_extra_fields_into_info() {
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&[0u8; 8]);

        let record = rmpv::Value::Map(vec![
            (
                rmpv::Value::from("crc"),
                rmpv::Value::Binary(0xABCDEF01u32.to_be_bytes().to_vec()),
            ),
            (rmpv::Value::from("name"), rmpv::Value::from("Sonic")),
            (rmpv::Value::from("publisher"), rmpv::Value::from("Sega")),
            (rmpv::Value::from("releaseyear"), rmpv::Value::from("1990")),
        ]);
        rmpv::encode::write_value(&mut buf, &record).unwrap();
        buf.push(0xc0);

        let rdb = parse_rdb(&buf).expect("parse");
        assert_eq!(rdb.entries.len(), 1);
        let e = &rdb.entries[0];
        assert_eq!(e.info.get("publisher").map(String::as_str), Some("Sega"));
        assert_eq!(e.info.get("releaseyear").map(String::as_str), Some("1990"));
    }

    #[test]
    fn accepts_crc_as_hex_string() {
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&[0u8; 8]);
        let record = rmpv::Value::Map(vec![
            (rmpv::Value::from("crc"), rmpv::Value::from("DEADBEEF")),
            (rmpv::Value::from("name"), rmpv::Value::from("HexGame")),
        ]);
        rmpv::encode::write_value(&mut buf, &record).unwrap();
        buf.push(0xc0);

        let rdb = parse_rdb(&buf).expect("parse");
        assert_eq!(rdb.entries.len(), 1);
        assert_eq!(rdb.entries[0].crc32, 0xDEADBEEF);
    }

    #[test]
    fn accepts_crc_as_integer() {
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&[0u8; 8]);
        let record = rmpv::Value::Map(vec![
            (rmpv::Value::from("crc"), rmpv::Value::from(0x12345678i64)),
            (rmpv::Value::from("name"), rmpv::Value::from("IntGame")),
        ]);
        rmpv::encode::write_value(&mut buf, &record).unwrap();
        buf.push(0xc0);

        let rdb = parse_rdb(&buf).expect("parse");
        assert_eq!(rdb.entries.len(), 1);
        assert_eq!(rdb.entries[0].crc32, 0x12345678);
    }

    #[test]
    fn accepts_crc_as_big_endian_binary() {
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&[0u8; 8]);
        let record = rmpv::Value::Map(vec![
            (
                rmpv::Value::from("crc"),
                rmpv::Value::Binary(vec![0x31, 0xB9, 0x65, 0xDB]),
            ),
            (rmpv::Value::from("name"), rmpv::Value::from("ROM")),
        ]);
        rmpv::encode::write_value(&mut buf, &record).unwrap();
        buf.push(0xc0);

        let rdb = parse_rdb(&buf).expect("parse");
        assert_eq!(rdb.entries[0].crc32, 0x31B965DB);
    }

    #[test]
    fn missing_crc_skips_record() {
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&[0u8; 8]);
        let record = rmpv::Value::Map(vec![(
            rmpv::Value::from("name"),
            rmpv::Value::from("NoCrc"),
        )]);
        rmpv::encode::write_value(&mut buf, &record).unwrap();
        buf.push(0xc0);

        let rdb = parse_rdb(&buf).expect("parse");
        assert!(rdb.entries.is_empty());
    }

    #[test]
    fn missing_name_skips_record() {
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&[0u8; 8]);
        let record = rmpv::Value::Map(vec![(
            rmpv::Value::from("crc"),
            rmpv::Value::Binary(0u32.to_be_bytes().to_vec()),
        )]);
        rmpv::encode::write_value(&mut buf, &record).unwrap();
        buf.push(0xc0);

        let rdb = parse_rdb(&buf).expect("parse");
        assert!(rdb.entries.is_empty());
    }

    #[test]
    fn empty_db() {
        let data = build_rdb(&[]);
        let rdb = parse_rdb(&data).expect("parse");
        assert!(rdb.entries.is_empty());
    }

    #[test]
    fn too_short_fails() {
        let data = vec![0u8; 10];
        assert!(matches!(parse_rdb(&data), Err(RdbError::TooShort)));
    }

    #[test]
    fn bad_magic_fails() {
        let mut data = build_rdb(&[]);
        data[0] = 0xFF;
        assert!(matches!(parse_rdb(&data), Err(RdbError::BadMagic)));
    }

    #[test]
    fn truncated_records_returns_partial() {
        let data = build_rdb(&[(1, "A"), (2, "B"), (3, "C")]);
        let truncated = data[..16].to_vec();
        let rdb = parse_rdb(&truncated).expect("parse");
        assert!(rdb.entries.is_empty());
    }

    #[test]
    fn metadata_offset_wrong_does_not_break_parsing() {
        let mut data = build_rdb(&[(0xCAFEBABE, "Robust")]);
        data[8..16].copy_from_slice(&[0u8; 8]);
        let rdb = parse_rdb(&data).expect("parse");
        assert_eq!(rdb.entries.len(), 1);
        assert_eq!(rdb.entries[0].name, "Robust");
    }
}
