# retro-egui-kit

egui design system for the desktop frontend: theme palettes, fonts,
icons, and the Win32-aligned widget wrappers.

This crate depends on no other project crate. Iterate on look and
keyboard behaviour in the gallery without building the emulator backend:

```sh
cargo run -p retro-egui-kit --example gallery
```

## Adding a widget

1. Add `widgets/<name>.rs` with a struct implementing `egui::Widget`
   and, where egui has one, a free function for the `ui.foo(...)` form.
2. Re-export both from `widgets/mod.rs`.
3. Add a section to `examples/gallery.rs`.
4. Keep the public API compatible with egui's default path; add new
   options as builder methods, not required parameters.
5. Win32 behaviour fixes belong in the widget, never at the call site.

Colours come from `theme::ThemePalette`; do not add colour literals in
widget code. Use `theme::bold(size)` for bold text, not
`RichText::strong()`.

See `docs/agents/16-widgets.md` for the full contract.
