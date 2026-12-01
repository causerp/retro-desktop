//! Structured game metadata extracted from a database entry.

/// One game entry as the UI sees it. Populated from an RDB record plus
/// the console key the record's file was associated with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameEntry {
    pub crc32: u32,
    pub name: String,
    pub console: String,
    /// Source `.rdb` filename stem. Empty for synthesized entries.
    pub rdb_name: String,
    pub region: Option<String>,
    pub publisher: Option<String>,
    pub developer: Option<String>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    /// Disc serial (e.g. `SLUS-01234`). Populated only by disc DBs.
    /// Cart DBs leave it `None`.
    pub serial: Option<String>,
}

/// Extract a year from RDB info fields. Handles:
/// - `"1990"` (simple integer)
/// - `"1990-11-21"` (ISO-ish date)
/// - `"1990|1992"` (multi-region)
fn extract_year(info: &std::collections::HashMap<String, String>) -> Option<u16> {
    let raw = info.get("releaseyear").or_else(|| info.get("year"))?;
    if let Ok(y) = raw.parse::<u16>() {
        return Some(y);
    }
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() >= 4 {
        for i in 0..=chars.len() - 4 {
            let slice = &chars[i..i + 4];
            if slice.iter().all(|c| c.is_ascii_digit()) {
                return slice.iter().collect::<String>().parse().ok();
            }
        }
    }
    None
}

impl GameEntry {
    /// Build from a raw RDB entry, attaching the given console key.
    pub fn from_rdb(console_key: &str, rdb: crate::library::rdb::RdbEntry) -> Self {
        let info = &rdb.info;
        Self {
            crc32: rdb.crc32,
            name: rdb.name,
            console: console_key.to_string(),
            rdb_name: String::new(),
            region: info.get("region").cloned(),
            publisher: info.get("publisher").cloned(),
            developer: info.get("developer").cloned(),
            year: extract_year(info),
            genre: info.get("genre").cloned(),
            serial: info.get("serial").cloned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn info(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn year_simple() {
        assert_eq!(extract_year(&info(&[("releaseyear", "1990")])), Some(1990));
    }

    #[test]
    fn year_iso_date() {
        assert_eq!(
            extract_year(&info(&[("releaseyear", "1990-11-21")])),
            Some(1990)
        );
    }

    #[test]
    fn year_multi_region() {
        assert_eq!(
            extract_year(&info(&[("releaseyear", "1990|1992")])),
            Some(1990)
        );
    }

    #[test]
    fn year_falls_back_to_year_key() {
        assert_eq!(extract_year(&info(&[("year", "1995")])), Some(1995));
    }

    #[test]
    fn year_missing() {
        assert_eq!(extract_year(&HashMap::new()), None);
    }

    #[test]
    fn year_non_numeric() {
        assert_eq!(extract_year(&info(&[("releaseyear", "unknown")])), None);
    }
}
