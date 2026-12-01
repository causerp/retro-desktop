//! Forwards per-frame input (joypad masks, mouse deltas, keyboard
//! events) and queued control messages (`UnloadGame`, `LoadGame`,
//! `Reset`, `ForceCrash`, `SetPaused`) to the worker's stdin.

use crate::session::SessionHandle;
use retro_core::ipc::{write_msg, ControlMsg, MouseInput, ParentMsg};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

pub(super) fn spawn(fwd: Arc<SessionHandle>, input_wake_rx: mpsc::Receiver<()>) {
    std::thread::spawn(move || {
        let mut was_running = false;
        let mut last_ports: [u32; 4] = [0; 4];
        let mut last_mouse_buttons: u8 = 0;
        let mut was_active = false;
        loop {
            let _ = input_wake_rx.recv_timeout(Duration::from_millis(16));
            if fwd.stop.load(Ordering::SeqCst) {
                break;
            }
            let mut w_guard = fwd.worker.lock().unwrap();
            let Some(w) = w_guard.as_mut() else { continue };
            let mut stdin = w.stdin.lock().unwrap();

            let is_running = fwd.view.shared_state.running.load(Ordering::SeqCst);
            if was_running && !is_running {
                let _ = write_msg(&mut *stdin, &ParentMsg::control(ControlMsg::UnloadGame));
            }
            was_running = is_running;

            if let Some(pending) = fwd.pending_rom.lock().unwrap().take() {
                let _ = write_msg(
                    &mut *stdin,
                    &ParentMsg::control(ControlMsg::LoadGame {
                        path: pending.path.to_string_lossy().into_owned(),
                        core_options: pending.core_options,
                        console: pending.console,
                        multi_extract: pending.multi_extract,
                        cheats: pending.cheats,
                    }),
                );
                if fwd.view.osd_open.load(Ordering::SeqCst) {
                    let _ = write_msg(
                        &mut *stdin,
                        &ParentMsg::control(ControlMsg::SetPaused { paused: true }),
                    );
                }
            }
            if fwd
                .view
                .shared_state
                .reset_requested
                .swap(false, Ordering::SeqCst)
            {
                let _ = write_msg(&mut *stdin, &ParentMsg::control(ControlMsg::Reset));
            }
            if fwd
                .view
                .shared_state
                .force_crash
                .swap(false, Ordering::SeqCst)
            {
                let _ = write_msg(&mut *stdin, &ParentMsg::control(ControlMsg::ForceCrash));
            }

            let is_active = fwd.view.shared_state.active.load(Ordering::Relaxed);

            let ports: [u32; 4] = std::array::from_fn(|i| {
                fwd.view.shared_state.joypad_ports[i].load(Ordering::Relaxed)
            });
            if is_active && (ports != last_ports || !was_active) {
                let _ = write_msg(&mut *stdin, &ParentMsg::input(ports));
                last_ports = ports;
            }

            if is_active {
                let dx = fwd.view.shared_state.mouse_dx.swap(0, Ordering::Relaxed);
                let dy = fwd.view.shared_state.mouse_dy.swap(0, Ordering::Relaxed);
                let buttons = fwd.view.shared_state.mouse_buttons.load(Ordering::Relaxed);
                if dx != 0 || dy != 0 || buttons != last_mouse_buttons {
                    let _ = write_msg(
                        &mut *stdin,
                        &ParentMsg::mouse(MouseInput { dx, dy, buttons }),
                    );
                    last_mouse_buttons = buttons;
                }
            }

            // Batched keyboard drain (fewer messages under fast typing).
            let kb_batch: Option<Vec<retro_core::ipc::KeyboardEvent>> = {
                let mut q = fwd.view.pending_keyboard.lock().unwrap();
                if q.is_empty() {
                    None
                } else {
                    Some(std::mem::take(&mut *q))
                }
            };
            if let Some(events) = kb_batch {
                let _ = write_msg(&mut *stdin, &ParentMsg::keyboard(events));
            }

            was_active = is_active;
        }
    });
}
