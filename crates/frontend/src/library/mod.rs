//! In-memory library cache and filtering helpers.

use app_config::{ScanEntry, Translations};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

/// Filter for the library view. Standalone entries live in their own
/// bucket (`cache.standalone`), keyed by core stem.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LibraryFilter {
    #[default]
    All,
    Standalone(String),
    Console(String),
}

#[derive(Default)]
pub struct LibraryCache {
    pub per_console: HashMap<String, Vec<ScanEntry>>,
    pub standalone: Vec<ScanEntry>,
    pub last_scan: HashMap<String, Instant>,
    pub consoles_scanned: HashSet<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum SortColumn {
    #[default]
    Name,
    System,
    Year,
    Publisher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum LibraryColumn {
    Name,
    System,
    Year,
    Publisher,
    Developer,
    Region,
    Genre,
    Serial,
    Size,
    Crc32,
    Path,
}

pub const ALL_LIBRARY_COLUMNS: &[LibraryColumn] = &[
    LibraryColumn::Name,
    LibraryColumn::System,
    LibraryColumn::Year,
    LibraryColumn::Publisher,
    LibraryColumn::Developer,
    LibraryColumn::Region,
    LibraryColumn::Genre,
    LibraryColumn::Serial,
    LibraryColumn::Size,
    LibraryColumn::Crc32,
    LibraryColumn::Path,
];

pub fn default_visible_columns() -> HashSet<LibraryColumn> {
    [
        LibraryColumn::Name,
        LibraryColumn::System,
        LibraryColumn::Year,
        LibraryColumn::Publisher,
    ]
    .into_iter()
    .collect()
}

impl LibraryColumn {
    pub fn label_key(self) -> &'static str {
        match self {
            LibraryColumn::Name => "library_col_name",
            LibraryColumn::System => "library_col_system",
            LibraryColumn::Year => "library_col_year",
            LibraryColumn::Publisher => "library_col_publisher",
            LibraryColumn::Developer => "library_col_developer",
            LibraryColumn::Region => "library_col_region",
            LibraryColumn::Genre => "library_col_genre",
            LibraryColumn::Serial => "library_col_serial",
            LibraryColumn::Size => "library_col_size",
            LibraryColumn::Crc32 => "library_col_crc32",
            LibraryColumn::Path => "library_col_path",
        }
    }

    pub fn is_toggleable(self) -> bool {
        self != LibraryColumn::Name
    }
}

fn dedup_content(entries: &mut Vec<ScanEntry>) {
    let mut seen: HashSet<(u32, u64)> = HashSet::new();
    entries.retain(|e| e.crc32 == 0 || seen.insert((e.crc32, e.size)));
}

impl LibraryCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply_console(
        &mut self,
        console: String,
        mut entries: Vec<ScanEntry>,
        warnings: Vec<String>,
    ) {
        dedup_content(&mut entries);
        self.per_console.insert(console.clone(), entries);
        self.last_scan.insert(console.clone(), Instant::now());
        self.consoles_scanned.insert(console);
        self.warnings.extend(warnings);
    }

    #[allow(dead_code)]
    pub fn clear_for_rescan(&mut self) {
        self.per_console.clear();
        self.standalone.clear();
        self.last_scan.clear();
        self.consoles_scanned.clear();
        self.warnings.clear();
    }

    pub fn remove_source(&mut self, console: &str, source: &std::path::Path) {
        if let Some(entries) = self.per_console.get_mut(console) {
            let prefix = format!("{}|", source.display());
            entries.retain(|e| {
                !(e.path.starts_with(source) || e.path.to_string_lossy().starts_with(&prefix))
            });
        }
    }

    pub fn merge_source(
        &mut self,
        console: String,
        entries: Vec<crate::library::ScanEntry>,
        warnings: Vec<String>,
    ) {
        let existing = self.per_console.entry(console.clone()).or_default();
        let mut seen: std::collections::HashSet<PathBuf> =
            existing.iter().map(|e| e.path.clone()).collect();
        for e in entries {
            if seen.insert(e.path.clone()) {
                existing.push(e);
            }
        }
        dedup_content(existing);
        self.last_scan.insert(console.clone(), Instant::now());
        self.consoles_scanned.insert(console);
        self.warnings.extend(warnings);
    }

    pub fn clear_console(&mut self, console: &str) {
        self.per_console.remove(console);
        self.last_scan.remove(console);
        self.consoles_scanned.remove(console);
    }

    pub fn entry_count(&self) -> usize {
        self.per_console.values().map(|v| v.len()).sum()
    }

    pub fn matched_count(&self) -> usize {
        self.per_console
            .values()
            .flat_map(|v| v.iter())
            .filter(|e| e.matched())
            .count()
    }

    #[allow(dead_code)]
    pub fn has_any(&self) -> bool {
        self.per_console.values().any(|v| !v.is_empty()) || !self.standalone.is_empty()
    }

    pub fn configured_but_unscanned(&self, configured: &[&str]) -> bool {
        configured
            .iter()
            .any(|c| !self.consoles_scanned.contains(*c))
    }

    pub fn oldest_scan(&self) -> Option<Instant> {
        self.last_scan.values().min().copied()
    }

    /// `(stem, display_name)` for each standalone entry, sorted by
    /// display name. Used by the flat filter dropdown.
    pub fn standalone_names(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = self
            .standalone
            .iter()
            .map(|e| (e.console.clone(), e.name.clone()))
            .collect();
        v.sort_by_key(|a| a.1.to_lowercase());
        v
    }
}

pub fn format_ago(when: Instant, t: &Translations) -> String {
    format_ago_secs(when.elapsed().as_secs(), t)
}

fn format_ago_secs(secs: u64, t: &Translations) -> String {
    if secs < 5 {
        t.get_ui("library_ago_just_now").to_string()
    } else if secs < 60 {
        t.format_ui("library_ago_seconds", &[("n", &secs.to_string())])
    } else if secs < 3600 {
        t.format_ui("library_ago_minutes", &[("n", &(secs / 60).to_string())])
    } else if secs < 86400 {
        t.format_ui("library_ago_hours", &[("n", &(secs / 3600).to_string())])
    } else {
        t.format_ui("library_ago_days", &[("n", &(secs / 86400).to_string())])
    }
}

fn compare_optional<T: Ord>(a: Option<&T>, b: Option<&T>, ascending: bool) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => {
            if ascending {
                x.cmp(y)
            } else {
                y.cmp(x)
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn entry_system_display(entry: &ScanEntry) -> Option<String> {
    if entry.standalone {
        return Some(entry.name.to_lowercase());
    }
    app_config::ConsoleDb::lookup(&entry.console).map(|c| c.display_name.to_lowercase())
}

fn entry_year(entry: &ScanEntry) -> Option<u16> {
    entry.metadata.as_ref().and_then(|m| m.year)
}

fn entry_publisher_lower(entry: &ScanEntry) -> Option<String> {
    entry
        .metadata
        .as_ref()
        .and_then(|m| m.publisher.as_deref())
        .map(|s| s.to_lowercase())
}

/// Filter the cache by `filter` and search query, then sort. Matched
/// ROMs and standalone entries share the "matched tier" and sort before
/// unrecognized files.
pub fn build_filtered_rows<'a>(
    cache: &'a LibraryCache,
    filter: &LibraryFilter,
    search: &str,
    sort_column: SortColumn,
    sort_ascending: bool,
) -> Vec<&'a ScanEntry> {
    let query = search.to_lowercase();
    let mut out: Vec<&ScanEntry> = match filter {
        LibraryFilter::All => cache
            .per_console
            .values()
            .flat_map(|v| v.iter())
            .chain(cache.standalone.iter())
            .collect(),
        LibraryFilter::Console(key) => cache
            .per_console
            .get(key)
            .map(|v| v.iter().collect())
            .unwrap_or_default(),
        LibraryFilter::Standalone(stem) => cache
            .standalone
            .iter()
            .filter(|e| e.console == *stem)
            .collect(),
    };
    if !query.is_empty() {
        out.retain(|e| e.name.to_lowercase().contains(&query));
    }
    out.sort_by(|a, b| {
        // Matched ROMs and standalone cores both live in the top tier.
        let a_tier = a.matched() || a.standalone;
        let b_tier = b.matched() || b.standalone;
        match (a_tier, b_tier) {
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        let primary = match sort_column {
            SortColumn::Name => {
                let a_name = a.name.to_lowercase();
                let b_name = b.name.to_lowercase();
                if sort_ascending {
                    a_name.cmp(&b_name)
                } else {
                    b_name.cmp(&a_name)
                }
            }
            SortColumn::System => {
                let a_sys = entry_system_display(a);
                let b_sys = entry_system_display(b);
                compare_optional(a_sys.as_ref(), b_sys.as_ref(), sort_ascending)
            }
            SortColumn::Year => {
                let a_y = entry_year(a);
                let b_y = entry_year(b);
                compare_optional(a_y.as_ref(), b_y.as_ref(), sort_ascending)
            }
            SortColumn::Publisher => {
                let a_p = entry_publisher_lower(a);
                let b_p = entry_publisher_lower(b);
                compare_optional(a_p.as_ref(), b_p.as_ref(), sort_ascending)
            }
        };
        primary.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_config::GameEntry;
    use std::path::PathBuf;

    fn t() -> Translations {
        Translations::load("en-US")
    }

    fn entry(name: &str, console: &str, matched: bool) -> ScanEntry {
        ScanEntry {
            path: PathBuf::from(format!("/roms/{}/{}.md", console, name)),
            console: console.to_string(),
            name: name.to_string(),
            crc32: 0,
            size: 0,
            mtime: 0,
            metadata: if matched {
                Some(GameEntry {
                    crc32: 0,
                    name: name.to_string(),
                    console: console.to_string(),
                    ..Default::default()
                })
            } else {
                None
            },
            standalone: false,
        }
    }

    fn standalone_entry(name: &str, stem: &str) -> ScanEntry {
        ScanEntry {
            path: PathBuf::from(format!("__standalone__/{}", stem)),
            console: stem.to_string(),
            name: name.to_string(),
            crc32: 0,
            size: 0,
            mtime: 0,
            metadata: None,
            standalone: true,
        }
    }

    fn entry_with(
        name: &str,
        console: &str,
        year: Option<u16>,
        publisher: Option<&str>,
    ) -> ScanEntry {
        ScanEntry {
            path: PathBuf::from(format!("/roms/{}/{}.md", console, name)),
            console: console.to_string(),
            name: name.to_string(),
            crc32: 0,
            size: 0,
            mtime: 0,
            metadata: Some(GameEntry {
                crc32: 0,
                name: name.to_string(),
                console: console.to_string(),
                year,
                publisher: publisher.map(|s| s.to_string()),
                ..Default::default()
            }),
            standalone: false,
        }
    }

    fn sample_cache() -> LibraryCache {
        let mut c = LibraryCache::new();
        c.apply_console(
            "genesis".to_string(),
            vec![
                entry("Sonic", "genesis", true),
                entry("Streets of Rage", "genesis", true),
                entry("Homebrew", "genesis", false),
            ],
            Vec::new(),
        );
        c.apply_console(
            "snes".to_string(),
            vec![
                entry("Super Mario World", "snes", true),
                entry("F-Zero", "snes", true),
            ],
            Vec::new(),
        );
        c
    }

    fn with_standalone() -> LibraryCache {
        let mut c = sample_cache();
        c.standalone.push(standalone_entry("2048", "2048_libretro"));
        c
    }

    #[test]
    fn default_is_empty() {
        let c = LibraryCache::new();
        assert_eq!(c.entry_count(), 0);
        assert!(!c.has_any());
        assert!(c.oldest_scan().is_none());
    }

    #[test]
    fn apply_console_records_scan() {
        let c = sample_cache();
        assert_eq!(c.entry_count(), 5);
        assert_eq!(c.matched_count(), 4);
        assert!(c.consoles_scanned.contains("genesis"));
        assert!(c.consoles_scanned.contains("snes"));
    }

    #[test]
    fn configured_but_unscanned_detects_missing() {
        let c = sample_cache();
        assert!(!c.configured_but_unscanned(&["genesis", "snes"]));
        assert!(c.configured_but_unscanned(&["genesis", "snes", "nes"]));
    }

    #[test]
    fn clear_console_removes_one() {
        let mut c = sample_cache();
        c.clear_console("genesis");
        assert!(!c.consoles_scanned.contains("genesis"));
        assert!(c.consoles_scanned.contains("snes"));
        assert_eq!(c.entry_count(), 2);
    }

    #[test]
    fn filter_by_console() {
        let c = sample_cache();
        let rows = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Name,
            true,
        );
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn filter_all_combines() {
        let c = sample_cache();
        let rows = build_filtered_rows(&c, &LibraryFilter::All, "", SortColumn::Name, true);
        assert_eq!(rows.len(), 5);
    }

    #[test]
    fn filter_all_includes_standalone() {
        let c = with_standalone();
        let rows = build_filtered_rows(&c, &LibraryFilter::All, "", SortColumn::Name, true);
        assert_eq!(rows.len(), 6);
        assert!(rows.iter().any(|e| e.standalone));
    }

    #[test]
    fn filter_standalone_only() {
        let c = with_standalone();
        let rows = build_filtered_rows(
            &c,
            &LibraryFilter::Standalone("2048_libretro".into()),
            "",
            SortColumn::Name,
            true,
        );
        assert_eq!(rows.len(), 1);
        assert!(rows[0].standalone);
    }

    #[test]
    fn standalone_sorts_with_matched() {
        let mut c = LibraryCache::new();
        c.apply_console(
            "genesis".into(),
            vec![
                entry("Zelda-like", "genesis", false),
                entry("Sonic", "genesis", true),
            ],
            Vec::new(),
        );
        c.standalone.push(standalone_entry("2048", "2048_libretro"));
        let rows = build_filtered_rows(&c, &LibraryFilter::All, "", SortColumn::Name, true);
        assert_eq!(rows[0].name, "2048", "standalone row in matched tier");
        assert_eq!(rows[1].name, "Sonic", "matched ROM");
        assert_eq!(rows[2].name, "Zelda-like", "unmatched last");
    }

    #[test]
    fn search_filters_by_name() {
        let c = sample_cache();
        let rows = build_filtered_rows(&c, &LibraryFilter::All, "sonic", SortColumn::Name, true);
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn matched_rows_come_first() {
        let c = sample_cache();
        let rows = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Name,
            true,
        );
        assert!(rows[0].matched());
        assert!(!rows[2].matched());
    }

    #[test]
    fn matched_still_first_when_sorting_by_year() {
        let mut c = LibraryCache::new();
        let mut matched_1995 = entry_with("Late", "genesis", Some(1995), None);
        matched_1995.metadata.as_mut().unwrap().crc32 = 1;
        let unmatched = entry("Homebrew", "genesis", false);
        c.apply_console(
            "genesis".to_string(),
            vec![unmatched, matched_1995],
            Vec::new(),
        );
        let rows = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Year,
            true,
        );
        assert!(rows[0].matched(), "matched should still be first");
        assert!(!rows[1].matched());
    }

    #[test]
    fn sort_by_name_descending() {
        let c = sample_cache();
        let rows = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Name,
            false,
        );
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["Streets of Rage", "Sonic", "Homebrew"]);
    }

    #[test]
    fn sort_by_year_ascending() {
        let mut c = LibraryCache::new();
        c.apply_console(
            "genesis".to_string(),
            vec![
                entry_with("Game C", "genesis", Some(1995), None),
                entry_with("Game A", "genesis", Some(1990), None),
                entry_with("Game B", "genesis", Some(1992), None),
            ],
            Vec::new(),
        );
        let rows = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Year,
            true,
        );
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["Game A", "Game B", "Game C"]);
    }

    #[test]
    fn sort_by_year_descending() {
        let mut c = LibraryCache::new();
        c.apply_console(
            "genesis".to_string(),
            vec![
                entry_with("Game C", "genesis", Some(1995), None),
                entry_with("Game A", "genesis", Some(1990), None),
                entry_with("Game B", "genesis", Some(1992), None),
            ],
            Vec::new(),
        );
        let rows = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Year,
            false,
        );
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["Game C", "Game B", "Game A"]);
    }

    #[test]
    fn sort_by_year_missing_goes_to_end() {
        let mut c = LibraryCache::new();
        c.apply_console(
            "genesis".to_string(),
            vec![
                entry_with("NoYear", "genesis", None, None),
                entry_with("HasYear", "genesis", Some(1990), None),
            ],
            Vec::new(),
        );
        let asc = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Year,
            true,
        );
        assert_eq!(asc[0].name, "HasYear");
        assert_eq!(asc[1].name, "NoYear");
        let desc = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Year,
            false,
        );
        assert_eq!(desc[0].name, "HasYear");
        assert_eq!(desc[1].name, "NoYear");
    }

    #[test]
    fn sort_by_publisher_ascending() {
        let mut c = LibraryCache::new();
        c.apply_console(
            "genesis".to_string(),
            vec![
                entry_with("Z", "genesis", None, Some("Sega")),
                entry_with("A", "genesis", None, Some("Capcom")),
                entry_with("M", "genesis", None, Some("Konami")),
            ],
            Vec::new(),
        );
        let rows = build_filtered_rows(
            &c,
            &LibraryFilter::Console("genesis".into()),
            "",
            SortColumn::Publisher,
            true,
        );
        let pubs: Vec<&str> = rows
            .iter()
            .map(|r| {
                r.metadata
                    .as_ref()
                    .and_then(|m| m.publisher.as_deref())
                    .unwrap_or("")
            })
            .collect();
        assert_eq!(pubs, vec!["Capcom", "Konami", "Sega"]);
    }

    #[test]
    fn sort_by_system_ascending() {
        let mut c = LibraryCache::new();
        c.apply_console(
            "snes".to_string(),
            vec![entry("A", "snes", true)],
            Vec::new(),
        );
        c.apply_console(
            "genesis".to_string(),
            vec![entry("B", "genesis", true)],
            Vec::new(),
        );
        let rows = build_filtered_rows(&c, &LibraryFilter::All, "", SortColumn::System, true);
        let systems: Vec<&str> = rows.iter().map(|r| r.console.as_str()).collect();
        assert_eq!(systems, vec!["snes", "genesis"]);
    }

    #[test]
    fn format_ago_just_now() {
        let tr = t();
        assert_eq!(format_ago_secs(0, &tr), "just now");
        assert_eq!(format_ago_secs(4, &tr), "just now");
    }

    #[test]
    fn format_ago_seconds() {
        let tr = t();
        assert_eq!(format_ago_secs(5, &tr), "5s ago");
        assert_eq!(format_ago_secs(59, &tr), "59s ago");
    }

    #[test]
    fn format_ago_minutes() {
        let tr = t();
        assert_eq!(format_ago_secs(60, &tr), "1m ago");
        assert_eq!(format_ago_secs(3599, &tr), "59m ago");
    }

    #[test]
    fn format_ago_hours() {
        let tr = t();
        assert_eq!(format_ago_secs(3600, &tr), "1h ago");
        assert_eq!(format_ago_secs(86399, &tr), "23h ago");
    }

    #[test]
    fn format_ago_days() {
        let tr = t();
        assert_eq!(format_ago_secs(86400, &tr), "1d ago");
        assert_eq!(format_ago_secs(86400 * 7, &tr), "7d ago");
    }

    #[test]
    fn clear_for_rescan_wipes_everything() {
        let mut c = sample_cache();
        c.clear_for_rescan();
        assert_eq!(c.entry_count(), 0);
        assert!(c.consoles_scanned.is_empty());
        assert!(c.standalone.is_empty());
    }

    #[test]
    fn standalone_names_sorted_by_display() {
        let mut c = LibraryCache::new();
        c.standalone
            .push(standalone_entry("Virtual Jaguar", "virtualjaguar"));
        c.standalone.push(standalone_entry("2048", "2048_libretro"));
        let names = c.standalone_names();
        assert_eq!(names[0].1, "2048");
        assert_eq!(names[1].1, "Virtual Jaguar");
    }

    #[test]
    fn all_columns_includes_every_variant() {
        let expected_variants = [
            LibraryColumn::Name,
            LibraryColumn::System,
            LibraryColumn::Year,
            LibraryColumn::Publisher,
            LibraryColumn::Developer,
            LibraryColumn::Region,
            LibraryColumn::Genre,
            LibraryColumn::Serial,
            LibraryColumn::Size,
            LibraryColumn::Crc32,
            LibraryColumn::Path,
        ];
        assert_eq!(ALL_LIBRARY_COLUMNS.len(), expected_variants.len());
        for v in &expected_variants {
            assert!(
                ALL_LIBRARY_COLUMNS.contains(v),
                "ALL_LIBRARY_COLUMNS is missing {:?}",
                v
            );
        }
    }

    #[test]
    fn name_is_first_in_column_order() {
        assert_eq!(ALL_LIBRARY_COLUMNS[0], LibraryColumn::Name);
    }

    #[test]
    fn default_columns_are_expected() {
        let set = default_visible_columns();
        assert!(set.contains(&LibraryColumn::Name));
        assert!(set.contains(&LibraryColumn::System));
        assert!(set.contains(&LibraryColumn::Year));
        assert!(set.contains(&LibraryColumn::Publisher));
        assert_eq!(set.len(), 4);
    }

    #[test]
    fn name_is_not_toggleable() {
        assert!(!LibraryColumn::Name.is_toggleable());
        for c in ALL_LIBRARY_COLUMNS {
            if *c != LibraryColumn::Name {
                assert!(c.is_toggleable(), "{:?} should be toggleable", c);
            }
        }
    }

    #[test]
    fn every_column_has_a_label_key() {
        for c in ALL_LIBRARY_COLUMNS {
            let key = c.label_key();
            assert!(!key.is_empty(), "{:?} has an empty label_key", c);
            assert!(
                key.starts_with("library_col_"),
                "{:?} label_key {:?} should start with library_col_",
                c,
                key
            );
        }
    }

    #[test]
    fn label_keys_are_unique() {
        let keys: HashSet<&'static str> =
            ALL_LIBRARY_COLUMNS.iter().map(|c| c.label_key()).collect();
        assert_eq!(
            keys.len(),
            ALL_LIBRARY_COLUMNS.len(),
            "label_key collisions detected"
        );
    }
}
