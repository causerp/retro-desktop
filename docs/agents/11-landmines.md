# 11. Known landmines

Do not reintroduce. Each item: rule + short "why". Code is the truth;
these are the ones that have bitten us.

## Core / bindings

1. **Worker exit on `core_loop` error.** Core thread calls
   `std::process::exit(1)`. Do not revert to bare `log::error!`.
2. **XRGB8888 channel order.** `0xXXRRGGBB`: R bits 16-23, B bits 0-7.
   Do not "fix" back.
3. **`MAX_PIXELS`.** 8 MP. Froze on 1080p at 1 MP. Do not lower.
4. **`debug_assert!` on `load_game` / `run` / `reset`.** Runtime checks
   now. A `debug_assert!` is UAF or abort in release.
5. **`let _ = SHARED_STATE.set(...)`.** Logs an error now. Do not swallow.

## Config

6. **Silent config overwrite.** Broken config copied to `.broken` first.
7. **Adding a field without `#[serde(default = "...")]`.** Fails on old
   configs.

## UI — library / rendering

8. **`render_gameplay` using `allocate_rect` not `interact`.** Advances
   layout cursor, renders at scale 0.
9. **`ui.put(Button)` for tab close.** Default padding bleeds into
   adjacent tabs. Use `interact` + `painter.text`.
10. **Core Options combo boxes that look editable before Phase 5.**
    Read-only until the write path is verified end to end.

## Threading / locks

11. **Holding `session.texture.lock()` across `ui.centered_and_justified`.**
    Tolerated today; do not extend.
12. **`rfd::FileDialog::pick_file()` on the UI thread.** Blocks in
    platform modal loop. Guarded three ways: single-flight
    (`AppUi.rom_dialog`), pointer modality
    (`render_modal_blocker`), keyboard gate. Removing any guard
    reintroduces the freeze / nested modal / responsive-while-picker bug.

## Menu hints

13. **Menu hints that lie.** Hint shown while the gate that fires it is
    off. Show accelerator hints only when the gate is enabled. §5.4,
    §8.7.
14. **`TextEdit` shortcut hardcoding.** Cut/Copy/Paste/Undo/Redo/
    Select-All/Delete-Word fire only inside text fields; cannot be
    disabled without patching egui. Listed as `Essential` so the user
    understands why.
15. **`debug_assert!` in release paths.** See item 4.
16. **`ViewportCommand::Resizable(false)` removes the OS maximize button
    on Windows.** Do not re-map `fix_size` to `Resizable(!fix_size)`.
17. **Chrome rendered in fullscreen.** Gate menu bar, tab bar, toolbar,
    status bar on `!self.is_fullscreen` in `app_run.rs`. The OSD is the
    only surface in fullscreen.
18. **OSD actions duplicated inline.** Every OSD item calls an
    `AppUi::action_*` in `actions.rs`. A page returns a `PageAction`;
    `apply_page_action` turns it into the concrete call. A page never
    touches `&mut AppUi`.
19. **`Event::MouseWheel` for OSD and tab-bar scroll.**
    `raw_scroll_delta` does not exist in egui 0.37.
    `smooth_scroll_delta` decays over frames (double-fires). Sum
    `Event::MouseWheel` from `i.raw.events`.

## Grab / input

20. **Grab mode is `Confined`, not `Locked`.** `Locked` pins cursor on
    Windows/macOS; egui-winit 0.37 loses deltas. §5.7.1.
21. **Mouse warp spike filter.** Deltas > `SPIKE_FILTER` discarded so
    warp jump does not reach `mouse_dx/dy`. §5.7.2.
22. **Ctrl+Alt grab toggle uses rising-edge detection.**
    `AppUi.was_ctrl_alt_held`. Firing on level stutters grab every frame.
23. **Core swap orphans `Arc<SessionView>`.** `respawn_internal`
    replaces the Arc in `views`. Do not cache `Arc<SessionView>` across
    frames; re-fetch via `active_session()`. §4.
24. **Flush `down_keys` on every grab release.** `release_grab` calls
    `flush_down_keys`. Every release path (Ctrl+Alt, focus loss, close
    ROM, OSD open) funnels through it. Skipping leaves a stuck key.
    §5.7.4.
25. **Modifiers are forwarded, not filtered.** `libretro_keys::make_event`
    emits `Ctrl`/`Shift`/`Alt`/`Meta` as real events. Do not re-add a
    modifier-only filter. §5.7.4.
26. **`resolve_core_for_rom` matches extension against all consoles.**
    That is what makes "open `.exe` while running Genesis Plus GX"
    work. `console_for_rom` (tab display) is restricted to
    `core_systems()`. Do not "harmonize" the two.
27. **`keyboard_passthrough` / `needs_mouse` derive from `core_path`
    every frame.** Do not cache as struct fields; a core swap leaves
    them stale.

## Theme

28. **`ctx.set_visuals()` writes only one theme slot.** Always write
    both: `set_visuals_of(Light, ...)` and `set_visuals_of(Dark, ...)`.
    §5.1.2.
29. **`Color32::PLACEHOLDER` in a `LayoutJob`.** Does not resolve
    `override_text_color`. Set explicit color per section.
    `highlight_job(text, search, ui.visuals().text_color())`. §5.1.8.
30. **`.strong()` is a color shift, not bold.** Uses
    `visuals.strong_text_color()` = `override_text_color` = no-op.
    Use `.font(crate::theme::bold(size))`. §5.1.3.
31. **`ui.selectable_label` sizes to text; `Button::frame(false)` loses
    hover/selected fill.** Settings nav paints manually. §5.6.1.
32. **`ui.put(rect, widget)` shifts parent cursor (negative in RTL).**
    Use `ui.new_child(...)`. §5.6.4.
33. **`Popup::menu` frame overhead.** `set_width(width)` -> total width
    `width + overhead`. Subtract. §5.6.4.
34. **egui built-in `Ctrl+=/-/0` does not clamp.** Set
    `o.zoom_with_keyboard = false`; custom handler in
    `handle_global_shortcuts`. §5.4.7.
35. **`ScrollArea::scroll_to_row(idx, Some(Center))` always centers.**
    Use `None` (minimum scroll). §5.6.2.
36. **`style.animation_time = 0` does not disable `ScrollArea` scroll
    animation.** Use `.animate_scrolling(false)` on `TableBuilder`.
    §5.6.2.
37. **`Sense::click()` on individual table cells has colliding
    auto-IDs.** Use `TableBuilder::sense(Sense::click())` +
    `row.response()`. Cells use `Sense::hover()`. §5.6.2.
38. **`Style::strong_text_color()` returns `override_text_color`.**
    See item 30.
39. **`atomic_write_json` temp file must be PID-suffixed.**
    `<path>.<pid>.tmp`. Without PID, two instances truncate each other.
40. **`Response::hovered()` false when a child widget is on top.** Use
    `Response::contains_pointer()`. §5.6.1.
41. **Every child viewport calls `handle_global_shortcuts`.** egui gives
    each viewport its own `ctx.input()`; global shortcuts are
    per-viewport. §5.4.7.
42. **Every child viewport calls `sync_zoom`.** Config-authoritative zoom
    propagates per-viewport. §5.4.7.
43. **`i.consume_key(...)` in a settings row steals from app-level
    handler.** Fine today (app runs first; no bare-arrow shortcuts). If
    a bare-arrow shortcut is ever added, gate the settings-row consume
    on dropdown-open.
44. **`highlight_job` callers pass `ui.visuals().text_color()`.** Helper
    does not consult `ui.visuals()` internally.
45. **Do not call `ctx.set_zoom_factor()` outside `sync_zoom`.**
    Zoom-changing actions write `config.ui.zoom_factor`. §5.4.7.
46. **`egui::Id::new(("ns", idx))` deprecated in egui 0.37.** Use
    `ui.scope_id().with(("ns", idx))`.
47. **`ui.selectable_label` in a scrollable list loses keyboard focus.**
    Use `SelectableTable`.
48. **`striped(true)` on `TableBuilder` is intentional.** Removing it
    collapses the visual separation. §5.6.3.

## Video display

49. **`compute_display_rect` uses `frame_h` for both axes on
    non-square-pixel systems.** Integer vertical scale N; horizontal
    stretch to display aspect. §5.8.2.
50. **`last_game_rect` is the panel rect, not the painted image rect.**
    OSD layout and mouse warp depend on panel size. §5.8.5.
51. **Preset application triggered by `RunningGame` rising edge, not
    tab switch.** `switched_tab_this_frame` excludes tab switch. §5.8.4.
52. **`WorkerMsg::GameLoaded` carries `base_width` / `base_height` /
    `aspect_ratio`.** Adding a geometry field touches `core_loop.rs`
    (write) and `video_poller.rs` (read + store). Clear on `Stopped`.

## Lifecycle

53. **Monitor re-checks `stop` after `try_wait`; `respawn_internal`
    shuts down gracefully.** `stop = true` before reaping; monitor
    races unless it re-checks. SIGKILL skips SHM unlink + temp ROM
    cleanup. Use `ControlMsg::Shutdown` + bounded wait.
54. **`respawn_internal` clears `SharedState.audio`.** Crashed worker's
    cpal consumer died; new worker must rebuild. Silent loss otherwise.

## IPC

55. **`FrameReader::read` / `FrameWriter::write` use `checked_mul`
    before size check.** `w * h * 4` overflows at `w = h = 2^31`;
    reaches egui with a `2^62`-pixel request.
56. **`GET_VARIABLE` single-slot `CString` cache.** Spec-compliant.
    No per-key cache; switch to `std::mem::forget(c)` only if a core
    reads past the next `GET_VARIABLE`.
57. **`video_buffer_pool` lock ordering.** Never hold both
    `video_buffer_pool` and `video_frame`. Poller: pool -> release ->
    read -> frame. UI: frame -> release -> pool.
58. **The seqlock copy must happen inside `FrameReader::read_into`, never
    after.** Borrowed-return API tore ~20% of frames. On x86_64
    `compiler_fence` suffices (TSO). On genuine ARM Linux, use
    `fence(SeqCst)`.

## Frame texture

59. **`OwnedWgpuFrame` frees its `egui::TextureId` on drop.** Holds a
    cloned `RenderState` so `Drop` can call `free_texture` during
    teardown. Do not remove the `render_state` field.
60. **Frame texture format matches `render_state.target_format`.** Pick
    the "space" from target. Hardcoding sRGB darkens; linear washes out.
61. **`crc_scan: false` consoles list files by stem, no RDB.** PSX
    today. Do not enable hashing for these; do not treat `matched == 0`
    as a scanner bug.

## Hardware rendering

62. **`get_instance_proc_addr` falls back to NULL instance for global
    commands.** `vkCreateInstance` / `vkEnumerate*` are only reachable
    with a null instance. Parallel-psx SIGSEGVs otherwise.
    `HwDevice::instance_proc_addr` tries real, then null.
63. **`DEVICE_FUNCTION_SELF_TEST` in `create_hw_device`.** Missing
    device extension -> null proc-addr -> core caches null -> SIGSEGV.
    Test names the failing symbols; add the extension to
    `DESIRED_DEVICE_EXTENSIONS`.
64. **Preserve the negotiation `create_device` handshake and defer
    `context_reset` until after `retro_load_game`.** SwanStation /
    parallel-psx register negotiation after `SET_HW_RENDER` returns.
    Synchronous `context_reset` -> null deref. `fire_hw_context_reset`
    invokes `create_device`, then `context_reset`.
65. **`retro_vulkan_image::create_info` at byte offset 16, not 12.**
    `VkImageViewCreateInfo` needs 8-byte alignment (has `pNext`).
    `_pad: u32` between `image_layout` and `create_info`. Do not remove.
66. **CPU readback is the slow path and it stays.** Blocks core loop
    ~2-5 ms/frame at PSX on integrated GPUs. Two replacements rejected:
    DMA-BUF export of core's image (impossible without external-memory
    allocate); async readback (violates queue sync — §67). Achievable
    path is negotiation-interface ownership (2-3 weeks). Do not
    optimize `readback_hw_image` in place.
67. **Do not submit to the core's `VkQueue` from any thread other than
    the core's.** `vkQueueSubmit` / `vkGetDeviceQueue` require external
    sync. We do not implement `lock_queue` / `unlock_queue`. Async
    readback attempt corrupted ANV's allocator. Symptoms: core logs
    `mmap failed: VK_ERROR_MAP_FAILED` + `anv_allocator` warnings, then
    hang. Always same bug.

## Config / serde

68. **`PathBuf` in `#[serde(untagged)]` fails inside `Content`.**
    `PathBuf` -> `OsString` -> `deserialize_enum` -> fails silently in
    `ContentDeserializer`. Use `String`, convert after match.
    `settings/library.rs::deserialize_folders` is the only current site.
69. **`LibrarySettings` tests must nest under `"folders"`.** Top-level
    keys trigger `#[serde(default)]` fallback = empty map. Tests pass
    `.unwrap()` on `from_str` and panic later.

## Hardware render — texture / handle / policy

70. **HW texture format must match parent's sampler expectation.**
    Worker exports core-requested format. Unsupported format ->
    silent mis-sample (hue, order, half-width). Import helper rejects
    or converts; log mismatch once.
71. **HW handles are per-frame, never cached.** Export fresh, consume
    once. Driver may recycle memory. `HwFrame` carries a new
    `HwHandle` per frame. `HwReady` = initial; `HwClosed` = release
    swapchain.
72. **`RETRO_HW_FRAME_BUFFER_VALID` sentinel checked *before*
    `data.is_null()`.** Sentinel is `(void*)-1`, not null. Reversed
    order -> HW core renders into null -> driver crash or silent drop.
73. **`video.hw_render = "disabled"` is the refusal default.** Escape
    hatch for broken HW path / backend mismatch. Keep the diagnostic
    log (context type, version, "falling back to software").
74. **Never two HW cores in one worker.** §3 is stricter here, not
    weaker. One worker = one `wgpu::Device` + one handle set. Two
    fight for the parent's `RenderState`. Feature wanting two cores =
    two tabs.

## Refactor churn

75. **Moving a file between crates: grep `use super::<name>`, `<name>::`,
    and the `pub mod` line in the target `mod.rs`.** Compiler catches missed
    `use` sites in the same file, not a missed `mod.rs` declaration reached
    later via `super::`.
76. **New `ControlMsg` variant needs four touches.** Wire variant +
    `label()` in `crates/core/src/ipc/wire.rs`, worker arm in
    `worker/control.rs`, `SessionApi` wrapper, UI call. Persistent spawn
    setting? Add `WorkerConfig::apply_control` too. New `ParentMsg`
    variant = sender + worker reader.
77. **`#[allow(clippy::too_many_arguments)]` per function, not a context
    struct.** Bundles unrelated `&mut config` / `&SessionApi` / value
    params and hides the shape. `render_footer` / `compute_display_rect`
    set precedent.

## UI design

78. **Every user-actionable command needs a non-toolbar entry point.**
    Menu item + default shortcut, even when the command also has a toolbar
    button. Hiding the only entry point behind a config toggle is a bug.

## Save states

79. **RDST has no legacy reader.** Older zstd-only files fail the magic
    check; the list skips them and load reports the error. Bump
    `FORMAT_VERSION` for a new layout; never add a silent fallback.
80. **Save cards read the header, not the state.** `list_saves` copies
    the optional PNG and metadata only; it must not decode or hold the
    full save payload for nine cards.
81. **Clear the screenshot on a new game.** `SharedState.screenshot` is
    otherwise the previous game's frozen frame. `core_loop` resets it
    after a successful load; keep that reset when adding load paths.

82. **Release cores are an allowlist, not a filter setting.** Debug uses
    `cores.dev.json`; release uses `cores.release.json`. Release also
    filters core discovery and rejects `LibretroCore::load` for stems
    outside the DB. Update `.github/workflows/release.yml::CORES` in the
    same change; there is no runtime toggle.


83. **BIOS manifests are MD5-based.** Paths in the core JSONs are
    relative to the system dir; build rejects absolute or `..` paths.
    Only files whose size matches a manifest entry are hashed. Do not
    add a second scanner; the library scan handles BIOS and excludes
    matched files from game entries.
