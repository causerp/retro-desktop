# 8. Where to add things

Procedures. "Which file do I open" is §14.

## 8.1 Core to the compile-time DB

1. Entry in `crates/config/cores.dev.json` (and `cores.release.json` only for
   v1-supported systems):
   - `display_name`
   - `systems` - console ids from the selected console JSON. Drives auto-detect
     and `resolve_core_for_rom`.
   - `compatibility` - `"stable"` / `"experimental"` / `"broken"`.
   - `needs_mouse`
   - `keyboard_passthrough` (§5.7.4)
   - `recommended` - `{ audio_latency, video_filter }`
   - `known_issues`, `notes`
2. Rebuild.
3. Verify `CoreInfo::lookup("<stem>")`.

No runtime lookup path.

## 8.2 Config field

1. Struct field in `crates/config/src/settings/<section>.rs`, with
   `#[serde(default = "...")]`.
2. Default in `config.json`.
3. UI in matching `settings/tabs/`.
4. Read in `bootstrap::setup`, `WorkerConfig`, or the UI.
5. Affects a spawned worker? Add a `WorkerConfig` field, set it in
   `bootstrap::setup`, and (if persistent) map it in
   `WorkerConfig::apply_control`.
6. Never make mandatory.

Shortcuts: §8.12. Pads: §8.11.

## 8.3 New `ControlMsg`

1. Variant + `label()` arm in `crates/core/src/ipc/wire.rs`.
2. Dispatch in `crates/core/src/worker/control.rs::handle`. An
   intentionally incomplete handler is a `log::warn!` there.
3. Persistent spawn setting? Map it in `WorkerConfig::apply_control`
   (`crates/core/src/worker/config.rs`).
4. Typed wrapper in `crates/frontend/src/session/api.rs` (one line).
   UI calls it, or `SessionApi::control` directly.
5. UI trigger. `add_enabled(is_running, ...)` if applicable.
6. Only then replace the temporary warn-only handler.

Do not merge steps 1-5 with 6. The warn-only commit is how reviewers
verify wiring.

`ParentMsg` is a sum type now; a new variant updates the sender and the
worker reader (§6.2).

## 8.4 Libretro feature needing a symbol

1. `load_sym!` (required) or `load_optional_sym!` (spec-optional) in
   `LibretroCore`.
2. Safe wrapper: check `is_loaded`, `// SAFETY:`, return `Result` or
   sensible default.
3. Call from `crates/core/src/worker/core_loop.rs` or the worker handler.
   Never from callbacks or parent.
4. New IPC -> extend variant (§8.3). No second IPC channel.

Keyboard passthrough is the worked example.

## 8.5 Per-session thread

1. Clone `handle.stop`, check at iteration top.
2. Do not hold `handle.worker.lock()` long.
3. UI-read state in `SharedState`. `input_wake` channel unless it
   genuinely does not fit.
4. Document in `session/mod.rs` `//!`.

## 8.6 `retro_*` callback handler

1. Constant in `bindings.rs` if missing.
2. Match, validate `data`, write out-param.
3. `// SAFETY:` on every read.
4. Return `false` for unknown.
5. Never panic.

## 8.7 Menu item

1. `MenuActions` field + merge line in `menu/mod.rs`.
2. Submenu (`menu/`): set `actions.field = true` on click, `ui.close()`.
3. Arm in `apply_menu_actions` - runs after `Panel::show`, no locks.
4. Hint from `self.shortcut_combo(label_key)`. Never hardcoded. Gate by
   `ShortcutGate`:
   - `Always` - always.
   - `App` - only when `shortcuts.enabled`.
   - `EguiZoom` - only when `egui_zoom_enabled`.
   - `EguiQuit` - only when `egui_quit_enabled`.
   - `Osd` / `Essential` - no hints.
   - `None` from combo or gate off -> pass `None`.
5. Stub: `ui.add_enabled(false, ...)`. Not a fake action.
6. Zoom: write `self.config.ui.zoom_factor` via `zoom_step_up` /
   `zoom_step_down` (§6.12).

## 8.8 Settings row

**With description (default)**

1. `*Settings` field, `#[serde(default = "...")]`.
2. Default in `config.json`.
3. In tab:
   ```rust
   let meta = OptionMeta {
       label: self.translations.get_settings("<label_key>").to_string(),
       description: self.translations.get_info("<key>_desc").to_string(),
       default: "<shipped default display text>".to_string(),
   };
   settings_row_meta(ui, &meta, search, new_hover, |ui| { /* widget */ });
   ```
4. Locale keys: `[settings] <label_key>`, `[info] <key>_desc`.
5. `default` = "Checked" / "Unchecked" / combo display text / "".

**Without description** - only for group separators, Reset buttons,
one-off actions. `settings_row(ui, label, search, |ui| {...})`. Rare.

**Warnings** - do not go inside tab bodies. `collect_info_lines`
(§8.20).

## 8.9 Toolbar button

1. `ToolbarAction` variant in `toolbar.rs`.
2. Button inside `Panel::top("toolbar")`. `add_sized`,
   `.on_hover_text`, `.clicked()` sets pending action.
3. Match arm in deferred-apply block at bottom of `render_toolbar`.
4. No accelerator hints on toolbar. Menu only.

## 8.10 UI surface

Pick kind per §5.6. Procedure below.

**OS window**

1. `show_<name>: bool` in `AppUi` (`app/mod.rs`). Default `false`.
2. Persisting? Add `WindowGeometry` to `UiSettings`, default in
   `UiSettings::default()`.
3. `[ui]` title key in every locale file.
4. `render_<name>_window(&mut self, ctx)` in `windows.rs` (tool
   palettes) or `modals.rs` (reference / crash). Body in
   `render_<name>_content(&mut self, ui)`.
5. Inside closure, in order, before content:
   - `self.sync_zoom(ctx);`
   - `if self.rom_dialog.is_none() { self.handle_global_shortcuts(ctx); }`
6. Call wrapper from `AppUi::ui` in `app_run.rs`.
7. `action_open_<name>` in `actions.rs`.

**In-app modal** - `render_<name>_modal` in `modals.rs`. `egui::Window`
+ anchor. Call from `app_run.rs`.

**Overlay** - `egui::Area` `Order::Foreground`. Rect from owner. Call
from owning module, not wrapper.

**Panel** - `egui::Panel::{top, bottom, left, right}` in `app_run.rs`.
Gate on `!is_fullscreen` unless OSD (§11.17). Defer side effects (§6.5).

Cross-cutting:
- `capture_child_window_geometry` for persisting windows.
- Title via `Translations::get_ui`. Own the `String` before the closure.
- One `WindowGeometry` per window.
- `panel_frame_no_right` for `ScrollArea` central panels (§5.1.7).

## 8.11 Console

1. Entry in `consoles.dev.json` (and `consoles.release.json` only for
   v1-supported systems):
   - `display_name`
   - `rom_extensions` (lowercase, matched case-insensitive)
   - `default_pad`
   - `players` (1-4)
   - `preferred_core` (stem in the selected core JSON)
   - `rdb_names` (unique across consoles)
   - `pads`
2. Rebuild.
3. Tests in `consoles.rs`: `lookup_<console>`, `extension_<console>_detected_under_<core>`.
4. `library/mapping.rs` - no code change if `rdb_names` set.

No runtime console DB.

### 8.11.1 Pad layout

Under `pads`:

1. `"<key>": { "display_name": "...", "buttons": [ ... ] }`
2. Per button: `id` (stable), `label`, `libretro` (RETRO_DEVICE_ID_JOYPAD_*),
   `keys` (default keys; `[]` for passthrough), `buttons` (gilrs
   variants: `"South"`, `"DPadUp"`, ...).
3. `default_pad` -> this key if it ships as default.

Conventions:
- 3-button: `J/1`->A, `K/2`->B, `L/3`->C.
- 6-button: add `U/4`->X, `I/5`->Y, `O/6`->Z.
- SNES: `J/1`->A, `K/2`->B, `U/4`->X, `I/5`->Y; `L/3`->L, `O/6`->R.

P2-P4 ship no keyboard bindings. Rule lives in
`input_helpers::effective_rows_for_game_and_player`, not JSON.

## 8.12 Rebindable shortcut

1. `SHORTCUTS` entry in `shortcuts.rs`: `label_key`, `default_binding`,
   `combo`, `gate`.
2. Locale key.
3. Wire in `handle_global_shortcuts` or `handle_input`:
   - `Always` / `App`: `self.shortcut_pressed(ctx, label_key)`. Effect
     gated on `shortcuts.enabled` for `App`.
   - `Always` skips while passthrough grabbed (§5.4.5).
   - `EguiZoom`: gated on `egui_zoom_enabled`. Write
     `config.ui.zoom_factor`. Never `ctx.set_zoom_factor` (§6.12).
4. Menu hint (if exposed): `shortcut_combo(label_key)` + same gate
   (§8.7 step 4).
5. Settings -> Shortcuts picks up automatically.
6. Global = fires from child viewports via existing
   `handle_global_shortcuts`. No new call site.

No user-visible shortcut bypasses `SHORTCUTS`. If it cannot be a
`KeyCombo`, handle in `handle_input` and document why.

## 8.13 List view

Use `SelectableTable`. Library is reference.

1. Row type `T`.
2. Columns: `ColumnSpec { label, kind: Flexible { min_width } | Fixed(w) }`.
3. Selection + sort state (from config or per-tab state).
4. Instantiate with `render_row`.
5. Handle `TableAction::{None, Select, Activate, Sort}`.
6. Cells: `render_meta_cell` (end-ellipsis + tooltip) for metadata;
   `ellipsize + painter.text` (middle-ellipsis) for primary name.
7. `Frame::fill(palette.panel)` inside `bg` parent.

Provided: click-select, double-click activate, arrow keys, Home/End,
PageUp/Down, Enter, instant scroll, minimum scroll, header paint,
hover tint, separators, sort indicator.

Do not patch around `SelectableTable` for one feature. Extend the widget.

## 8.14 Editable combo

For numeric setting with curated presets.

1. `*Settings` field.
2. Replace `DragValue` with `editable_combo(ui, "<id>", &mut value,
   &[presets], "<suffix>", width, popup_width, format, parse, clamp)`.
3. `OptionMeta` per §8.8.

See §5.6.4 and §6.11. Extend generic for other numeric types, do not
fork.

## 8.15 Settings nav button

1. `SettingsTab` variant in `crates/frontend/src/types.rs`.
2. `render_settings_tab_<name>` in `settings/tabs/<name>.rs`.
3. `nav_labels` entry in `settings/nav.rs`.
4. `[ui]` key in every locale.
5. Match arm in `settings/mod.rs::render_settings_content`.
6. `[info] <name>_intro` + arm in `settings/info/collect.rs::section_info`.

Do not use `selectable_label` or `Button::frame(false)` for nav
(§11.31).

## 8.16 Library column

1. `ColumnSpec` in columns array.
2. `row.col(|ui| {...})` in same position in `render_row`.
3. Sortable? Extend `SortColumn`, `sort_to_visible_index` /
   `visible_index_to_sort_column`, `build_filtered_rows`.
4. Widths: primary name `Flexible`, rest `Fixed`.
5. `[ui]` column header key.

Do not add a sortable column without the `ScanEntry` field that backs
it.

## 8.17 Zoom behavior

See §5.4.7, §6.12.

- Min / max: `menu/mod.rs::ZOOM_MIN`, `ZOOM_MAX`.
- Step: `ZOOM_STEP_PCT`.
- Presets: `settings/tabs/interface/appearance.rs` array.
- Triggers: `handle_global_shortcuts` (keyboard),
  `apply_menu_actions` (menu), `interface/appearance.rs` (field).
  All write `config.ui.zoom_factor`. Never `ctx.set_zoom_factor`.

## 8.18 Theme colors

1. Palette function in `crates/egui-kit/src/theme/palettes.rs`.
2. Update six hex + `dark`. Contrast rules §5.1.9.
3. Rebuild. Check Fusion light + theme.

No color literals in widget code. If you need a new role, extend
`ThemePalette` (rare; `warning_color` is a function, not a field).

## 8.19 New theme

§5.1.9. Summary:

1. `crates/egui-kit/src/theme/mod.rs` `Theme` variant.
2. Arms in `label()`, `config_value()`, `from_config()`, `palette()`.
3. Palette fn.
4. `SYSTEM` / `DARK` / `LIGHT` entry.

Light theme: `bg` darker than `panel`. Dark: `bg` darker than `panel`.

## 8.20 Settings info-panel warning

1. Condition in `collect_info_lines`.
2. `InfoLine::Warning` for `⚠` glyph + warning color. `InfoLine::Info`
   for context notes.
3. Do not add banners in tab bodies.
4. Per-row markers (`!` on binding rows) are row decoration, not
   banners. Keep in row renderer; info panel shows count only.

## 8.21 File / View menu action

Same as §8.7. Gate on `MenuContext::is_running` / `can_open_rom`.
Chrome toggles: mutate `config.ui.<field>` in closure. Collect-then-apply
if the toggle affects a panel below.

## 8.22 Help menu entry

Keyboard Shortcuts / About via `menu/` per §8.7. New help modal: pick
surface per §5.6 (usually OS window, non-blocking reference).

## 8.23 Translation

§5.5. Summary:

1. `locales/en-US.json` first.
2. All shipped locale files. English placeholder is WIP, not final.
3. Test DE / RU / EL for overflow.
4. `_desc` keys: keep under ~120 chars (info panel 112 px).

## 8.24 Status bar variable

`gameplay/display.rs::gameplay_status_text` - `vars` array.

1. Compute value before `vars`. Missing data = `"-"`.
2. `(name, value.as_str())` entry. Bump array length.
3. Update `status_bar_format_hint` in every locale.
4. Optional preset in `settings/tabs/interface/status_bar.rs`.

Substitution is `.replace("{name}", value)`. No template engine.

New `SharedState` data (e.g. live FPS): atomic on `SharedState`,
populate from worker via drain thread, expose as variable. Live FPS
flickers; add only if users ask.

## 8.25 Video display option

`[video]` is minimal (`aspect_ratio`, `keep_aspect`, HW fields).
Do not add fields requiring shader pipeline, core options, or HW
(§5.9).

1. `VideoSettings` field, default.
2. `config.json`.
3. Row in `settings/tabs/video.rs`.
4. Wire in `render_gameplay` / `compute_display_rect` /
   `try_apply_preset`.
5. Locale keys.
6. Status bar variable if user-facing (§8.24).

Do not add "stretch to fill" boolean - `aspect_ratio = "stretch"` exists.
Do not add "integer scale only" - all non-stretch is integer.

Display-layer decision or core-option concern? Frame content (internal
resolution, texture filter, deinterlacing) is core-option. See §9
Done (writable core options).

## 8.26 Save-state field or card

**Binary RDST field**

1. Add to `crates/core/src/worker/save_format.rs` header/encode/parse.
2. Bump `FORMAT_VERSION`; no legacy fallback (§11.79).
3. Write/read it in `worker/save_state.rs`.
4. Tests: round-trip, short file, bad magic.

**JSON index field**

1. Add to `save_index::SaveEntry` with `#[serde(default)]`.
2. Populate in `save_state::do_save`.
3. Expose via `SaveCard` in `save_state::list_saves`.
4. Render in `ui-egui/src/osd/grid.rs` if user-facing.

**OSD card**

1. `crates/core/src/savestate.rs::SaveCard`.
2. Fill it in `worker/save_state.rs::list_saves`.
3. Add text/layout in `ui-egui/src/osd/grid.rs`.
4. Keep the 3x3/4:3 layout and card border contract.
