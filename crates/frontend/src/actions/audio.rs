use crate::session::SessionApi;
use app_config::AppConfig;
use std::path::Path;

/// Config-only: cpal fixes the audio buffer size at stream creation,
/// so a live worker cannot change latency without restarting the
/// audio stream. Takes effect on the next worker spawn.
pub fn set_audio_latency(config: &mut AppConfig, config_path: &Path, latency: &str) {
    if config.global.audio_latency == latency {
        return;
    }
    config.global.audio_latency = latency.to_string();
    config.save(config_path);
}

/// `session_id == 0` means no active session: config write still
/// happens so the setting applies to the next worker spawn.
pub fn set_ff_pitch_preserved(
    config: &mut AppConfig,
    config_path: &Path,
    api: &SessionApi,
    session_id: u64,
    preserved: bool,
) {
    if config.audio.ff_pitch_preserved == preserved {
        return;
    }
    config.audio.ff_pitch_preserved = preserved;
    config.save(config_path);
    if session_id != 0 {
        api.set_ff_pitch_preserved(session_id, preserved);
    }
}

/// Mid-game toggle is glitch-free: `AudioSink::set_hq_resampler`
/// resets both resampler pipelines.
pub fn set_hq_resampler(
    config: &mut AppConfig,
    config_path: &Path,
    api: &SessionApi,
    session_id: u64,
    enabled: bool,
) {
    if config.audio.hq_resampler == enabled {
        return;
    }
    config.audio.hq_resampler = enabled;
    config.save(config_path);
    if session_id != 0 {
        api.set_hq_resampler(session_id, enabled);
    }
}

/// Surfaced on the Emulation tab, not Audio, because it also stops
/// rewind memory capture.
pub fn set_audio_effects_muted(
    config: &mut AppConfig,
    config_path: &Path,
    api: &SessionApi,
    session_id: u64,
    muted: bool,
) {
    if config.emulation.audio_effects_muted == muted {
        return;
    }
    config.emulation.audio_effects_muted = muted;
    config.save(config_path);
    if session_id != 0 {
        api.set_audio_effects_muted(session_id, muted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{SessionApi, SessionCmd};
    use app_config::AppConfig;
    use retro_core::ipc::ControlMsg;
    use std::path::PathBuf;

    fn config() -> AppConfig {
        serde_json::from_str(include_str!("../../../../config.json")).unwrap()
    }

    fn tmp_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "retro-frontend-actions-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("config.json")
    }

    fn cleanup(path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn set_audio_latency_writes_config_and_disk() {
        let mut cfg = config();
        let path = tmp_path("latency");
        set_audio_latency(&mut cfg, &path, "low");
        assert_eq!(cfg.global.audio_latency, "low");
        let on_disk: AppConfig =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(on_disk.global.audio_latency, "low");
        cleanup(&path);
    }

    #[test]
    fn set_audio_latency_noop_when_unchanged() {
        let mut cfg = config();
        let path = tmp_path("latency-noop");
        let current = cfg.global.audio_latency.clone();
        std::fs::write(&path, "SENTINEL").unwrap();
        set_audio_latency(&mut cfg, &path, &current);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "SENTINEL");
        cleanup(&path);
    }

    #[test]
    fn set_hq_resampler_writes_config_and_sends_ipc() {
        let mut cfg = config();
        let path = tmp_path("hq-ipc");
        let (api, rx) = SessionApi::channel();
        set_hq_resampler(&mut cfg, &path, &api, 42, true);
        assert!(cfg.audio.hq_resampler);
        match rx.try_recv().expect("IPC message sent") {
            SessionCmd::Control {
                id: 42,
                msg: ControlMsg::SetHqResampler { enabled: true },
            } => {}
            other => panic!("unexpected message: {:?}", other.label()),
        }
        cleanup(&path);
    }

    #[test]
    fn set_hq_resampler_no_ipc_when_session_zero() {
        let mut cfg = config();
        let path = tmp_path("hq-session0");
        let (api, rx) = SessionApi::channel();
        set_hq_resampler(&mut cfg, &path, &api, 0, true);
        assert!(cfg.audio.hq_resampler);
        assert!(rx.try_recv().is_err(), "no IPC for session_id == 0");
        cleanup(&path);
    }

    #[test]
    fn set_hq_resampler_noop_when_unchanged() {
        let mut cfg = config();
        let path = tmp_path("hq-noop");
        let (api, rx) = SessionApi::channel();
        let current = cfg.audio.hq_resampler;
        set_hq_resampler(&mut cfg, &path, &api, 42, current);
        assert!(rx.try_recv().is_err(), "no IPC when value unchanged");
        cleanup(&path);
    }

    #[test]
    fn set_ff_pitch_preserved_writes_config_and_sends_ipc() {
        let mut cfg = config();
        let path = tmp_path("ff-ipc");
        let (api, rx) = SessionApi::channel();
        set_ff_pitch_preserved(&mut cfg, &path, &api, 7, false);
        assert!(!cfg.audio.ff_pitch_preserved);
        match rx.try_recv().expect("IPC message sent") {
            SessionCmd::Control {
                id: 7,
                msg: ControlMsg::SetFfPitchPreserved { preserved: false },
            } => {}
            other => panic!("unexpected message: {:?}", other.label()),
        }
        cleanup(&path);
    }

    #[test]
    fn set_audio_effects_muted_writes_config_and_sends_ipc() {
        let mut cfg = config();
        let path = tmp_path("muted-ipc");
        let (api, rx) = SessionApi::channel();
        set_audio_effects_muted(&mut cfg, &path, &api, 3, true);
        assert!(cfg.emulation.audio_effects_muted);
        match rx.try_recv().expect("IPC message sent") {
            SessionCmd::Control {
                id: 3,
                msg: ControlMsg::SetAudioEffectsMuted { muted: true },
            } => {}
            other => panic!("unexpected message: {:?}", other.label()),
        }
        cleanup(&path);
    }
}
