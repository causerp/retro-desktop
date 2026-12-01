//! Parser for RetroArch `.cht` files.

use std::collections::BTreeMap;

pub const MAX_CHT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_CHEATS: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cheat {
    pub index: usize,
    pub desc: String,
    pub code: String,
    pub enabled: bool,
}

#[derive(Default)]
struct PartialCheat {
    desc: Option<String>,
    code: Option<String>,
    enabled: bool,
}

pub fn parse_cht(data: &[u8]) -> Vec<Cheat> {
    if data.len() > MAX_CHT_BYTES {
        return Vec::new();
    }

    let text = String::from_utf8_lossy(data);
    let mut found: BTreeMap<usize, PartialCheat> = BTreeMap::new();

    for line in text.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = unquote(value.trim());

        let Some(rest) = key.strip_prefix("cheat") else {
            continue;
        };
        let Some((index_text, field)) = rest.split_once('_') else {
            continue;
        };
        let Ok(index) = index_text.parse::<usize>() else {
            continue;
        };

        let entry = found.entry(index).or_default();
        match field {
            "desc" => entry.desc = Some(value),
            "code" => entry.code = Some(value),
            "enable" => entry.enabled = parse_bool(&value),
            _ => {}
        }
    }

    let mut out = Vec::new();
    for (index, entry) in found {
        let (Some(desc), Some(code)) = (entry.desc, entry.code) else {
            continue;
        };
        if desc.is_empty() || code.is_empty() {
            continue;
        }
        out.push(Cheat {
            index,
            desc,
            code,
            enabled: entry.enabled,
        });
        if out.len() >= MAX_CHEATS {
            break;
        }
    }
    out
}

fn unquote(value: &str) -> String {
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes" | "on"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_cheats() {
        let text = br#"
cheats = 2

cheat0_desc = "Infinite lives"
cheat0_code = "RGJB-Y6Z8"
cheat0_enable = true

cheat1_desc = "Start with 9 lives"
cheat1_code = "HEAB-0AC0"
cheat1_enable = false
"#;
        let cheats = parse_cht(text);
        assert_eq!(cheats.len(), 2);
        assert_eq!(cheats[0].index, 0);
        assert_eq!(cheats[0].desc, "Infinite lives");
        assert_eq!(cheats[0].code, "RGJB-Y6Z8");
        assert!(cheats[0].enabled);
        assert!(!cheats[1].enabled);
    }

    #[test]
    fn skips_incomplete_entries() {
        let text = br#"
cheat0_desc = "No code"
cheat0_enable = true
cheat1_code = "AAAA-BBBB"
cheat1_enable = true
cheat2_desc = "Good"
cheat2_code = "CCCC-DDDD"
"#;
        let cheats = parse_cht(text);
        assert_eq!(cheats.len(), 1);
        assert_eq!(cheats[0].index, 2);
    }

    #[test]
    fn ignores_unknown_fields_and_count() {
        let text = br#"
cheats = 1
cheat5_desc = "Good"
cheat5_code = "AAAA"
cheat5_comment = "ignored"
"#;
        let cheats = parse_cht(text);
        assert_eq!(cheats.len(), 1);
        assert_eq!(cheats[0].index, 5);
    }
}
