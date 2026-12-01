//! `SessionApi`: the only command surface a UI needs.
//!
//! Wraps the private command channel. Lifecycle operations and typed
//! worker controls live here; `control` is the escape hatch for a new
//! backend command before a typed wrapper exists.

use super::command::SessionCmd;
use retro_core::ipc::{CheatCode, ControlMsg, MultiExtract};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc;

#[derive(Clone)]
pub struct SessionApi {
    tx: mpsc::Sender<SessionCmd>,
}

impl SessionApi {
    pub(crate) fn new(tx: mpsc::Sender<SessionCmd>) -> Self {
        Self { tx }
    }

    /// Create the API and the receiver half for the dispatcher.
    pub(crate) fn channel() -> (Self, mpsc::Receiver<SessionCmd>) {
        let (tx, rx) = mpsc::channel();
        (Self::new(tx), rx)
    }

    fn send(&self, cmd: SessionCmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn new_tab(&self) {
        self.send(SessionCmd::NewTab);
    }

    pub fn close(&self, id: u64) {
        self.send(SessionCmd::Close { id });
    }

    pub fn switch_to(&self, id: u64) {
        self.send(SessionCmd::SwitchTo { id });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load_rom(
        &self,
        id: u64,
        path: PathBuf,
        core_options: Vec<(String, String)>,
        console: Option<String>,
        multi_extract: Option<MultiExtract>,
        cheats: Vec<CheatCode>,
    ) {
        self.send(SessionCmd::LoadRom {
            id,
            path,
            core_options,
            console,
            multi_extract,
            cheats,
        });
    }

    pub fn load_standalone(&self, id: u64, core_stem: String) {
        self.send(SessionCmd::LoadStandalone { id, core_stem });
    }

    pub fn close_rom(&self, id: u64) {
        self.send(SessionCmd::CloseRom { id });
    }

    pub fn restart(&self, id: u64, core_options: Vec<(String, String)>) {
        self.send(SessionCmd::Restart { id, core_options });
    }

    pub fn set_paused(&self, id: u64, paused: bool) {
        self.send(SessionCmd::SetPaused { id, paused });
    }

    pub fn set_paused_internal(&self, id: u64, paused: bool) {
        self.send(SessionCmd::SetPausedInternal { id, paused });
    }

    pub fn set_cheat(&self, id: u64, cheat: CheatCode) {
        self.send(SessionCmd::SetCheat { id, cheat });
    }

    pub fn reset_cheats(&self, id: u64) {
        self.send(SessionCmd::ResetCheats { id });
    }

    pub fn set_language(&self, tag: String) {
        self.send(SessionCmd::SetLanguage { tag });
    }

    pub fn set_enabled_cores(&self, stems: HashSet<String>) {
        self.send(SessionCmd::SetEnabledCores { stems });
    }

    pub fn shutdown_all(&self, done: mpsc::Sender<()>) {
        self.send(SessionCmd::ShutdownAll { done });
    }

    /// Forward one worker control. `id == 0` means "no active session":
    /// persistent controls still update the spawn defaults.
    pub fn control(&self, id: u64, msg: ControlMsg) {
        self.send(SessionCmd::Control { id, msg });
    }

    pub fn set_core_options(&self, id: u64, values: Vec<(String, String)>) {
        if values.is_empty() {
            return;
        }
        self.control(id, ControlMsg::SetCoreOptions { values });
    }

    pub fn save_resume_state(&self, id: u64, path: PathBuf) {
        self.control(
            id,
            ControlMsg::SaveResume {
                path: path.to_string_lossy().into_owned(),
            },
        );
    }

    pub fn load_resume_state(&self, id: u64, path: PathBuf) {
        self.control(
            id,
            ControlMsg::LoadResume {
                path: path.to_string_lossy().into_owned(),
            },
        );
    }

    pub fn save_screenshot(&self, id: u64) {
        self.control(id, ControlMsg::SaveScreenshot);
    }

    pub fn save_state(&self, id: u64) {
        self.control(
            id,
            ControlMsg::SaveState {
                name: String::new(),
                group_id: None,
                group_name: None,
                file: None,
            },
        );
    }

    pub fn save_state_to_group(&self, id: u64, group_id: String, group_name: String) {
        self.control(
            id,
            ControlMsg::SaveState {
                name: String::new(),
                group_id: Some(group_id),
                group_name: Some(group_name),
                file: None,
            },
        );
    }

    pub fn save_state_to_file(&self, id: u64, file: String) {
        self.control(
            id,
            ControlMsg::SaveState {
                name: String::new(),
                group_id: None,
                group_name: None,
                file: Some(file),
            },
        );
    }

    pub fn load_state(&self, id: u64) {
        self.control(id, ControlMsg::LoadState { file: None });
    }

    pub fn load_state_file(&self, id: u64, file: String) {
        self.control(id, ControlMsg::LoadState { file: Some(file) });
    }

    pub fn list_saves(&self, id: u64) {
        self.control(id, ControlMsg::ListSaves);
    }

    pub fn list_disks(&self, id: u64, dirs: Vec<PathBuf>, files: Vec<PathBuf>) {
        self.control(
            id,
            ControlMsg::ListDisks {
                dirs: dirs
                    .into_iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect(),
                files: files
                    .into_iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect(),
            },
        );
    }

    pub fn change_disk(&self, id: u64, index: u32) {
        self.control(id, ControlMsg::ChangeDisk { index });
    }

    pub fn change_disk_path(&self, id: u64, path: PathBuf) {
        self.control(
            id,
            ControlMsg::ChangeDiskPath {
                path: path.to_string_lossy().into_owned(),
            },
        );
    }

    pub fn set_save_pinned(&self, id: u64, file: String, pinned: bool) {
        self.control(id, ControlMsg::SetSavePinned { file, pinned });
    }

    pub fn create_group(&self, id: u64, group_id: String, name: String) {
        self.control(id, ControlMsg::CreateGroup { id: group_id, name });
    }

    pub fn rename_group(&self, id: u64, group_id: String, name: String) {
        self.control(id, ControlMsg::RenameGroup { id: group_id, name });
    }

    pub fn delete_group(&self, id: u64, group_id: String) {
        self.control(id, ControlMsg::DeleteGroup { id: group_id });
    }

    pub fn rename_save(&self, id: u64, file: String, name: String) {
        self.control(id, ControlMsg::RenameSave { file, name });
    }

    pub fn delete_save(&self, id: u64, file: String) {
        self.control(id, ControlMsg::DeleteSave { file });
    }

    pub fn move_save(&self, id: u64, file: String, group_id: String, group_name: String) {
        self.control(
            id,
            ControlMsg::MoveSave {
                file,
                group_id,
                group_name,
            },
        );
    }

    pub fn set_fast_forward(&self, id: u64, enabled: bool) {
        self.control(id, ControlMsg::SetFastForward { enabled });
    }

    pub fn set_fast_forward_ratio(&self, id: u64, ratio: f32) {
        self.control(id, ControlMsg::SetFastForwardRatio { ratio });
    }

    pub fn set_speed(&self, id: u64, multiplier: f32) {
        self.control(id, ControlMsg::SetSpeed { multiplier });
    }

    pub fn set_rewind(&self, id: u64, active: bool) {
        self.control(id, ControlMsg::SetRewind { active });
    }

    pub fn set_rewind_frames(&self, id: u64, frames: u32) {
        self.control(id, ControlMsg::SetRewindFrames { frames });
    }

    pub fn set_rewind_granularity(&self, id: u64, granularity: u32) {
        self.control(id, ControlMsg::SetRewindGranularity { granularity });
    }

    pub fn set_save_limit(&self, id: u64, limit: u32) {
        self.control(id, ControlMsg::SetSaveLimit { limit });
    }

    pub fn set_audio_effects_muted(&self, id: u64, muted: bool) {
        self.control(id, ControlMsg::SetAudioEffectsMuted { muted });
    }

    pub fn set_ff_pitch_preserved(&self, id: u64, preserved: bool) {
        self.control(id, ControlMsg::SetFfPitchPreserved { preserved });
    }

    pub fn set_hq_resampler(&self, id: u64, enabled: bool) {
        self.control(id, ControlMsg::SetHqResampler { enabled });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api() -> (SessionApi, mpsc::Receiver<SessionCmd>) {
        SessionApi::channel()
    }

    #[test]
    fn lifecycle_commands_use_registry_variants() {
        let (api, rx) = api();
        api.new_tab();
        assert!(matches!(rx.try_recv().unwrap(), SessionCmd::NewTab));
        api.close(4);
        assert!(matches!(
            rx.try_recv().unwrap(),
            SessionCmd::Close { id: 4 }
        ));
        api.switch_to(7);
        assert!(matches!(
            rx.try_recv().unwrap(),
            SessionCmd::SwitchTo { id: 7 }
        ));
    }

    #[test]
    fn controls_use_generic_control_arm() {
        let (api, rx) = api();
        api.set_speed(3, 2.0);
        match rx.try_recv().unwrap() {
            SessionCmd::Control {
                id: 3,
                msg: ControlMsg::SetSpeed { multiplier },
            } => assert!((multiplier - 2.0).abs() < 1e-6),
            other => panic!("unexpected: {}", other.label()),
        }
    }

    #[test]
    fn save_state_uses_quicksave_name() {
        let (api, rx) = api();
        api.save_state(5);
        match rx.try_recv().unwrap() {
            SessionCmd::Control {
                id: 5,
                msg:
                    ControlMsg::SaveState {
                        name,
                        group_id,
                        group_name,
                        file,
                    },
            } => {
                assert!(name.is_empty());
                assert!(group_id.is_none());
                assert!(group_name.is_none());
                assert!(file.is_none());
            }
            other => panic!("unexpected: {}", other.label()),
        }
    }

    #[test]
    fn load_state_file_and_list_saves_use_control_arm() {
        let (api, rx) = api();
        api.load_state_file(9, "Sonic.1.rdstate".into());
        assert!(matches!(
            rx.try_recv().unwrap(),
            SessionCmd::Control {
                id: 9,
                msg: ControlMsg::LoadState { file: Some(_) }
            }
        ));
        api.list_saves(9);
        assert!(matches!(
            rx.try_recv().unwrap(),
            SessionCmd::Control {
                id: 9,
                msg: ControlMsg::ListSaves
            }
        ));
    }

    #[test]
    fn control_with_zero_id_still_sends_for_spawn_defaults() {
        let (api, rx) = api();
        api.set_save_limit(0, 25);
        assert!(matches!(
            rx.try_recv().unwrap(),
            SessionCmd::Control {
                id: 0,
                msg: ControlMsg::SetSaveLimit { limit: 25 }
            }
        ));
    }
}
