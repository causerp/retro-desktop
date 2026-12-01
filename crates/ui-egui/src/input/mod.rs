//! Gamepad polling and the captured-button queue shared by the binding
//! editor. Runtime code lives in `retro_frontend::input::gamepad`.

mod handle;
mod keyboard;
mod shortcuts;

pub use retro_frontend::input::gamepad::spawn_gamepad_thread;
pub(crate) use retro_frontend::input::gamepad::{
    begin_gamepad_capture, cancel_gamepad_capture, gilrs_button_name,
};
pub(crate) use retro_frontend::input::gamepad::{
    current_gamepad_buttons, current_gamepad_joypad, gamepad_button_bit,
};
