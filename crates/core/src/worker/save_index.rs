//! Per-ROM save index. `<state_dir>/<rom_stem>.rdindex.json`.

use super::save_format::STATE_EXTENSION;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const INDEX_VERSION: u32 = 1;
pub const INDEX_SUFFIX: &str = ".rdindex.json";
pub const GENERAL_ID: &str = "general";
pub const GENERAL_NAME: &str = "General";
pub const MAX_SAVES_PER_ROM: usize = 1000;
pub const MAX_GROUPS_PER_ROM: usize = 100;
pub const MAX_FILE_LEN: usize = 260;
pub const MAX_NAME_LEN: usize = 100;
pub const MAX_ID_LEN: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveIndex {
    pub version: u32,
    #[serde(default)]
    pub groups: Vec<SaveGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGroup {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub saves: Vec<SaveEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveEntry {
    pub file: String,
    pub timestamp: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pinned: bool,
}

fn is_false(b: &bool) -> bool {
    !b
}

/// The JSON index path for `stem` under `state_dir`.
pub fn index_path(state_dir: &Path, stem: &str) -> PathBuf {
    state_dir.join(format!("{stem}{INDEX_SUFFIX}"))
}

impl SaveIndex {
    pub fn empty() -> Self {
        Self {
            version: INDEX_VERSION,
            groups: Vec::new(),
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::empty());
        }
        let bytes = std::fs::read(path).map_err(|e| format!("read {}: {}", path.display(), e))?;
        let idx: SaveIndex = serde_json::from_slice(&bytes)
            .map_err(|e| format!("parse {}: {}", path.display(), e))?;
        idx.validate(path)?;
        Ok(idx)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|e| format!("serialize {}: {}", path.display(), e))?;
        atomic_write(path, &bytes).map_err(|e| format!("write {}: {}", path.display(), e))
    }

    fn validate(&self, path: &Path) -> Result<(), String> {
        if self.version != INDEX_VERSION {
            return Err(format!(
                "{}: unsupported version {}",
                path.display(),
                self.version
            ));
        }
        if self.groups.len() > MAX_GROUPS_PER_ROM {
            return Err(format!(
                "{}: {} groups exceeds cap {}",
                path.display(),
                self.groups.len(),
                MAX_GROUPS_PER_ROM
            ));
        }
        let mut total = 0usize;
        for g in &self.groups {
            if g.id.is_empty() || g.id.len() > MAX_ID_LEN {
                return Err(format!("{}: invalid group id", path.display()));
            }
            for s in &g.saves {
                if s.file.is_empty() || s.file.len() > MAX_FILE_LEN {
                    return Err(format!("{}: invalid file field", path.display()));
                }
                if s.file.contains('/') || s.file.contains('\\') || s.file == ".." || s.file == "."
                {
                    return Err(format!("{}: unsafe file {:?}", path.display(), s.file));
                }
                if !s.file.ends_with(STATE_EXTENSION) {
                    return Err(format!(
                        "{}: file must end with {}",
                        path.display(),
                        STATE_EXTENSION
                    ));
                }
            }
            total += g.saves.len();
        }
        if total > MAX_SAVES_PER_ROM {
            return Err(format!(
                "{}: {} saves exceeds cap {}",
                path.display(),
                total,
                MAX_SAVES_PER_ROM
            ));
        }
        Ok(())
    }

    /// Remove entries whose state files no longer exist in `state_dir`.
    pub fn prune_missing(&mut self, state_dir: &Path) -> usize {
        let mut removed = 0;
        for group in &mut self.groups {
            let before = group.saves.len();
            group.saves.retain(|s| state_dir.join(&s.file).exists());
            removed += before - group.saves.len();
        }
        removed
    }

    pub fn general(&self) -> Option<&SaveGroup> {
        self.groups.iter().find(|g| g.id == GENERAL_ID)
    }

    #[cfg(test)]
    pub fn general_mut(&mut self) -> &mut SaveGroup {
        self.group_mut_or_insert(GENERAL_ID, GENERAL_NAME)
    }

    pub fn group_mut_or_insert(&mut self, id: &str, name: &str) -> &mut SaveGroup {
        if !self.groups.iter().any(|g| g.id == id) {
            self.groups.push(SaveGroup {
                id: id.to_string(),
                name: name.to_string(),
                saves: Vec::new(),
            });
        }
        self.groups.iter_mut().find(|g| g.id == id).unwrap()
    }

    pub fn find_file_mut(&mut self, file: &str) -> Option<&mut SaveEntry> {
        self.groups
            .iter_mut()
            .flat_map(|group| group.saves.iter_mut())
            .find(|entry| entry.file == file)
    }

    pub fn move_file(
        &mut self,
        file: &str,
        group_id: &str,
        group_name: &str,
    ) -> Result<(), String> {
        if group_id == GENERAL_ID {
            // General must always exist.
        }
        // Remove every occurrence. Manually edited indexes can contain
        // the same file in more than one group; moving only the first
        // would leave the card behind in its old group.
        let mut entry: Option<SaveEntry> = None;
        for group in &mut self.groups {
            let mut kept = Vec::with_capacity(group.saves.len());
            for save in group.saves.drain(..) {
                if save.file == file {
                    if entry.is_none() {
                        entry = Some(save);
                    }
                } else {
                    kept.push(save);
                }
            }
            group.saves = kept;
        }
        let entry = entry.ok_or_else(|| format!("save slot {:?} is not in the index", file))?;
        if group_id == GENERAL_ID {
            let group = self.group_mut_or_insert(GENERAL_ID, GENERAL_NAME);
            group.saves.push(entry);
            group.saves.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        } else {
            let group = self.group_mut_or_insert(group_id, group_name);
            group.saves.push(entry);
            group.saves.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        }
        Ok(())
    }

    pub fn remove_file(&mut self, file: &str) -> Option<SaveEntry> {
        for group in &mut self.groups {
            if let Some(pos) = group.saves.iter().position(|entry| entry.file == file) {
                return Some(group.saves.remove(pos));
            }
        }
        None
    }

    pub fn latest_file(&self) -> Option<&str> {
        self.general()
            .and_then(|g| g.saves.first())
            .map(|s| s.file.as_str())
    }

    /// Insert at top of `general`, then drop oldest unpinned entries
    /// beyond `limit`.
    #[cfg(test)]
    pub fn push_and_rotate(&mut self, entry: SaveEntry, limit: u32, removed: &mut Vec<String>) {
        self.push_and_rotate_group(GENERAL_ID, GENERAL_NAME, entry, limit, removed);
    }

    /// Insert at top of one group, then drop oldest unpinned entries
    /// beyond `limit` in that group. `limit == 0` disables rotation.
    pub fn push_and_rotate_group(
        &mut self,
        group_id: &str,
        group_name: &str,
        entry: SaveEntry,
        limit: u32,
        removed: &mut Vec<String>,
    ) {
        let group = self.group_mut_or_insert(group_id, group_name);
        group.saves.insert(0, entry);
        if limit == 0 {
            return;
        }
        let limit = limit as usize;
        let unpinned = group.saves.iter().filter(|s| !s.pinned).count();
        if unpinned <= limit {
            return;
        }
        let mut to_remove = unpinned - limit;
        let mut i = group.saves.len();
        while to_remove > 0 && i > 0 {
            i -= 1;
            if !group.saves[i].pinned {
                removed.push(group.saves.remove(i).file);
                to_remove -= 1;
            }
        }
    }

    pub fn total_saves(&self) -> usize {
        self.groups.iter().map(|g| g.saves.len()).sum()
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp_os = path.as_os_str().to_owned();
    tmp_os.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp_os);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// `(YYMMDDhhmmssmmm, ISO-8601 with ms)` for the current UTC instant.
#[allow(clippy::many_single_char_names)]
pub fn now_timestamp() -> (String, String) {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let ms = now.subsec_millis();

    let days = secs / 86400;
    let mut rem = (secs % 86400) as u32;
    let h = rem / 3600;
    rem %= 3600;
    let mi = rem / 60;
    let s = rem % 60;

    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era as u32 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    let file_ts = format!(
        "{:02}{:02}{:02}{:02}{:02}{:02}{:03}",
        y % 100,
        m,
        d,
        h,
        mi,
        s,
        ms
    );
    let iso_ts = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        y, m, d, h, mi, s, ms
    );
    (file_ts, iso_ts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(file: &str, pinned: bool) -> SaveEntry {
        SaveEntry {
            file: file.to_string(),
            timestamp: String::new(),
            name: String::new(),
            pinned,
        }
    }

    fn index_with(saves: Vec<SaveEntry>) -> SaveIndex {
        SaveIndex {
            version: INDEX_VERSION,
            groups: vec![SaveGroup {
                id: GENERAL_ID.to_string(),
                name: GENERAL_NAME.to_string(),
                saves,
            }],
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("retro-si-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn now_timestamp_shapes() {
        let (file_ts, iso_ts) = now_timestamp();
        assert_eq!(file_ts.len(), 15);
        assert!(file_ts.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(iso_ts.len(), 24);
        assert!(iso_ts.ends_with('Z'));
        assert_eq!(&iso_ts[4..5], "-");
        assert_eq!(&iso_ts[10..11], "T");
        assert_eq!(&iso_ts[19..20], ".");
    }

    #[test]
    fn rotation_drops_oldest_unpinned() {
        let mut idx = index_with(vec![
            entry("a.rdstate", false),
            entry("b.rdstate", false),
            entry("c.rdstate", false),
        ]);
        let mut removed = Vec::new();
        idx.push_and_rotate(entry("new.rdstate", false), 2, &mut removed);
        assert_eq!(removed, vec!["c.rdstate", "b.rdstate"]);
        assert_eq!(idx.general().unwrap().saves.len(), 2);
        assert_eq!(idx.latest_file(), Some("new.rdstate"));
    }

    #[test]
    fn rotation_skips_pinned() {
        let mut idx = index_with(vec![
            entry("p1.rdstate", true),
            entry("u1.rdstate", false),
            entry("u2.rdstate", false),
        ]);
        let mut removed = Vec::new();
        idx.push_and_rotate(entry("new.rdstate", false), 1, &mut removed);
        assert_eq!(removed, vec!["u2.rdstate", "u1.rdstate"]);
        assert_eq!(idx.general().unwrap().saves.len(), 2);
    }

    #[test]
    fn rotation_limit_zero_disables() {
        let mut idx = index_with(vec![entry("a.rdstate", false)]);
        let mut removed = Vec::new();
        for i in 0..50 {
            idx.push_and_rotate(entry(&format!("x{}.rdstate", i), false), 0, &mut removed);
        }
        assert!(removed.is_empty());
        assert_eq!(idx.general().unwrap().saves.len(), 51);
    }

    #[test]
    fn rotation_all_pinned_keeps_everything() {
        let mut idx = index_with(vec![entry("a.rdstate", true), entry("b.rdstate", true)]);
        let mut removed = Vec::new();
        idx.push_and_rotate(entry("new.rdstate", false), 1, &mut removed);
        assert!(removed.is_empty());
        idx.push_and_rotate(entry("new2.rdstate", false), 1, &mut removed);
        assert_eq!(removed, vec!["new.rdstate"]);
    }

    #[test]
    fn general_recreated_on_save_if_missing() {
        let mut idx = SaveIndex::empty();
        let mut removed = Vec::new();
        idx.push_and_rotate(entry("x.rdstate", false), 25, &mut removed);
        let g = idx.general().unwrap();
        assert_eq!(g.id, GENERAL_ID);
        assert_eq!(g.name, GENERAL_NAME);
        assert_eq!(g.saves.len(), 1);
    }

    #[test]
    fn validate_rejects_unsafe_file() {
        for bad in ["../x.rdstate", "a/b.rdstate", "x", "x.rdstate.png"] {
            let mut idx = index_with(vec![entry(bad, false)]);
            idx.groups[0].id = GENERAL_ID.to_string();
            let p = Path::new("/tmp/test.json");
            assert!(
                idx.validate(p).is_err(),
                "expected {:?} to be rejected",
                bad
            );
        }
    }

    #[test]
    fn prune_missing_removes_stale_entries() {
        let tmp = temp_dir("prune-mixed");
        std::fs::write(tmp.join("a.rdstate"), b"a").unwrap();
        // b.rdstate intentionally not created
        std::fs::write(tmp.join("c.rdstate"), b"c").unwrap();

        let mut idx = index_with(vec![
            entry("a.rdstate", false),
            entry("b.rdstate", false),
            entry("c.rdstate", false),
        ]);
        let removed = idx.prune_missing(&tmp);
        assert_eq!(removed, 1);
        let files: Vec<&str> = idx
            .general()
            .unwrap()
            .saves
            .iter()
            .map(|s| s.file.as_str())
            .collect();
        assert_eq!(files, vec!["a.rdstate", "c.rdstate"]);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prune_missing_prunes_pinned_too() {
        let tmp = temp_dir("prune-pinned");
        std::fs::write(tmp.join("real.rdstate"), b"x").unwrap();

        let mut idx = index_with(vec![
            entry("real.rdstate", true),
            entry("gone.rdstate", true),
        ]);
        let removed = idx.prune_missing(&tmp);
        assert_eq!(removed, 1);
        assert_eq!(idx.general().unwrap().saves.len(), 1);
        assert_eq!(idx.latest_file(), Some("real.rdstate"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prune_missing_empty_dir_removes_all() {
        let tmp = temp_dir("prune-empty");

        let mut idx = index_with(vec![entry("a.rdstate", false), entry("b.rdstate", false)]);
        let removed = idx.prune_missing(&tmp);
        assert_eq!(removed, 2);
        assert!(idx.general().unwrap().saves.is_empty());
        assert_eq!(idx.latest_file(), None);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prune_missing_all_present_no_change() {
        let tmp = temp_dir("prune-none");
        std::fs::write(tmp.join("a.rdstate"), b"a").unwrap();
        std::fs::write(tmp.join("b.rdstate"), b"b").unwrap();

        let mut idx = index_with(vec![entry("a.rdstate", false), entry("b.rdstate", false)]);
        let removed = idx.prune_missing(&tmp);
        assert_eq!(removed, 0);
        assert_eq!(idx.general().unwrap().saves.len(), 2);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
