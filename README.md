# Retro Desktop

A cross-platform libretro emulator frontend written in Rust. Desktop-first
(Windows, macOS, Linux), multi-tab, process-isolated, built on `egui`.

It does not emulate anything itself. It loads third-party libretro cores
(`.so` / `.dylib` / `.dll`) - Genesis Plus GX, Snes9x, mGBA, and friends -
and drives them over the libretro C ABI.

**Website:** https://causerp.github.io/retro-desktop/

## Screenshots

<table>
<tr>
<td align="center" valign="top"><strong>Main window</strong><br><img src="docs/screenshots/01-main.png" width="420" alt="Main window"></td>
<td align="center" valign="top"><strong>Game library</strong><br><img src="docs/screenshots/02-game-library.png" width="420" alt="Game library"></td>
</tr>
<tr>
<td align="center" valign="top"><strong>Game playing</strong><br><img src="docs/screenshots/03-game-playing.png" width="420" alt="Game playing"></td>
<td align="center" valign="top"><strong>In-game OSD</strong><br><img src="docs/screenshots/04-osd.png" width="420" alt="In-game OSD"></td>
</tr>
<tr>
<td align="center" valign="top"><strong>Multi-tab gaming</strong><br><img src="docs/screenshots/05-multi-tab.png" width="420" alt="Multi-tab gaming"></td>
<td align="center" valign="top"><strong>Settings</strong><br><img src="docs/screenshots/06-settings.png" width="420" alt="Settings"></td>
</tr>
</table>

## Why

RetroArch is an excellent multi-core frontend, but its UI is designed for
gamepads and home-theater PCs. The recent crop of frontends follow the same
TV-first path.

This project is the opposite: a **desktop WIMP application** - a real menu
bar, real dialogs, a Qt-style look - in the spirit of Duckstation, PCSX2,
and Dolphin, but multi-core. The long-term goal is a *browser for games*:
many games open in tabs, paused, restored on reboot, resumed when you select
the tab - each in its own process so a broken core kills one tab, not the app.

It is aimed primarily at 16-bit consoles and earlier, with the architecture
kept open to modern software-rendered cores.

## Features

**Working today:**

- Multiple tabs, each with its own worker process and audio device
- Browser-like session restore across reboots (tabs, library filters,
  selection, paused game resume)
- Per-tab crash isolation with a restart modal
- Keyboard and gamepad input (configurable keyboard bindings; Xbox-style
  gamepad mapping out of the box)
- Mouse support for cores that need it, with click-to-grab /
  `Ctrl+Alt`-to-release
- Light / dark / system theme, Qt-style menu bar/toolbar/settings UI,
  compile-time core database with per-core recommended settings
- Cheat browser with persistent per-game enable/disable overrides
- Bundled per-console RDB metadata and cheat archives in portable builds
- In-app log viewer with filtering and copy-to-clipboard
- Save states with PNG screenshots (RDST container, rotation), speed control, and rewind
- Aspect-correct game viewport with optional integer scaling
- Manual multi-disc switching with m3u and single-image fallback
- In-game OSD (ESC): Load/Save card grid, pause, close game
- Portable mode: drop a `portable/` folder next to the executable
- Runs under Wine (glow renderer selected automatically; GPU shaders unavailable)

See the [release notes](docs/release-notes.md) for the current release and
known limitations. See `AGENTS.md` §9 for remaining roadmap work.

## Status

v1.0 supports the 16-bit-and-earlier cores in the release database. Save
states (including screenshots), rewind, speed control, core cheating, the
OSD Load/Save grid, and session resume are implemented. See
`AGENTS.md` §9 for the dependency-ordered roadmap.

## Supported systems

Release builds are the v1 support set. Debug builds keep the full
development core and console database.

| Family | Console | Core |
|---|---|---|
| Sega 8/16-bit | Master System, Genesis, Game Gear, SG-1000, Sega CD | Genesis Plus GX |
| Sega 32X | 32X | PicoDrive |
| Nintendo 8-bit | NES / Famicom | Mesen |
| Nintendo 16-bit | SNES / Super Famicom | Snes9x |
| Nintendo handheld | Game Boy, Game Boy Color, Game Boy Advance | mGBA |

Release builds ignore and reject core files outside this set. PlayStation,
N64, DOS, Saturn, and Dreamcast are development-only.

Sega CD BIOS files and the Famicom Disk System BIOS (`disksys.rom`) found in
configured library folders are copied into the system directory automatically. Matching is by MD5 and size, so the source
filename does not matter. Existing valid files are left alone; a wrong file
is backed up to `.bak` before replacement. This only runs during a library
scan and is logged, with no separate UI.

Print the compiled set for the current build:

```sh
retro-desktop --list-cores
retro-desktop --list-consoles
retro-desktop --list-env
retro-desktop --cli
```

`--cli`, `--info`, and `--help` print a human-readable summary with usage
and the supported list. `--list-env` lists the remaining user-facing environment variables, their
defaults, and their purpose. Settings-backed values are passed to workers
as serialized config, not environment variables.

## Building

Requires a recent stable Rust toolchain.

### Linux build dependencies

`cpal` links against ALSA and `gilrs` links against udev; both locate
their system headers through `pkg-config` at build time. Install the
development packages before running `cargo build`:

```sh
# Debian / Ubuntu (including CI runners)
sudo apt-get install -y libasound2-dev libudev-dev pkg-config

# Fedora / RHEL
sudo dnf install -y alsa-lib-devel systemd-devel pkgconf-pkg-config

# Arch
sudo pacman -S --needed alsa-lib systemd-libs pkgconf
```

macOS and Windows builds do not need these.

### Linux release builds (glibc 2.17 floor)

Release binaries are built with `cargo-zigbuild`, pinned to a glibc floor
of **2.17**. This makes them run on RHEL/CentOS 7, Ubuntu 16.04+, Debian
9+, and every newer glibc distro. The workflow invokes:

```sh
cargo zigbuild \
  --locked \
  --config ./.cargo/release.toml \
  --release \
  --target x86_64-unknown-linux-gnu.2.17
```

(`aarch64-unknown-linux-gnu.2.17` for the arm64 tarball). The `.2.17`
suffix tells zigbuild to synthesise stub libraries pinned to that glibc
version, so no newer symbol can leak into the binary. To verify the floor
locally:

```sh
objdump -T target/x86_64-unknown-linux-gnu/release/retro-desktop \
  | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1
```

If that prints `GLIBC_2.17` (or lower), the build is good.

The musl targets are **not** used. `alsa-sys` requires dynamic linking,
and musl defaults to static; linking ALSA on musl needs either a
from-source static `libasound.a` or disabling `crt-static` for the whole
binary (which makes musl's only advantage over glibc moot). A glibc build
pinned to 2.17 gives strictly wider runtime reach for a desktop app than
a hybrid musl build.

```sh
cargo build --workspace --release
```

Iterate on the shared egui widgets and theme in the `egui-kit`
repository; run its gallery from that checkout with
`cargo run --example gallery`.

The resulting binary is `target/release/retro-desktop` (or
`retro-desktop.exe` on Windows). It expects cores in `cores/` next to the
executable, or accepts a core path as its first argument / via
`RETRO_CORE_PATH`.

`crates/config` and the external `egui-kit` are platform-neutral. WASM is
not a target; the two-process model and core loading are not portable.

## Running

```sh
# Default: looks for cores/<default-core> next to the executable
cargo run -p retro-desktop-egui

# Explicit core
cargo run -p retro-desktop-egui -- /path/to/genesis_plus_gx_libretro.so

# List what this build supports
cargo run -p retro-desktop-egui -- --list-cores
cargo run -p retro-desktop-egui -- --list-consoles
cargo run -p retro-desktop-egui -- --list-env
cargo run -p retro-desktop-egui -- --cli
```

The binary searches for a core in this order:

1. `<exe_dir>/cores/`          — bundled or installed next to the executable
2. `<exe_dir>/portable/cores/` — portable override

The system config directory is never searched — cores are install assets,
not user data. A first-argument core path or `RETRO_CORE_PATH` env var
overrides the search entirely.

Then **System -> Open ROM...** (or the button on the Game List tab).

### Keys (defaults)

| Action          | Keyboard                     | Gamepad         |
|-----------------|------------------------------|-----------------|
| D-Pad           | `WASD` / arrow keys          | D-Pad           |
| A / B / X / Y   | `J U Num1` / `K I Num2` / `L O Num3` / `Num4` | South / East / North / West |
| L / R           | `Num5` / `Num6`              | LeftTrigger / RightTrigger |
| Start / Select  | `Enter` / `Backspace`        | Start / Select  |
| Fullscreen      | `F11`                        | -               |
| Reset           | `Ctrl+R`                     | -               |
| New / close tab | `Ctrl+T` / `Ctrl+W`          | -               |
| Cycle tabs      | `Ctrl+Tab` / `Ctrl+Shift+Tab`| -               |
| Grab / release mouse | Click viewport / `Ctrl+Alt` | -          |
| In-game OSD     | `ESC`                        | -               |

Keyboard bindings are editable in **Settings -> Shortcuts**. Gamepad mapping is
currently fixed; rebinding is on the roadmap.

## Configuration

Config lives in `config.json`:

- **Portable mode:** `<exe_dir>/portable/config.json` if that folder exists
- **Otherwise:** the OS config directory (XDG on Linux, Application Support
  on macOS, `%APPDATA%` on Windows)

A broken config file is backed up to `config.json.broken` and replaced with
the embedded defaults on next launch - it will not silently overwrite your
edits.

## Save-state format

Save states use the RDST v1 container (`.rdstate`). The full byte layout,
index JSON, screenshot rules, and compatibility rules are documented for
other emulators and tools in [docs/rdstate-format.md](docs/rdstate-format.md).

There is no legacy save-state reader.

## Workspace

- `crates/core` - backend: libretro ABI, IPC, worker host.
- `crates/frontend` - UI-agnostic logic, `SessionApi`, runtime.
- `crates/ui-egui` - egui adapter; external `egui-kit` - widgets/theme.
- `crates/config` - settings, databases, paths, library.

## Contributing

Read `AGENTS.md` first. It covers the architecture, the invariants that must
not be broken, the code conventions, and the roadmap. It is written for both
humans and AI coding agents.

CI runs these on every push and pull request:

```sh
cargo fmt --all --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo doc --no-deps --locked
cargo test --locked --all-targets
cargo test --locked --doc
```

## License

MIT No Attribution.
