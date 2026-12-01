# 4. State ownership map

Know where state lives and who owns it. Wrong here is the largest
source of bugs.

| State | Owner | Shared via |
|---|---|---|
| `SharedState` | worker + parent each have one | `Arc<SharedState>` in `SessionView` |
| Worker process handle | parent only | `SessionHandle.worker` |
| `pending_rom`, `stop` | parent only | `SessionHandle` |
| `SessionView` | parent only | `Arc<SessionView>` in `registry.views` |
| `SessionView.core_path` | parent only | `Mutex<PathBuf>` |
| `SessionView.pending_keyboard` | parent -> forwarder | `Mutex<Vec<KeyboardEvent>>` + `input_wake` |
| `SessionView.save_list` | parent only | `Mutex<SaveListState>` (Loading / Ready(cards) / Error) |
| `SessionView.down_keys` | parent only | `Mutex<HashSet<u32>>` |
| `SessionView.library` | parent only | `Mutex<LibraryState>` |
| `SessionRegistry.available_cores` | parent only | `HashMap<stem, PathBuf>` |
| `WorkerConfig` | parent only | `SessionRegistry.worker` (`Mutex`) + env to the worker |
| `SessionRegistry.default_core_path` | parent only | `PathBuf` |
| Config | parent only | `AppUi.config` |
| `config.ui.zoom_factor` | parent only | `AppUi.config.ui.zoom_factor` |
| `AppUi.settings_hover_info` | parent only | `Option<OptionMeta>` |
| `SessionApi` | parent only | Cloneable sender in `frontend::session` |
| `AppUi.library_cache` | parent only | `LibraryCache` |
| `OverrideStore` | parent only | `frontend::session::OverrideStore` — per-session override cache |
| `TabViewState` | parent only | `frontend::session::TabViewState` — per-session console / player / scope |
| `CoreOptionsNav` | parent only | `frontend::settings::CoreOptionsNav` — core picker state |
| `AppUi.hamburger_page` | parent only | `HamburgerPage` |
| `AppUi.tab_bar_state` | parent only | `TabBarState` (hover-freeze) |
| `OsdState.confirm` | parent only | pending core-mismatch load confirmation |
| `AppUi.log_cache` | parent only | `Vec<LogEntry>` + version |
| `Translations` | parent only | `AppUi.translations` |
| Core options | worker only | written by `env_callback`, read via `SharedState.options` |
| Save screenshot | worker only | `SharedState.screenshot` (latest <=480p frame) |
| Core name/version | worker only | `SharedState.core_name` / `core_version`, from `retro_get_system_info` |
| Save/load result version | worker + parent | `SharedState.result_version`, `load_result_version` |
| Keyboard callback | worker only | `SharedState.keyboard_cb` |
| Joypad masks | parent -> worker | `SharedState.joypad_ports: [AtomicU32; 4]` |
| Audio device | worker only | `SharedState.audio_sink` |
| Video frame | worker -> SHM -> parent | `FrameReader` -> `SharedState.video_frame` |
| Log buffer | parent only | `SharedState.logs` |
| Temp ROM path | worker only | `SharedState.temp_rom_path` |
| Shutdown flags | worker only | `SharedState.shutdown_requested`, `core_loop_done` |
| Mouse grab | parent only | `AppUi.mouse_grabbed`, `grab_last_pos` |
| Window state | parent only | `AppUi.is_fullscreen`, eframe persistence |
| Theme tokens | parent only | `crates/egui-kit/src/theme/` |
| Shortcut bindings | parent only | `config.shortcuts.bindings` |
| Pad bindings | parent only | `config.input.consoles[<console>]` |
| Per-game profile | parent only | `<base>/games/<hash>.json` sidecar |

**Rule:** cross-process agreement is either (a) shared by
`Arc<SharedState>`, (b) IPC, or (c) derived deterministically. Do not
invent a fourth channel.

## 4.1 Core swap invariant

`load_rom` decides to change core -> `respawn_internal`:
- Kills worker.
- Clears `SharedState.keyboard_cb`.
- Resets `crashed` / `running` / `user_paused`.
- Clears `SharedState.audio` (§11.54).
- Replaces `Arc<SessionView>` in `views`.
- Starts new worker.

Any code holding the old `Arc<SessionView>` keeps the old one - it is
orphaned. `active_session()` returns the new one next frame.
`SessionView.core_path` is `Mutex` and `core_systems()` /
`keyboard_passthrough()` are methods, not fields, so a stale Arc still
reads a valid (old) core path.

## 4.2 Zoom invariant

`config.ui.zoom_factor` = single source of truth. All windows share.
`sync_zoom` propagates config -> `ctx` every frame. Nothing else
writes `ctx.set_zoom_factor` except `handle_global_shortcuts`'s custom
handler (which writes config; `sync_zoom` propagates next frame). Do
not read `ctx.zoom_factor()` back into config (§11.45, §5.4.7).
