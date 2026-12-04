# 14. Where to edit X

Cheat sheet. Full procedures in §8. Paths under `egui-kit/` refer to
the external dependency's repository. Update this table in the same PR
that moves an edit site.

| I want to add... | File |
|---|---|
| A user-triggerable action | `crates/ui-egui/src/actions.rs` (new `action_*`); call from `menu/render_item.rs`, `toolbar.rs`, `osd/*`. Backend commands go through `SessionApi`. |
| A menu item | `crates/frontend/src/models/menu_items.rs` (variant) + `ui-egui/src/menu/render_item.rs` (arm) + `MenuActions` field + `apply_menu_actions` in `ui-egui/src/menu/mod.rs` |
| A toolbar button | `toolbar.rs` (`render_toolbar`, `ToolbarAction`) |
| An OSD page | `osd/<name>.rs` (items, page_title_key, handle_esc, activate, render_body); `OsdPage` variant in `crates/frontend/src/types.rs`; arms in `osd_items`, `osd_page_title_key`, `render_body` dispatch, `apply_page_action` |
| An OSD item | `osd/main.rs` / `close_game.rs` - extend `ITEM_KEYS`, add `activate` arm |
| A settings tab | `settings/tabs/<name>.rs` or `<name>/mod.rs`; `settings/tabs/mod.rs`; `render_settings_content` arm; `nav.rs` entry; `info/collect.rs::section_info`; `SettingsTab` variant |
| A settings row (with description) | `settings_row_meta` + `OptionMeta` in `ui-egui/src/settings/tabs/<tab>.rs`; rows come from `egui-kit`; locales (§8.8, §16) |
| A settings row (no description) | `ui.horizontal(...)` + `widgets::Label(...)`. Rare. |
| A settings warning | `settings/info/collect.rs::collect_info_lines` (§8.20) |
| A modal (blocking) | `modals.rs` |
| A tool palette (OS window) | Wrapper `windows.rs`; body with module. `sync_zoom` + `handle_global_shortcuts` inside closure (§8.10). |
| A numeric field with presets | `widgets::EditableNumeric` (§16) |
| A string field with presets | `widgets::StringCombo` (§16) |
| A list | `widgets::SelectableTable` (§5.6.2, §8.13, §16) |
| A new interactive control | `egui-kit/src/widgets/<name>.rs` (struct impl `Widget` + free function); re-export from `widgets/mod.rs`; add a gallery section (§16) |
| A custom control with no egui counterpart | `egui-kit/src/widgets/<name>.rs`; options struct with `Default`; re-export + gallery (§16) |
| A new option on an existing control | Builder method or opts-struct field with `Default`. Free-function path untouched (§16.1) |
| A Win32 fix for an existing control | Inside `egui-kit/src/widgets/<name>.rs`. Call sites never change (§16.1) |
| A theme | `egui-kit/src/theme/mod.rs` variant + `palette()` / `label()` / `config_value()` / `from_config()`; `palettes.rs` fn; group entry (§5.1.9, §8.19) |
| A color change | `egui-kit/src/theme/palettes.rs`, that theme's fn (§8.18) |
| A language | `locales/<code>.json` + rebuild (§5.5, §8.23) |
| A shortcut | `shortcuts.rs::SHORTCUTS` + locale key; fire from `handle_global_shortcuts` or `handle_input`; menu hint via `shortcut_combo` (§8.12) |
| A shortcut gate | `ShortcutGate` + handler in `handle_global_shortcuts` / `handle_input` |
| Zoom limits / step | `menu/mod.rs::ZOOM_MIN` / `ZOOM_MAX` / `ZOOM_STEP_PCT`; presets in `interface/appearance.rs` (§8.17) |
| A new `OptionMeta` field | `settings/info/mod.rs::OptionMeta` + every construction site. Do not add speculatively. |
| A new `InfoLine` variant | `settings/info/mod.rs::InfoLine` + render arm in `render_info_panel` |
| A new `ColumnKind` | `egui-kit/src/widgets/selectable_table/columns.rs::ColumnKind` + `compute_column_widths` |
| A new `TableAction` variant | `egui-kit/src/widgets/selectable_table/mod.rs::TableAction` + every `match action` caller |
| A config field | `settings/<section>.rs` + `config.json` + `settings/tabs/` (§8.2) |
| A new settings section | `settings/<section>.rs`; `settings/mod.rs` `pub mod` + `pub use`; `AppConfig` field |
| A brand string | `crates/config/src/branding.rs`. Read as `app_config::APP_*`, never inline |
| A core (compile-time) | `cores.dev.json`; add to `cores.release.json` only for v1 support (§8.1). Rebuild. |
| A console | `consoles.dev.json`; add to `consoles.release.json` only for v1 support (§8.11). Rebuild. |
| A pad layout | The selected console JSON `pads.<key>` (§8.11.1) |
| A ROM extension | Console's `rom_extensions` in the selected console JSON |
| `preferred_core` | Console's `preferred_core`; must match a stem in the selected core JSON |
| `rdb_names` | Console's `rdb_names` (unique); build fails on duplicates |
| A libretro callback handler | `callbacks/mod.rs` (non-HW) or `callbacks_hw.rs` (HW) |
| A libretro keycode | `crates/ui-egui/src/libretro_keys.rs::keycode()` |
| A `ControlMsg` | `crates/core/src/ipc/wire.rs` + `worker/control.rs` + `SessionApi` wrapper (§8.3) |
| A `ParentMsg` variant | `crates/core/src/ipc/wire.rs` + sender + `worker/mod.rs` reader. Grep `ParentMsg::` (§6.2). |
| A `WorkerMsg::GameLoaded` field | `crates/core/src/ipc/wire.rs` + `worker/core_loop.rs` (write) + `session/threads/video_poller.rs` (read + store) (§11.52) |
| A worker thread | `crates/core/src/worker/mod.rs::run_inner` |
| A per-session thread | `session/threads/<name>.rs` + `threads/mod.rs::start_threads` (§8.5) |
| A `SessionCmd` | `crates/frontend/src/session/command.rs` + `bootstrap.rs` dispatch + `session/registry/{lifecycle,playback,mod}.rs`. Prefer a `ControlMsg` + `SessionApi` wrapper; `SessionCmd` is crate-private. |
| A BIOS entry | Release core `bios` array (`path`, `description`, `size`, `md5`) in `cores.release.json`; scanner handles it (§2.2.1). |
| A RDST header field | `crates/core/src/worker/save_format.rs` (encode/parse + tests) + `save_state.rs` write/read. No legacy fallback (§11.79). |
| A save-state card field | `crates/core/src/savestate.rs::SaveCard` + `worker/save_state.rs::list_saves` + `ui-egui/src/osd/grid.rs` text/layout. |
| A core-swap trigger | `registry/playback.rs::resolve_core_for_rom` (decision) + `registry/lifecycle.rs::respawn_internal` (mechanism). Single swap path. |
| A player port | Set `players` in the selected console JSON. `MAX_PLAYERS = 4` already. |
| A grab-release side effect | `input/handle.rs::release_grab` (all paths funnel through it) |
| An archive format (RAR, tar) | `library/archive.rs` - magic, `ArchiveKind`, dispatch arms, workspace dep (§2.4) |
| `need_fullpath` core flag | `LibretroCore::need_fullpath` reads ABI. Not policy. |
| A cache invalidation rule | `library/scanner/cache.rs::CachedEntry::is_fresh` (size + mtime). Change requires cache-format bump. |
| A warning marker color | `egui-kit/src/theme/mod.rs::warning_color(bg, panel)`. No hardcoded warnings. |
| A bold site | `.font(crate::theme::bold(size))`. Not `.strong()` (§5.1.3). |
| A video display option | `settings/video.rs` + `settings/tabs/video.rs` + `gameplay/running.rs` / `gameplay/display.rs` (§8.25) |
| A status bar variable | `gameplay/display.rs::gameplay_status_text` `vars` array + `status_bar_format_hint` locales (§8.24) |
| A status bar preset | `settings/tabs/interface/status_bar.rs` presets + locales |
| An aspect ratio mode | `gameplay/display.rs::resolve_display_aspect` + aspect combo + `aspect_label` + locales |
| Preset resize behavior | `lifecycle.rs::try_apply_preset` |
| Display-rect math | `gameplay/display.rs::compute_display_rect` + `resolve_display_aspect` |
| A hardware backend | `crates/core/src/hw/renderer.rs` (`Renderer` variant + `present` arm); new `hw/<backend>/`; `bindings_hw.rs` if new FFI; one `cb.context_type` arm in `callbacks_hw.rs`; `hw/mod.rs` (§15.5). **Do not touch** `bindings.rs`, `callbacks/`, `worker/core_loop.rs`, `video_callback`. |
| `video.hw_render` accept/refuse policy | `settings/video.rs` + `config.json` + `settings/tabs/video.rs` + `callbacks_hw.rs::set_hw_render` + locales (§15.8) |
| HW IPC handling | `crates/core/src/ipc/wire.rs` (`WorkerMsg::Hw*`, `HwHandle`) + `session/threads/video_poller.rs` + `worker/mod.rs` send sites. No `ParentMsg` additions (§15.7). |
| HW handle wire format | `crates/core/src/ipc/hw.rs::HwHandle`. Same binary at both ends. |
| Frame-poll wake | `session/threads/video_poller.rs` (wait) + `worker/mod.rs` (`FrameReady` after `FrameWriter::write`). Keep 50 ms fallback. |
| An HW config field beyond §15.8 | Check §15.11 first. Display-layer or core-option? No per-core overrides in core JSON. |
| A parent-side shader | `ui-egui/src/gameplay/shader/<name>.rs` + registry + `gpu_texture.rs`; `config.video.shader`; preset list; locales (§5.9, §15.6 Phase 6) |
| HW FFI type / callback | `bindings_hw.rs` + `callbacks_hw.rs`. Never in `bindings.rs` or `callbacks/`. |
| A new UI | new `crates/ui-<name>` + `apps/desktop-<name>/src/main.rs` copy; UI calls `runtime::start()` and `SessionApi` (§17.10) |

If this table is wrong, the *file it points at* is right. Update the
table.
