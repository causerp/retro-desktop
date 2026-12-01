//! Worker core loop: load, run, unload. Drives rewind, fast-forward,
//! persistent speed control, and mid-game AV info updates.

use super::rewind::{self, RewindBuffer};
use super::save_state::execute_save_or_load;
use crate::cheats::QueuedCheat;
use crate::ipc::{
    write_msg, WireCoreCategory, WireCoreOption, WireCoreOptionValue, WireCoreOptions, WorkerMsg,
};
use crate::savestate::MAX_SERIALIZE_SIZE;
use crate::SharedState;
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub(super) struct RewindConfig {
    pub buffer_bytes: usize,
}

#[allow(unsafe_code)]
fn load_core(path: &std::path::Path) -> Result<crate::LibretroCore, crate::CoreError> {
    // SAFETY: Loading a native library executes its code. The user
    // explicitly selected this core.
    unsafe { crate::LibretroCore::load(path) }
}

fn snapshot_core_options(state: &SharedState) -> WireCoreOptions {
    let options = state.options.lock().unwrap().clone();
    WireCoreOptions {
        categories: options
            .categories
            .iter()
            .map(|c| WireCoreCategory {
                key: c.key.clone(),
                desc: c.desc.clone(),
            })
            .collect(),
        options: options
            .options
            .iter()
            .map(|o| WireCoreOption {
                key: o.key.clone(),
                desc: o.desc.clone(),
                info: o.info.clone(),
                default_value: o.default_value.clone(),
                values: o
                    .values
                    .iter()
                    .map(|v| WireCoreOptionValue {
                        value: v.value.clone(),
                        label: v.label.clone(),
                    })
                    .collect(),
                category: o.category.clone(),
            })
            .collect(),
    }
}

fn prepare_multi_file_load(
    archive_path: &Path,
    plan: &crate::ipc::MultiExtract,
    ipc_out: &Arc<Mutex<BufWriter<io::Stdout>>>,
) -> Option<(String, PathBuf)> {
    log::info!(
        "Multi-file extract: {} -> {} (+{} extra member{})",
        archive_path.display(),
        plan.primary,
        plan.members.len().saturating_sub(1),
        if plan.members.len() == 2 { "" } else { "s" }
    );
    match app_config::extract_members_to_temp_dir(archive_path, &plan.primary, &plan.members) {
        Ok(dir) => {
            let primary_path = dir.join(&plan.primary);
            Some((primary_path.to_string_lossy().into_owned(), dir))
        }
        Err(e) => {
            send_error(
                ipc_out,
                &format!("extract archive {}: {}", archive_path.display(), e),
            );
            None
        }
    }
}

fn apply_queued_cheats(core: &crate::LibretroCore, state: &SharedState) {
    loop {
        let cmd = state.pending_cheats.lock().unwrap().pop_front();
        let Some(cmd) = cmd else {
            break;
        };
        match cmd {
            QueuedCheat::Reset => {
                core.cheat_reset();
                state.cheat_slot.store(0, Ordering::Relaxed);
            }
            QueuedCheat::Set {
                index,
                enabled,
                code,
            } => {
                if !enabled {
                    // Live changes are sent as reset + enabled codes only.
                    continue;
                }
                let slot = state.cheat_slot.load(Ordering::Relaxed);
                if slot >= crate::worker::control::MAX_CORE_CHEATS {
                    log::warn!(
                        "cheat_set: dropping cheat index {} (slot limit {})",
                        index,
                        crate::worker::control::MAX_CORE_CHEATS
                    );
                    continue;
                }
                if core.cheat_set(slot, true, &code) {
                    state.cheat_slot.store(slot + 1, Ordering::Relaxed);
                } else {
                    log::warn!("cheat_set failed for source index {}", index);
                }
            }
        }
    }
}

fn collect_disc_files(
    dir: &std::path::Path,
    depth: u8,
    visited: &mut std::collections::HashSet<std::path::PathBuf>,
    out: &mut Vec<std::path::PathBuf>,
) {
    if depth == 0 || out.len() >= 32 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 1 {
                let key = path.clone();
                if visited.insert(key) {
                    collect_disc_files(&path, depth - 1, visited, out);
                }
            }
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if matches!(
            ext.to_ascii_lowercase().as_str(),
            "cue" | "chd" | "iso" | "cso"
        ) {
            out.push(path);
        }
    }
}

fn sram_file_path(state: &SharedState) -> Option<PathBuf> {
    let stem = state.loaded_stem.lock().unwrap().clone()?;
    let dir = state.current_save_dir.lock().unwrap().clone();
    Some(dir.join(format!("{}.srm", stem)))
}

fn load_battery_save(core: &crate::LibretroCore, state: &SharedState) {
    let Some(path) = sram_file_path(state) else {
        return;
    };
    if let Ok(bytes) = std::fs::read(&path) {
        if core.restore_save_ram(&bytes) {
            log::info!("Loaded battery save: {}", path.display());
        } else {
            log::warn!("Core has no save RAM for {}", path.display());
        }
    }
    *state.sram_path.lock().unwrap() = Some(path);
    // Treat the current core SRAM as the on-disk baseline. This avoids a
    // pointless rewrite on the first periodic flush.
    *state.sram_last_written.lock().unwrap() = core.save_ram().map(|bytes| bytes.to_vec());
}

fn flush_battery_save(core: &crate::LibretroCore, state: &SharedState) {
    let Some(path) = state.sram_path.lock().unwrap().clone() else {
        return;
    };
    let Some(bytes) = core.save_ram() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("srm.tmp");
    if let Err(e) = std::fs::write(&tmp, bytes) {
        log::warn!("Battery save write {}: {}", tmp.display(), e);
        return;
    }
    if let Err(e) = std::fs::rename(&tmp, &path) {
        log::warn!("Battery save rename {}: {}", path.display(), e);
        let _ = std::fs::remove_file(tmp);
    }
}

fn fallback_disk_images(state: &SharedState) -> Option<Vec<crate::ipc::DiskImage>> {
    let rom = state.rom_path.lock().unwrap().clone()?;
    let ext = rom.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "cue" | "chd" | "iso" | "cso" | "m3u") {
        return None;
    }
    let label = |path: &std::path::Path| {
        path.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned())
    };
    let mut images = vec![crate::ipc::DiskImage {
        label: label(&rom),
        path: rom.to_string_lossy().into_owned(),
    }];

    let mut seen = std::collections::HashSet::new();
    seen.insert(rom.clone());
    let mut others = Vec::new();
    for path in state.disk_files.lock().unwrap().iter() {
        if path.is_file() && seen.insert(path.clone()) {
            others.push(path.clone());
        }
    }

    if others.is_empty() {
        let mut roots = Vec::new();
        if let Some(parent) = rom.parent() {
            roots.push((parent.to_path_buf(), 2));
            if let Some(grandparent) = parent.parent() {
                roots.push((grandparent.to_path_buf(), 2));
            }
        }
        roots.extend(
            state
                .disk_dirs
                .lock()
                .unwrap()
                .iter()
                .cloned()
                .map(|dir| (dir, 2)),
        );
        let mut visited = std::collections::HashSet::new();
        for (root, depth) in roots {
            if visited.insert(root.clone()) {
                collect_disc_files(&root, depth, &mut visited, &mut others);
            }
        }
    }

    others.sort_by_key(|p| p.file_name().map(|n| n.to_owned()));
    for path in others {
        if images.len() >= 4 {
            break;
        }
        if seen.insert(path.clone()) {
            images.push(crate::ipc::DiskImage {
                label: label(&path),
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    if images.len() > 1 {
        Some(images)
    } else {
        None
    }
}

fn m3u_disk_images(state: &SharedState) -> Option<Vec<crate::ipc::DiskImage>> {
    let path = state.rom_path.lock().unwrap().clone()?;
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("m3u"))
        != Some(true)
    {
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let mut images = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let member = std::path::Path::new(line);
        let full = if member.is_absolute() {
            member.to_path_buf()
        } else {
            parent.join(member)
        };
        let label = full
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| line.to_string());
        images.push(crate::ipc::DiskImage {
            label,
            path: full.to_string_lossy().into_owned(),
        });
    }
    if images.is_empty() {
        None
    } else {
        Some(images)
    }
}

fn apply_resume_requests(core: &crate::LibretroCore, state: &SharedState) {
    loop {
        let req = state.pending_resume.lock().unwrap().pop_front();
        let Some(req) = req else {
            break;
        };
        let result = match req.kind {
            crate::shared_state::ResumeKind::Save => {
                crate::worker::save_state::save_resume(core, state, &req.path)
            }
            crate::shared_state::ResumeKind::Load => {
                crate::worker::save_state::load_resume(core, state, &req.path)
            }
        };
        if let Err(e) = result {
            log::warn!("Resume state: {}", e);
        }
    }
}

fn apply_disk_commands(state: &Arc<SharedState>, ipc_out: &Arc<Mutex<BufWriter<io::Stdout>>>) {
    loop {
        let cmd = state.pending_disk.lock().unwrap().pop_front();
        let Some(cmd) = cmd else {
            break;
        };
        let (images, current, error) = {
            let guard = state.disk_control.lock().unwrap();
            let Some(control) = guard.as_ref() else {
                write_msg(
                    &mut *ipc_out.lock().unwrap(),
                    &WorkerMsg::DiskList {
                        images: Vec::new(),
                        current: 0,
                        error: Some("core has no disk-control interface".to_string()),
                    },
                )
                .ok();
                continue;
            };

            let core_list = control.list();
            let core_count = core_list.0.len() as u32;
            if let crate::shared_state::DiskCommand::List { dirs, files } = &cmd {
                *state.disk_dirs.lock().unwrap() = dirs.clone();
                *state.disk_files.lock().unwrap() = files.clone();
            }
            if let crate::shared_state::DiskCommand::SetPath(path) = &cmd {
                {
                    let mut files = state.disk_files.lock().unwrap();
                    if !files.iter().any(|p| p == path) {
                        files.push(path.clone());
                    }
                }
                let list = fallback_disk_images(state).unwrap_or_else(|| core_list.0.clone());
                let index = list
                    .iter()
                    .position(|img| std::path::Path::new(&img.path) == path)
                    .unwrap_or(0) as u32;
                let ok = if index >= core_count {
                    control.replace_or_add(index, &path.to_string_lossy())
                } else {
                    control.set_index(index)
                };
                let (current, error) = if ok {
                    *state.disk_selection.lock().unwrap() = Some(index);
                    (index, None)
                } else {
                    (
                        core_list.1,
                        Some(format!(
                            "cannot open disc {}; core does not support replacing images",
                            path.display()
                        )),
                    )
                };
                let _ = write_msg(
                    &mut *ipc_out.lock().unwrap(),
                    &WorkerMsg::DiskList {
                        images: list,
                        current,
                        error,
                    },
                );
                continue;
            }

            let m3u = m3u_disk_images(state);
            let fallback = fallback_disk_images(state);
            let (list, current) = if let Some(m3u) = m3u {
                (m3u, core_list.1)
            } else if let Some(fallback) = fallback {
                let selected = state
                    .disk_selection
                    .lock()
                    .unwrap()
                    .unwrap_or(0)
                    .min(fallback.len().saturating_sub(1) as u32);
                (fallback, selected)
            } else {
                core_list
            };

            match cmd {
                crate::shared_state::DiskCommand::SetPath(_) => unreachable!(),
                crate::shared_state::DiskCommand::List { .. } => (list, current, None),
                crate::shared_state::DiskCommand::Set(index) => {
                    let needs_replace = index >= core_count;
                    let ok = if needs_replace {
                        list.get(index as usize)
                            .map(|img| control.replace_or_add(index, &img.path))
                            .unwrap_or(false)
                    } else {
                        control.set_index(index)
                    };
                    if ok {
                        *state.disk_selection.lock().unwrap() = Some(index);
                        let selected = state.disk_selection.lock().unwrap().unwrap_or(0);
                        (list, selected, None)
                    } else {
                        (
                            list,
                            current,
                            Some(format!(
                                "cannot select disc {}; core does not support replacing images",
                                index + 1
                            )),
                        )
                    }
                }
            }
        };
        let _ = write_msg(
            &mut *ipc_out.lock().unwrap(),
            &WorkerMsg::DiskList {
                images,
                current,
                error,
            },
        );
    }
}

fn send_error(out: &Arc<Mutex<BufWriter<io::Stdout>>>, msg: &str) {
    let mut w = out.lock().unwrap();
    let _ = write_msg(
        &mut *w,
        &WorkerMsg::Error {
            msg: msg.to_string(),
        },
    );
}

pub(super) fn core_loop(
    state: Arc<SharedState>,
    ipc_out: Arc<Mutex<BufWriter<io::Stdout>>>,
    core_path: PathBuf,
    rewind_cfg: RewindConfig,
) -> io::Result<()> {
    let core = load_core(&core_path).map_err(|e| {
        let msg = format!("load core {}: {}", core_path.display(), e);
        send_error(&ipc_out, &msg);
        io::Error::other(msg)
    })?;
    core.init_callbacks(state.clone());
    let (core_name, core_version) = core.system_info_strings();
    *state.core_name.lock().unwrap() = core_name.clone();
    *state.core_version.lock().unwrap() = core_version.clone();
    log::info!(
        "Core loaded: {} ({} {})",
        core_path.display(),
        core_name,
        core_version
    );

    let need_fullpath = core.need_fullpath();
    log::info!("Core need_fullpath: {}", need_fullpath);

    let mut current_temp: Option<PathBuf> = None;
    let mut last_core_options_version: u64 = u64::MAX;

    loop {
        let current_options_version = state.core_options_version.load(Ordering::Relaxed);
        if current_options_version != last_core_options_version {
            let wire = snapshot_core_options(&state);
            log::info!(
                "Sending CoreOptions to parent: {} categories, {} options (version {})",
                wire.categories.len(),
                wire.options.len(),
                current_options_version
            );
            {
                let mut out = ipc_out.lock().unwrap();
                let _ = write_msg(&mut *out, &WorkerMsg::CoreOptions { data: wire });
            }
            last_core_options_version = current_options_version;
        }

        if state.shutdown_requested.load(Ordering::SeqCst) {
            log::info!("Shutdown: step 1 - unload_game");
            flush_battery_save(&core, &state);
            core.unload_game();
            log::info!("Shutdown: step 2 - temp cleanup");
            if let Some(p) = current_temp.take() {
                app_config::cleanup_temp_rom(&p);
            }
            *state.temp_rom_path.lock().unwrap() = None;
            *state.loaded_rom.lock().unwrap() = None;

            // **Run retro_deinit synchronously before signalling
            // `core_loop_done`.** `retro_deinit` fires when `core`
            // drops (via `LibretroCore::Drop`). Without this
            // explicit drop, `core` would drop after `core_loop`
            // returns, racing with the worker main thread's
            // `process::exit(0)`. gliden64's FrameBuffer destructor
            // calls GL functions that must not run concurrently with
            // process teardown. This has been a shutdown crash with
            // mupen64plus-next since long before HW render existed.
            log::info!("Shutdown: step 3 - retro_deinit");
            drop(core);
            log::info!("Shutdown: step 4 - retro_deinit complete");

            state.core_loop_done.store(true, Ordering::SeqCst);
            log::info!("Shutdown: step 5 - signalled core_loop_done");
            return Ok(());
        }

        if !state.running.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }

        let path_opt = state.rom_path.lock().unwrap().take();
        let Some(path) = path_opt else {
            std::thread::sleep(Duration::from_millis(16));
            continue;
        };
        let pending_multi = state.pending_multi_extract.lock().unwrap().take();

        flush_battery_save(&core, &state);
        core.unload_game();
        state.resume_mute.store(false, Ordering::SeqCst);
        *state.loaded_rom.lock().unwrap() = None;
        if let Some(p) = current_temp.take() {
            app_config::cleanup_temp_rom(&p);
        }
        *state.temp_rom_path.lock().unwrap() = None;

        let is_standalone = state.standalone_pending.swap(false, Ordering::SeqCst);

        if is_standalone {
            let core_stem = state
                .loaded_stem
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| "standalone".to_string());
            log::info!("Loading standalone core: {}", core_stem);
            if !core.load_game_standalone() {
                send_error(&ipc_out, "load_game(NULL) failed");
                state.running.store(false, Ordering::SeqCst);
                continue;
            }
            current_temp = None;
            *state.temp_rom_path.lock().unwrap() = None;
            *state.loaded_rom.lock().unwrap() = None;
        } else if let Some(plan) = pending_multi {
            #[allow(clippy::unnecessary_debug_formatting)]
            let Some(path_str) = path.to_str() else {
                send_error(
                    &ipc_out,
                    &format!("non-UTF-8 ROM path rejected: {:?}", path),
                );
                state.running.store(false, Ordering::SeqCst);
                continue;
            };

            let Some((path_for_core, temp_dir)) =
                prepare_multi_file_load(Path::new(path_str), &plan, &ipc_out)
            else {
                state.running.store(false, Ordering::SeqCst);
                continue;
            };

            log::info!(
                "Loading ROM (multi-file): {} (primary {}, {} members total)",
                path.display(),
                plan.primary,
                plan.members.len()
            );

            if !core.load_game(&path_for_core, None) {
                app_config::cleanup_temp_rom(&temp_dir);
                send_error(&ipc_out, "load_game failed (multi-file archive)");
                state.running.store(false, Ordering::SeqCst);
                continue;
            }

            *state.temp_rom_path.lock().unwrap() = Some(temp_dir.clone());
            current_temp = Some(temp_dir);
            *state.loaded_rom.lock().unwrap() = Some(path.clone());
        } else {
            #[allow(clippy::unnecessary_debug_formatting)]
            let Some(path_str) = path.to_str() else {
                send_error(
                    &ipc_out,
                    &format!("non-UTF-8 ROM path rejected: {:?}", path),
                );
                state.running.store(false, Ordering::SeqCst);
                continue;
            };

            let rom_bytes = match app_config::read_rom_bytes(path_str) {
                Ok(b) => b,
                Err(e) => {
                    send_error(&ipc_out, &format!("read ROM {}: {}", path.display(), e));
                    state.running.store(false, Ordering::SeqCst);
                    continue;
                }
            };

            let from_archive = path_str.contains('|');
            let (path_for_core, new_temp) = if need_fullpath && from_archive {
                let entry_name = path_str.split_once('|').map(|(_, e)| e).unwrap_or("rom");
                match app_config::write_bytes_to_temp(entry_name, &rom_bytes) {
                    Ok(p) => {
                        log::info!(
                            "Core needs a real path; extracted archive entry to {}",
                            p.display()
                        );
                        *state.temp_rom_path.lock().unwrap() = Some(p.clone());
                        (p.to_string_lossy().into_owned(), Some(p))
                    }
                    Err(e) => {
                        send_error(
                            &ipc_out,
                            &format!("write temp file for {}: {}", path.display(), e),
                        );
                        state.running.store(false, Ordering::SeqCst);
                        continue;
                    }
                }
            } else {
                (path_str.to_string(), None)
            };

            log::info!(
                "Loading ROM: {} ({} bytes, need_fullpath={}{})",
                path.display(),
                rom_bytes.len(),
                need_fullpath,
                if from_archive { ", from archive" } else { "" },
            );

            let load_data = if need_fullpath { None } else { Some(rom_bytes) };
            if !core.load_game(&path_for_core, load_data) {
                if let Some(p) = new_temp {
                    app_config::cleanup_temp_rom(&p);
                }
                *state.temp_rom_path.lock().unwrap() = None;
                send_error(&ipc_out, "load_game failed");
                state.running.store(false, Ordering::SeqCst);
                continue;
            }

            *state.loaded_rom.lock().unwrap() = Some(path.clone());
            current_temp = new_temp;
        }

        load_battery_save(&core, &state);

        // A new game/content invalidates the previous game's screenshot.
        *state.screenshot.lock().unwrap() = None;
        state.frame_counter.store(0, Ordering::Relaxed);
        state.screenshot_request.store(false, Ordering::Relaxed);

        // Cheats are applied after the core has run for a short startup
        // grace period. Applying them on the first frame is still too
        // early for some cores, which have not finished initializing
        // game memory yet. Do not apply them here.

        let cheats_ready_at = Instant::now() + Duration::from_secs(2);
        let av = core.get_system_av_info();

        state
            .base_width
            .store(av.geometry.base_width, Ordering::Relaxed);
        state
            .base_height
            .store(av.geometry.base_height, Ordering::Relaxed);
        state
            .max_width
            .store(av.geometry.max_width, Ordering::Relaxed);
        state
            .max_height
            .store(av.geometry.max_height, Ordering::Relaxed);
        state
            .aspect_ratio_bits
            .store(av.geometry.aspect_ratio.to_bits(), Ordering::Relaxed);
        state
            .game_fps_bits
            .store(av.timing.fps.to_bits(), Ordering::Relaxed);
        state
            .game_sample_rate_bits
            .store(av.timing.sample_rate.to_bits(), Ordering::Relaxed);

        if state.fire_hw_context_reset() {
            log::info!("HW context_reset returned (deferred)");
        } else {
            log::debug!("No deferred HW context_reset (SW-rendered core, or non-Linux)");
        }

        if let Ok(guard) = state.audio.lock() {
            if let Some(audio) = guard.as_ref() {
                audio.sink.set_source_rate(av.timing.sample_rate);
            }
        }

        {
            let mut out = ipc_out.lock().unwrap();
            let _ = write_msg(
                &mut *out,
                &WorkerMsg::GameLoaded {
                    fps: av.timing.fps,
                    sample_rate: av.timing.sample_rate,
                    base_width: av.geometry.base_width,
                    base_height: av.geometry.base_height,
                    aspect_ratio: av.geometry.aspect_ratio,
                },
            );
        }

        log::info!(
            "Game loaded: {} @ {:.2} fps, {:.0} Hz",
            path.display(),
            av.timing.fps,
            av.timing.sample_rate
        );

        let rewind_enabled = app_config::CoreInfo::lookup_path(&core_path)
            .map(|i| i.recommended.rewind_enabled)
            .unwrap_or(false);
        let mut rewind = if rewind_enabled {
            let target_frames = state.rewind_frames_target.load(Ordering::Relaxed) as usize;
            let target_gran = state.rewind_granularity_target.load(Ordering::Relaxed);
            let mut rb = RewindBuffer::new(rewind_cfg.buffer_bytes, target_frames);
            rb.set_granularity(target_gran);
            state
                .rewind_granularity
                .store(target_gran, Ordering::Relaxed);
            log::info!(
                "Rewind: {} frames, {} granularity, {} MB cap",
                target_frames,
                target_gran,
                rewind_cfg.buffer_bytes / 1_048_576
            );
            Some(rb)
        } else {
            log::info!("Rewind: disabled for this core");
            state.rewind_granularity.store(0, Ordering::Relaxed);
            None
        };

        let initial_speed = f32::from_bits(state.speed_bits.load(Ordering::Relaxed));
        if let Ok(guard) = state.audio.lock() {
            if let Some(audio) = guard.as_ref() {
                audio.sink.set_tempo(initial_speed);
            }
        }

        let mut last_fps = av.timing.fps.max(1.0);
        let mut last_sample_rate = av.timing.sample_rate;
        let mut last_bw = av.geometry.base_width;
        let mut last_bh = av.geometry.base_height;
        let mut last_ar_bits = av.geometry.aspect_ratio.to_bits();

        let mut rewind_prev = false;
        let mut last_tempo = initial_speed;
        let mut rewind_raw: Vec<u8> = Vec::new();
        let mut last_sram_flush = Instant::now();
        let mut audio_started = false;

        while state.running.load(Ordering::SeqCst) {
            if state.shutdown_requested.load(Ordering::SeqCst) {
                break;
            }
            if state.rom_path.lock().unwrap().is_some() {
                break;
            }

            if let Some(buf) = rewind.as_mut() {
                let target_frames = state.rewind_frames_target.load(Ordering::Relaxed) as usize;
                if buf.max_entries() != target_frames {
                    buf.set_max_entries(target_frames);
                }
                let target_gran = state.rewind_granularity_target.load(Ordering::Relaxed);
                if buf.granularity() != target_gran {
                    buf.clear();
                    buf.set_granularity(target_gran);
                    state
                        .rewind_granularity
                        .store(target_gran, Ordering::Relaxed);
                }
            }

            let rewind_now = state.rewind_active.load(Ordering::SeqCst);
            if rewind_prev && !rewind_now {
                if let Some(buf) = rewind.as_mut() {
                    buf.clear();
                }
                log::debug!("Rewind buffer cleared after release");
            }
            rewind_prev = rewind_now;

            if rewind_now {
                if (last_tempo - 1.0).abs() > 0.001 {
                    if let Ok(guard) = state.audio.lock() {
                        if let Some(audio) = guard.as_ref() {
                            audio.sink.set_tempo(1.0);
                        }
                    }
                    last_tempo = 1.0;
                }

                if let Some(buf) = rewind.as_mut() {
                    if buf.due() {
                        if let Some(state_bytes) = buf.pop_decompressed() {
                            if core.unserialize(&state_bytes) {
                                if let Ok(mut a) = state.rewind_audio_accum.lock() {
                                    a.clear();
                                }
                                core.run();
                                if !state.audio_effects_muted.load(Ordering::Relaxed) {
                                    let samples = state
                                        .rewind_audio_accum
                                        .lock()
                                        .map(|mut a| std::mem::take(&mut *a))
                                        .unwrap_or_default();
                                    if let Ok(guard) = state.audio.lock() {
                                        if let Some(audio) = guard.as_ref() {
                                            audio.sink.push_samples_reversed(&samples);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(16));
                continue;
            }

            let pending_save = state.pending_saves.lock().unwrap().pop_front();
            if let Some(req) = pending_save {
                execute_save_or_load(&core, &state, &ipc_out, req);
            }

            if state.reset_requested.swap(false, Ordering::SeqCst) {
                state.paused.store(false, Ordering::SeqCst);
                core.reset();
            }
            apply_resume_requests(&core, &state);
            apply_disk_commands(&state, &ipc_out);

            if state.paused.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(16));
                continue;
            }

            let start = Instant::now();
            core.run();
            if !audio_started {
                audio_started = true;
                if let Ok(guard) = state.audio.lock() {
                    if let Some(audio) = guard.as_ref() {
                        audio
                            .sink
                            .set_muted(state.resume_mute.load(Ordering::SeqCst));
                    }
                }
            }
            if last_sram_flush.elapsed() >= Duration::from_secs(30) {
                flush_battery_save(&core, &state);
                last_sram_flush = Instant::now();
            }

            // Wait for the core to finish startup before touching game
            // memory. Applying a code before initialization can corrupt
            // state and produce a red screen in some cores.
            if Instant::now() >= cheats_ready_at {
                apply_queued_cheats(&core, &state);
            }

            let current_fps = f64::from_bits(state.game_fps_bits.load(Ordering::Relaxed)).max(1.0);
            let current_sr = f64::from_bits(state.game_sample_rate_bits.load(Ordering::Relaxed));
            let current_bw = state.base_width.load(Ordering::Relaxed);
            let current_bh = state.base_height.load(Ordering::Relaxed);
            let current_ar_bits = state.aspect_ratio_bits.load(Ordering::Relaxed);

            #[allow(clippy::float_cmp)]
            if current_fps != last_fps
                || current_sr != last_sample_rate
                || current_bw != last_bw
                || current_bh != last_bh
                || current_ar_bits != last_ar_bits
            {
                if (current_sr - last_sample_rate).abs() > 0.1 {
                    if let Ok(guard) = state.audio.lock() {
                        if let Some(audio) = guard.as_ref() {
                            audio.sink.set_source_rate(current_sr);
                        }
                    }
                }
                {
                    let mut out = ipc_out.lock().unwrap();
                    let _ = write_msg(
                        &mut *out,
                        &WorkerMsg::AvInfoChanged {
                            fps: current_fps,
                            sample_rate: current_sr,
                            base_width: current_bw,
                            base_height: current_bh,
                            aspect_ratio: f32::from_bits(current_ar_bits),
                        },
                    );
                }
                log::info!(
                    "AV info changed: {}x{} @ {:.2}fps, {:.0}Hz, aspect {:.3}",
                    current_bw,
                    current_bh,
                    current_fps,
                    current_sr,
                    f32::from_bits(current_ar_bits)
                );
                last_fps = current_fps;
                last_sample_rate = current_sr;
                last_bw = current_bw;
                last_bh = current_bh;
                last_ar_bits = current_ar_bits;
            }

            if !state.fast_forward.load(Ordering::Relaxed) {
                if let Some(buf) = rewind.as_mut() {
                    if buf.due() {
                        let size = core.serialize_size();
                        if size > 0 && size <= MAX_SERIALIZE_SIZE {
                            rewind_raw.resize(size, 0);
                            if core.serialize(&mut rewind_raw) {
                                if let Some(compressed) = rewind::compress_state(&rewind_raw) {
                                    buf.push_compressed(compressed, size);
                                }
                                state.rewind_state_bytes.store(size, Ordering::Relaxed);
                                let history = buf.len() as f32 * buf.granularity() as f32
                                    / current_fps as f32;
                                state
                                    .rewind_history_secs_bits
                                    .store(history.to_bits(), Ordering::Relaxed);
                                state
                                    .rewind_buffer_full
                                    .store(!buf.is_empty(), Ordering::Relaxed);
                            }
                        }
                    }
                }
            }

            let speed = f32::from_bits(state.speed_bits.load(Ordering::Relaxed));
            let ff_now = state.fast_forward.load(Ordering::Relaxed);
            let ff_ratio = if ff_now {
                f32::from_bits(state.ff_ratio_bits.load(Ordering::Relaxed))
            } else {
                1.0
            };
            let effective_mult = speed * ff_ratio;

            if (effective_mult - last_tempo).abs() > 0.001 {
                if let Ok(guard) = state.audio.lock() {
                    if let Some(audio) = guard.as_ref() {
                        audio.sink.set_tempo(effective_mult);
                    }
                }
                last_tempo = effective_mult;
            }

            let target_duration =
                Duration::from_secs_f64((1.0 / current_fps) / effective_mult as f64);
            let elapsed = start.elapsed();
            if elapsed < target_duration {
                std::thread::sleep(target_duration.saturating_sub(elapsed));
            }
        }

        if let Ok(guard) = state.audio.lock() {
            if let Some(audio) = guard.as_ref() {
                audio.sink.set_tempo(1.0);
            }
        }
        state.rewind_active.store(false, Ordering::SeqCst);
        state.fast_forward.store(false, Ordering::Relaxed);
        state.rewind_granularity.store(0, Ordering::Relaxed);
        state.rewind_buffer_full.store(false, Ordering::Relaxed);
        if let Ok(mut a) = state.rewind_audio_accum.lock() {
            a.clear();
        }

        core.unload_game();
        *state.loaded_rom.lock().unwrap() = None;
        if let Some(p) = current_temp.take() {
            app_config::cleanup_temp_rom(&p);
        }
        *state.temp_rom_path.lock().unwrap() = None;
        {
            let mut out = ipc_out.lock().unwrap();
            let _ = write_msg(&mut *out, &WorkerMsg::Stopped);
        }
        log::info!("Game unloaded");
    }
}
