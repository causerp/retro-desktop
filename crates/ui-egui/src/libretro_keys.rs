//! Mapping from `egui::Key` to libretro keyboard scancodes.
//!
//! libretro uses SDL 1.2-style keycodes (`RETROK_*`). This module
//! produces `retro_frontend::KeyboardEvent` values that the worker passes
//! straight to the core's registered keyboard callback.

use egui::{Key, Modifiers};
use retro_frontend::KeyboardEvent;

pub const RETROKMOD_SHIFT: u16 = 0x01;
pub const RETROKMOD_CTRL: u16 = 0x02;
pub const RETROKMOD_ALT: u16 = 0x04;
pub const RETROKMOD_META: u16 = 0x08;

fn keycode(key: Key) -> u32 {
    match key.name() {
        "Escape" => 27,
        "Tab" => 9,
        "Backspace" => 8,
        "Enter" => 13,
        "Space" => 32,
        "ArrowUp" => 273,
        "ArrowDown" => 274,
        "ArrowRight" => 275,
        "ArrowLeft" => 276,
        "Insert" => 277,
        "Home" => 278,
        "End" => 279,
        "PageUp" => 280,
        "PageDown" => 281,
        "Delete" => 127,
        "F1" => 282,
        "F2" => 283,
        "F3" => 284,
        "F4" => 285,
        "F5" => 286,
        "F6" => 287,
        "F7" => 288,
        "F8" => 289,
        "F9" => 290,
        "F10" => 291,
        "F11" => 292,
        "F12" => 293,
        "F13" => 294,
        "F14" => 295,
        "F15" => 296,
        "0" | "Num0" => 48,
        "1" | "Num1" => 49,
        "2" | "Num2" => 50,
        "3" | "Num3" => 51,
        "4" | "Num4" => 52,
        "5" | "Num5" => 53,
        "6" | "Num6" => 54,
        "7" | "Num7" => 55,
        "8" | "Num8" => 56,
        "9" | "Num9" => 57,
        "," => 44,
        "." => 46,
        "/" => 47,
        ";" => 59,
        "=" => 61,
        "-" => 45,
        "[" => 91,
        "]" => 93,
        "\\" => 92,
        "`" => 96,
        "'" => 39,
        "+" => 43,
        // Modifier keycodes. SDL has separate left/right for each; egui
        // does not expose the distinction, so we always report the left
        // variant. DOS games care about "Ctrl held", not which one.
        "Ctrl" => 306,
        "Shift" => 304,
        "Alt" => 308,
        "MacCmd" | "Command" | "Super" | "Win" | "Meta" => 310,
        "A" | "a" => 97,
        "B" | "b" => 98,
        "C" | "c" => 99,
        "D" | "d" => 100,
        "E" | "e" => 101,
        "F" | "f" => 102,
        "G" | "g" => 103,
        "H" | "h" => 104,
        "I" | "i" => 105,
        "J" | "j" => 106,
        "K" | "k" => 107,
        "L" | "l" => 108,
        "M" | "m" => 109,
        "N" | "n" => 110,
        "O" | "o" => 111,
        "P" | "p" => 112,
        "Q" | "q" => 113,
        "R" | "r" => 114,
        "S" | "s" => 115,
        "T" | "t" => 116,
        "U" | "u" => 117,
        "V" | "v" => 118,
        "W" | "w" => 119,
        "X" | "x" => 120,
        "Y" | "y" => 121,
        "Z" | "z" => 122,
        _ => 0,
    }
}

fn modifiers_bits(m: Modifiers) -> u16 {
    let mut bits = 0u16;
    if m.shift {
        bits |= RETROKMOD_SHIFT;
    }
    if m.ctrl || m.command {
        bits |= RETROKMOD_CTRL;
    }
    if m.alt {
        bits |= RETROKMOD_ALT;
    }
    if m.mac_cmd {
        bits |= RETROKMOD_META;
    }
    bits
}

fn character_for(key: Key, shift: bool) -> u32 {
    let name = key.name();
    if name.len() == 1 {
        let c = name.chars().next().unwrap();
        if c.is_ascii_alphabetic() {
            return if shift {
                c.to_ascii_uppercase() as u32
            } else {
                c.to_ascii_lowercase() as u32
            };
        }
    }
    match key {
        Key::Space => 32,
        Key::Enter => 13,
        Key::Tab => 9,
        Key::Backspace => 8,
        Key::Escape => 27,
        _ => 0,
    }
}

/// Convert an `egui::Event::Key` into a `retro_frontend::KeyboardEvent`.
///
/// Modifier keys (`Ctrl`, `Shift`, `Alt`, `Meta`) ARE forwarded so DOS
/// apps that inspect modifier state directly see them. Unmappable keys
/// return `None`. Callers are expected to track held keycodes and flush
/// key-up events on grab release so a held key does not leave the core
/// with a "stuck" key after focus loss.
pub fn make_event(key: Key, pressed: bool, modifiers: Modifiers) -> Option<KeyboardEvent> {
    let keycode = keycode(key);
    if keycode == 0 {
        return None;
    }
    Some(KeyboardEvent {
        keycode,
        character: character_for(key, modifiers.shift),
        modifiers: modifiers_bits(modifiers),
        pressed,
    })
}
