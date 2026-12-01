#!/usr/bin/env bash
# Build the portable data tree exactly once per workflow run.
#
# Output:
#   <out>/portable/library/databases/*.rdb
#   <out>/portable/cheats/<RetroArch console name>.zip
#
# Zip members are sorted, timestamps are fixed, and extra metadata is
# omitted so repeated builds on any host produce identical archives.
# The cheat zips are recompressed with maximum Deflate compression.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
OUT=${1:?output directory}
OUT=$(mkdir -p "$OUT" && cd "$OUT" && pwd)
export LC_ALL=C
export TZ=UTC

cd "$ROOT"

if [ ! -d assets/generated/databases ] || [ ! -d assets/generated/cheats ]; then
    ./scripts/fetch-libretro-database.sh
fi

rm -rf "$OUT/portable"
shopt -s nullglob
rdbs=(assets/generated/databases/*.rdb)
if [ ${#rdbs[@]} -gt 0 ]; then
    mkdir -p "$OUT/portable/library/databases"
    cp "${rdbs[@]}" "$OUT/portable/library/databases/"
fi

cheat_dirs=(assets/generated/cheats/*)
for dir in "${cheat_dirs[@]}"; do
    [ -d "$dir" ] || continue
    files=("$dir"/*.cht)
    [ ${#files[@]} -gt 0 ] || continue
    mkdir -p "$OUT/portable/cheats"
    name=$(basename "$dir")
    zip="$OUT/portable/cheats/${name}.zip"
    # Fixed timestamp + -X make the source archive deterministic.
    chmod 0644 "${files[@]}"
    touch -t 198001010000.00 "${files[@]}"
    (
        cd "$dir"
        zip -q -X -9 "$zip" "${files[@]##*/}"
    )
    if ! command -v advzip >/dev/null 2>&1; then
        echo "ERROR: advzip is required for maximum-Deflate cheat archives" >&2
        exit 1
    fi
    advzip -q -z -4 "$zip"
done
