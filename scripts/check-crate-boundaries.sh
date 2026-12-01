#!/usr/bin/env bash
# Guard the multi-UI dependency rules (docs/agents/17-multi-frontend.md).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fail=0

forbid() {
    local file="$1"
    shift
    local dep
    for dep in "$@"; do
        if grep -Eq "^[[:space:]]*${dep}[[:space:]]*=" "$root/$file"; then
            echo "forbidden dependency '$dep' in $file" >&2
            fail=1
        fi
    done
}

forbid crates/frontend/Cargo.toml egui eframe
forbid crates/egui-kit/Cargo.toml app-config retro-core retro-frontend retro-ui-egui
forbid crates/ui-egui/Cargo.toml retro-core retro-ipc retro-worker
forbid crates/core/Cargo.toml egui eframe
forbid crates/config/Cargo.toml retro-core retro-frontend retro-ui-egui egui

exit "$fail"
