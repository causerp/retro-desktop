//! Gamepad polling via `gilrs`. Writes per-port joypad masks into a
//! process-wide static that both UIs read from their frame loop.
//! Also owns the "capture the next button press" slot used by the
//! binding editor (`begin_gamepad_capture` / `cancel_gamepad_capture`).

use gilrs::{Button, EventType, GamepadId, Gilrs};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

static GAMEPAD_STATE: OnceLock<[AtomicU32; 4]> = OnceLock::new();
static GAMEPAD_BUTTONS: OnceLock<[AtomicU32; 4]> = OnceLock::new();
static CAPTURE_TX: OnceLock<Mutex<Option<mpsc::Sender<Button>>>> = OnceLock::new();

fn gamepad_state() -> &'static [AtomicU32; 4] {
    GAMEPAD_STATE.get_or_init(|| std::array::from_fn(|_| AtomicU32::new(0)))
}

fn gamepad_buttons() -> &'static [AtomicU32; 4] {
    GAMEPAD_BUTTONS.get_or_init(|| std::array::from_fn(|_| AtomicU32::new(0)))
}

/// Stable bit for a physical pad button name. Used to apply the
/// console/profile button mappings instead of hardcoded defaults.
pub fn gamepad_button_bit(name: &str) -> Option<u32> {
    Some(match name {
        "South" => 0,
        "East" => 1,
        "North" => 2,
        "West" => 3,
        "LeftTrigger" => 4,
        "RightTrigger" => 5,
        "LeftTrigger2" => 6,
        "RightTrigger2" => 7,
        "Select" => 8,
        "Start" => 9,
        "Mode" => 10,
        "LeftThumb" => 11,
        "RightThumb" => 12,
        "DPadUp" => 13,
        "DPadDown" => 14,
        "DPadLeft" => 15,
        "DPadRight" => 16,
        _ => return None,
    })
}

fn read_gamepad_buttons(gamepad: &gilrs::Gamepad<'_>) -> u32 {
    let mut buttons = 0u32;
    for button in [
        Button::South,
        Button::East,
        Button::North,
        Button::West,
        Button::LeftTrigger,
        Button::RightTrigger,
        Button::LeftTrigger2,
        Button::RightTrigger2,
        Button::Select,
        Button::Start,
        Button::Mode,
        Button::LeftThumb,
        Button::RightThumb,
        Button::DPadUp,
        Button::DPadDown,
        Button::DPadLeft,
        Button::DPadRight,
    ] {
        if gamepad.is_pressed(button) {
            if let Some(bit) = gamepad_button_bit(gilrs_button_name(button)) {
                buttons |= 1 << bit;
            }
        }
    }
    buttons
}

fn capture_slot() -> &'static Mutex<Option<mpsc::Sender<Button>>> {
    CAPTURE_TX.get_or_init(|| Mutex::new(None))
}

/// One-shot capture for the binding editor: returns a receiver that
/// fires on the next button press. Only one capture can be active at
/// a time; a second call replaces the first.
pub fn begin_gamepad_capture() -> mpsc::Receiver<Button> {
    let (tx, rx) = mpsc::channel();
    *capture_slot().lock().unwrap() = Some(tx);
    rx
}

pub fn cancel_gamepad_capture() {
    *capture_slot().lock().unwrap() = None;
}

pub fn gilrs_button_name(b: Button) -> &'static str {
    match b {
        Button::South => "South",
        Button::East => "East",
        Button::North => "North",
        Button::West => "West",
        Button::LeftTrigger => "LeftTrigger",
        Button::RightTrigger => "RightTrigger",
        Button::LeftTrigger2 => "LeftTrigger2",
        Button::RightTrigger2 => "RightTrigger2",
        Button::Select => "Select",
        Button::Start => "Start",
        Button::Mode => "Mode",
        Button::LeftThumb => "LeftThumb",
        Button::RightThumb => "RightThumb",
        Button::DPadUp => "DPadUp",
        Button::DPadDown => "DPadDown",
        Button::DPadLeft => "DPadLeft",
        Button::DPadRight => "DPadRight",
        _ => "Unknown",
    }
}

fn read_gamepad_mask(gamepad: &gilrs::Gamepad<'_>) -> u32 {
    let mut mask: u32 = 0;
    if gamepad.is_pressed(Button::South) {
        mask |= 1 << 8;
    }
    if gamepad.is_pressed(Button::East) {
        mask |= 1 << 0;
    }
    if gamepad.is_pressed(Button::North) {
        mask |= 1 << 1;
    }
    if gamepad.is_pressed(Button::West) {
        mask |= 1 << 9;
    }
    if gamepad.is_pressed(Button::Start) {
        mask |= 1 << 3;
    }
    if gamepad.is_pressed(Button::Select) {
        mask |= 1 << 2;
    }
    if gamepad.is_pressed(Button::DPadUp) {
        mask |= 1 << 4;
    }
    if gamepad.is_pressed(Button::DPadDown) {
        mask |= 1 << 5;
    }
    if gamepad.is_pressed(Button::DPadLeft) {
        mask |= 1 << 6;
    }
    if gamepad.is_pressed(Button::DPadRight) {
        mask |= 1 << 7;
    }
    if gamepad.is_pressed(Button::LeftTrigger) {
        mask |= 1 << 10;
    }
    if gamepad.is_pressed(Button::RightTrigger) {
        mask |= 1 << 11;
    }
    mask
}

fn next_free_port(assignment: &HashMap<GamepadId, u8>) -> Option<u8> {
    (0..4u8).find(|&p| !assignment.values().any(|v| *v == p))
}

/// Start the gamepad polling thread. Idempotent: the second call is a
/// no-op. Call once at app startup.
pub fn spawn_gamepad_thread() {
    if GAMEPAD_STATE.get().is_some() {
        return;
    }
    let _ = GAMEPAD_STATE.set(std::array::from_fn(|_| AtomicU32::new(0)));
    let _ = GAMEPAD_BUTTONS.set(std::array::from_fn(|_| AtomicU32::new(0)));

    std::thread::spawn(move || {
        let mut gilrs = match Gilrs::new() {
            Ok(g) => g,
            Err(e) => {
                log::warn!("gilrs init failed (no gamepad?): {}", e);
                return;
            }
        };

        let mut assignment: HashMap<GamepadId, u8> = HashMap::new();

        loop {
            while let Some(ev) = gilrs.next_event() {
                if let EventType::ButtonPressed(button, _) = ev.event {
                    let mut slot = capture_slot().lock().unwrap();
                    if let Some(tx) = slot.take() {
                        let _ = tx.send(button);
                    }
                }
            }

            let connected: Vec<GamepadId> = gilrs
                .gamepads()
                .filter(|(_, g)| g.is_connected())
                .map(|(id, _)| id)
                .collect();
            assignment.retain(|id, _| connected.contains(id));
            for id in &connected {
                if assignment.contains_key(id) {
                    continue;
                }
                if let Some(port) = next_free_port(&assignment) {
                    assignment.insert(*id, port);
                }
            }

            let mut masks = [0u32; 4];
            let mut buttons = [0u32; 4];
            for (id, port) in &assignment {
                if let Some(gp) = gilrs.connected_gamepad(*id) {
                    masks[*port as usize] = read_gamepad_mask(&gp);
                    buttons[*port as usize] = read_gamepad_buttons(&gp);
                }
            }
            for (i, slot) in gamepad_state().iter().enumerate() {
                slot.store(masks[i], Ordering::Relaxed);
            }
            for (i, slot) in gamepad_buttons().iter().enumerate() {
                slot.store(buttons[i], Ordering::Relaxed);
            }

            std::thread::sleep(Duration::from_millis(16));
        }
    });
}

/// Current joypad mask for `port`, zero when no gamepad is assigned.
pub fn current_gamepad_joypad(port: u8) -> u32 {
    let idx = port as usize;
    if idx < 4 {
        gamepad_state()[idx].load(Ordering::Relaxed)
    } else {
        0
    }
}

/// Raw physical button bits for `port`, independent of any game mapping.
pub fn current_gamepad_buttons(port: u8) -> u32 {
    let idx = port as usize;
    if idx < 4 {
        gamepad_buttons()[idx].load(Ordering::Relaxed)
    } else {
        0
    }
}
