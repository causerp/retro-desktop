//! Worker process creation, destruction, and restart.

use super::SessionRegistry;
use crate::session::SessionView;
use crate::session::{PendingRomLoad, SessionHandle};
use retro_core::ipc::{write_msg, CheatCode, ControlMsg, ParentMsg};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub(super) enum RespawnMode {
    RestartState { core_options: Vec<(String, String)> },
    Fresh,
}

impl SessionRegistry {
    fn resolve_spawn_core(&self) -> Option<PathBuf> {
        if let Some(p) = &self.default_core_path {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if self.is_core_enabled(stem) {
                return Some(p.clone());
            }
        }
        let mut stems: Vec<&String> = self
            .available_cores
            .keys()
            .filter(|s| self.is_core_enabled(s))
            .collect();
        stems.sort();
        let stem = stems.first()?;
        self.available_cores.get(*stem).cloned()
    }

    pub fn spawn(&self) -> Option<Arc<SessionView>> {
        let core_path = self.resolve_spawn_core()?;

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let state = self.new_shared_state(&core_path);
        let (input_wake_tx, input_wake_rx) = mpsc::channel::<()>();
        let view = Arc::new(SessionView::new(
            id,
            state,
            input_wake_tx,
            core_path.clone(),
        ));

        let worker = self.spawn_worker_process(&core_path);
        let handle = Arc::new(SessionHandle {
            view: view.clone(),
            worker: Mutex::new(Some(worker)),
            pending_rom: Mutex::new(None),
            stop: Arc::new(AtomicBool::new(false)),
            was_ever_loaded: AtomicBool::new(false),
        });
        self.handles.lock().unwrap().insert(id, handle.clone());
        self.views.lock().unwrap().push(view.clone());

        self.start_threads(handle, input_wake_rx);
        self.switch_to(id);

        Some(view)
    }

    pub fn restart(&self, id: u64, core_options: Vec<(String, String)>) {
        let current_core = {
            let views = self.views.lock().unwrap();
            let Some(view) = views.iter().find(|v| v.id == id) else {
                return;
            };
            let core = view.core_path.lock().unwrap().clone();
            core
        };
        self.respawn_internal(id, current_core, RespawnMode::RestartState { core_options });
    }

    pub(super) fn respawn_internal(&self, id: u64, new_core_path: PathBuf, mode: RespawnMode) {
        let old = self.handles.lock().unwrap().remove(&id);
        let Some(old_handle) = old else {
            return;
        };
        old_handle.stop.store(true, Ordering::SeqCst);

        if let Some(w) = old_handle.worker.lock().unwrap().as_mut() {
            let _ = write_msg(
                &mut *w.stdin.lock().unwrap(),
                &ParentMsg::control(ControlMsg::Shutdown),
            );
            let deadline = std::time::Instant::now() + Duration::from_millis(2500);
            loop {
                if let Ok(Some(_)) = w.child.try_wait() {
                    break;
                }
                if std::time::Instant::now() > deadline {
                    let _ = w.child.kill();
                    let _ = w.child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        let old_view = old_handle.view.clone();
        drop(old_handle);

        let (
            preserved_title,
            preserved_rom_and_options,
            preserved_console,
            preserved_multi_extract,
            preserved_cheats,
            preserved_standalone_stem,
            preserved_app_state,
            preserved_osd_open,
            preserved_osd,
        ) = match mode {
            RespawnMode::RestartState { core_options } => {
                let title = old_view.title.lock().unwrap().clone();
                let rom = old_view.last_rom.lock().unwrap().clone();
                let console = old_view.last_load_console.lock().unwrap().clone();
                let multi = old_view.last_multi_extract.lock().unwrap().clone();
                let cheats: Vec<CheatCode> = old_view.last_cheats.lock().unwrap().clone();
                let standalone = old_view.last_standalone_stem.lock().unwrap().clone();
                let rom_and_options = rom.map(|r| (r, core_options));
                let aps = *old_view.app_state.lock().unwrap();
                let osd_open = old_view.osd_open.load(Ordering::SeqCst);
                let page_and_focus = {
                    let g = old_view.osd.lock().unwrap();
                    (g.page, g.focus)
                };
                (
                    Some(title),
                    rom_and_options,
                    console,
                    multi,
                    cheats,
                    standalone,
                    Some(aps),
                    osd_open,
                    Some(page_and_focus),
                )
            }
            RespawnMode::Fresh => (None, None, None, None, Vec::new(), None, None, false, None),
        };
        let preserved_library = old_view.library.lock().unwrap().clone();

        *old_view.shared_state.crashed.lock().unwrap() = None;
        *old_view.shared_state.audio.lock().unwrap() = None;
        old_view.shared_state.running.store(false, Ordering::SeqCst);
        old_view
            .shared_state
            .user_paused
            .store(false, Ordering::SeqCst);
        old_view
            .shared_state
            .paused
            .store(preserved_osd_open, Ordering::SeqCst);
        old_view
            .shared_state
            .active
            .store(self.active.load(Ordering::Relaxed) == id, Ordering::SeqCst);
        let new_needs_mouse = app_config::CoreInfo::lookup_path(&new_core_path)
            .map(|info| info.needs_mouse)
            .unwrap_or(false);
        old_view
            .shared_state
            .needs_mouse
            .store(new_needs_mouse, Ordering::SeqCst);
        *old_view.shared_state.keyboard_cb.lock().unwrap() = None;

        let (input_wake_tx, input_wake_rx) = mpsc::channel::<()>();
        let new_view = Arc::new(SessionView::new(
            id,
            old_view.shared_state.clone(),
            input_wake_tx,
            new_core_path.clone(),
        ));
        if let Some(t) = preserved_title {
            *new_view.title.lock().unwrap() = t;
        }
        if let Some((rom, _)) = &preserved_rom_and_options {
            *new_view.last_rom.lock().unwrap() = Some(rom.clone());
        }
        *new_view.last_load_console.lock().unwrap() = preserved_console;
        *new_view.last_multi_extract.lock().unwrap() = preserved_multi_extract;
        *new_view.last_cheats.lock().unwrap() = preserved_cheats.clone();
        if preserved_standalone_stem.is_some() {
            *new_view.last_standalone_stem.lock().unwrap() = preserved_standalone_stem;
        }
        if let Some(aps) = preserved_app_state {
            *new_view.app_state.lock().unwrap() = aps;
        }
        new_view
            .osd_open
            .store(preserved_osd_open, Ordering::SeqCst);
        if let Some((page, focus)) = preserved_osd {
            let mut g = new_view.osd.lock().unwrap();
            g.page = page;
            g.focus = focus;
        }
        *new_view.library.lock().unwrap() = preserved_library;
        *new_view.resume_state.lock().unwrap() = old_view.resume_state.lock().unwrap().clone();
        *new_view.pending_resume.lock().unwrap() = old_view.pending_resume.lock().unwrap().clone();
        *new_view.last_core_options.lock().unwrap() =
            old_view.last_core_options.lock().unwrap().clone();
        new_view.resume_applied.store(
            old_view.resume_applied.load(Ordering::SeqCst),
            Ordering::SeqCst,
        );

        {
            let mut views = self.views.lock().unwrap();
            if let Some(slot) = views.iter_mut().find(|v| v.id == id) {
                *slot = new_view.clone();
            }
        }

        let pending_rom = preserved_rom_and_options
            .as_ref()
            .map(|(rom, core_options)| PendingRomLoad {
                path: rom.clone(),
                core_options: core_options.clone(),
                console: new_view.last_load_console.lock().unwrap().clone(),
                multi_extract: new_view.last_multi_extract.lock().unwrap().clone(),
                cheats: preserved_cheats,
            });

        let worker = self.spawn_worker_process(&new_core_path);
        let handle = Arc::new(SessionHandle {
            view: new_view,
            worker: Mutex::new(Some(worker)),
            pending_rom: Mutex::new(pending_rom),
            stop: Arc::new(AtomicBool::new(false)),
            // Fresh worker; `load_rom` / `load_standalone` will set
            // this to `true` when they queue the pending load.
            was_ever_loaded: AtomicBool::new(false),
        });
        self.handles.lock().unwrap().insert(id, handle.clone());
        self.start_threads(handle, input_wake_rx);
    }

    pub fn close(&self, id: u64) {
        let handle = self.handles.lock().unwrap().remove(&id);
        if let Some(h) = handle {
            h.stop.store(true, Ordering::SeqCst);
            if let Some(w) = h.worker.lock().unwrap().as_mut() {
                let _ = write_msg(
                    &mut *w.stdin.lock().unwrap(),
                    &ParentMsg::control(ControlMsg::Shutdown),
                );
                let mut reaped = false;
                for _ in 0..125 {
                    if let Ok(Some(_)) = w.child.try_wait() {
                        reaped = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                if !reaped {
                    let _ = w.child.kill();
                    let _ = w.child.wait();
                }
            }
        }

        let was_active = self.active.load(Ordering::Relaxed) == id;

        let next_active_id = {
            let mut views = self.views.lock().unwrap();
            let closed_idx = views.iter().position(|v| v.id == id);
            views.retain(|v| v.id != id);
            match closed_idx {
                Some(idx) if idx < views.len() => views.get(idx).map(|v| v.id),
                Some(idx) if idx > 0 => views.get(idx - 1).map(|v| v.id),
                Some(_) => None,
                None => views.first().map(|v| v.id),
            }
        };

        if was_active {
            if let Some(next_id) = next_active_id {
                self.switch_to(next_id);
            } else {
                self.active.store(0, Ordering::Relaxed);
                let _ = self.spawn();
            }
        }
    }

    pub fn shutdown_all(&self) {
        let snapshot: Vec<Arc<SessionHandle>> =
            self.handles.lock().unwrap().values().cloned().collect();

        for handle in &snapshot {
            if let Some(w) = handle.worker.lock().unwrap().as_mut() {
                let _ = write_msg(
                    &mut *w.stdin.lock().unwrap(),
                    &ParentMsg::control(ControlMsg::Shutdown),
                );
            }
        }
        // 5000ms per child: enough for `retro_deinit` on gliden64 to
        // complete without the parent killing the child mid-teardown.
        for handle in &snapshot {
            if let Some(w) = handle.worker.lock().unwrap().as_mut() {
                let deadline = std::time::Instant::now() + Duration::from_millis(5000);
                loop {
                    if let Ok(Some(_)) = w.child.try_wait() {
                        break;
                    }
                    if std::time::Instant::now() > deadline {
                        log::warn!("shutdown_all: child did not exit within 5000ms; killing");
                        let _ = w.child.kill();
                        let _ = w.child.wait();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }
}
