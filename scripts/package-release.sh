#!/usr/bin/env bash
# Finalize a release staging tree:
#   - UPX-compress the main binary and bundled cores
#   - put RDBs under portable/library/databases
#   - put one Deflate-compressed cheat archive per console under portable/cheats
#
# Usage: scripts/package-release.sh STAGING_DIR BINARY_NAME [DATA_DIR]
# Run from the repository root after the binary and cores have been copied
# into STAGING_DIR. Only non-empty asset directories are created.

set -euo pipefail

STAGING=${1:?staging directory}
BINARY=${2:?binary name}
DATA_DIR=${3:-}
STAGING=$(cd "$STAGING" && pwd)

compress() {
    local file=$1
    [ -f "$file" ] || return 0
    if ! command -v upx >/dev/null 2>&1; then
        echo "WARNING: upx not installed; leaving $file uncompressed" >&2
        return 0
    fi

    # Archives often extract shared libraries without the executable bit.
    # UPX refuses such ELF/PE files, so make the staged copy executable.
    if [ ! -x "$file" ]; then
        chmod u+x "$file" || true
    fi

    if [ "$(uname -s)" = "Darwin" ]; then
        # UPX 5.x gates Mach-O compression behind this flag.
        if upx --best --force-macos "$file"; then
            # Packing invalidates the linker's ad-hoc signature.
            if command -v codesign >/dev/null 2>&1; then
                codesign --force --sign - "$file" >/dev/null 2>&1 || true
            fi
            return 0
        fi
    elif upx --best "$file"; then
        return 0
    fi
    echo "WARNING: upx failed for $file; leaving original" >&2
    return 0
}

compress "$STAGING/$BINARY"

if [ -d "$STAGING/cores" ]; then
    for core in "$STAGING"/cores/*; do
        [ -f "$core" ] || continue
        compress "$core"
    done
fi

if [ -n "$DATA_DIR" ]; then
    if [ ! -d "$DATA_DIR/portable" ]; then
        echo "ERROR: packaged data not found at $DATA_DIR/portable" >&2
        exit 1
    fi
    cp -a "$DATA_DIR/portable" "$STAGING/"
    exit 0
fi

# Local fallback when a pre-packaged artifact is not supplied.
# RDBs live where the portable profile expects them:
#   <portable>/library/databases/*.rdb
shopt -s nullglob
rdbs=(assets/generated/databases/*.rdb)
if [ ${#rdbs[@]} -gt 0 ]; then
    mkdir -p "$STAGING/portable/library/databases"
    cp "${rdbs[@]}" "$STAGING/portable/library/databases/"
fi

# One zip per console, with the .cht files at the archive root. The cheat
# loader accepts both folders and archives.
cheat_dirs=(assets/generated/cheats/*)
if [ ${#cheat_dirs[@]} -gt 0 ]; then
    for dir in "${cheat_dirs[@]}"; do
        [ -d "$dir" ] || continue
        files=("$dir"/*.cht)
        [ ${#files[@]} -gt 0 ] || continue
        mkdir -p "$STAGING/portable/cheats"
        name=$(basename "$dir")
        (
            cd "$dir"
            zip -9 -q -X "$STAGING/portable/cheats/${name}.zip" "${files[@]##*/}"
        )
    done
fi
