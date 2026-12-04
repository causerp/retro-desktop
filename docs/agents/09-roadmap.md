# 9. Roadmap

Dependency-ordered. An "unimplemented" item means a `log::warn!`
handler in `crates/core/src/worker/control.rs`; enabling it = real logic
there plus an enabled UI item (§8.3).

## Done

Grouped by feature area. Not exhaustive — the code is the truth.

**Foundations**
- Two-process model (§3): one worker per tab, crash isolation, IPC.
- Shared-memory video transport with seqlock (§11.58).
- Compile-time core + console DBs: `.dev.json` for debug, `.release.json`
  for the v1 support set.
- Compile-time localisation: `locales/*.json`, build-script codegen,
  `Translations` overlay (§5.5).

**Input**
- Multi-player (4 ports): `[u32; 4]` IPC, gilrs port assignment,
  per-port overrides.
- Keyboard passthrough for DOSBox-class cores: modifier forwarding,
  stuck-key flush, focus-loss release, Ctrl+Alt toggle, status hint.
- Rebindable shortcuts: capture UI, conflict detection, live menu hints,
  per-row Reset.
- Per-console profiles (New / Copy / Rename / Delete).
- Per-game profile overrides via `<base>/games/<hash>.json` sidecars.
- Runtime core dispatch: preferred_core swap on ROM open, single
  `respawn_internal` path.

**Emulation**
- Save states: RDST v1 container with core name/version, optional 480p
  PNG screenshot, compressed flag, per-ROM JSON index, rotation, retry
  on `serialize_size() == 0`, atomic writes. No legacy format reader.
- Speed control: `SetSpeed`, clamped, applies to audio + pacing.
- Rewind: zstd ring buffer, granularity throttle, reverse audio.
  Controlled by `SetRewind { active }`.
- Writable core options: `SetCoreOptions` reaches `get_variable`;
  `get_variable_update` reflects mid-game changes.

**UI**
- Library view: sortable `SelectableTable`, filter, search, folder
  config, per-console scan, DB loading.
- Theme model: 19 palettes (2 SYSTEM, 11 DARK, 6 LIGHT), contrast
  helpers, `readable_text`, `warning_color`, `bold` font family.
- Settings window: search, nav with Core Options sub-nav, info panel,
  editable combos, binding-list widget, per-tab orchestrators.
- In-game OSD (ESC): pause/resume, close game, page state machine.
  Load/Save pages render a 4:3 3x3 card grid with screenshots; Save has
  a top default action; core-mismatch loads ask for confirmation.
- Zoom: config-authoritative, per-viewport propagation, menu +
  shortcuts + settings field (§5.4.7).

**Hardware rendering** (per §15)
- Phase 0: DMA-BUF cross-process export/import (`RETRO_HW_TEST_PATTERN=1`).
- Phase 2a: Vulkan negotiation handshake + `create_device`.
- Phase 2b: CPU readback (`HwDevice::readback_hw_image`).
- OpenGL Core backend (Linux, Windows, macOS via glutin).
- D3D11 backend (Windows).
- Poll fix: event-driven frame pickup with 50 ms fallback.

**Building / CI**
- glibc 2.17 floor via `cargo-zigbuild` for Linux releases.
- CI: fmt, clippy, doc, test, doc-test.
- Portable mode (`portable/` next to exe).

**Multi-frontend** (§17)
- `retro-frontend` extraction: `actions`, `settings::*_apply`,
  `app::console`, `app::library`, `OverrideStore`, `TabViewState`,
  `CoreOptionsNav`.
- Single `SessionApi` command surface; `Runtime::start()` composition
  root; backend types re-exported so UI crates do not depend on core.
- `egui-kit` extracted, consumed as a pinned dependency, and kept with a
  standalone gallery. §16.
- Crate consolidation: worker and ipc live in `retro-core`;
  `retro-worker` / `retro-ipc` removed. §2.

## Tier 1 — next

1. Grab improvement: `DeviceEvent::MouseMotion`. `Confined` + warp has
   a visible "wall hit" cost. Fix requires intercepting winit raw
   motion (not exposed by eframe 0.37) — patch eframe/egui-winit or
   add a winit side channel.

## Tier 2 — larger

2. Runtime audio latency change. Rebuild cpal stream on receipt. §6.4.
3. BIOS auto-selection at `LoadGame`. The release manifest and library
   auto-copy exist; selecting/validating BIOS at load is still TODO.
4. DOS completeness: `preferred_core_candidates` or per-user override.
5. Per-game keyboard passthrough override.

## Tier 3 — design note required

6. Hardware rendering, remaining phases (§15):
    - Phase 3: D3D12 backend on Windows.
    - Phase 4: `SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE` for cores
      that bring their own device.
    - Phase 6: shader scalers (parent-side, `egui_wgpu`).
    - Latency parity: negotiation-interface ownership of the swapchain
      (zero-copy). CPU readback stays the fallback.
    - macOS via MoltenVK.
7. Run-ahead. Needs save states + rewind + pacing redesign.
8. Achievements. HTTP, hashing, UI.
9. Multiple cores per session / hot-swap. Redesigns §3.
10. WASM target. Two-process model does not survive. Out of scope.
11. Per-console per-player pad type.

## Cleanup (anytime)

- Monitor 100 ms tick -> interruptible wait (`session/threads/monitor.rs`).
- `CString` leak in `env_callback`: cache in `OnceLock<CString>`.
- Narrow `AppUi` `pub` fields to `pub(crate)` (`ui-egui/src/app/mod.rs`).
- Gamepad capture timeout. `render_capture_overlay` gamepad branch has
  no timeout; keyboard branch has 5 s.
- Search match counts in settings nav (`Audio (3)`).
- Redundant `retro_ui_egui::OsdPage` re-export if `respawn_internal` stops
  needing it.
