#![cfg(target_os = "linux")]

use retro_core::ipc::{read_msg, write_msg, ControlMsg, ParentMsg, WorkerMsg};
use std::io::{BufReader, BufWriter};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const FAKE_CORE: &str = r#"
#include <stdbool.h>
#include <stddef.h>
#include <string.h>
struct retro_system_info { const char *library_name; const char *library_version; const char *valid_extensions; bool need_fullpath; bool block_extract; };
struct geo { unsigned base_width, base_height, max_width, max_height; float aspect_ratio; };
struct timing { double fps, sample_rate; };
struct av { struct geo geometry; struct timing timing; };
unsigned retro_api_version(void) { return 1; }
void retro_init(void) {}
void retro_deinit(void) {}
void retro_get_system_info(struct retro_system_info *i) { i->library_name="WorkerFake"; i->library_version="1.0"; i->valid_extensions="rom"; i->need_fullpath=false; i->block_extract=false; }
void retro_get_system_av_info(struct av *i) { i->geometry.base_width=320; i->geometry.base_height=240; i->geometry.max_width=320; i->geometry.max_height=240; i->geometry.aspect_ratio=1.333f; i->timing.fps=60.0; i->timing.sample_rate=32000.0; }
void retro_set_environment(void *cb) { (void)cb; } void retro_set_video_refresh(void *cb) { (void)cb; }
void retro_set_audio_sample(void *cb) { (void)cb; } void retro_set_audio_sample_batch(void *cb) { (void)cb; }
void retro_set_input_poll(void *cb) { (void)cb; } void retro_set_input_state(void *cb) { (void)cb; }
bool retro_load_game(const void *g) { (void)g; return true; } void retro_unload_game(void) {}
void retro_run(void) {} void retro_reset(void) {}
size_t retro_serialize_size(void) { return 32; }
bool retro_serialize(void *d, size_t n) { memset(d, 0xAB, n); return true; }
bool retro_unserialize(const void *d, size_t n) { (void)d; (void)n; return true; }
void retro_cheat_reset(void) {} void retro_cheat_set(unsigned i, bool e, const char *c) { (void)i; (void)e; (void)c; }
void *retro_get_memory_data(unsigned id) { (void)id; return 0; } size_t retro_get_memory_size(unsigned id) { (void)id; return 0; }
"#;

fn setup() -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("retro-worker-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("fake.c");
    let so = dir.join("fake.so");
    std::fs::write(&src, FAKE_CORE).unwrap();
    let status = Command::new("cc")
        .args(["-shared", "-fPIC", "-O0", "-o"])
        .arg(&so)
        .arg(&src)
        .status()
        .unwrap();
    assert!(status.success());
    (dir, so)
}

#[test]
fn worker_save_and_list_do_not_hang() {
    let (dir, so) = setup();
    let rom = dir.join("test.rom");
    std::fs::write(&rom, b"x").unwrap();

    let mut cfg = retro_core::WorkerConfig::defaults(&app_config::AppPaths::resolve());
    cfg.save_dir = dir.clone();
    cfg.state_dir = dir.clone();
    cfg.system_dir = dir.clone();
    let cfg_json = serde_json::to_string(&cfg).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_retro-desktop"))
        .arg("--worker")
        .arg(&so)
        .arg(cfg_json)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut stdin = BufWriter::new(child.stdin.take().unwrap());
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(m) = read_msg::<_, WorkerMsg>(&mut stdout) {
            if tx.send(m).is_err() {
                break;
            }
        }
    });

    let recv = |label: &str, want: fn(&WorkerMsg) -> bool| loop {
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(m) => {
                if want(&m) {
                    return m;
                }
            }
            Err(e) => panic!("{label} timed out: {e:?}"),
        }
    };

    recv("shm", |m| matches!(m, WorkerMsg::ShmReady { .. }));
    write_msg(
        &mut stdin,
        &ParentMsg::control(ControlMsg::LoadGame {
            path: rom.to_string_lossy().into_owned(),
            core_options: vec![],
            console: None,
            multi_extract: None,
            cheats: vec![],
        }),
    )
    .unwrap();
    recv("load", |m| matches!(m, WorkerMsg::GameLoaded { .. }));
    // Running save exercises the screenshot-retry path.
    write_msg(
        &mut stdin,
        &ParentMsg::control(ControlMsg::SaveState {
            name: "running".into(),
            group_id: None,
            group_name: None,
            file: None,
        }),
    )
    .unwrap();
    recv("running save", |m| {
        matches!(m, WorkerMsg::SaveStateDone { .. })
    });
    write_msg(
        &mut stdin,
        &ParentMsg::control(ControlMsg::SetPaused { paused: true }),
    )
    .unwrap();
    write_msg(
        &mut stdin,
        &ParentMsg::control(ControlMsg::SaveState {
            name: "one".into(),
            group_id: None,
            group_name: None,
            file: None,
        }),
    )
    .unwrap();
    recv("save", |m| matches!(m, WorkerMsg::SaveStateDone { .. }));
    write_msg(&mut stdin, &ParentMsg::control(ControlMsg::ListSaves)).unwrap();
    let list = recv("list", |m| matches!(m, WorkerMsg::SaveList { .. }));
    if let WorkerMsg::SaveList { cards, error, .. } = list {
        assert!(error.is_none(), "list error: {error:?}");
        assert_eq!(cards.len(), 2);
        assert!(cards.iter().any(|c| c.name == "running"));
        assert!(cards[0].screenshot_png.is_none());
    }
    write_msg(&mut stdin, &ParentMsg::control(ControlMsg::Shutdown)).unwrap();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
}
