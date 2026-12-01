//! Per-ROM load and unload, including runtime core dispatch.

mod resolve;

use super::lifecycle::RespawnMode;
use super::SessionRegistry;
use crate::session::PendingRomLoad;
use crate::types::AppState;
use retro_core::ipc::{write_msg, CheatCode, ControlMsg, MultiExtract, ParentMsg};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

impl SessionRegistry {
    pub fn load_rom(
        &self,
        id: u64,
        path: PathBuf,
        core_options: Vec<(String, String)>,
        console: Option<String>,
        multi_extract: Option<MultiExtract>,
        cheats: Vec<CheatCode>,
    ) {
        let (current_core, was_running, was_ever_loaded) = {
            let handles = self.handles.lock().unwrap();
            let Some(h) = handles.get(&id) else {
                return;
            };
            let core = h.view.core_path.lock().unwrap().clone();
            let running = h.view.shared_state.running.load(Ordering::SeqCst);
            let ever = h.was_ever_loaded.load(Ordering::SeqCst);
            (core, running, ever)
        };

        let Some(target_core) = self.resolve_core_for_rom(&path, console.as_deref(), &current_core)
        else {
            return;
        };

        // Respawn when a game is currently running, when this worker
        // has ever loaded a game (a second `retro_load_game` in the
        // same process crashes Kronos and gliden64), or when the core
        // needs to change. `close_rom` clears `was_running` but does
        // not reset the worker's GL context or core state, so
        // `was_ever_loaded` is the signal that catches "close game,
        // load another".
        if was_running || was_ever_loaded || target_core != current_core {
            log::info!(
                "Session {}: respawning worker for new load \
                 (was_running={}, was_ever_loaded={}, core_changed={})",
                id,
                was_running,
                was_ever_loaded,
                target_core != current_core
            );
            self.respawn_internal(id, target_core, RespawnMode::Fresh);
        }

        let handle = self.handles.lock().unwrap().get(&id).cloned();
        if let Some(h) = handle {
            h.was_ever_loaded.store(true, Ordering::SeqCst);
            h.view.game_loaded.store(false, Ordering::SeqCst);
            *h.view.shared_state.video_frame.lock().unwrap() = None;
            h.view.resume_saved_frame.store(u32::MAX, Ordering::SeqCst);
            *h.view.disk_list.lock().unwrap() = crate::types::DiskListState::Loading;

            *h.view.last_rom.lock().unwrap() = Some(path.clone());
            *h.view.last_standalone_stem.lock().unwrap() = None;
            *h.view.last_load_console.lock().unwrap() = console.clone();
            *h.view.last_multi_extract.lock().unwrap() = multi_extract.clone();
            *h.view.last_cheats.lock().unwrap() = cheats.clone();
            *h.view.last_core_options.lock().unwrap() = core_options.clone();
            *h.pending_rom.lock().unwrap() = Some(PendingRomLoad {
                path: path.clone(),
                core_options,
                console,
                multi_extract,
                cheats,
            });
            *h.view.title.lock().unwrap() = app_config::display_name(&path);
            *h.view.app_state.lock().unwrap() = AppState::RunningGame;

            h.view.osd_open.store(false, Ordering::SeqCst);
            h.view
                .shared_state
                .user_paused
                .store(false, Ordering::SeqCst);
            h.view
                .shared_state
                .resume_paused
                .store(false, Ordering::SeqCst);
            h.view
                .shared_state
                .focus_paused
                .store(false, Ordering::SeqCst);
            h.view
                .shared_state
                .resume_mute
                .store(false, Ordering::SeqCst);
            h.view.shared_state.paused.store(false, Ordering::SeqCst);
            h.view.shared_state.running.store(true, Ordering::SeqCst);
        }
    }

    pub fn load_standalone(&self, id: u64, core_stem: String) {
        if !self.is_core_enabled(&core_stem) {
            log::warn!(
                "LoadStandalone: core {:?} is disabled in Core Management; refusing",
                core_stem
            );
            return;
        }

        let (current_core, was_running, was_ever_loaded) = {
            let handles = self.handles.lock().unwrap();
            let Some(h) = handles.get(&id) else {
                return;
            };
            let core = h.view.core_path.lock().unwrap().clone();
            let running = h.view.shared_state.running.load(Ordering::SeqCst);
            let ever = h.was_ever_loaded.load(Ordering::SeqCst);
            (core, running, ever)
        };

        let Some(target_core) = self.available_cores.get(&core_stem).cloned() else {
            log::warn!(
                "LoadStandalone: core {:?} not in available_cores",
                core_stem
            );
            return;
        };

        // Same policy as `load_rom`: respawn on every second load.
        if was_running || was_ever_loaded || target_core != current_core {
            log::info!(
                "Session {}: respawning worker for standalone load \
                 (was_running={}, was_ever_loaded={}, core_changed={})",
                id,
                was_running,
                was_ever_loaded,
                target_core != current_core
            );
            self.respawn_internal(id, target_core, RespawnMode::Fresh);
        }

        let handle = self.handles.lock().unwrap().get(&id).cloned();
        if let Some(h) = handle {
            h.was_ever_loaded.store(true, Ordering::SeqCst);
            h.view.game_loaded.store(false, Ordering::SeqCst);
            *h.view.shared_state.video_frame.lock().unwrap() = None;
            h.view.resume_saved_frame.store(u32::MAX, Ordering::SeqCst);
            *h.view.disk_list.lock().unwrap() = crate::types::DiskListState::Loading;

            *h.view.last_rom.lock().unwrap() = None;
            *h.view.last_standalone_stem.lock().unwrap() = Some(core_stem.clone());
            *h.view.last_load_console.lock().unwrap() = None;
            *h.view.last_multi_extract.lock().unwrap() = None;
            *h.view.last_cheats.lock().unwrap() = Vec::new();
            *h.pending_rom.lock().unwrap() = None;
            *h.view.title.lock().unwrap() = app_config::CoreInfo::lookup(&core_stem)
                .map(|i| i.display_name.to_string())
                .unwrap_or_else(|| core_stem.clone());
            *h.view.app_state.lock().unwrap() = AppState::RunningGame;

            h.view.osd_open.store(false, Ordering::SeqCst);
            h.view
                .shared_state
                .user_paused
                .store(false, Ordering::SeqCst);
            h.view.shared_state.paused.store(false, Ordering::SeqCst);
            h.view.shared_state.running.store(true, Ordering::SeqCst);

            if let Some(w) = h.worker.lock().unwrap().as_mut() {
                let _ = write_msg(
                    &mut *w.stdin.lock().unwrap(),
                    &ParentMsg::control(ControlMsg::LoadStandalone { core_stem }),
                );
            }
        }
    }

    pub fn close_rom(&self, id: u64) {
        let handle = self.handles.lock().unwrap().get(&id).cloned();
        if let Some(h) = handle {
            *h.pending_rom.lock().unwrap() = None;
            if let Some(w) = h.worker.lock().unwrap().as_mut() {
                let _ = write_msg(
                    &mut *w.stdin.lock().unwrap(),
                    &ParentMsg::control(ControlMsg::SetPaused { paused: true }),
                );
            }

            h.view.shared_state.running.store(false, Ordering::SeqCst);
            h.view.shared_state.paused.store(true, Ordering::SeqCst);
            h.view
                .shared_state
                .resume_paused
                .store(false, Ordering::SeqCst);
            h.view
                .shared_state
                .focus_paused
                .store(false, Ordering::SeqCst);
            h.view
                .shared_state
                .resume_mute
                .store(false, Ordering::SeqCst);
            *h.view.pending_resume.lock().unwrap() = None;
            *h.view.resume_state.lock().unwrap() = None;
            h.view.resume_saved_frame.store(u32::MAX, Ordering::SeqCst);
            h.view.resume_applied.store(true, Ordering::SeqCst);
            h.view.osd_open.store(false, Ordering::SeqCst);
            h.view
                .shared_state
                .user_paused
                .store(false, Ordering::SeqCst);
            *h.view.shared_state.crashed.lock().unwrap() = None;

            *h.view.app_state.lock().unwrap() = AppState::Library;
            *h.view.shared_state.video_frame.lock().unwrap() = None;
            *h.view.disk_list.lock().unwrap() = crate::types::DiskListState::Loading;
            *h.view.last_rom.lock().unwrap() = None;
            *h.view.last_standalone_stem.lock().unwrap() = None;
            *h.view.last_load_console.lock().unwrap() = None;
            *h.view.last_multi_extract.lock().unwrap() = None;
            *h.view.last_cheats.lock().unwrap() = Vec::new();
        }
    }
}
