# 2. Workspace map

| Path | Kind | Responsibility |
|---|---|---|
| `apps/desktop-egui` | bin | Entry: `--worker` / `--introspect-core` dispatch, then `retro_ui_egui::run()` |
| `crates/config` | lib | `config.json`, `Translations`, compile-time DBs, paths, library, archives |
| `crates/core` | lib | libretro FFI, callbacks, video/audio, hardware rendering, shared state, IPC, worker host |
| `crates/frontend` | lib | UI-agnostic logic, `SessionApi`, runtime composition, actions, input, library models |
| `egui-kit` (git) | dep | external egui design system: widgets, theme, fonts, icons, gallery example |
| `crates/ui-egui` | lib | egui screens, frame loop, menus, OSD, settings, `run()` |

Paths under `egui-kit/` elsewhere in these docs refer to the external
dependency's repository.

Dependency direction:

```
config <- core <- frontend <- ui-egui <- app
                  \         ^
                   \-- egui-kit
```

- `ui-*` may depend on `frontend`, `config`, and its own widget kit.
- `ui-*` never depends on `core` directly; the facade in `retro-frontend`
  re-exports backend types.
- `frontend` has no egui/eframe dependency.
- `egui-kit` is an external git dependency pinned in `Cargo.lock`; it is
  not a workspace member.
- `egui-kit` depends on no other project crate.
- Guardrail: `scripts/check-crate-boundaries.sh` (CI).

**Build dependencies:** `crates/config/build.rs` parses at build time:
- `cores.dev.json` (debug) / `cores.release.json` (release) -> `$OUT_DIR/cores_gen.rs` (`include!` by `src/cores.rs`).
- `consoles.dev.json` (debug) / `consoles.release.json` (release) -> `$OUT_DIR/consoles_gen.rs` (`include!` by `src/consoles.rs`).
- `locales/*.json` -> `$OUT_DIR/locales_gen.rs` (`include!` by `src/translations.rs`).

All three use `serde_json` at build time. No runtime JSON parser.

`build.rs` selects the DB by Cargo `PROFILE`:
- debug -> `*.dev.json`
- release -> `*.release.json`

Release is the v1 support set. Release discovery ignores core files outside
the DB, and `LibretroCore::load` rejects them. Debug lists every core in the
cores directory.

**libretro API:** v1.22.2 vendored at workspace root. `bindings.rs` is
the transcription. When it grows, transcribe from the header.

### 2.1 Where cores live

Install assets, not user data. Searched next to the exe only:

1. `<exe_dir>/cores/`
2. `<exe_dir>/portable/cores/`

First match wins (`AppPaths::find_core`). `<base_dir>/cores/` never
searched. CLI arg or `RETRO_CORE_PATH` overrides entirely.

`SessionRegistry` scans both at construction into `available_cores`.
Release filters the scan to the selected core DB; debug keeps all.
Cores added after start not seen until restart. `load_rom` uses this
map to answer "is `preferred_core` present?" before deciding to swap.

### 2.2 Console database

The selected console JSON (`*.dev.json` / `*.release.json`) - per-console:
- `rom_extensions` - auto-detection. Does not decide archive forwarding (§2.2.2).
- `default_pad` - shipped pad when `active_pad` is `None`.
- `players` - 1-4; caps the player-tab list.
- `preferred_core` - stem in the selected core JSON; runtime dispatch target.
- `rdb_names` - RetroArch `.rdb` stems. Unique across consoles (build fails otherwise).
- `crc_scan` - `false` for ISO consoles (PSX). Files by stem, no CRC.
- `multi_file_archives` - `true` for CD-class (PSX / Saturn / Sega CD /
  Dreamcast). Picker extracts all members and loads the primary.
- `pads` - named layouts; `libretro` matches `RETRO_DEVICE_ID_JOYPAD_*`.

`ConsoleDb::iter()` alphabetical. Two matchers, deliberately different
(§11.26):
- `console_for_rom(systems, path)` - tab display, restricted to
  `core_systems()`.
- `resolve_core_for_rom` - dispatch, matches all consoles.

### 2.2.1 BIOS manifest

Release core entries may declare `bios`:
- `path` - target path relative to the system dir. Absolute and `..` rejected.
- `size` - expected file size.
- `md5` - accepted hashes, most preferred first.
- `description` - log text.

Entries exist in both JSONs where the cores use them: Sega CD BIOS for Genesis
Plus GX and PicoDrive, and `disksys.rom` for FCEUmm and Mesen.

The existing library scanner handles BIOS in the same pass:
- files matching a BIOS size are hashed even without a ROM extension
- MD5 is cached with size + mtime in the scan cache
- matched files are excluded from game entries
- the best source per target path is copied after the scan
- existing valid targets are left alone; invalid targets become `.bak`
- one `.bak` is kept; an older `.bak` is overwritten
- logs only, no UI or separate scanner

### 2.2.2 CoreInfo archive forwarding

`forwards_archives` = archive extensions the core parses itself.
`flycast_libretro`, both `dosbox_*_libretro`. Empty elsewhere.

Drives two decisions:
- **Scanner** - forwarding -> list whole file. Otherwise introspect
  root entries; each matching entry = one library row.
- **Picker** - forwarding -> raw path. Otherwise introspect and pass
  single entry, multi-extract, or refuse (cart multi-game zip).

### 2.3 Module layout

`apps/desktop-egui/src/` - `main.rs` only. The process entry handles
`--worker` / `--introspect-core`; the UI bootstrap lives in
`retro-ui-egui::run()`.

`crates/config/src/`:
- `lib.rs`, `branding.rs`, `cores.rs`, `consoles.rs`,
  `game_override.rs`, `paths.rs`, `translations.rs`.
- `library/` - `archive.rs`, `db.rs`, `entry.rs`, `mapping.rs`,
  `rdb.rs`, `scanner/` (`mod.rs`, `cache.rs`).
- `settings/` - one struct per section.

`crates/core/src/`:
- `lib.rs`, `core.rs`, `shared_state.rs`, `bindings.rs`,
  `bindings_hw.rs`, `callbacks_hw.rs`, `audio.rs`, `video.rs`,
  `introspect.rs`, `lang.rs`, `logs.rs`.
- `callbacks/` - env callbacks.
- `ipc/` - `mod.rs`, `wire.rs`, `shm.rs`, `hw.rs`, `tests.rs`.
- `worker/` - `mod.rs`, `config.rs`, `control.rs`, `core_loop.rs`,
  `save_state.rs`, `save_format.rs`, `save_index.rs`, `rewind.rs`,
  `test_pattern.rs`.
- `hw/` - `mod.rs`, `renderer.rs`, `sw.rs`, `export.rs`, `import.rs`,
  `device/`, `vulkan/`, `opengl/`, `d3d11/`.
- `options/` - `mod.rs`, `tests.rs`.

`crates/frontend/src/`:
- `bootstrap.rs` - paths, config, logging, library DB, worker config.
- `runtime.rs` - `start()` composition root: registry, initial worker,
  scanner, gamepad thread, dispatcher, `SessionApi`.
- `actions/` - `audio.rs`, `core_management.rs`, `navigation.rs`,
  `options.rs`, `shortcuts.rs`.
- `app/` - `cheats.rs`, `console.rs`, `library.rs`.
- `input/` - `binding/`, `conflicts.rs`, `gamepad.rs`, `helpers/`,
  `shortcuts.rs`.
- `library/`, `models/menu_items.rs`.
- `session/` - `api.rs`, `command.rs`, `handle.rs`, `override_store.rs`,
  `tab_view_state.rs`, `registry/`, `threads/`.
- `settings/` - write-back handlers and shared settings types.
- `core_cache.rs`, `core_scan.rs`, `types.rs`.

`egui-kit/src/` (external repository):
- `widgets/` - one file per control; `combo/`, `selectable_table/`.
- `theme/` - `mod.rs`, `palettes.rs`, `contrast.rs`.
- `font.rs`, `icons.rs`.
- `examples/gallery.rs` - standalone gallery, run from the egui-kit checkout.
- `assets/` - embedded Inter fonts.

`crates/ui-egui/src/`:
- `run.rs` - eframe setup; owns `retro_frontend::runtime::start()`.
- `app/`, `app_run.rs`, `app_icon.rs`, `actions.rs`, `cheats.rs`.
- `gameplay/` - `display.rs`, `gpu_texture.rs`, `library/`,
  `rom_picker.rs`, `running.rs`.
- `input/`, `libretro_keys.rs`, `lifecycle.rs`, `logs_window.rs`.
- `menu/`, `modals.rs`, `osd/`.
- `settings/` - `nav.rs`, `info/`, `binding_list/`, `tabs/`.
- `tab_bar/`, `toolbar.rs`, `windows.rs`, `wgpu.rs` (Linux).
- `run.rs` re-exports `setup_fonts`, `install_image_loaders`, `app_icon`.

### 2.4 Archive handling

Magic-byte sniff (zip / 7z), not extension. `forwards_archives`
decides (§2.2.2). Pseudo-path: `archive.zip|ENTRY.MD`. `|` cannot
appear in a real filename.

- `read_rom_bytes("archive.zip|entry")` -> `Vec<u8>`.
- `write_bytes_to_temp` for `need_fullpath` cores.
- `extract_members_to_temp_dir` for `MultiExtract`.
- `cleanup_temp_rom` handles file or dir.
- `display_name` strips archive prefix + extension for tab titles.

Scanner cache: key = direct path or `archive_path|entry_name`. Fresh
on size + mtime. Atomic write via PID-suffixed temp file (§11.39).
Root-level only; no recursive subfolder scan yet.

### 2.5 Save-state container

`.rdstate` is a binary RDST v1 file. No legacy format is read.
The full wire format is documented in `docs/rdstate-format.md`.

- Header: magic `RDST`, format version, flags (compressed / screenshot
  present), core name/version lengths, PNG length, state length.
- Payload: core library name, core library version, optional PNG
  screenshot, save-state bytes.
- Screenshot: downscaled to at most 480p height, aspect preserved, PNG.
  Optional. Captured from the latest rendered frame.
- Compression flag: true when the payload is zstd-compressed by us;
  false when the core already compresses its serialize output.
- Core version mismatch: log warning only. Core name mismatch: log plus
  a visible OSD confirmation; loading still allowed.
- `retro_get_system_info` supplies the core name/version.

The per-ROM JSON index (`<stem>.rdindex.json`) remains the list source.
Each `SaveEntry` carries
`file`, `timestamp`, `name`, `pinned`. A `ListSaves`
control returns up to 100 cards (`SaveCard`) with header metadata and the
embedded PNG; `WorkerMsg::SaveList` carries them to the UI.
The OSD renders JSON groups in array order as sections, with dynamic
columns and vertical scrolling.
