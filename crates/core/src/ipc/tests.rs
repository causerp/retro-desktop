use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn temp_shm(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "retro-ipc-test-{}-{}-{}.mmap",
        tag,
        std::process::id(),
        nanos
    ))
}

fn sample_dmabuf(fd: i32) -> HwHandle {
    HwHandle::DmaBuf {
        worker_pid: 1234,
        fd,
        drm_modifier: 0,
        stride: 1280,
        offset: 0,
        generation: 1,
    }
}

#[test]
fn seqlock_stress_no_torn_frames() {
    const FRAMES: usize = 10_000;
    const SIZES: &[(usize, usize)] = &[(64, 32), (32, 64), (128, 16), (16, 128), (100, 100)];

    let path = temp_shm("seqlock");
    let mut writer = FrameWriter::create(&path).expect("create shm");
    let reader = FrameReader::open(&path).expect("open shm");

    let done = Arc::new(AtomicBool::new(false));
    let done_w = done.clone();

    let writer_handle = std::thread::spawn(move || {
        for i in 0..FRAMES {
            let (w, h) = SIZES[i % SIZES.len()];
            let fill = (i & 0xFF) as u8;
            let bytes = vec![fill; w * h * 4];
            writer.write(w, h, &bytes);
            std::thread::yield_now();
        }
        done_w.store(true, Ordering::Release);
    });

    let mut accepted = 0usize;
    let mut torn = 0usize;
    let mut buf: Vec<u8> = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some((w, h)) = reader.read_into(&mut buf) {
            accepted += 1;
            let expected_len = w * h * 4;
            if buf.len() != expected_len {
                torn += 1;
                continue;
            }
            if buf.is_empty() {
                continue;
            }
            let first = buf[0];
            if !buf.iter().all(|&b| b == first) {
                torn += 1;
            }
        }
        if done.load(Ordering::Acquire) {
            while reader.read_into(&mut buf).is_some() {
                accepted += 1;
            }
            break;
        }
        if Instant::now() > deadline {
            panic!("deadline exceeded; accepted = {accepted}");
        }
    }

    writer_handle.join().expect("writer");
    let _ = std::fs::remove_file(&path);

    assert!(accepted > 0, "reader saw no frames");
    assert_eq!(torn, 0, "reader saw {torn} torn frames out of {accepted}");
}

#[test]
fn seqlock_skips_unchanged_frame() {
    let path = temp_shm("seqlock-skip");
    let mut writer = FrameWriter::create(&path).expect("create shm");
    let reader = FrameReader::open(&path).expect("open shm");

    let mut buf: Vec<u8> = Vec::new();
    assert!(
        reader.read_into(&mut buf).is_none(),
        "empty shm returns None"
    );

    let bytes = vec![7u8; 4 * 4 * 4];
    writer.write(4, 4, &bytes);

    let (w, h) = reader.read_into(&mut buf).expect("first frame after write");
    assert_eq!(w, 4);
    assert_eq!(h, 4);
    assert!(buf.iter().all(|&b| b == 7));

    assert!(
        reader.read_into(&mut buf).is_none(),
        "second read returns None for unchanged frame"
    );

    writer.write(4, 4, &bytes);
    assert!(
        reader.read_into(&mut buf).is_some(),
        "a new write publishes a new frame"
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn roundtrip_control_msg_variants() {
    let variants: Vec<ControlMsg> = vec![
        ControlMsg::LoadGame {
            path: "/roms/Sonic.md".into(),
            core_options: vec![
                ("region".into(), "usa".into()),
                ("scale".into(), "2x".into()),
            ],
            console: Some("genesis".into()),
            multi_extract: None,
            cheats: vec![],
        },
        ControlMsg::LoadGame {
            path: "/roms/ff7.zip".into(),
            core_options: vec![],
            console: Some("psx".into()),
            multi_extract: Some(MultiExtract {
                primary: "ff7.cue".into(),
                members: vec!["ff7.cue".into(), "ff7.bin".into()],
            }),
            cheats: vec![crate::CheatCode {
                index: 3,
                enabled: true,
                code: "RGJB-Y6Z8".into(),
            }],
        },
        ControlMsg::LoadStandalone {
            core_stem: "2048_libretro".into(),
        },
        ControlMsg::UnloadGame,
        ControlMsg::Reset,
        ControlMsg::SetPaused { paused: true },
        ControlMsg::SetCoreOptions {
            values: vec![("region".into(), "eur".into())],
        },
        ControlMsg::SetLanguage {
            tag: "ru-RU".into(),
        },
        ControlMsg::Shutdown,
        ControlMsg::ForceCrash,
        ControlMsg::SaveState {
            name: "boss".into(),
            group_id: None,
            group_name: None,
            file: None,
        },
        ControlMsg::LoadState {
            file: Some("Sonic.261109143205001.rdstate".into()),
        },
        ControlMsg::ListSaves,
        ControlMsg::SetFastForward { enabled: true },
        ControlMsg::SetFastForwardRatio { ratio: 3.0 },
        ControlMsg::SetSpeed { multiplier: 2.0 },
        ControlMsg::SetRewind { active: false },
        ControlMsg::SetRewindFrames { frames: 600 },
        ControlMsg::SetRewindGranularity { granularity: 4 },
        ControlMsg::SetSaveLimit { limit: 100 },
        ControlMsg::SetAudioEffectsMuted { muted: true },
        ControlMsg::SetFfPitchPreserved { preserved: true },
        ControlMsg::SetHqResampler { enabled: false },
        ControlMsg::SetCheat {
            index: 7,
            enabled: true,
            code: "AAAA-BBBB".into(),
        },
    ];
    for v in variants {
        let mut buf = Vec::new();
        write_msg(&mut buf, &v).expect("write");
        let mut cursor = std::io::Cursor::new(&buf[..]);
        let decoded: ControlMsg = read_msg(&mut cursor).expect("read");
        assert_eq!(v.label(), decoded.label());
    }
}

#[test]
fn roundtrip_keyboard_event() {
    let events = vec![
        KeyboardEvent {
            keycode: 27,
            character: 0,
            modifiers: 0,
            pressed: true,
        },
        KeyboardEvent {
            keycode: 27,
            character: 0,
            modifiers: 0,
            pressed: false,
        },
        KeyboardEvent {
            keycode: 65,
            character: b'a' as u32,
            modifiers: 0x01,
            pressed: true,
        },
    ];
    let msg = ParentMsg::keyboard(events);
    let mut buf = Vec::new();
    write_msg(&mut buf, &msg).expect("write");
    let mut cursor = std::io::Cursor::new(&buf[..]);
    let decoded: ParentMsg = read_msg(&mut cursor).expect("read");
    let ParentMsg::Keyboard(decoded_kb) = decoded else {
        panic!("keyboard preserved");
    };
    assert_eq!(decoded_kb.len(), 3);
    assert_eq!(decoded_kb[0].keycode, 27);
    assert!(decoded_kb[0].pressed);
    assert!(!decoded_kb[1].pressed);
    assert_eq!(decoded_kb[2].modifiers, 0x01);
}

#[test]
fn roundtrip_hw_handle() {
    let handles = [
        sample_dmabuf(7),
        sample_dmabuf(-1),
        HwHandle::NtHandle(0xDEAD_BEEF_CAFE_BABE),
        HwHandle::IoSurface(42),
        HwHandle::None,
    ];
    for h in handles {
        let encoded =
            bincode_next::encode_to_vec(&h, bincode_next::config::standard()).expect("encode");
        let (decoded, _) = bincode_next::decode_from_slice::<HwHandle, _>(
            &encoded,
            bincode_next::config::standard(),
        )
        .expect("decode");
        assert_eq!(h, decoded);
    }
}

#[test]
fn dmabuf_worker_pid_survives_roundtrip() {
    let original = HwHandle::DmaBuf {
        worker_pid: 4242,
        fd: 17,
        drm_modifier: 0xdeadbeef,
        stride: 5120,
        offset: 64,
        generation: 99,
    };
    let encoded =
        bincode_next::encode_to_vec(&original, bincode_next::config::standard()).expect("encode");
    let (decoded, _) =
        bincode_next::decode_from_slice::<HwHandle, _>(&encoded, bincode_next::config::standard())
            .expect("decode");
    match decoded {
        HwHandle::DmaBuf {
            worker_pid,
            fd,
            drm_modifier,
            stride,
            offset,
            generation,
        } => {
            assert_eq!(worker_pid, 4242);
            assert_eq!(fd, 17);
            assert_eq!(drm_modifier, 0xdeadbeef);
            assert_eq!(stride, 5120);
            assert_eq!(offset, 64);
            assert_eq!(generation, 99);
        }
        other => panic!("expected DmaBuf, got {:?}", other),
    }
}

#[test]
fn roundtrip_worker_msg() {
    fn variant_name(m: &WorkerMsg) -> &'static str {
        match m {
            WorkerMsg::ShmReady { .. } => "ShmReady",
            WorkerMsg::GameLoaded { .. } => "GameLoaded",
            WorkerMsg::AvInfoChanged { .. } => "AvInfoChanged",
            WorkerMsg::CoreOptions { .. } => "CoreOptions",
            WorkerMsg::CoreMessage { .. } => "CoreMessage",
            WorkerMsg::Error { .. } => "Error",
            WorkerMsg::Stopped => "Stopped",
            WorkerMsg::HwReady { .. } => "HwReady",
            WorkerMsg::HwFrame { .. } => "HwFrame",
            WorkerMsg::HwClosed => "HwClosed",
            WorkerMsg::FrameReady => "FrameReady",
            WorkerMsg::SaveStateDone { .. } => "SaveStateDone",
            WorkerMsg::LoadStateDone { .. } => "LoadStateDone",
            WorkerMsg::SaveList { .. } => "SaveList",
            WorkerMsg::DiskList { .. } => "DiskList",
        }
    }

    let variants: Vec<WorkerMsg> = vec![
        WorkerMsg::ShmReady {
            path: "/tmp/retro-shm-1234.mmap".into(),
            size: 32 * 1024 * 1024,
        },
        WorkerMsg::GameLoaded {
            fps: 60.0,
            sample_rate: 32000.0,
            base_width: 320,
            base_height: 240,
            aspect_ratio: 4.0 / 3.0,
        },
        WorkerMsg::AvInfoChanged {
            fps: 50.0,
            sample_rate: 44100.0,
            base_width: 512,
            base_height: 240,
            aspect_ratio: 1.5,
        },
        WorkerMsg::CoreOptions {
            data: WireCoreOptions {
                categories: vec![],
                options: vec![],
            },
        },
        WorkerMsg::CoreMessage {
            text: "Insert Disc 2".into(),
            duration_ms: 5000,
            priority: 2,
            target: 0,
            msg_type: 0,
            level: 1,
            progress: -1,
        },
        WorkerMsg::Error {
            msg: "test error".into(),
        },
        WorkerMsg::Stopped,
        WorkerMsg::HwReady {
            handle: sample_dmabuf(7),
            size: [320, 240],
            format: 0,
        },
        WorkerMsg::HwFrame {
            handle: sample_dmabuf(8),
            size: [320, 240],
        },
        WorkerMsg::HwClosed,
        WorkerMsg::FrameReady,
        WorkerMsg::SaveStateDone {
            result: crate::SaveStateResult {
                file: Some("Sonic.261109143205001.rdstate".into()),
                ok: true,
                error: None,
                warning: None,
            },
        },
        WorkerMsg::LoadStateDone {
            result: crate::SaveStateResult {
                file: None,
                ok: false,
                error: Some("no quicksave available".into()),
                warning: Some("saved with another core".into()),
            },
        },
        WorkerMsg::DiskList {
            images: vec![crate::DiskImage {
                label: "Disc 1".into(),
                path: "/tmp/disc1.cue".into(),
            }],
            current: 0,
            error: None,
        },
        WorkerMsg::SaveList {
            groups: Vec::new(),
            cards: vec![crate::SaveCard {
                file: "Sonic.261109143205001.rdstate".into(),
                group_id: "general".into(),
                group_name: "General".into(),
                name: "boss".into(),
                timestamp: "2026-11-09T14:32:05.001Z".into(),
                core_name: "Genesis Plus GX".into(),
                core_version: "1.7.4".into(),
                core_matches: true,
                version_matches: true,
                pinned: false,
                screenshot_png: None,
            }],
            error: None,
        },
    ];

    for v in &variants {
        let mut buf = Vec::new();
        write_msg(&mut buf, v).expect("write");
        let mut cursor = std::io::Cursor::new(&buf[..]);
        let decoded: WorkerMsg = read_msg(&mut cursor).expect("read");
        assert_eq!(variant_name(v), variant_name(&decoded));

        if let (
            WorkerMsg::HwReady {
                handle: h1,
                size: s1,
                format: f1,
            },
            WorkerMsg::HwReady {
                handle: h2,
                size: s2,
                format: f2,
            },
        ) = (v, &decoded)
        {
            assert_eq!(h1, h2);
            assert_eq!(s1, s2);
            assert_eq!(f1, f2);
        }
        if let (
            WorkerMsg::HwFrame {
                handle: h1,
                size: s1,
            },
            WorkerMsg::HwFrame {
                handle: h2,
                size: s2,
            },
        ) = (v, &decoded)
        {
            assert_eq!(h1, h2);
            assert_eq!(s1, s2);
        }
    }
}

#[test]
fn read_msg_rejects_zero_length() {
    let buf = vec![0u8; 4];
    let mut cursor = std::io::Cursor::new(buf);
    let r: std::io::Result<ControlMsg> = read_msg(&mut cursor);
    assert!(r.is_err());
}

#[test]
fn read_msg_rejects_oversize_length() {
    let mut buf = vec![0u8; 4];
    buf.copy_from_slice(&(65u32 * 1024 * 1024).to_le_bytes());
    let mut cursor = std::io::Cursor::new(buf);
    let r: std::io::Result<ControlMsg> = read_msg(&mut cursor);
    assert!(r.is_err());
}

#[test]
fn frame_writer_rejects_oversized_frame() {
    let path = temp_shm("oversize");
    let mut writer = FrameWriter::create(&path).expect("create shm");
    let reader = FrameReader::open(&path).expect("open shm");

    let w = MAX_PIXELS + 1;
    let h = 1;
    let bytes = vec![0u8; 64];
    writer.write(w, h, &bytes);
    let mut buf = Vec::new();
    assert!(reader.read_into(&mut buf).is_none());

    writer.write(1 << 31, 1 << 31, &bytes);
    assert!(reader.read_into(&mut buf).is_none());

    let _ = std::fs::remove_file(&path);
}
