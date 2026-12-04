# 12. Build / verify

## 12.1 CI commands

`.github/workflows/ci.yml`:

```sh
./scripts/check-crate-boundaries.sh
cargo fmt --all --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo doc --no-deps --locked
cargo test --locked --all-targets
cargo test --locked --doc
```

## 12.2 Local

```sh
cargo build --workspace
cargo build --workspace --release
cargo run -p retro-desktop-egui -- <path/to/core.so>
cargo run -p retro-desktop-egui -- --cli
cargo run -p retro-desktop-egui -- --list-cores
cargo run -p retro-desktop-egui -- --list-consoles
cargo run -p retro-desktop-egui -- --list-env
cargo doc --no-deps --locked --open
cargo run --example gallery   # in the egui-kit checkout
./scripts/check-crate-boundaries.sh
```

## 12.3 Release build

`.cargo/release.toml` selects `panic = "immediate-abort"` and
`build-std` (needs `RUSTC_BOOTSTRAP=1`). Plain `cargo build --release`
uses workspace default `panic = "abort"`. Both build clean.

Release builds use `crates/config/cores.release.json` and
`consoles.release.json`; debug uses the `.dev.json` pair. Release loads
only cores in the release DB. `--list-cores` / `--list-consoles` print the
compiled set for the current profile. `--list-env` prints the remaining user-facing variables in
`crates/config/src/env_vars.rs` with their defaults and purpose.
Settings-backed values are serialized into the worker config argument,
not passed through the environment.

## 12.4 Linux system deps

Build-time only. `alsa-sys` and `libudev-sys` (via `cpal` / `gilrs`)
locate headers through `pkg-config`.

```sh
# Debian / Ubuntu
sudo apt-get install -y libasound2-dev libudev-dev pkg-config

# Fedora / RHEL
sudo dnf install -y alsa-lib-devel systemd-devel pkgconf-pkg-config

# Arch
sudo pacman -S --needed alsa-lib systemd-libs pkgconf
```

macOS, Windows: not needed.

New dependency linking a Linux system library -> extend this list +
`.github/workflows/ci.yml` + `.github/workflows/release.yml` in the
same PR.

## 12.5 Linux release (glibc 2.17 floor)

`cargo-zigbuild`, floor `2.17`. Runs on RHEL/CentOS 7, Ubuntu 16.04+,
Debian 9+, every newer glibc.

```sh
cargo zigbuild --locked --config ./.cargo/release.toml --release \
  --target x86_64-unknown-linux-gnu.2.17
```

(`aarch64-unknown-linux-gnu.2.17` for arm64). Suffix tells zigbuild to
synthesise stub libraries at that glibc version; no newer symbol can
leak.

Verify:

```sh
objdump -T target/x86_64-unknown-linux-gnu/release/retro-desktop \
  | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1
```

Prints `GLIBC_2.17` or lower -> good.

**aarch64 cross**: enable multiarch (`dpkg --add-architecture arm64`),
install `libasound2-dev:arm64` / `libudev-dev:arm64`, set
`PKG_CONFIG_ALLOW_CROSS=1` and
`PKG_CONFIG_PATH=/usr/lib/aarch64-linux-gnu/pkgconfig`. Native x86_64
needs neither.

**Why not musl**: `alsa-sys` requires dynamic linking; musl defaults
static; linking ALSA on musl needs from-source static `libasound.a` or
`crt-static` disabled (moots musl). glibc-2.17 gives wider reach for a
desktop app. If a genuinely static musl target is ever required for
Alpine, that is a separate target where `cpal` is gated out.

## 12.6 Env vars

`RETRO_CORE_PATH`, `RETRO_AUDIO_FRAMES`, `RUST_LOG`,
`RETRO_HW_TEST_PATTERN`, `RETRO_SKIP_CACHE_HASH`.
