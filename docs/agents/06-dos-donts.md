# 6. Hard do's and don'ts

Positive form. Each rule maps to a §11 landmine.

## 6.1 Unsafe

- `unsafe` only in `crates/core`. Workspace denies; core overrides.
  Exception: the `AttachConsole` shim in `apps/desktop-egui/src/main.rs`.
- `// SAFETY:` on every `unsafe` block. `clippy::undocumented_unsafe_blocks = deny`.
- `debug_assert!` only for internal invariants whose violation is UB.
  User-reachable invariants: `if` + `log::error!` + early return (§11.4).
- `OnceLock` over `unsafe static mut`.

## 6.2 IPC

- Small, typed messages.
- New `ParentMsg` variant -> sender + `crates/core/src/worker/mod.rs`
  reader. Grep `ParentMsg::`.
- One payload per message. No all-`None` constructor.
- New `ControlMsg` -> §8.3. Wire through IPC and dispatch in
  `worker/control.rs`; an intentionally incomplete handler is a
  `log::warn!` there.
- Never `std::thread::sleep()` to fix a race. Add an ack message.
- 4-byte LE length prefix + 64 MB message cap stay.

## 6.3 Shared-memory video

- Seqlock stays: writer odd seq -> pixels -> even seq (Release);
  reader Acquire, check even, copy, re-check. Any deviation is tearing
  (§11.58).
- `last_seq` fast-path in `FrameReader::read` stays.
- `MAX_PIXELS` >= 8 MP (§11.3).
- Oversized frame: warn once, drop.

## 6.4 Audio

- Audio device owned by worker. Kernel closes with process.
- Do not close cpal stream on pause / tab-switch. `set_muted` instead.
- `cpal::Stream` is `!Sync`; stays out of `SharedState`.

## 6.5 UI / threading

- Never block UI. `rfd::FileDialog::pick_file()` on worker via
  `begin_open_rom` (§11.12).
- Never hold a `Mutex` across an egui frame if a background thread
  needs it at ~60 Hz.
- Side effects go through `SessionApi`. Never `registry.spawn()` from
  UI code.
- Release grab before any transition out of `RunningGame`.
- Collect-inside / apply-after in `menu/`, `toolbar.rs`,
  `tab_bar/`. Applying inside holds locks the closure needs.
- Read-at-frame-start, apply-at-frame-end for panels below content
  (info panel). One-frame lag is idiomatic.
- Lists use `SelectableTable` (§6.9). Keyboard, header, scroll-to-row
  are not worth hand-rolling.
- Child viewports call `sync_zoom(ctx)` and `handle_global_shortcuts(ctx)`
  at closure top. Per-viewport in egui (§11.41, §11.42).
- No >1 frame work on UI thread. Archive extraction in worker; ROM
  scanning in background; RDB parsing before event loop.

## 6.6 Config

- Broken `config.json` backed up before overwrite (§11.6).
- New field: `#[serde(default = "...")]`. Add to `config.json`.
- New rebindable shortcut: `SHORTCUTS` entry + locale key. Settings ->
  Shortcuts tab picks up automatically. No hand-built row.
- New console: add to `consoles.dev.json`; mirror to `consoles.release.json`
  only for v1-supported systems (§8.11). Rebuild.
- New pad: `pads.<key>` under console. `default_pad` if it ships as
  default.
- Persistent UI state (`ui.toolbar_enabled`, etc.) belongs in
  `UiSettings`, not `GlobalSettings`.
- `atomic_write_json` temp file PID-suffixed (§11.39). Any new atomic
  write does the same.

## 6.7 Logging

- `log` crate everywhere except two documented exceptions.
- Worker stderr: `LEVEL|target|message`.

## 6.8 Grab, keyboard passthrough, core swap

**Grab**
- `Confined` + warp. Never `Locked` (§11.20).
- Keep the spike filter in `handle_input` (§11.21).
- Ctrl+Alt = rising-edge (`was_ctrl_alt_held`, §11.22).

**Keyboard passthrough**
- `flush_down_keys` on every release via `release_grab`. No bypassing
  path (§11.24).
- Modifiers are real events. No filter in `libretro_keys::make_event`
  (§11.25).

**Core swap**
- `respawn_internal` is the only swap path. Clears `keyboard_cb`,
  replaces Arc (§11.23).
- Never cache `Arc<SessionView>` across frames. Re-fetch via
  `active_session()` (§11.23).
- `core_systems()` / `keyboard_passthrough()` derive from `core_path`
  per call (§11.27).
- `resolve_core_for_rom` matches all consoles. `console_for_rom` only
  `core_systems()` (§11.26).

## 6.9 Lists and tables

- Use `SelectableTable`. Do not hand-roll `TableBuilder` + click + arrows.
- `.sense(Sense::click())` on `TableBuilder`, not per-cell (§11.37).
- `.animate_scrolling(false)` for instant keyboard scroll (§11.36).
- `scroll_to_row(idx, None)` for minimum scroll (§11.35).
- Header bg: one rect, extended `HEADER_H + 8.0` tall. Not per-cell
  (§5.6.3).
- `Column::exact(width)` from `compute_column_widths`. Not
  `Column::remainder()`.
- Cell text: `palette.readable_text(palette.panel)`, not
  `ui.visuals().text_color()`.
- Table in `Frame::fill(palette.panel)` inside a `bg` panel. Qt
  listview look.
- `striped(true)` stays (§11.48).

## 6.10 Settings rows and info panel

- `settings_row_meta(ui, &meta, search, new_hover, |ui| {...})` for any
  described row (§5.6.1).
- `OptionMeta` = `label`, `description`, `default`. `default` is
  shipped default's display text ("Checked" / combo text / "").
- Translations: `[info] <key>_desc` (§5.5).
- Warnings via `collect_info_lines`. Not in tab bodies (§8.20).
- `InfoLine::Warning` for glyph items, `InfoLine::Info` for context.
- `highlight_job(text, search, ui.visuals().text_color())` for
  search-dimmed labels. Plain `ui.label` does not dim (§11.44).
- Nav strip painted manually (§11.31).
- Row widget via `ui.horizontal` or `ui.new_child`, not `ui.put`
  (§11.32).
- No hardcoded colors for warnings. `palette.warning_color()`.
- Info panel scroll fade disabled locally.

## 6.11 Editable combos

- Use `editable_combo` for numeric settings with curated presets (§5.6.4).
- Supply a `clamp`. User cannot type out-of-range into config.
- Do not parse-apply per keystroke. Commit on Enter.
- Re-sync buffer on external change via `last_synced` cache. Keep it.
- Popup width: `set_width(width - frame_overhead)` (§11.33).
- Do not fork for another numeric type. Extend the generic.

## 6.12 Zoom

- `config.ui.zoom_factor` = source of truth. Every zoom action writes
  here.
- `sync_zoom(ctx)` at start of every viewport's frame (§11.42).
- `sync_zoom` is the only writer to `ctx.set_zoom_factor` (§11.45).
- `zoom_step_up` / `zoom_step_down` for keyboard and menu. Never
  multiply by 1.1 (drifts).
- `o.zoom_with_keyboard = false` in `apply_egui_options` (§11.34).
- Keyboard zoom gated on `shortcuts.egui_zoom_enabled`. Menu Zoom not
  gated. Settings field not gated.
- `handle_global_shortcuts(ctx)` in every child viewport (§11.41).
- Do not extend the preset list above 300. Typed clamps to 400.

## 6.13 Multi-instance safety

Two instances may run. Own workers, audio, PID-scoped SHM. Only disk
shared.

- PID-suffix every atomic-write temp (§11.39).
- `config.json` writes: last-write-wins. Known limitation.
- No process-wide singleton assuming single-instance. No file locks,
  PID files, un-suffixed sockets.

## 6.14 egui 0.37 quirks

Re-verify on egui bump.

- Per-item ids: `ui.scope_id().with(("ns", idx))`, not `egui::Id::new`
  (§11.46).
- `ctx.style_of(theme)` for a `Style` outside a widget. `ctx.style()`
  removed.
- `ui.style_mut()` for subtree scoped overrides.
  `ctx.all_styles_mut(...)` for app-wide.
- `animation_time` does not disable `ScrollArea` animation (§11.36).
- `Response::contains_pointer()` for row hover with interactive
  children (§11.40).
- `ui.new_child(...)` not `ui.put(...)` (§11.32).
- Verify new APIs against docs.rs for the pinned version.
- No `Sense::click()` on table cells (§11.37).

## 6.15 Custom controls

- Every interactive control lives in `crates/egui-kit/src/widgets/`. No
  `egui::Foo` or `ui.foo(...)` in surface code (§16).
- Wrapper API matches egui 1:1 for the default path. Adding a required
  parameter is a §16.1 violation.
- Win32 fixes go in the wrapper. Call sites never change when a
  control's behavior changes.
- New options: builder method or opts-struct field with a `Default`.
  Adding one must not touch call sites that use defaults.
- The `ComboBox` has two APIs: `.show_ui()` (egui-compatible, stock
  behavior) and `.items().show()` (Win32 behavior, returns
  `Option<String>`). See §16.3.
- No egui counterpart -> options struct or builder as documented per
  control. Freely deviate from egui.

## 6.16 Multi-frontend

- Logic in `retro-frontend`. UI crates render, capture events, viewport
  commands. §17.
- Shared actions: explicit params, no `&self`, no `AppUi`. §17.4.
- No-op guard first; save inside the action. §17.5.
- `session_id == 0` = no active session; config still writes. §17.5.
- UI commands go through `SessionApi`; `SessionCmd` is crate-private. §17.9.
- Regular cores get joypad masks; only `keyboard_passthrough` cores get
  `KeyboardEvent`. §17.8.
- No cross-UI dependencies. §17.1.
- Worker mode lives in `apps/desktop-egui/src/main.rs`, not in UI crates. §17.6.
