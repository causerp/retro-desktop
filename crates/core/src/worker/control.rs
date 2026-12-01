//! ControlMsg dispatch and handlers.

use crate::cheats::QueuedCheat;
use crate::ipc::{write_msg, CheatCode, ControlMsg, MultiExtract, WorkerMsg};
use crate::savestate::{SaveRequest, SaveRequestKind};
use crate::{SharedState, WorkerAudio};
use std::io::{self, BufWriter};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) fn handle(
    ctrl: ControlMsg,
    state: &Arc<SharedState>,
    ipc_out: &Arc<Mutex<BufWriter<io::Stdout>>>,
) -> ControlFlow<()> {
    match ctrl {
        ControlMsg::LoadGame {
            path,
            core_options,
            console,
            multi_extract,
            cheats,
        } => handle_load_game(state, path, console, core_options, multi_extract, cheats),
        ControlMsg::LoadStandalone { core_stem } => handle_load_standalone(state, core_stem),
        ControlMsg::UnloadGame => handle_unload_game(state),
        ControlMsg::Reset => handle_reset(state),
        ControlMsg::SetPaused { paused } => handle_set_paused(state, paused),
        ControlMsg::SetCoreOptions { values } => handle_set_core_options(state, values),
        ControlMsg::SetLanguage { tag } => handle_set_language(state, tag),
        ControlMsg::ForceCrash => handle_force_crash(),
        ControlMsg::Shutdown => return handle_shutdown(state),
        ControlMsg::SaveState {
            name,
            group_id,
            group_name,
            file,
        } => {
            handle_save_state(state, name, group_id, group_name, file);
        }
        ControlMsg::LoadState { file } => handle_load_state(state, file),
        ControlMsg::ListSaves => handle_list_saves(state, ipc_out),
        ControlMsg::SaveScreenshot => {
            state
                .screenshot_save_request
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
        ControlMsg::SaveResume { path } => {
            state
                .pending_resume
                .lock()
                .unwrap()
                .push_back(crate::shared_state::ResumeRequest {
                    kind: crate::shared_state::ResumeKind::Save,
                    path: PathBuf::from(path),
                });
        }
        ControlMsg::LoadResume { path } => {
            state
                .pending_resume
                .lock()
                .unwrap()
                .push_back(crate::shared_state::ResumeRequest {
                    kind: crate::shared_state::ResumeKind::Load,
                    path: PathBuf::from(path),
                });
        }
        ControlMsg::ListDisks { dirs, files } => {
            state
                .pending_disk
                .lock()
                .unwrap()
                .push_back(crate::shared_state::DiskCommand::List {
                    dirs: dirs.into_iter().map(PathBuf::from).collect(),
                    files: files.into_iter().map(PathBuf::from).collect(),
                });
        }
        ControlMsg::ChangeDisk { index } => {
            state
                .pending_disk
                .lock()
                .unwrap()
                .push_back(crate::shared_state::DiskCommand::Set(index));
        }
        ControlMsg::ChangeDiskPath { path } => {
            state.pending_disk.lock().unwrap().push_back(
                crate::shared_state::DiskCommand::SetPath(PathBuf::from(path)),
            );
        }
        ControlMsg::RenameSave { file, name } => handle_rename_save(state, file, name),
        ControlMsg::SetSavePinned { file, pinned } => {
            if let Err(e) = super::save_state::set_save_pinned(state, &file, pinned) {
                log::warn!("SetSavePinned failed: {}", e);
            }
        }
        ControlMsg::CreateGroup { id, name } => {
            if let Err(e) = super::save_state::create_group(state, &id, &name) {
                log::warn!("CreateGroup failed: {}", e);
            }
        }
        ControlMsg::RenameGroup { id, name } => {
            if let Err(e) = super::save_state::rename_group(state, &id, &name) {
                log::warn!("RenameGroup failed: {}", e);
            }
        }
        ControlMsg::DeleteGroup { id } => {
            if let Err(e) = super::save_state::delete_group(state, &id) {
                log::warn!("DeleteGroup failed: {}", e);
            }
        }
        ControlMsg::MoveSave {
            file,
            group_id,
            group_name,
        } => {
            if let Err(e) = super::save_state::move_save(state, &file, &group_id, &group_name) {
                log::warn!("MoveSave failed: {}", e);
            }
        }
        ControlMsg::DeleteSave { file } => handle_delete_save(state, file),
        ControlMsg::SetFastForward { enabled } => handle_set_fast_forward(state, enabled),
        ControlMsg::SetFastForwardRatio { ratio } => handle_set_fast_forward_ratio(state, ratio),
        ControlMsg::SetRewind { active } => handle_set_rewind(state, active),
        ControlMsg::SetRewindFrames { frames } => handle_set_rewind_frames(state, frames),
        ControlMsg::SetRewindGranularity { granularity } => {
            handle_set_rewind_granularity(state, granularity);
        }
        ControlMsg::SetSaveLimit { limit } => handle_set_save_limit(state, limit),
        ControlMsg::SetAudioEffectsMuted { muted } => handle_set_audio_effects_muted(state, muted),
        ControlMsg::SetFfPitchPreserved { preserved } => {
            handle_set_ff_pitch_preserved(state, preserved);
        }
        ControlMsg::SetHqResampler { enabled } => handle_set_hq_resampler(state, enabled),
        ControlMsg::SetSpeed { multiplier } => handle_set_speed(state, multiplier),
        ControlMsg::SetCheat {
            index,
            enabled,
            code,
        } => handle_set_cheat(state, index, enabled, code),
        ControlMsg::ResetCheats => {
            state
                .pending_cheats
                .lock()
                .unwrap()
                .push_back(crate::cheats::QueuedCheat::Reset);
        }
    }
    ControlFlow::Continue(())
}

/// Maximum simultaneous active cheats, matching RetroArch. Core cheat
/// table sizes are not exposed through the libretro API. Active cheats
/// are compacted into slots 0..99, so the original index from the .cht
/// file does not need to be below this limit.
pub(super) const MAX_CORE_CHEATS: u32 = 100;

fn ensure_audio_stream(state: &Arc<SharedState>, media_name: &str) {
    let needs_rebuild = {
        let guard = state.audio.lock().unwrap();
        match guard.as_ref() {
            None => true,
            Some(a) => a.name != media_name,
        }
    };
    if !needs_rebuild {
        return;
    }

    // Stop the old stream before opening the new one. Starting the new
    // stream while the old one is still draining causes an audible
    // overlap/click on close + load.
    let _ = state.audio.lock().unwrap().take();

    let frames = state
        .audio_frames
        .load(std::sync::atomic::Ordering::Relaxed);
    let hq_resampler = state
        .hq_resampler
        .load(std::sync::atomic::Ordering::Relaxed);

    let created = crate::audio::create_audio(
        frames,
        app_config::APP_NAME,
        app_config::APP_ICON_NAME,
        Some(media_name),
        state.ff_pitch_preserved.load(Ordering::Relaxed),
        hq_resampler,
    );

    match created {
        Some((stream, sink)) => {
            // Keep the freshly opened device muted until the core has
            // completed loading and its first audio configuration is set.
            sink.set_muted(true);
            *state.audio.lock().unwrap() = Some(WorkerAudio {
                stream,
                sink,
                name: media_name.to_string(),
            });
            log::info!(
                "Audio ready (mixer media.name = {:?}, hq_resampler={})",
                media_name,
                hq_resampler
            );
        }
        None => {
            log::warn!(
                "Audio creation failed for {:?}; keeping previous stream",
                media_name
            );
        }
    }
}

fn handle_load_game(
    state: &Arc<SharedState>,
    path: String,
    console_hint: Option<String>,
    core_options: Vec<(String, String)>,
    multi_extract: Option<MultiExtract>,
    cheats: Vec<CheatCode>,
) {
    let n_multi = multi_extract.as_ref().map(|m| m.members.len()).unwrap_or(0);
    log::info!(
        "LoadGame: {} ({} core option{}, {} multi-file member{}, {} cheat{})",
        path,
        core_options.len(),
        if core_options.len() == 1 { "" } else { "s" },
        n_multi,
        if n_multi == 1 { "" } else { "s" },
        cheats.len(),
        if cheats.len() == 1 { "" } else { "s" }
    );

    {
        let mut q = state.pending_cheats.lock().unwrap();
        q.clear();
        q.push_back(QueuedCheat::Reset);
        for cheat in cheats {
            q.push_back(QueuedCheat::Set {
                index: cheat.index,
                enabled: cheat.enabled,
                code: cheat.code,
            });
        }
    }

    state.standalone_pending.store(false, Ordering::SeqCst);
    *state.disk_selection.lock().unwrap() = None;

    *state.pending_multi_extract.lock().unwrap() = multi_extract;

    {
        let mut guard = state.core_option_values.lock().unwrap();
        guard.clear();
        guard.extend(core_options);
    }

    let path_buf = PathBuf::from(&path);
    *state.rom_path.lock().unwrap() = Some(path_buf.clone());

    let console = console_hint
        .as_deref()
        .and_then(app_config::ConsoleDb::lookup)
        .or_else(|| app_config::console_for_rom_path(&path_buf));
    if let Some(console) = console {
        let save_sub = state.save_dir.join(console.key);
        let state_sub = state.state_dir.join(console.key);
        let _ = std::fs::create_dir_all(&save_sub);
        let _ = std::fs::create_dir_all(&state_sub);
        *state.current_save_dir.lock().unwrap() = save_sub;
        *state.current_state_dir.lock().unwrap() = state_sub;
    } else {
        *state.current_save_dir.lock().unwrap() = state.save_dir.clone();
        *state.current_state_dir.lock().unwrap() = state.state_dir.clone();
    }

    let game_stem = app_config::display_name(&path_buf);
    *state.loaded_stem.lock().unwrap() = Some(game_stem.clone());

    ensure_audio_stream(state, &game_stem);
    if let Ok(guard) = state.audio.lock() {
        if let Some(audio) = guard.as_ref() {
            audio
                .sink
                .set_muted(state.resume_mute.load(Ordering::SeqCst));
        }
    }

    state.running.store(true, Ordering::SeqCst);
    state.paused.store(false, Ordering::SeqCst);
    state.resume_paused.store(false, Ordering::SeqCst);
    state.focus_paused.store(false, Ordering::SeqCst);
    if let Ok(guard) = state.audio.lock() {
        if let Some(audio) = guard.as_ref() {
            audio.sink.set_muted(false);
        }
    }
}

fn handle_load_standalone(state: &Arc<SharedState>, core_stem: String) {
    log::info!("LoadStandalone: {}", core_stem);

    {
        let mut q = state.pending_cheats.lock().unwrap();
        q.clear();
        q.push_back(QueuedCheat::Reset);
    }

    state.core_option_values.lock().unwrap().clear();
    *state.pending_multi_extract.lock().unwrap() = None;

    *state.rom_path.lock().unwrap() = Some(PathBuf::from("__standalone__"));
    *state.loaded_stem.lock().unwrap() = Some(core_stem.clone());
    state.standalone_pending.store(true, Ordering::SeqCst);

    let state_sub = state.state_dir.join("standalone").join(&core_stem);
    let save_sub = state.save_dir.join("standalone").join(&core_stem);
    let _ = std::fs::create_dir_all(&save_sub);
    let _ = std::fs::create_dir_all(&state_sub);
    *state.current_save_dir.lock().unwrap() = save_sub;
    *state.current_state_dir.lock().unwrap() = state_sub;

    ensure_audio_stream(state, &core_stem);

    state.running.store(true, Ordering::SeqCst);
    state.paused.store(false, Ordering::SeqCst);
    state.resume_paused.store(false, Ordering::SeqCst);
    state.focus_paused.store(false, Ordering::SeqCst);
    if let Ok(guard) = state.audio.lock() {
        if let Some(audio) = guard.as_ref() {
            audio.sink.set_muted(false);
        }
    }
}

fn handle_unload_game(state: &Arc<SharedState>) {
    log::info!("UnloadGame");
    {
        let mut q = state.pending_cheats.lock().unwrap();
        q.clear();
        q.push_back(QueuedCheat::Reset);
    }
    state.running.store(false, Ordering::SeqCst);
    state.focus_paused.store(false, Ordering::SeqCst);
    state.resume_mute.store(false, Ordering::SeqCst);
}

fn handle_reset(state: &Arc<SharedState>) {
    state.reset_requested.store(true, Ordering::SeqCst);
}

fn handle_set_paused(state: &Arc<SharedState>, paused: bool) {
    log::info!("SetPaused: {}", paused);
    state.paused.store(paused, Ordering::SeqCst);
    if !paused {
        state.resume_paused.store(false, Ordering::SeqCst);
        state.focus_paused.store(false, Ordering::SeqCst);
        state.resume_mute.store(false, Ordering::SeqCst);
    }
    if let Ok(guard) = state.audio.lock() {
        if let Some(audio) = guard.as_ref() {
            audio.sink.set_muted(paused);
        }
    }
}

fn handle_set_core_options(state: &Arc<SharedState>, values: Vec<(String, String)>) {
    log::info!("SetCoreOptions: {} entries", values.len());
    {
        let mut guard = state.core_option_values.lock().unwrap();
        for (k, v) in values {
            guard.insert(k, v);
        }
    }
    state.core_options_update.store(true, Ordering::SeqCst);
}

fn handle_set_language(state: &Arc<SharedState>, tag: String) {
    let code = crate::lang::from_tag(&tag);
    log::info!("SetLanguage: {:?} -> code {}", tag, code);
    state.language.store(code, Ordering::SeqCst);
}

fn handle_save_state(
    state: &Arc<SharedState>,
    name: String,
    group_id: Option<String>,
    group_name: Option<String>,
    file: Option<String>,
) {
    log::info!("SaveState queued: name={:?}", name);
    state.pending_saves.lock().unwrap().push_back(SaveRequest {
        kind: SaveRequestKind::Save,
        name,
        group_id,
        group_name,
        file,
        retries: 0,
        screenshot_retries: 0,
    });
}

fn handle_load_state(state: &Arc<SharedState>, file: Option<String>) {
    log::info!("LoadState queued: file={:?}", file);
    state.pending_saves.lock().unwrap().push_back(SaveRequest {
        kind: SaveRequestKind::Load,
        name: String::new(),
        group_id: None,
        group_name: None,
        file,
        retries: 0,
        screenshot_retries: 0,
    });
}

fn handle_rename_save(state: &Arc<SharedState>, file: String, name: String) {
    if let Err(e) = super::save_state::rename_save(state, &file, &name) {
        log::warn!("RenameSave failed: {}", e);
    }
}

fn handle_delete_save(state: &Arc<SharedState>, file: String) {
    if let Err(e) = super::save_state::delete_save(state, &file) {
        log::warn!("DeleteSave failed: {}", e);
    }
}

fn handle_list_saves(state: &Arc<SharedState>, ipc_out: &Arc<Mutex<BufWriter<io::Stdout>>>) {
    let (cards, groups, error) = match super::save_state::list_saves(state) {
        Ok((cards, groups)) => (cards, groups, None),
        Err(e) => {
            log::warn!("ListSaves failed: {}", e);
            (Vec::new(), Vec::new(), Some(e))
        }
    };
    if let Ok(mut out) = ipc_out.lock() {
        let _ = write_msg(
            &mut *out,
            &WorkerMsg::SaveList {
                cards,
                groups,
                error,
            },
        );
    }
}

fn handle_set_fast_forward(state: &Arc<SharedState>, enabled: bool) {
    log::info!("SetFastForward: {}", enabled);
    state.fast_forward.store(enabled, Ordering::SeqCst);
}

fn handle_set_fast_forward_ratio(state: &Arc<SharedState>, ratio: f32) {
    if !(ratio > 0.0 && ratio.is_finite()) {
        return;
    }
    log::info!("SetFastForwardRatio: {}", ratio);
    state.ff_ratio_bits.store(ratio.to_bits(), Ordering::SeqCst);
}

fn handle_set_rewind(state: &Arc<SharedState>, active: bool) {
    log::info!("SetRewind: {}", active);
    state.rewind_active.store(active, Ordering::SeqCst);
}

fn handle_set_rewind_frames(state: &Arc<SharedState>, frames: u32) {
    log::info!("SetRewindFrames: {}", frames);
    state.rewind_frames_target.store(frames, Ordering::SeqCst);
}

fn handle_set_rewind_granularity(state: &Arc<SharedState>, granularity: u32) {
    if granularity == 0 {
        return;
    }
    log::info!("SetRewindGranularity: {}", granularity);
    state
        .rewind_granularity_target
        .store(granularity, Ordering::SeqCst);
}

fn handle_set_save_limit(state: &Arc<SharedState>, limit: u32) {
    log::info!("SetSaveLimit: {}", limit);
    state.save_limit.store(limit, Ordering::SeqCst);
}

fn handle_set_audio_effects_muted(state: &Arc<SharedState>, muted: bool) {
    log::info!("SetAudioEffectsMuted: {}", muted);
    state.audio_effects_muted.store(muted, Ordering::SeqCst);
}

fn handle_set_ff_pitch_preserved(state: &Arc<SharedState>, preserved: bool) {
    log::info!("SetFfPitchPreserved: {}", preserved);
    state.ff_pitch_preserved.store(preserved, Ordering::SeqCst);
    if let Ok(guard) = state.audio.lock() {
        if let Some(audio) = guard.as_ref() {
            audio.sink.set_pitch_preserved(preserved);
        }
    }
}

fn handle_set_hq_resampler(state: &Arc<SharedState>, enabled: bool) {
    log::info!("SetHqResampler: {}", enabled);
    state
        .hq_resampler
        .store(enabled, std::sync::atomic::Ordering::Relaxed);
    if let Ok(guard) = state.audio.lock() {
        if let Some(audio) = guard.as_ref() {
            audio.sink.set_hq_resampler(enabled);
        }
    }
}

fn handle_set_cheat(state: &Arc<SharedState>, index: u32, enabled: bool, code: String) {
    log::info!(
        "SetCheat: index={} enabled={} code={:?}",
        index,
        enabled,
        code
    );
    state
        .pending_cheats
        .lock()
        .unwrap()
        .push_back(QueuedCheat::Set {
            index,
            enabled,
            code,
        });
}

fn handle_set_speed(state: &Arc<SharedState>, multiplier: f32) {
    if !multiplier.is_finite() || multiplier <= 0.0 {
        return;
    }
    let clamped = multiplier.clamp(
        app_config::settings::emulation::SPEED_MIN,
        app_config::settings::emulation::SPEED_MAX,
    );
    if (clamped - multiplier).abs() > 0.001 {
        log::warn!("SetSpeed: clamping {} to {}", multiplier, clamped);
    }
    log::info!("SetSpeed: {}", clamped);
    state.speed_bits.store(clamped.to_bits(), Ordering::SeqCst);
}

fn handle_force_crash() {
    log::error!("FORCED CRASH (requested by frontend)");
    std::process::abort();
}

fn handle_shutdown(state: &Arc<SharedState>) -> ControlFlow<()> {
    log::info!("Shutdown: waiting for core loop to finish (up to 3000ms)");

    state.shutdown_requested.store(true, Ordering::SeqCst);
    state.running.store(false, Ordering::SeqCst);

    let deadline = Instant::now() + Duration::from_millis(3000);
    while !state.core_loop_done.load(Ordering::SeqCst) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }

    if state.core_loop_done.load(Ordering::SeqCst) {
        log::info!("Shutdown: core loop and retro_deinit completed cleanly");
    } else {
        log::warn!(
            "Shutdown: core loop did not finish within 3000ms; \
             forcing exit (worker thread may still be in retro_deinit)"
        );
        if let Some(p) = state.temp_rom_path.lock().unwrap().take() {
            log::info!("Fallback: deleting temp ROM path {}", p.display());
            app_config::cleanup_temp_rom(&p);
        }
    }

    ControlFlow::Break(())
}
