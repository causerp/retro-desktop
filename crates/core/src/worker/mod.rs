//! Worker process entry point.

pub mod config;
mod control;
mod core_loop;
mod rewind;
mod save_format;
mod save_index;
mod save_state;
mod test_pattern;

pub use config::WorkerConfig;

use crate::ipc::{read_msg, write_msg, FrameWriter, ParentMsg, WorkerMsg, SHM_SIZE};
use crate::SharedState;
use app_config::AppPaths;
use std::io::{self, BufReader, BufWriter};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn save_screenshot(state: &Arc<SharedState>, frame: &crate::video::VideoFrame) {
    let (Ok(w), Ok(h)) = (u32::try_from(frame.width), u32::try_from(frame.height)) else {
        log::warn!("Screenshot: frame too large");
        return;
    };
    let Some(img) = image::RgbaImage::from_raw(w, h, frame.rgba_data.clone()) else {
        log::warn!("Screenshot: invalid RGB data");
        return;
    };
    let stem = state
        .loaded_stem
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(|| "screenshot".to_string());
    let stem: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = stem.trim().replace(' ', "_");
    let (_, iso) = crate::worker::save_index::now_timestamp();
    let stamp = iso
        .split('.')
        .next()
        .unwrap_or(&iso)
        .replace('T', "_")
        .replace(':', "-");
    let dir = state.current_save_dir.lock().unwrap().join("screenshots");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("Screenshot: create {}: {}", dir.display(), e);
        return;
    }
    let path = dir.join(format!("{}_{}.png", stem, stamp));
    match img.save_with_format(&path, image::ImageFormat::Png) {
        Ok(()) => log::info!("Screenshot saved: {}", path.display()),
        Err(e) => log::warn!("Screenshot save {}: {}", path.display(), e),
    }
}

pub fn run(core_path_arg: Option<String>, worker_cfg: WorkerConfig) -> ! {
    let paths = AppPaths::resolve();

    let core_path = match core_path_arg {
        Some(arg) => PathBuf::from(arg),
        None => match std::env::var(app_config::env_vars::RETRO_CORE_PATH).ok() {
            Some(env) => PathBuf::from(env),
            None => match paths.find_default_core() {
                Some(p) => p,
                None => {
                    eprintln!("[worker] error: no default core found. Searched:");
                    for p in paths.core_search_paths() {
                        eprintln!("[worker]   {}", p.display());
                    }
                    eprintln!("[worker] Pass a core path as an argument or set RETRO_CORE_PATH.");
                    std::process::exit(1);
                }
            },
        },
    };

    let code = match run_inner(core_path, paths, worker_cfg) {
        Ok(()) => 0,
        Err(e) => {
            log::error!("Worker fatal: {}", e);
            1
        }
    };
    std::process::exit(code);
}

fn run_inner(core_path: PathBuf, _paths: AppPaths, worker_cfg: WorkerConfig) -> io::Result<()> {
    let shm_path = std::env::temp_dir().join(format!("retro-shm-{}.mmap", std::process::id()));
    let mut writer = FrameWriter::create(&shm_path)?;

    let stdout = io::stdout();
    let ipc_out: Arc<Mutex<BufWriter<io::Stdout>>> = Arc::new(Mutex::new(BufWriter::new(stdout)));

    {
        let mut out = ipc_out.lock().unwrap();
        write_msg(
            &mut *out,
            &WorkerMsg::ShmReady {
                path: shm_path.to_string_lossy().into_owned(),
                size: SHM_SIZE as u64,
            },
        )?;
    }

    let rewind_cfg = core_loop::RewindConfig {
        buffer_bytes: (worker_cfg.rewind_buffer_mb as usize).saturating_mul(1_048_576),
    };

    let hw_test_pattern = std::env::var(app_config::env_vars::RETRO_HW_TEST_PATTERN)
        .ok()
        .as_deref()
        == Some("1");
    if hw_test_pattern {
        log::warn!(
            "RETRO_HW_TEST_PATTERN=1: skipping core load, running static DMA-BUF export test pattern"
        );
    }

    let logs = crate::logs::LogBuffer::new(64, std::env::temp_dir().join("retro-worker.log"));
    let shared_state = Arc::new(SharedState::new(&worker_cfg, logs, true, false));

    if hw_test_pattern {
        shared_state.core_loop_done.store(true, Ordering::SeqCst);
    } else {
        let video_state = shared_state.clone();
        let writer_ipc = ipc_out.clone();
        std::thread::Builder::new()
            .name("retro-shm-writer".to_string())
            .spawn(move || {
                let mut last_msg_version: u64 = 0;
                loop {
                    let msg_ver = video_state.core_message_version.load(Ordering::Relaxed);
                    if msg_ver != last_msg_version {
                        last_msg_version = msg_ver;
                        let msg_copy = video_state.core_message.lock().unwrap().clone();
                        if let Some(m) = msg_copy {
                            if let Ok(mut out) = writer_ipc.lock() {
                                let _ = write_msg(
                                    &mut *out,
                                    &WorkerMsg::CoreMessage {
                                        text: m.text,
                                        duration_ms: m.duration_ms,
                                        priority: m.priority,
                                        target: m.target,
                                        msg_type: m.msg_type,
                                        level: m.level,
                                        progress: m.progress,
                                    },
                                );
                            }
                        }
                    }

                    let frame_opt = {
                        let mut guard = video_state.video_frame.lock().unwrap();
                        if guard.is_none() {
                            let (g, _timeout) = video_state
                                .video_frame_cv
                                .wait_timeout(guard, Duration::from_millis(50))
                                .unwrap();
                            guard = g;
                        }
                        guard.take()
                    };

                    let Some(frame) = frame_opt else {
                        continue;
                    };

                    writer.write(frame.width, frame.height, &frame.rgba_data);
                    if video_state
                        .screenshot_save_request
                        .swap(false, Ordering::SeqCst)
                    {
                        save_screenshot(&video_state, &frame);
                    }

                    let mut buf = frame.rgba_data;
                    if buf.capacity() > 0 {
                        let mut pool = video_state.video_buffer_pool.lock().unwrap();
                        if pool.len() < 4 {
                            buf.clear();
                            pool.push(buf);
                        }
                    }

                    if let Ok(mut out) = writer_ipc.lock() {
                        let _ = write_msg(&mut *out, &WorkerMsg::FrameReady);
                    }
                }
            })
            .expect("spawn shm writer");
    }

    // Zero-copy hardware frame forwarder. Populated by `video_callback`
    // when the active renderer is Vulkan / OpenGL; `SharedState.hw_frame`
    // is drained here and forwarded as `WorkerMsg::HwFrame`.
    {
        let hw_state = shared_state.clone();
        let hw_ipc = ipc_out.clone();
        std::thread::Builder::new()
            .name("retro-hw-frame-writer".to_string())
            .spawn(move || loop {
                let msg_opt = {
                    let mut guard = hw_state.hw_frame.lock().unwrap();
                    if guard.is_none() {
                        let (g, _) = hw_state
                            .hw_frame_cv
                            .wait_timeout(guard, Duration::from_millis(50))
                            .unwrap();
                        guard = g;
                    }
                    guard.take()
                };
                let Some((handle, size)) = msg_opt else {
                    continue;
                };
                if let Ok(mut out) = hw_ipc.lock() {
                    let _ = write_msg(&mut *out, &WorkerMsg::HwFrame { handle, size });
                }
            })
            .expect("spawn hw frame writer");
    }

    if hw_test_pattern {
        test_pattern::run_test_pattern(shared_state.clone(), ipc_out.clone());
    } else {
        // 32 MB stack for the core loop. gliden64 (and possibly other
        // older GL cores) use deep recursion in their rendering
        // pipelines; the default 2 MB stack can overflow mid-frame,
        // which manifests as a jump through two null stack frames.
        // 32 MB is a small cost and covers everything in scope.
        let core_state_for_loop = shared_state.clone();
        let core_state_for_err = shared_state.clone();
        let core_out = ipc_out.clone();
        std::thread::Builder::new()
            .name("retro-core-loop".to_string())
            .stack_size(32 * 1024 * 1024)
            .spawn(move || {
                if let Err(e) =
                    core_loop::core_loop(core_state_for_loop, core_out, core_path, rewind_cfg)
                {
                    log::error!("Core loop error: {}", e);
                    if let Some(p) = core_state_for_err.temp_rom_path.lock().unwrap().take() {
                        app_config::cleanup_temp_rom(&p);
                    }
                    core_state_for_err
                        .core_loop_done
                        .store(true, Ordering::SeqCst);
                    std::process::exit(1);
                }
            })
            .expect("spawn core loop");
    }

    let stdin = io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    loop {
        let msg: ParentMsg = match read_msg(&mut reader) {
            Ok(m) => m,
            Err(e) => {
                if e.kind() == io::ErrorKind::UnexpectedEof {
                    log::info!("IPC EOF (parent exited); performing shutdown cleanup");
                    let _ =
                        control::handle(crate::ipc::ControlMsg::Shutdown, &shared_state, &ipc_out);
                    break;
                }
                log::error!("IPC read error: {}", e);
                std::process::exit(1);
            }
        };

        match msg {
            ParentMsg::Input(ports) => {
                log::trace!("ParentMsg input={:?}", ports);
                for (i, mask) in ports.iter().enumerate().take(4) {
                    shared_state.joypad_ports[i].store(*mask, Ordering::Relaxed);
                }
            }
            ParentMsg::Mouse(mouse) => {
                log::trace!(
                    "ParentMsg mouse dx={} dy={} buttons={:#x}",
                    mouse.dx,
                    mouse.dy,
                    mouse.buttons
                );
                shared_state.mouse_dx.fetch_add(mouse.dx, Ordering::Relaxed);
                shared_state.mouse_dy.fetch_add(mouse.dy, Ordering::Relaxed);
                shared_state
                    .mouse_buttons
                    .store(mouse.buttons, Ordering::Relaxed);
            }
            ParentMsg::Keyboard(events) => {
                for ev in events {
                    shared_state.fire_keyboard_event(
                        ev.pressed,
                        ev.keycode,
                        ev.character,
                        ev.modifiers,
                    );
                }
            }
            ParentMsg::Control(ctrl) => {
                log::trace!("ParentMsg control={}", ctrl.label());
                if control::handle(ctrl, &shared_state, &ipc_out).is_break() {
                    break;
                }
            }
        }
    }

    let _ = std::fs::remove_file(&shm_path);
    Ok(())
}
