//! Reads the worker's `WorkerMsg` stream (drain) and polls SHM for
//! frames (poller). Wakes on `FrameReady` with a 50 ms fallback.

use crate::session::PendingHwReady;
use crate::session::SessionHandle;
use retro_core::ipc::{read_msg, FrameReader, WorkerMsg};
use std::io::BufReader;
use std::process::ChildStdout;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

pub(super) fn spawn(handle: std::sync::Arc<SessionHandle>, stdout: ChildStdout) {
    let view = handle.view.clone();
    let stop = handle.stop.clone();
    drop(handle);

    let (frame_wake_tx, frame_wake_rx) = mpsc::sync_channel::<()>(1);

    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let shm_path = loop {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            match read_msg::<_, WorkerMsg>(&mut reader) {
                Ok(WorkerMsg::ShmReady { path, .. }) => break std::path::PathBuf::from(path),
                Ok(_) => {}
                Err(_) => return,
            }
        };

        let view_for_drain = view.clone();
        let stop_for_drain = stop.clone();
        let frame_wake_tx_for_drain = frame_wake_tx.clone();
        std::thread::spawn(move || loop {
            if stop_for_drain.load(Ordering::SeqCst) {
                return;
            }
            match read_msg::<_, WorkerMsg>(&mut reader) {
                Ok(WorkerMsg::GameLoaded {
                    fps,
                    sample_rate,
                    base_width,
                    base_height,
                    aspect_ratio,
                }) => {
                    view_for_drain.game_loaded.store(true, Ordering::SeqCst);
                    log::info!(
                        "[tab {}] GameLoaded @ {:.2}fps, {:.0}Hz, base {}x{}, aspect {:.3}",
                        view_for_drain.id,
                        fps,
                        sample_rate,
                        base_width,
                        base_height,
                        aspect_ratio
                    );
                    view_for_drain
                        .shared_state
                        .base_width
                        .store(base_width, Ordering::Release);
                    view_for_drain
                        .shared_state
                        .base_height
                        .store(base_height, Ordering::Release);
                    view_for_drain
                        .shared_state
                        .aspect_ratio_bits
                        .store(aspect_ratio.to_bits(), Ordering::Release);
                    view_for_drain
                        .shared_state
                        .game_fps_bits
                        .store(fps.to_bits(), Ordering::Release);
                    view_for_drain
                        .shared_state
                        .game_sample_rate_bits
                        .store(sample_rate.to_bits(), Ordering::Release);
                }
                Ok(WorkerMsg::AvInfoChanged {
                    fps,
                    sample_rate,
                    base_width,
                    base_height,
                    aspect_ratio,
                }) => {
                    log::info!(
                        "[tab {}] AvInfoChanged: {:.2}fps, {:.0}Hz, base {}x{}, aspect {:.3}",
                        view_for_drain.id,
                        fps,
                        sample_rate,
                        base_width,
                        base_height,
                        aspect_ratio
                    );
                    view_for_drain
                        .shared_state
                        .base_width
                        .store(base_width, Ordering::Release);
                    view_for_drain
                        .shared_state
                        .base_height
                        .store(base_height, Ordering::Release);
                    view_for_drain
                        .shared_state
                        .aspect_ratio_bits
                        .store(aspect_ratio.to_bits(), Ordering::Release);
                    view_for_drain
                        .shared_state
                        .game_fps_bits
                        .store(fps.to_bits(), Ordering::Release);
                    view_for_drain
                        .shared_state
                        .game_sample_rate_bits
                        .store(sample_rate.to_bits(), Ordering::Release);
                }
                Ok(WorkerMsg::CoreOptions { data }) => {
                    log::info!(
                        "[tab {}] CoreOptions: {} categories, {} options",
                        view_for_drain.id,
                        data.categories.len(),
                        data.options.len()
                    );
                    let conv = retro_core::options::CoreOptions {
                        categories: data
                            .categories
                            .into_iter()
                            .map(|c| retro_core::options::CoreCategory {
                                key: c.key,
                                desc: c.desc,
                            })
                            .collect(),
                        options: data
                            .options
                            .into_iter()
                            .map(|o| retro_core::options::CoreOption {
                                key: o.key,
                                desc: o.desc,
                                info: o.info,
                                default_value: o.default_value,
                                values: o
                                    .values
                                    .into_iter()
                                    .map(|v| retro_core::options::CoreOptionValue {
                                        value: v.value,
                                        label: v.label,
                                    })
                                    .collect(),
                                category: o.category,
                            })
                            .collect(),
                    };
                    *view_for_drain.shared_state.options.lock().unwrap() = conv;
                }
                Ok(WorkerMsg::CoreMessage {
                    text,
                    duration_ms,
                    priority,
                    target,
                    msg_type,
                    level,
                    progress,
                }) => {
                    let msg = retro_core::CoreMessage {
                        text,
                        duration_ms,
                        priority,
                        target,
                        msg_type,
                        level,
                        progress,
                        received_at: std::time::Instant::now(),
                    };
                    *view_for_drain.shared_state.core_message.lock().unwrap() = Some(msg);
                    view_for_drain
                        .shared_state
                        .core_message_version
                        .fetch_add(1, Ordering::Relaxed);
                }
                Ok(WorkerMsg::DiskList {
                    images,
                    current,
                    error,
                }) => {
                    let next = match error {
                        Some(e) => crate::types::DiskListState::Error(e),
                        None => crate::types::DiskListState::Ready { images, current },
                    };
                    *view_for_drain.disk_list.lock().unwrap() = next;
                }
                Ok(WorkerMsg::Error { msg }) => {
                    log::error!("[tab {}] Worker error: {}", view_for_drain.id, msg);
                }
                Ok(WorkerMsg::Stopped) => {
                    view_for_drain.game_loaded.store(false, Ordering::SeqCst);
                    log::info!("[tab {}] Worker stopped", view_for_drain.id);
                    view_for_drain
                        .shared_state
                        .base_width
                        .store(0, Ordering::Release);
                    view_for_drain
                        .shared_state
                        .base_height
                        .store(0, Ordering::Release);
                    view_for_drain
                        .shared_state
                        .aspect_ratio_bits
                        .store(0, Ordering::Release);
                    view_for_drain
                        .shared_state
                        .game_fps_bits
                        .store(0, Ordering::Release);
                    view_for_drain
                        .shared_state
                        .game_sample_rate_bits
                        .store(0, Ordering::Release);
                }
                Ok(WorkerMsg::HwReady {
                    handle,
                    size,
                    format,
                }) => {
                    log::info!(
                        "[tab {}] HwReady: handle={:?}, size={:?}, format={}",
                        view_for_drain.id,
                        handle,
                        size,
                        format
                    );
                    *view_for_drain.pending_hw.lock().unwrap() = Some(PendingHwReady {
                        handle,
                        size,
                        format,
                    });
                }
                Ok(WorkerMsg::HwFrame { handle, size }) => {
                    // Zero-copy DMA-BUF from a GL / Vulkan HW core. Hand
                    // it to the renderer on the next frame; the previous
                    // frame's `FrameTex::Hw` is dropped when the new one
                    // replaces it (§11.59).
                    *view_for_drain.pending_hw.lock().unwrap() = Some(PendingHwReady {
                        handle,
                        size,
                        format: 0,
                    });
                }
                Ok(WorkerMsg::HwClosed) => {
                    log::debug!("[tab {}] HwClosed", view_for_drain.id);
                }
                Ok(WorkerMsg::FrameReady) => {
                    let _ = frame_wake_tx_for_drain.try_send(());
                }
                Ok(WorkerMsg::SaveStateDone { result }) => {
                    if result.ok {
                        log::info!(
                            "[tab {}] SaveState: ok ({})",
                            view_for_drain.id,
                            result.file.as_deref().unwrap_or("?")
                        );
                    } else if let Some(ref e) = result.error {
                        log::warn!("[tab {}] SaveState: {}", view_for_drain.id, e);
                    }
                    *view_for_drain.shared_state.last_save_state.lock().unwrap() = Some(result);
                    view_for_drain
                        .shared_state
                        .result_version
                        .fetch_add(1, Ordering::SeqCst);
                }
                Ok(WorkerMsg::LoadStateDone { result }) => {
                    if result.ok {
                        log::info!(
                            "[tab {}] LoadState: ok ({})",
                            view_for_drain.id,
                            result.file.as_deref().unwrap_or("?")
                        );
                    } else if let Some(ref e) = result.error {
                        log::warn!("[tab {}] LoadState: {}", view_for_drain.id, e);
                    }
                    *view_for_drain.shared_state.last_load_state.lock().unwrap() = Some(result);
                    view_for_drain
                        .shared_state
                        .result_version
                        .fetch_add(1, Ordering::SeqCst);
                    view_for_drain
                        .shared_state
                        .load_result_version
                        .fetch_add(1, Ordering::SeqCst);
                }
                Ok(WorkerMsg::SaveList {
                    cards,
                    groups,
                    error,
                }) => {
                    *view_for_drain.save_groups.lock().unwrap() = groups;
                    let next = match error {
                        Some(e) => crate::types::SaveListState::Error(e),
                        None => crate::types::SaveListState::Ready(cards),
                    };
                    *view_for_drain.save_list.lock().unwrap() = next;
                }
                Ok(_) => {}
                Err(_) => return,
            }
        });
        drop(frame_wake_tx);

        let reader = match FrameReader::open(&shm_path) {
            Ok(r) => r,
            Err(e) => {
                log::error!("[tab {}] FrameReader::open failed: {}", view.id, e);
                return;
            }
        };
        loop {
            if stop.load(Ordering::SeqCst) {
                return;
            }

            match frame_wake_rx.recv_timeout(Duration::from_millis(50)) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return;
                }
            }

            if stop.load(Ordering::SeqCst) {
                return;
            }
            if !view.shared_state.active.load(Ordering::Relaxed) {
                continue;
            }

            let mut buf = {
                let mut pool = view.shared_state.video_buffer_pool.lock().unwrap();
                pool.pop().unwrap_or_default()
            };
            match reader.read_into(&mut buf) {
                Some((w, h)) => {
                    let frame = retro_core::video::VideoFrame {
                        width: w,
                        height: h,
                        rgba_data: buf,
                    };
                    *view.shared_state.video_frame.lock().unwrap() = Some(frame);
                }
                None => {
                    if buf.capacity() > 0 {
                        let mut pool = view.shared_state.video_buffer_pool.lock().unwrap();
                        if pool.len() < 4 {
                            pool.push(buf);
                        }
                    }
                }
            }
        }
    });
}
