//! Keyboard helpers: press detection against a `KeyCombo`, per-frame
//! capture for grabbed passthrough cores, and stuck-key flush on grab
//! release.

use app_config::KeyCombo;
use egui::Key;
use retro_frontend::session::SessionView;
use std::sync::Arc;

pub(super) fn binding_pressed(input: &egui::InputState, binding: &KeyCombo) -> bool {
    let Some(key) = Key::from_name(&binding.key) else {
        return false;
    };
    if !input.key_pressed(key) {
        return false;
    }
    let m = &input.modifiers;
    let ctrl_held = m.command || m.ctrl;
    binding.ctrl == ctrl_held && binding.shift == m.shift && binding.alt == m.alt
}

pub(super) fn is_keyboard_grabbed(session: Option<&Arc<SessionView>>) -> bool {
    session.map(|s| s.keyboard_passthrough()).unwrap_or(false)
}

pub(super) fn capture_keyboard_to_session(ctx: &egui::Context, session: &Arc<SessionView>) {
    let mut captured: Vec<retro_frontend::KeyboardEvent> = Vec::new();
    {
        let mut down = session.down_keys.lock().unwrap();
        ctx.input(|i| {
            for event in &i.events {
                if let egui::Event::Key {
                    key,
                    modifiers,
                    pressed,
                    repeat,
                    ..
                } = event
                {
                    if *repeat {
                        continue;
                    }
                    if let Some(ev) = crate::libretro_keys::make_event(*key, *pressed, *modifiers) {
                        if *pressed {
                            down.insert(ev.keycode);
                        } else {
                            down.remove(&ev.keycode);
                        }
                        captured.push(ev);
                    }
                }
            }
        });
    }
    if !captured.is_empty() {
        session.pending_keyboard.lock().unwrap().extend(captured);
        let _ = session.input_wake.send(());
    }
}

pub(super) fn flush_down_keys(session: &Arc<SessionView>) {
    let mut down = session.down_keys.lock().unwrap();
    if down.is_empty() {
        return;
    }
    let mut pending = session.pending_keyboard.lock().unwrap();
    for keycode in down.drain() {
        pending.push(retro_frontend::KeyboardEvent {
            keycode,
            character: 0,
            modifiers: 0,
            pressed: false,
        });
    }
    drop(pending);
    drop(down);
    let _ = session.input_wake.send(());
}
