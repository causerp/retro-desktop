//! Build-time parsers. Submodules are `#[path]`-included because
//! `build.rs` is the build-script crate root, so bare `mod cores;`
//! would resolve to the runtime module.

#![allow(
    clippy::format_push_string,
    clippy::manual_assert,
    clippy::uninlined_format_args,
    clippy::used_underscore_binding
)]

#[path = "build/consoles.rs"]
mod consoles;
#[path = "build/cores.rs"]
mod cores;
#[path = "build/locales.rs"]
mod locales;

fn main() {
    cores::parse_cores();
    consoles::parse_consoles();
    locales::parse_locales();
}
