# 10. Definition of done

## 10.1 Checklist

- `cargo fmt --all --check`
- `cargo clippy --all-targets --all-features --locked -- -D warnings`
- `cargo doc --no-deps --locked`
- `cargo test --locked --all-targets`
- `cargo test --locked --doc`
- `cargo build --examples` in the egui-kit checkout.
- `./scripts/check-crate-boundaries.sh`
- `unsafe` touched: every block has `// SAFETY:`.
- IPC touched: sender + receiver updated.
- SHM layout touched: seqlock still matches.
- Worker lifecycle touched: `close` / `restart` / `CloseRom` /
  `respawn_internal` terminate cleanly.
- Config field added: default + `config.json` updated.
- Feature added: disableable via config without panic.
- Menu accelerator: hint gated on correct `ShortcutGate` (§5.4, §8.7).
- Console added: the selected console JSON parses, Input dropdown shows it,
  `console_for_rom` returns it.
- Grab changed: `Confined` + warp still works; no `Locked` reference
  (§11.20).

## 10.2 Tests to write first

1. `crates/core` ipc seqlock: writer + reader, 10k frames, varying sizes,
   no torn frame.
2. `crates/core` ipc round-trip: every variant incl. `KeyboardEvent`.
3. `crates/core` `CoreOptions::parse_v2` against a fake struct.
4. `crates/config` console detection: `console_for_rom` for each
   console; `preferred_core` values reference the selected core JSON
   stems.

## 10.3 Smoke tests

### Core app
- Tab opens, worker spawns, `GameList` shows.
- ROM loads, frames within ~1 s.
- `Ctrl+T` opens tab 2; both run; audio from active only.
- Closing tab drops worker.
- `Ctrl+Alt` grabs / releases on `needs_mouse` core.
- ESC opens OSD; frame freezes, audio stops.
- Debug build: `Force Crash` -> crash modal within ~200 ms.
- Restart Core respawns and reloads.

### Save states

- F5 writes one `.rdstate`: magic `RDST`, core name/version, optional
  PNG screenshot, compressed flag matching the core setting.
- Screenshot is at most 480p high and keeps aspect ratio.
- F8 loads the newest state; OSD Load shows up to 100 cards in a 4:3
  dynamic grid. JSON groups render in array order with their JSON names
  as section headers; cards show name, timestamp, and image. Overflow
  scrolls vertically.
- OSD Save shows the same grid; the top action saves (F5 behaviour) and
  the list refreshes when the result arrives.
- Card activation loads that specific file. Core-name mismatch shows the
  banner and asks for confirmation; version-only mismatch logs.
- Older zstd-only saves are rejected on load and skipped in the list.

### Shortcuts
- Gating: `shortcuts.enabled = false` -> Ctrl+R no-op, hint absent.
- Rebind: Ctrl+T -> Ctrl+N, menu hint follows, Ctrl+N fires.
- Conflict: bind Ctrl+O to New Tab -> banner + `!` on both rows.
- Clear: `×` on bound row -> `(none)`, hint gone.
- Reset: restores shipped default.
- Zoom: `Ctrl+=/-/0` gated on `egui_zoom_enabled`. Menu Zoom always
  works.

### Input bindings
- Add: `+` on A row -> `M` -> chip appears, `M` in-game fires A.
- Remove: `×` -> `M` does nothing, `J` still fires A.
- Gamepad: `+` -> button -> chip appears, button fires action.
- Row reset: modified row Reset enabled; click -> shipped default,
  other rows unchanged.

### Profiles
- New -> dropdown shows -> edit one binding -> only profile changes.
- Copy -> clone -> editing does not affect original.
- Rename -> sidecars referencing old name -> new name.
- Delete -> sidecars `profile: null` -> falls back to console default.
- Reset semantics: change key, Reset -> key reverts, profile exists.

### Per-game overrides
- Set "For this game:" -> sidecar with `profile: "<name>"`.
- Inherit -> sidecar deleted.
- Reload -> override applies.

### Multi-player
- Player tabs for `players > 1`.
- P2 view: profile hidden, override hidden, P2 rows.
- P2 edit -> P1 unchanged.
- Two gamepads: P1 / P2 separate.

### Console selection + dispatch
- Console dropdown change -> pads shown, game still uses original
  input (view-only).
- Runtime dispatch: GXG -> `.exe` -> log shows swap -> DOS runs.
- Reverse: DOSBox -> `.md` -> log shows swap -> Genesis runs.
- Fallback: preferred core missing -> stays on current core, warns,
  no crash.

### DOS keyboard passthrough
- Grab: click viewport -> cursor hidden, hint shown.
- Type `dir` -> characters appear.
- Ctrl+A -> modifier received.
- Ctrl+Alt -> release, hint gone.
- Focus loss -> release (does not re-grab).
- Hold `A` -> Alt+Tab -> release `A` -> not stuck.
- Grabbed: Ctrl+R / F11 / Ctrl+T no-op.

### Mouse warp
- Move to each edge -> continuous motion, no wall-hit pause. Verify
  in Doom / DOSBox-Pure pointer.

### Chrome toggles
- Toolbar / status bar / tab bar show/hide immediately; state survives
  restart.
- Menu style toggle persists.

### Modals
- About: text selectable, GitHub right-click Copy, Copy button works,
  Close works.
- Keyboard Shortcuts: gated groups dim with "(disabled)".

### Settings search
- "audio" highlights nav item + tab heading; non-matching rows dim.

### Hardware rendering

Log targets:
- `retro_core::callbacks_hw` - six HW `env_callback` arms.
- `retro_core::hw::vulkan` - `VulkanRenderer`, `retro_vulkan_*` shims,
  `finish_setup`, `interface_bundle`.
- `retro_core::hw::device` - `create_hw_device`, `set_negotiated`.
- `retro_core::hw::device::readback` - `readback_hw_image` failures.
- `retro_core::hw::import` - parent-side import.

`retro_core::callbacks` (video_callback itself) has no `log::info!` on
SW path.

Useful single line: `retro_core::hw::vulkan: finish_hw_render_setup:
readback device set to negotiated 0x...` - absence means §11.66
regressed.

**Phase 0** - `RETRO_HW_TEST_PATTERN=1` fills viewport, animated. Close
tab mid-frame: pattern stops, no leaked `TextureId`. Worker exits
cleanly.

**Phase 1** - `mednafen_psx_hw_libretro`: log shows Vulkan request
(Linux) / D3D12 (Windows), refusal + SW fallback. Wine: `NONE`,
refusal.

**Phase 2** - `mednafen_psx_hw_libretro` on Linux: HW path, pacing
matches SW. `hw_render = "disabled"`: refusal, SW fallback. `"d3d12"`
on Linux: refusal, SW fallback.

**Phase 2a/2b** - `swanstation_libretro` + `renderer = vulkan`:

```
callbacks_hw: GET_PREFERRED_HW_RENDER: answered Vulkan
callbacks_hw: SET_HW_RENDER: accepted Vulkan (deferred: ...)
callbacks_hw: SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE: accepted (version 2, has_create_device=true)
hw::vulkan: finish_hw_render_setup: invoking core create_device (negotiation)
hw::vulkan: finish_hw_render_setup: create_device succeeded: ...
hw::vulkan: finish_hw_render_setup: readback device set to negotiated 0x...
hw::vulkan: finish_hw_render_setup: invoking core context_reset
hw::vulkan: finish_hw_render_setup: core context_reset returned
hw::vulkan: interface_bundle: using NEGOTIATED device: ...
hw::vulkan: Vulkan set_image #0: vk_image=0x..., format=37, layout=...
hw::vulkan: video_callback: first HW frame readback: 320x240, 307200 bytes
```

Viewport paints. Frame pacing matches SW. `renderer = software`: no
HW log. `Force Crash`: monitor logs `Core exited unexpectedly`, crash
modal.

Missing `first HW frame readback`:

- No `Vulkan set_image #0`: core did not call `set_image`.
- No `readback device set to negotiated`: `set_negotiated` never called,
  every frame silently dropped (§11.66).
- `readback_hw_image: unsupported VkFormat N`: add format to
  `readback.rs` supported list + byte-swap path if BGR-ordered.
- `readback_hw_image: could not create readback context`: staging
  buffer allocation failed.
- `SET_HW_RENDER: create_hw_device failed`: no Vulkan GPU with
  `VK_EXT_external_memory_dma_buf`, or no Vulkan device.

**Regression** - core's stdout must **not** contain
`mmap failed: VK_ERROR_MAP_FAILED` or `anv_allocator` warnings. Means
a second submitter was added to the core's `VkQueue` (§11.67).

**Phase 0b (test pattern)**
- `RETRO_HW_TEST_PATTERN=1 cargo run -p retro-desktop-egui -- <core>`.
- Viewport: static test pattern.
- Logs: `HW test pattern: exported ...`,
  `hw::import: import_dmabuf_texture: imported 320x240`,
  `hw::import: hw import readback: first pixel = [255, 255, 255, 255]`.
- Missing line names the broken step.

### OpenGL Core
- SwanStation on Linux (or any GL-only core): log shows
  `SET_HW_RENDER: accepted OpenGL Core 3.3 (ring armed at 1920x1080,
  context_reset deferred)`, then
  `finish_setup: invoking OpenGL context_reset (deferred, FBO 1920x1080)`,
  then `opengl: present_hw frame 0 readback WxH`.
- Pacing matches SW. `hw_render = "disabled"` reverts.
- Windows / macOS: same via WGL / CGL.

### D3D11 (Windows)
- SwanStation with `renderer = d3d11` (if core supports it):
  `SET_HW_RENDER: accepted D3D11 (deferred context_reset)`, then
  `finish_setup: invoking D3D11 context_reset (deferred, framebuffer 1920x1080)`.
- Game renders.
- Non-Windows: D3D11 refusal names the platform.

### Poll fix (independent)
- Any SW-path game: worst-case render-pickup latency sub-ms (was ~2 ms).
- Idle background tab: fallback timeout still fires on switch, CPU
  usage not worse than previous 50 ms sleep.

### BIOS install

- Sega CD BIOS and the FDS BIOS (`disksys.rom`) found in a configured
  library folder are copied to the system dir by the normal library scan.
- Matching is by size + MD5, so the source filename does not matter.
- Existing valid BIOS is left alone; a wrong target is backed up to one
  `.bak` before replacement.
- The result is logged; no separate UI or scanner.

### egui-kit gallery

- `cargo run --example gallery` from the egui-kit checkout opens without a
  core.
- Theme and font switchers update the whole window.
- Table: arrows / Home / End / PageUp / PageDown / Enter select and
  activate; header click sorts.
- Combo popup closes and refocuses on Enter / Escape.
- Focus follows pointer-down on buttons; row checkbox is one tab stop.
- Event log shows the expected action for each interaction.

### Second UI readiness (contract check)

- `crates/frontend/Cargo.toml` has no `egui` / `eframe`.
- `crates/ui-egui/Cargo.toml` has no direct `retro-core` dependency.
- A new UI can call `retro_frontend::runtime::start()` and issue every
  command through `SessionApi`; no registry or dispatcher wiring.
- Close window: workers exit cleanly, no orphan processes.
