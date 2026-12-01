//! BCP-47 language tag → libretro `retro_language` code.
//!
//! Covers every `RETRO_LANGUAGE_*` the header defines, so cores that
//! query `GET_LANGUAGE` get their preferred language even when the
//! frontend has no UI translation for it. Unknown tags fall back to
//! `RETRO_LANGUAGE_ENGLISH`.

use crate::bindings::*;

/// Map a BCP-47 tag (e.g. `"ru-RU"`, `"en-GB"`, `"zh-TW"`) to a
/// libretro language code.
pub fn from_tag(tag: &str) -> u8 {
    let normalized = tag.to_ascii_lowercase().replace('_', "-");
    let region_match = match normalized.as_str() {
        "en-gb" => Some(RETRO_LANGUAGE_BRITISH_ENGLISH),
        "en-us" => Some(RETRO_LANGUAGE_ENGLISH),
        "pt-br" => Some(RETRO_LANGUAGE_PORTUGUESE_BRAZIL),
        "pt-pt" => Some(RETRO_LANGUAGE_PORTUGUESE_PORTUGAL),
        "zh-tw" | "zh-hant" => Some(RETRO_LANGUAGE_CHINESE_TRADITIONAL),
        "zh-cn" | "zh-hans" => Some(RETRO_LANGUAGE_CHINESE_SIMPLIFIED),
        "ca-es-valencia" => Some(RETRO_LANGUAGE_CATALAN_VALENCIA),
        _ => None,
    };
    if let Some(code) = region_match {
        return code as u8;
    }

    let lang = normalized.split('-').next().unwrap_or("");
    let code = match lang {
        "en" => RETRO_LANGUAGE_ENGLISH,
        "ja" => RETRO_LANGUAGE_JAPANESE,
        "fr" => RETRO_LANGUAGE_FRENCH,
        "es" => RETRO_LANGUAGE_SPANISH,
        "de" => RETRO_LANGUAGE_GERMAN,
        "it" => RETRO_LANGUAGE_ITALIAN,
        "nl" => RETRO_LANGUAGE_DUTCH,
        "pt" => RETRO_LANGUAGE_PORTUGUESE_PORTUGAL,
        "ru" => RETRO_LANGUAGE_RUSSIAN,
        "ko" => RETRO_LANGUAGE_KOREAN,
        "zh" => RETRO_LANGUAGE_CHINESE_SIMPLIFIED,
        "eo" => RETRO_LANGUAGE_ESPERANTO,
        "pl" => RETRO_LANGUAGE_POLISH,
        "vi" => RETRO_LANGUAGE_VIETNAMESE,
        "ar" => RETRO_LANGUAGE_ARABIC,
        "el" => RETRO_LANGUAGE_GREEK,
        "tr" => RETRO_LANGUAGE_TURKISH,
        "sk" => RETRO_LANGUAGE_SLOVAK,
        "fa" => RETRO_LANGUAGE_PERSIAN,
        "he" => RETRO_LANGUAGE_HEBREW,
        "ast" => RETRO_LANGUAGE_ASTURIAN,
        "fi" => RETRO_LANGUAGE_FINNISH,
        "id" => RETRO_LANGUAGE_INDONESIAN,
        "sv" => RETRO_LANGUAGE_SWEDISH,
        "uk" => RETRO_LANGUAGE_UKRAINIAN,
        "cs" => RETRO_LANGUAGE_CZECH,
        "ca" => RETRO_LANGUAGE_CATALAN,
        "hu" => RETRO_LANGUAGE_HUNGARIAN,
        "be" => RETRO_LANGUAGE_BELARUSIAN,
        "gl" => RETRO_LANGUAGE_GALICIAN,
        "no" | "nb" | "nn" => RETRO_LANGUAGE_NORWEGIAN,
        "ga" => RETRO_LANGUAGE_IRISH,
        _ => RETRO_LANGUAGE_ENGLISH,
    };
    code as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_specific() {
        assert_eq!(from_tag("en-US"), RETRO_LANGUAGE_ENGLISH as u8);
        assert_eq!(from_tag("en-GB"), RETRO_LANGUAGE_BRITISH_ENGLISH as u8);
        assert_eq!(from_tag("ru-RU"), RETRO_LANGUAGE_RUSSIAN as u8);
        assert_eq!(from_tag("pt-BR"), RETRO_LANGUAGE_PORTUGUESE_BRAZIL as u8);
        assert_eq!(from_tag("pt-PT"), RETRO_LANGUAGE_PORTUGUESE_PORTUGAL as u8);
        assert_eq!(from_tag("zh-TW"), RETRO_LANGUAGE_CHINESE_TRADITIONAL as u8);
        assert_eq!(from_tag("zh-CN"), RETRO_LANGUAGE_CHINESE_SIMPLIFIED as u8);
        assert_eq!(
            from_tag("zh-Hant"),
            RETRO_LANGUAGE_CHINESE_TRADITIONAL as u8
        );
        assert_eq!(from_tag("zh-Hans"), RETRO_LANGUAGE_CHINESE_SIMPLIFIED as u8);
        assert_eq!(
            from_tag("ca-ES-valencia"),
            RETRO_LANGUAGE_CATALAN_VALENCIA as u8
        );
    }

    #[test]
    fn bare_language_fallback() {
        assert_eq!(from_tag("en"), RETRO_LANGUAGE_ENGLISH as u8);
        assert_eq!(from_tag("fr"), RETRO_LANGUAGE_FRENCH as u8);
        assert_eq!(from_tag("de-DE"), RETRO_LANGUAGE_GERMAN as u8);
        assert_eq!(from_tag("ja-JP"), RETRO_LANGUAGE_JAPANESE as u8);
        assert_eq!(from_tag("el-GR"), RETRO_LANGUAGE_GREEK as u8);
        assert_eq!(from_tag("ca-ES"), RETRO_LANGUAGE_CATALAN as u8);
    }

    #[test]
    fn norwegian_variants() {
        assert_eq!(from_tag("no-NO"), RETRO_LANGUAGE_NORWEGIAN as u8);
        assert_eq!(from_tag("nb-NO"), RETRO_LANGUAGE_NORWEGIAN as u8);
        assert_eq!(from_tag("nn-NO"), RETRO_LANGUAGE_NORWEGIAN as u8);
    }

    #[test]
    fn case_insensitive() {
        assert_eq!(from_tag("RU-ru"), RETRO_LANGUAGE_RUSSIAN as u8);
        assert_eq!(from_tag("EN-US"), RETRO_LANGUAGE_ENGLISH as u8);
        assert_eq!(from_tag("EN-gb"), RETRO_LANGUAGE_BRITISH_ENGLISH as u8);
    }

    #[test]
    fn underscore_separator() {
        assert_eq!(from_tag("ru_RU"), RETRO_LANGUAGE_RUSSIAN as u8);
        assert_eq!(from_tag("en_gb"), RETRO_LANGUAGE_BRITISH_ENGLISH as u8);
        assert_eq!(from_tag("pt_br"), RETRO_LANGUAGE_PORTUGUESE_BRAZIL as u8);
        assert_eq!(from_tag("zh_tw"), RETRO_LANGUAGE_CHINESE_TRADITIONAL as u8);
    }

    #[test]
    fn unknown_falls_back_to_english() {
        assert_eq!(from_tag("xx-XX"), RETRO_LANGUAGE_ENGLISH as u8);
        assert_eq!(from_tag(""), RETRO_LANGUAGE_ENGLISH as u8);
        assert_eq!(from_tag("klingon"), RETRO_LANGUAGE_ENGLISH as u8);
    }

    #[test]
    fn all_codes_in_range() {
        // Every RETRO_LANGUAGE_* fits in u8; the AtomicU8 that stores
        // it in SharedState relies on this.
        for tag in [
            "en-US", "en-GB", "ja-JP", "fr-FR", "es-ES", "de-DE", "it-IT", "nl-NL", "pt-BR",
            "pt-PT", "ru-RU", "ko-KR", "zh-TW", "zh-CN", "eo", "pl-PL", "vi-VN", "ar-SA", "el-GR",
            "tr-TR", "sk-SK", "fa-IR", "he-IL", "ast", "fi-FI", "id-ID", "sv-SE", "uk-UA", "cs-CZ",
            "ca-ES", "hu-HU", "be-BY", "gl-ES", "no-NO", "ga-IE",
        ] {
            let code = from_tag(tag);
            assert!(code <= 35, "{} -> {} out of range", tag, code);
        }
    }
}
