//! Session control dispatch: one generic path for worker mutations,
//! plus the few commands that also update parent-side session state.

use super::SessionRegistry;
use retro_core::ipc::ControlMsg;
use std::sync::atomic::Ordering;

impl SessionRegistry {
    /// Apply the persistent spawn defaults, then forward the message to
    /// the live worker. `id == 0` updates spawn defaults only.
    pub(crate) fn receive_control(&self, id: u64, msg: ControlMsg) {
        self.worker.lock().unwrap().apply_control(&msg);
        if id == 0 {
            return;
        }
        let handle = self.handles.lock().unwrap().get(&id).cloned();
        if let Some(h) = handle {
            h.send_control(msg);
        }
    }

    pub(crate) fn set_paused(&self, id: u64, paused: bool) {
        let handle = self.handles.lock().unwrap().get(&id).cloned();
        if let Some(h) = handle {
            if !paused {
                h.view.osd_open.store(false, Ordering::SeqCst);
            }
            h.view
                .shared_state
                .user_paused
                .store(paused, Ordering::SeqCst);
            h.view.shared_state.paused.store(paused, Ordering::SeqCst);
            if !paused {
                h.view
                    .shared_state
                    .resume_paused
                    .store(false, Ordering::SeqCst);
                h.view
                    .shared_state
                    .focus_paused
                    .store(false, Ordering::SeqCst);
            }
            h.send_control(ControlMsg::SetPaused { paused });
        }
    }

    pub(crate) fn set_paused_internal(&self, id: u64, paused: bool) {
        let handle = self.handles.lock().unwrap().get(&id).cloned();
        if let Some(h) = handle {
            h.view.osd_open.store(paused, Ordering::SeqCst);
            let user_paused = h.view.shared_state.user_paused.load(Ordering::SeqCst);
            let effective_paused = paused || user_paused;
            h.view
                .shared_state
                .paused
                .store(effective_paused, Ordering::SeqCst);
            h.send_control(ControlMsg::SetPaused {
                paused: effective_paused,
            });
        }
    }

    pub(crate) fn set_cheat(&self, id: u64, cheat: retro_core::CheatCode) {
        let handle = self.handles.lock().unwrap().get(&id).cloned();
        if let Some(h) = handle {
            {
                let mut cheats = h.view.last_cheats.lock().unwrap();
                if cheat.enabled {
                    if let Some(existing) = cheats
                        .iter_mut()
                        .find(|c| c.index == cheat.index && c.code == cheat.code)
                    {
                        *existing = cheat.clone();
                    } else {
                        cheats.push(cheat.clone());
                    }
                } else {
                    cheats.retain(|c| !(c.index == cheat.index && c.code == cheat.code));
                }
            }
            h.send_control(ControlMsg::SetCheat {
                index: cheat.index,
                enabled: cheat.enabled,
                code: cheat.code,
            });
        }
    }

    pub(crate) fn reset_cheats(&self, id: u64) {
        let handle = self.handles.lock().unwrap().get(&id).cloned();
        if let Some(h) = handle {
            h.view.last_cheats.lock().unwrap().clear();
            h.send_control(ControlMsg::ResetCheats);
        }
    }

    pub(crate) fn set_language(&self, tag: String) {
        self.worker.lock().unwrap().language.clone_from(&tag);
        let code = retro_core::lang::from_tag(&tag);
        let handles = self.handles.lock().unwrap();
        for handle in handles.values() {
            handle
                .view
                .shared_state
                .language
                .store(code, Ordering::SeqCst);
            handle.send_control(ControlMsg::SetLanguage { tag: tag.clone() });
        }
        log::info!("Language set to {:?} (code {})", tag, code);
    }
}
