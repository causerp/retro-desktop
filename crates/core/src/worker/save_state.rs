//! Save-state persistence: encode `retro_serialize` output into the
//! RDST container, read it back, list cards, and rotate the per-ROM
//! index.

use super::rewind::compress_state;
use super::save_format;
use crate::ipc::{write_msg, WorkerMsg};
use crate::savestate::{
    SaveCard, SaveRequest, SaveRequestKind, SaveStateResult, INIT_RETRY_LIMIT, MAX_SERIALIZE_SIZE,
};
use crate::SharedState;
use std::io::{self, BufWriter};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

const CARD_LIMIT: usize = 100;

enum SaveOutcome {
    Ok {
        file: String,
        warning: Option<String>,
    },
    Fail(String),
    Retry,
    RetryScreenshot,
}

fn do_save(
    core: &crate::LibretroCore,
    state: &SharedState,
    req: &SaveRequest,
    state_dir: &Path,
    stem: &str,
    index_path: &Path,
) -> SaveOutcome {
    let mut index = match super::save_index::SaveIndex::load(index_path) {
        Ok(i) => i,
        Err(e) => return SaveOutcome::Fail(e),
    };

    let pruned = index.prune_missing(state_dir);
    if pruned > 0 {
        log::info!(
            "SaveState: pruned {} stale index entries before saving",
            pruned
        );
    }

    let size = core.serialize_size();
    if size == 0 {
        if req.retries < INIT_RETRY_LIMIT {
            return SaveOutcome::Retry;
        }
        return SaveOutcome::Fail("serialize_size returned 0".into());
    }
    if size > MAX_SERIALIZE_SIZE {
        return SaveOutcome::Fail(format!(
            "serialize_size {} exceeds {} cap",
            size, MAX_SERIALIZE_SIZE
        ));
    }
    let mut buf = vec![0u8; size];
    if !core.serialize(&mut buf) {
        return SaveOutcome::Fail("retro_serialize returned false".into());
    }

    // A running game gets a fresh frame for the screenshot. While the OSD
    // has the game paused, the last rendered frame is the frozen picture
    // the user is looking at.
    if !state.paused.load(Ordering::Relaxed) && req.screenshot_retries == 0 {
        state.screenshot_request.store(true, Ordering::SeqCst);
        return SaveOutcome::RetryScreenshot;
    }
    let screenshot_png = state
        .screenshot
        .lock()
        .unwrap()
        .as_ref()
        .and_then(crate::video::encode_save_thumbnail);

    let raw_len = buf.len();
    let (payload, compressed) = if state.core_compresses_saves.load(Ordering::Relaxed) {
        (buf, false)
    } else {
        match compress_state(&buf) {
            Some(c) => (c, true),
            None => return SaveOutcome::Fail("compressing state failed".into()),
        }
    };

    let core_name = state.core_name.lock().unwrap().clone();
    let core_version = state.core_version.lock().unwrap().clone();
    let bytes = save_format::encode(
        &core_name,
        &core_version,
        screenshot_png.as_deref(),
        &payload,
        compressed,
    );

    let name = truncate_chars(&req.name, super::save_index::MAX_NAME_LEN);
    let (file_ts, iso_ts) = super::save_index::now_timestamp();

    if let Some(target) = req.file.as_deref() {
        if !safe_state_file(target) {
            return SaveOutcome::Fail(format!("unsafe save file name {:?}", target));
        }
        let Some(entry) = index.find_file_mut(target) else {
            return SaveOutcome::Fail(format!("save slot {:?} is not in the index", target));
        };
        entry.timestamp = iso_ts;
        if !name.is_empty() {
            entry.name = name;
        }
        let file_path = state_dir.join(target);
        if let Err(e) = std::fs::write(&file_path, &bytes) {
            return SaveOutcome::Fail(format!("write {}: {}", file_path.display(), e));
        }
        if let Err(e) = index.write(index_path) {
            return SaveOutcome::Fail(e);
        }
        log::info!(
            "SaveState: overwrote {} ({} raw -> {} payload bytes, screenshot {} bytes)",
            target,
            raw_len,
            payload.len(),
            screenshot_png.as_ref().map_or(0, Vec::len)
        );
        return SaveOutcome::Ok {
            file: target.to_string(),
            warning: None,
        };
    }

    let filename = format!("{stem}.{file_ts}{}", save_format::STATE_EXTENSION);
    let entry = super::save_index::SaveEntry {
        file: filename.clone(),
        timestamp: iso_ts,
        name,
        pinned: false,
    };

    let group_id = req
        .group_id
        .as_deref()
        .unwrap_or(super::save_index::GENERAL_ID);
    let group_name = req
        .group_name
        .as_deref()
        .unwrap_or(super::save_index::GENERAL_NAME);
    let mut removed = Vec::new();
    index.push_and_rotate_group(
        group_id,
        group_name,
        entry,
        state.save_limit.load(Ordering::Relaxed),
        &mut removed,
    );

    if index.total_saves() > super::save_index::MAX_SAVES_PER_ROM {
        return SaveOutcome::Fail(format!(
            "save limit {} reached; delete saves or enable rotation",
            super::save_index::MAX_SAVES_PER_ROM
        ));
    }

    let file_path = state_dir.join(&filename);
    if let Err(e) = std::fs::write(&file_path, &bytes) {
        return SaveOutcome::Fail(format!("write {}: {}", file_path.display(), e));
    }
    if let Err(e) = index.write(index_path) {
        return SaveOutcome::Fail(e);
    }

    for f in &removed {
        let _ = std::fs::remove_file(state_dir.join(f));
    }

    log::info!(
        "SaveState: {} raw -> {} payload bytes ({}), screenshot {} bytes, core {} {} -> {}",
        raw_len,
        payload.len(),
        if compressed { "zstd" } else { "raw" },
        screenshot_png.as_ref().map_or(0, Vec::len),
        core_name,
        core_version,
        filename
    );
    SaveOutcome::Ok {
        file: filename,
        warning: None,
    }
}

fn do_load(
    core: &crate::LibretroCore,
    state: &SharedState,
    req: &SaveRequest,
    state_dir: &Path,
    index_path: &Path,
) -> SaveOutcome {
    let mut index = match super::save_index::SaveIndex::load(index_path) {
        Ok(i) => i,
        Err(e) => return SaveOutcome::Fail(e),
    };

    let pruned = index.prune_missing(state_dir);
    if pruned > 0 {
        log::info!("LoadState: pruned {} stale index entries", pruned);
        if let Err(e) = index.write(index_path) {
            log::warn!("LoadState: failed to persist pruned index: {}", e);
        }
    }

    let Some(filename) = req
        .file
        .clone()
        .or_else(|| index.latest_file().map(ToString::to_string))
    else {
        return SaveOutcome::Fail("no quicksave available".into());
    };
    if !safe_state_file(&filename) {
        return SaveOutcome::Fail(format!("unsafe save file name {:?}", filename));
    }
    let path = state_dir.join(&filename);
    let file_bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => return SaveOutcome::Fail(format!("read {}: {}", path.display(), e)),
    };

    let decoded = match save_format::decode(&file_bytes) {
        Ok(s) => s,
        Err(e) => return SaveOutcome::Fail(format!("{}: {}", filename, e)),
    };

    let current_name = state.core_name.lock().unwrap().clone();
    let current_version = state.core_version.lock().unwrap().clone();
    let warning = if decoded.meta.core_name != current_name {
        let msg = format!(
            "State was saved with {} {}, running {} {}; loading anyway",
            decoded.meta.core_name, decoded.meta.core_version, current_name, current_version
        );
        log::warn!("LoadState: {}", msg);
        Some(msg)
    } else if decoded.meta.core_version != current_version {
        log::warn!(
            "LoadState: core version changed ({} -> {}); loading anyway",
            decoded.meta.core_version,
            current_version
        );
        None
    } else {
        None
    };

    let state_bytes = if decoded.compressed {
        use std::io::Read;
        let decoder = match zstd::stream::read::Decoder::new(&decoded.state[..]) {
            Ok(d) => d,
            Err(e) => {
                return SaveOutcome::Fail(format!("decompress {}: {}", path.display(), e));
            }
        };
        let mut out = Vec::new();
        if let Err(e) = decoder
            .take((MAX_SERIALIZE_SIZE + 1) as u64)
            .read_to_end(&mut out)
        {
            return SaveOutcome::Fail(format!("decompress {}: {}", path.display(), e));
        }
        if out.len() > MAX_SERIALIZE_SIZE {
            return SaveOutcome::Fail(format!(
                "{}: decompressed state exceeds {} cap",
                path.display(),
                MAX_SERIALIZE_SIZE
            ));
        }
        out
    } else {
        decoded.state
    };

    if state_bytes.is_empty() {
        return SaveOutcome::Fail("state is empty".into());
    }
    if state_bytes.len() > MAX_SERIALIZE_SIZE {
        return SaveOutcome::Fail(format!(
            "{}: state exceeds {} cap",
            path.display(),
            MAX_SERIALIZE_SIZE
        ));
    }
    if !core.unserialize(&state_bytes) {
        return SaveOutcome::Fail("retro_unserialize returned false".into());
    }
    log::info!(
        "LoadState: {} raw bytes <- {} ({} on disk)",
        state_bytes.len(),
        filename,
        file_bytes.len()
    );
    SaveOutcome::Ok {
        file: filename,
        warning,
    }
}

fn write_result(
    state: &SharedState,
    ipc_out: &Arc<Mutex<BufWriter<io::Stdout>>>,
    kind: SaveRequestKind,
    result: SaveStateResult,
) {
    match kind {
        SaveRequestKind::Save => *state.last_save_state.lock().unwrap() = Some(result.clone()),
        SaveRequestKind::Load => *state.last_load_state.lock().unwrap() = Some(result.clone()),
    }
    state.result_version.fetch_add(1, Ordering::SeqCst);
    if matches!(kind, SaveRequestKind::Load) {
        state.load_result_version.fetch_add(1, Ordering::SeqCst);
    }
    let msg = match kind {
        SaveRequestKind::Save => WorkerMsg::SaveStateDone { result },
        SaveRequestKind::Load => WorkerMsg::LoadStateDone { result },
    };
    if let Ok(mut out) = ipc_out.lock() {
        let _ = write_msg(&mut *out, &msg);
    }
}

/// Resolve the save-state stem. Standalone mode sets `loaded_stem` to
/// the core stem; ROM mode sets it to the ROM display name. Falls back
/// to `display_name(loaded_rom)` only if `loaded_stem` is unset.
fn resolve_stem(state: &SharedState) -> Option<String> {
    if let Some(s) = state.loaded_stem.lock().unwrap().clone() {
        return Some(s);
    }
    state
        .loaded_rom
        .lock()
        .unwrap()
        .as_ref()
        .map(|rom| app_config::display_name(rom))
}

/// Build the cards shown in the load/save OSD. Reads the per-ROM JSON
/// index, then only the header + screenshot of each RDST file.
fn state_location(state: &SharedState) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let Some(stem) = resolve_stem(state) else {
        return Err("no game loaded".into());
    };
    let state_dir = state.current_state_dir.lock().unwrap().clone();
    let index_path = super::save_index::index_path(&state_dir, &stem);
    Ok((state_dir, index_path))
}

pub(super) fn rename_save(state: &SharedState, file: &str, name: &str) -> Result<(), String> {
    if !safe_state_file(file) {
        return Err(format!("unsafe save file name {:?}", file));
    }
    let (_, index_path) = state_location(state)?;
    let mut index = super::save_index::SaveIndex::load(&index_path)?;
    let display_name = truncate_chars(name, super::save_index::MAX_NAME_LEN);
    let Some(entry) = index.find_file_mut(file) else {
        return Err(format!("save slot {:?} is not in the index", file));
    };
    // Only the display name changes. `entry.file` stays the same so the
    // existing .rdstate file is not moved or renamed.
    entry.name = display_name.clone();
    index.write(&index_path)?;
    log::info!(
        "SaveState: renamed display name for {} to {:?}",
        file,
        display_name
    );
    Ok(())
}

pub(super) fn create_group(state: &SharedState, id: &str, name: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > super::save_index::MAX_ID_LEN {
        return Err("invalid group id".into());
    }
    if id == super::save_index::GENERAL_ID {
        return Err("the General group already exists".into());
    }
    let (_, index_path) = state_location(state)?;
    let mut index = super::save_index::SaveIndex::load(&index_path)?;
    if index.groups.iter().any(|group| group.id == id) {
        return Err(format!("group {:?} already exists", id));
    }
    if index.groups.len() >= super::save_index::MAX_GROUPS_PER_ROM {
        return Err("too many groups".into());
    }
    let display_name = truncate_chars(name, super::save_index::MAX_NAME_LEN);
    index.groups.push(super::save_index::SaveGroup {
        id: id.to_string(),
        name: if display_name.is_empty() {
            "Group".to_string()
        } else {
            display_name
        },
        saves: Vec::new(),
    });
    index.write(&index_path)?;
    Ok(())
}

pub(super) fn rename_group(state: &SharedState, id: &str, name: &str) -> Result<(), String> {
    if id == super::save_index::GENERAL_ID {
        return Err("the General group cannot be renamed".into());
    }
    let (_, index_path) = state_location(state)?;
    let mut index = super::save_index::SaveIndex::load(&index_path)?;
    let display_name = truncate_chars(name, super::save_index::MAX_NAME_LEN);
    let Some(group) = index.groups.iter_mut().find(|group| group.id == id) else {
        return Err(format!("group {:?} is not in the index", id));
    };
    group.name = display_name;
    index.write(&index_path)?;
    Ok(())
}

pub(super) fn delete_group(state: &SharedState, id: &str) -> Result<(), String> {
    if id == super::save_index::GENERAL_ID {
        return Err("the General group cannot be deleted".into());
    }
    let (_, index_path) = state_location(state)?;
    let mut index = super::save_index::SaveIndex::load(&index_path)?;
    let Some(pos) = index.groups.iter().position(|group| group.id == id) else {
        return Err(format!("group {:?} is not in the index", id));
    };
    let removed = index.groups.remove(pos);
    if !removed.saves.is_empty() {
        let general = index.group_mut_or_insert(
            super::save_index::GENERAL_ID,
            super::save_index::GENERAL_NAME,
        );
        general.saves.extend(removed.saves);
        general.saves.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    }
    index.write(&index_path)?;
    Ok(())
}

pub(super) fn set_save_pinned(state: &SharedState, file: &str, pinned: bool) -> Result<(), String> {
    if !safe_state_file(file) {
        return Err(format!("unsafe save file name {:?}", file));
    }
    let (_, index_path) = state_location(state)?;
    let mut index = super::save_index::SaveIndex::load(&index_path)?;
    let Some(entry) = index.find_file_mut(file) else {
        return Err(format!("save slot {:?} is not in the index", file));
    };
    entry.pinned = pinned;
    index.write(&index_path)?;
    log::info!("SaveState: {} pinned={}", file, pinned);
    Ok(())
}

pub(super) fn move_save(
    state: &SharedState,
    file: &str,
    group_id: &str,
    group_name: &str,
) -> Result<(), String> {
    if !safe_state_file(file) {
        return Err(format!("unsafe save file name {:?}", file));
    }
    let (_, index_path) = state_location(state)?;
    let mut index = super::save_index::SaveIndex::load(&index_path)?;
    index.move_file(file, group_id, group_name)?;
    index.write(&index_path)?;
    Ok(())
}

pub(super) fn delete_save(state: &SharedState, file: &str) -> Result<(), String> {
    if !safe_state_file(file) {
        return Err(format!("unsafe save file name {:?}", file));
    }
    let (state_dir, index_path) = state_location(state)?;
    let mut index = super::save_index::SaveIndex::load(&index_path)?;
    if index.remove_file(file).is_none() {
        return Err(format!("save slot {:?} is not in the index", file));
    }
    index.write(&index_path)?;
    let path = state_dir.join(file);
    if let Err(e) = std::fs::remove_file(&path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("remove {}: {}", path.display(), e));
        }
    }
    log::info!("SaveState: deleted {}", file);
    Ok(())
}

pub(super) fn list_saves(
    state: &SharedState,
) -> Result<(Vec<SaveCard>, Vec<crate::savestate::SaveGroupInfo>), String> {
    let Some(stem) = resolve_stem(state) else {
        return Err("no game loaded".into());
    };
    let state_dir = state.current_state_dir.lock().unwrap().clone();
    let index_path = super::save_index::index_path(&state_dir, &stem);
    let mut index = super::save_index::SaveIndex::load(&index_path)?;
    let pruned = index.prune_missing(&state_dir);
    if pruned > 0 {
        if let Err(e) = index.write(&index_path) {
            log::warn!("ListSaves: failed to persist pruned index: {}", e);
        }
    }

    let current_name = state.core_name.lock().unwrap().clone();
    let current_version = state.core_version.lock().unwrap().clone();

    // Preserve the JSON group order. The OSD renders sections in this order.
    let mut cards = Vec::new();
    'groups: for group in &index.groups {
        for entry in &group.saves {
            let path = state_dir.join(&entry.file);
            let meta = match save_format::read_meta_from_path(&path) {
                Ok(m) => m,
                Err(e) => {
                    log::warn!("ListSaves: skip {}: {}", path.display(), e);
                    continue;
                }
            };
            let core_matches = meta.core_name == current_name;
            let version_matches = core_matches && meta.core_version == current_version;
            cards.push(SaveCard {
                file: entry.file.clone(),
                group_id: group.id.clone(),
                group_name: group.name.clone(),
                name: entry.name.clone(),
                timestamp: entry.timestamp.clone(),
                core_name: meta.core_name,
                core_version: meta.core_version,
                core_matches,
                version_matches,
                pinned: entry.pinned,
                screenshot_png: meta.screenshot_png,
            });
            if cards.len() >= CARD_LIMIT {
                break 'groups;
            }
        }
    }
    let groups = index
        .groups
        .iter()
        .map(|group| crate::savestate::SaveGroupInfo {
            id: group.id.clone(),
            name: group.name.clone(),
        })
        .collect();
    Ok((cards, groups))
}

pub(super) fn execute_save_or_load(
    core: &crate::LibretroCore,
    state: &SharedState,
    ipc_out: &Arc<Mutex<BufWriter<io::Stdout>>>,
    req: SaveRequest,
) {
    let Some(stem) = resolve_stem(state) else {
        write_result(
            state,
            ipc_out,
            req.kind,
            SaveStateResult {
                file: None,
                ok: false,
                error: Some("no game loaded".into()),
                warning: None,
            },
        );
        return;
    };

    let state_dir = state.current_state_dir.lock().unwrap().clone();
    let index_path = super::save_index::index_path(&state_dir, &stem);

    let outcome = match req.kind {
        SaveRequestKind::Save => do_save(core, state, &req, &state_dir, &stem, &index_path),
        SaveRequestKind::Load => do_load(core, state, &req, &state_dir, &index_path),
    };

    match outcome {
        SaveOutcome::Ok { file, warning } => write_result(
            state,
            ipc_out,
            req.kind,
            SaveStateResult {
                file: Some(file),
                ok: true,
                error: None,
                warning,
            },
        ),
        SaveOutcome::Fail(e) => write_result(
            state,
            ipc_out,
            req.kind,
            SaveStateResult {
                file: None,
                ok: false,
                error: Some(e),
                warning: None,
            },
        ),
        SaveOutcome::Retry => {
            let mut next = req;
            next.retries += 1;
            state.pending_saves.lock().unwrap().push_front(next);
        }
        SaveOutcome::RetryScreenshot => {
            let mut next = req;
            next.screenshot_retries += 1;
            state.pending_saves.lock().unwrap().push_front(next);
        }
    }
}

fn safe_state_file(file: &str) -> bool {
    !file.is_empty()
        && file.ends_with(save_format::STATE_EXTENSION)
        && !file.contains('/')
        && !file.contains('\\')
        && file != "."
        && file != ".."
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

/// Write a hidden auto-resume state to an explicit path. No index entry
/// and no card screenshot are created.
pub(super) fn save_resume(
    core: &crate::LibretroCore,
    state: &SharedState,
    path: &Path,
) -> Result<(), String> {
    let size = core.serialize_size();
    if size == 0 || size > MAX_SERIALIZE_SIZE {
        return Err(format!("serialize_size {}", size));
    }
    let mut raw = vec![0u8; size];
    if !core.serialize(&mut raw) {
        return Err("retro_serialize returned false".into());
    }
    let (payload, compressed) = if state.core_compresses_saves.load(Ordering::Relaxed) {
        (raw, false)
    } else {
        (
            compress_state(&raw).ok_or_else(|| "compress failed".to_string())?,
            true,
        )
    };
    let core_name = state.core_name.lock().unwrap().clone();
    let core_version = state.core_version.lock().unwrap().clone();
    let bytes = save_format::encode(&core_name, &core_version, None, &payload, compressed);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("rdstate.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("write {}: {}", tmp.display(), e))?;
    let _ = std::fs::remove_file(path);
    std::fs::rename(&tmp, path).map_err(|e| format!("rename {}: {}", path.display(), e))?;
    log::info!("Resume state saved: {}", path.display());
    Ok(())
}

/// Load a hidden auto-resume state and leave the game paused.
pub(super) fn load_resume(
    core: &crate::LibretroCore,
    state: &SharedState,
    path: &Path,
) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {}", path.display(), e))?;
    let decoded = save_format::decode(&bytes)?;
    let state_bytes = if decoded.compressed {
        use std::io::Read;
        let decoder =
            zstd::stream::read::Decoder::new(&decoded.state[..]).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        decoder
            .take((MAX_SERIALIZE_SIZE + 1) as u64)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
        out
    } else {
        decoded.state
    };
    if state_bytes.is_empty() || state_bytes.len() > MAX_SERIALIZE_SIZE {
        return Err("resume state size invalid".into());
    }
    if !core.unserialize(&state_bytes) {
        return Err("retro_unserialize returned false".into());
    }
    // Render one frame after restoring so the paused tab shows the
    // resumed image instead of the pre-load blank frame. Mute the sink
    // and discard that frame's audio to avoid a startup crackle.
    if let Ok(guard) = state.audio.lock() {
        if let Some(audio) = guard.as_ref() {
            audio.sink.set_muted(true);
        }
    }
    if let Ok(mut buf) = state.audio_buffer.lock() {
        buf.clear();
    }
    core.run();
    if let Ok(mut buf) = state.audio_buffer.lock() {
        buf.clear();
    }
    // Do not replace the geometry captured when the game was loaded
    // with get_system_av_info() here. Genesis can report stale
    // vwidth/vheight/aspect values immediately after unserialize,
    // which changes the display aspect even though keep-aspect is on.
    // The core's next SET_GEOMETRY callback remains authoritative.
    state.paused.store(true, Ordering::SeqCst);
    state.user_paused.store(true, Ordering::SeqCst);
    state.resume_paused.store(true, Ordering::SeqCst);
    log::info!("Resume state loaded (paused): {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SharedState;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("retro-save-list-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn state(dir: &Path, core_name: &str, core_version: &str) -> Arc<SharedState> {
        let cfg = crate::worker::WorkerConfig::for_introspect(dir.to_path_buf(), dir.to_path_buf());
        let logs =
            crate::logs::LogBuffer::new(8, std::env::temp_dir().join("retro-save-list-test.log"));
        let state = SharedState::new(&cfg, logs, true, false);
        *state.current_state_dir.lock().unwrap() = dir.to_path_buf();
        *state.loaded_stem.lock().unwrap() = Some("game".to_string());
        *state.core_name.lock().unwrap() = core_name.to_string();
        *state.core_version.lock().unwrap() = core_version.to_string();
        Arc::new(state)
    }

    #[test]
    fn list_saves_returns_cards_and_marks_core_mismatch() {
        let dir = temp_dir("cards");
        let index_path = super::super::save_index::index_path(&dir, "game");
        let mut index = super::super::save_index::SaveIndex::empty();
        index
            .general_mut()
            .saves
            .push(super::super::save_index::SaveEntry {
                file: "same.rdstate".into(),
                timestamp: "2026-11-09T14:32:05.001Z".into(),
                name: "one".into(),
                pinned: false,
            });
        index
            .general_mut()
            .saves
            .push(super::super::save_index::SaveEntry {
                file: "other.rdstate".into(),
                timestamp: "2026-11-09T14:31:05.001Z".into(),
                name: "two".into(),
                pinned: false,
            });
        index.write(&index_path).unwrap();

        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
        std::fs::write(
            dir.join("same.rdstate"),
            super::super::save_format::encode("Genesis Plus GX", "1.7.4", Some(&png), &[1], true),
        )
        .unwrap();
        std::fs::write(
            dir.join("other.rdstate"),
            super::super::save_format::encode("Snes9x", "1.62", None, &[2], false),
        )
        .unwrap();
        // Legacy/random file is skipped rather than aborting the list.
        std::fs::write(dir.join("old.rdstate"), b"\x28\xb5\x2f\xfd").unwrap();

        let state = state(&dir, "Genesis Plus GX", "1.7.4");
        let (cards, _groups) = list_saves(&state).unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].file, "same.rdstate");
        assert!(cards[0].core_matches);
        assert!(cards[0].version_matches);
        assert_eq!(cards[0].screenshot_png.as_deref(), Some(&png[..]));

        assert_eq!(cards[1].file, "other.rdstate");
        assert!(!cards[1].core_matches);
        assert!(!cards[1].version_matches);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_saves_preserves_group_order_and_names() {
        let dir = temp_dir("groups");
        let index_path = super::super::save_index::index_path(&dir, "game");
        let mut index = super::super::save_index::SaveIndex::empty();
        index.groups.push(super::super::save_index::SaveGroup {
            id: "secret".into(),
            name: "Special Secret Areas".into(),
            saves: vec![super::super::save_index::SaveEntry {
                file: "secret.rdstate".into(),
                timestamp: "2026-11-09T14:32:05.001Z".into(),
                name: "hidden".into(),
                pinned: false,
            }],
        });
        index
            .general_mut()
            .saves
            .push(super::super::save_index::SaveEntry {
                file: "normal.rdstate".into(),
                timestamp: "2026-11-09T14:31:05.001Z".into(),
                name: "normal".into(),
                pinned: false,
            });
        index.write(&index_path).unwrap();
        std::fs::write(
            dir.join("secret.rdstate"),
            super::super::save_format::encode("Snes9x", "1.62", None, &[1], false),
        )
        .unwrap();
        std::fs::write(
            dir.join("normal.rdstate"),
            super::super::save_format::encode("Snes9x", "1.62", None, &[2], false),
        )
        .unwrap();

        let state = state(&dir, "Snes9x", "1.62");
        let (cards, _groups) = list_saves(&state).unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].group_id, "secret");
        assert_eq!(cards[0].group_name, "Special Secret Areas");
        assert_eq!(cards[0].file, "secret.rdstate");
        assert_eq!(cards[1].group_id, "general");
        assert_eq!(cards[1].file, "normal.rdstate");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_saves_without_game_errors() {
        let dir = temp_dir("no-game");
        let cfg = crate::worker::WorkerConfig::for_introspect(dir.to_path_buf(), dir.to_path_buf());
        let logs =
            crate::logs::LogBuffer::new(8, std::env::temp_dir().join("retro-save-list-test-2.log"));
        let state = Arc::new(SharedState::new(&cfg, logs, true, false));
        assert!(list_saves(&state).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod fake_core_tests {
    use super::*;
    use crate::video::Thumbnail;
    use std::process::Command;

    const FAKE_CORE: &str = r#"
#include <stdbool.h>
#include <stddef.h>
#include <string.h>
struct retro_system_info {
    const char *library_name;
    const char *library_version;
    const char *valid_extensions;
    bool need_fullpath;
    bool block_extract;
};
struct retro_game_geometry {
    unsigned base_width, base_height, max_width, max_height;
    float aspect_ratio;
};
struct retro_system_timing { double fps, sample_rate; };
struct retro_system_av_info { struct retro_game_geometry geometry; struct retro_system_timing timing; };
unsigned retro_api_version(void) { return 1; }
void retro_init(void) {}
void retro_deinit(void) {}
void retro_get_system_info(struct retro_system_info *i) {
    i->library_name = "FakeCore"; i->library_version = "9.9";
    i->valid_extensions = "rom"; i->need_fullpath = false; i->block_extract = false;
}
void retro_get_system_av_info(struct retro_system_av_info *i) {
    i->geometry.base_width = 320; i->geometry.base_height = 240;
    i->geometry.max_width = 320; i->geometry.max_height = 240;
    i->geometry.aspect_ratio = 4.0f / 3.0f; i->timing.fps = 60.0; i->timing.sample_rate = 32000.0;
}
void retro_set_environment(void *cb) { (void)cb; }
void retro_set_video_refresh(void *cb) { (void)cb; }
void retro_set_audio_sample(void *cb) { (void)cb; }
void retro_set_audio_sample_batch(void *cb) { (void)cb; }
void retro_set_input_poll(void *cb) { (void)cb; }
void retro_set_input_state(void *cb) { (void)cb; }
bool retro_load_game(const void *g) { (void)g; return true; }
void retro_unload_game(void) {}
void retro_run(void) {}
void retro_reset(void) {}
size_t retro_serialize_size(void) { return 16; }
bool retro_serialize(void *d, size_t n) { memset(d, 0xAB, n); return true; }
bool retro_unserialize(const void *d, size_t n) { (void)d; (void)n; return true; }
void retro_cheat_reset(void) {}
void retro_cheat_set(unsigned i, bool e, const char *c) { (void)i; (void)e; (void)c; }
void *retro_get_memory_data(unsigned id) { (void)id; return 0; }
size_t retro_get_memory_size(unsigned id) { (void)id; return 0; }
"#;

    fn compile_fake_core(dir: &Path) -> std::path::PathBuf {
        let src = dir.join("fake.c");
        let so = dir.join("fake.so");
        std::fs::write(&src, FAKE_CORE).unwrap();
        let status = Command::new("cc")
            .args(["-shared", "-fPIC", "-O0", "-o"])
            .arg(&so)
            .arg(&src)
            .status()
            .expect("cc");
        assert!(status.success(), "failed to compile fake core");
        so
    }

    fn state(dir: &Path) -> Arc<SharedState> {
        let cfg = crate::worker::WorkerConfig::for_introspect(dir.to_path_buf(), dir.to_path_buf());
        let logs = crate::logs::LogBuffer::new(8, std::env::temp_dir().join("retro-fake-core.log"));
        let state = SharedState::new(&cfg, logs, true, false);
        *state.current_state_dir.lock().unwrap() = dir.to_path_buf();
        *state.loaded_stem.lock().unwrap() = Some("game".to_string());
        state.paused.store(true, Ordering::SeqCst);
        *state.screenshot.lock().unwrap() = Some(Thumbnail {
            width: 4,
            height: 3,
            rgba_data: vec![0x40; 4 * 3 * 4],
        });
        Arc::new(state)
    }

    #[test]
    fn save_and_load_roundtrip_with_fake_core() {
        let dir = std::env::temp_dir().join(format!("retro-fake-core-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let so = compile_fake_core(&dir);
        // SAFETY: test-only fake library compiled from the source above.
        let core = unsafe { crate::LibretroCore::load(&so) }.expect("load fake core");
        let state = state(&dir);
        core.init_callbacks(state.clone());
        *state.core_name.lock().unwrap() = "FakeCore".into();
        *state.core_version.lock().unwrap() = "9.9".into();
        assert!(core.load_game("fake.rom", None));

        let index_path = super::super::save_index::index_path(&dir, "game");
        let save_req = SaveRequest {
            kind: SaveRequestKind::Save,
            name: "slot".into(),
            group_id: None,
            group_name: None,
            file: None,
            retries: 0,
            screenshot_retries: 0,
        };
        let outcome = do_save(&core, &state, &save_req, &dir, "game", &index_path);
        let file = match outcome {
            SaveOutcome::Ok { file, .. } => file,
            SaveOutcome::Fail(e) => panic!("save failed: {e}"),
            other => panic!(
                "unexpected save outcome: {:?}",
                matches!(other, SaveOutcome::Retry)
            ),
        };

        let (cards, _groups) = list_saves(&state).unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].file, file);
        assert!(cards[0].screenshot_png.is_some());

        // A running save asks for one fresh frame, then proceeds.
        state.paused.store(false, Ordering::SeqCst);
        let first = SaveRequest {
            kind: SaveRequestKind::Save,
            name: "running".into(),
            group_id: None,
            group_name: None,
            file: None,
            retries: 0,
            screenshot_retries: 0,
        };
        assert!(matches!(
            do_save(&core, &state, &first, &dir, "game", &index_path),
            SaveOutcome::RetryScreenshot
        ));
        let second = SaveRequest {
            screenshot_retries: 1,
            ..first
        };
        assert!(matches!(
            do_save(&core, &state, &second, &dir, "game", &index_path),
            SaveOutcome::Ok { .. }
        ));
        state.paused.store(true, Ordering::SeqCst);

        let load_req = SaveRequest {
            kind: SaveRequestKind::Load,
            name: String::new(),
            group_id: None,
            group_name: None,
            file: Some(file),
            retries: 0,
            screenshot_retries: 0,
        };
        let outcome = do_load(&core, &state, &load_req, &dir, &index_path);
        assert!(matches!(outcome, SaveOutcome::Ok { warning: None, .. }));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
