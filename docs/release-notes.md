# Release Notes

## 1.0.0

First stable desktop release.

### Emulation

- One worker process per tab, with multi-game tabs.
- Per-tab crash isolation with a restart modal.
- Libretro core loading, core management, and per-console core dispatch.
- Persistent battery SRAM with dirty-write suppression.
- Manual save states, quick save/load, save groups, thumbnails, and
  rewind.
- Session resume on clean exit and tab switch.
- Resume restores the active game, paused state, cheats, and multi-file
  archive extraction plans.
- Periodic resume autosave is off by default. Clean exits and tab
  switches still save.
- Manual multi-disc switching.

### Library and content

- Folder library with console detection and RDB metadata.
- ZIP and 7z loading, including multi-file archive extraction.
- Cheat browser with persistent per-game enable/disable overrides.
- Sega CD and FDS BIOS installation from library folders.
- Portable mode.

### Video

- Native-resolution rendering, integer or fractional scaling, and
  aspect-ratio control.
- Default aspect is square pixels.
- Shaders:
  - None
  - 2xSaI (default)
  - Bicubic
  - MMPX
  - SuperEagle
  - xBRZ
- Shader passes follow the RetroArch preset structure:
  - SuperEagle and Bicubic run at viewport size.
  - MMPX and 2xSaI run at 2x, then bicubic (2xSaI uses separable Y/X).
  - xBRZ runs at 4x, then linear.
- Shader resources are allocated lazily; selecting None performs no
  shader work.
- Action toasts for manual save, load, and screenshot, with a settings
  toggle under Interface.
- Screenshot save.

### Input and OSD

- Keyboard and gamepad input, with per-console keyboard bindings.
- Mouse support for cores that need it, with click-to-grab and
  Ctrl+Alt release.
- In-game OSD (ESC) with Load/Save cards, pause, and Close Game.
- Rewind and fast-forward.

### Audio

- Low, medium, and high latency presets.
- Optional high-quality sinc resampling, off by default.
- Fast-forward pitch preservation.
- Audio mute during fast-forward and rewind.

### UI

- Fusion default theme with explicit light/dark palettes.
- Chrome-like tabs, menu bar, optional labeled toolbar, and status bar.
- Status-bar format presets shown as literal templates, with a live
  preview and configurable placeholder text.
- Settings, Logs, Cheats, About, and Keyboard Shortcuts use deferred
  child viewports, so they remain interactive while the main window is
  minimized.
- Rebindable shortcuts.

### Known limitations

- GPU shaders are unavailable under Wine because the renderer falls
  back to Glow. The shader control is disabled there with an
  explanation.
- Release builds support the v1 console/core set; PlayStation, N64, DOS,
  Saturn, and Dreamcast remain development-only.
- Child windows can take 1-2 seconds to finish closing while the main
  window is minimized; the window hides immediately.
- The screenshot toast appears when the request is issued, not when the
  write is confirmed.
- Core option values are not stored in auto-resume. They are re-resolved
  on load, so changing options between runs can affect a resumed game.
- Gamepad mapping is fixed in v1.0; gamepad rebinding is on the roadmap.
- The F1 wiki/walkthrough viewer is not part of this release.

### Verification

- Clippy: clean with `-D warnings`
- Tests: 416 passing
- Release build: succeeds
