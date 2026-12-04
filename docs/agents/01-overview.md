# 1. What this project is

Cross-platform libretro emulator frontend in Rust. Loads third-party
`.so` / `.dylib` / `.dll` cores (Genesis Plus GX, Snes9x, mGBA, ...)
over the libretro C ABI. Does not emulate.

**Audience:** desktop users - Duckstation / PCSX2 / Dolphin / Suyu.
This is a *WIMP* app (windows, icons, menus, pointer), not a
TV/HTPC/console frontend. That is the differentiator from RetroArch
and the recent TV-first frontends: real menu bar, real dialogs, real
file pickers, Qt-style look.

**Goals, in order:**

1. Qt 5/6 desktop look. Customize egui until it reads as Qt, not as
   egui demo. Goal #1.
2. Browser-like multi-game tabs. Many games open, paused in background,
   restored on reboot, resumed on select. Each in its own worker
   process so a core crash kills one tab, not the app. Isolation is
   what makes this safe; it is not the product.
3. In-game OSD (ESC) for state management and settings, Duckstation /
   PCSX2 style.

**Target hardware:** 16-bit consoles and earlier (Genesis, SNES, NES,
GB/GBC/GBA, DOS). Architecture must not preclude modern
*software-rendered* cores. *Hardware-rendered* cores (N64, PS2,
GC/Wii, PSP) are out of scope until the hardware render pipeline is
complete - see §15. The integer-scale viewport work must not assume
16-bit resolutions; PS2+ report native resolutions well above 640x480.

**Platforms:** Windows, macOS, Linux, Wine (glow renderer under Wine).
WASM not a target; `crates/config` and the external `egui-kit` are reusable,
`crates/core` and `crates/frontend` are not (§5.3).

**Save-state format:** RDST v1, `.rdstate`. Spec: `docs/rdstate-format.md`.
Do not restate byte details here or in comments - link.
