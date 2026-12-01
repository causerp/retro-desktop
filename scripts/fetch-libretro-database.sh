#!/usr/bin/env bash
# Fetch the active-console slices of libretro-database for packaging.
#
# The repository intentionally does not store RDB or cheat files. CI runs
# this script, caches the upstream checkout, and packages only the
# databases/cheats for consoles present in consoles.release.json.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
CACHE_DIR=${LIBRETRO_DATABASE_CACHE:-"$ROOT/.cache/libretro-database"}
OUT_DIR=${LIBRETRO_DATABASE_OUT:-"$ROOT/assets/generated"}
RDB_OUT="$OUT_DIR/databases"
CHT_OUT="$OUT_DIR/cheats"

if [[ -n ${LIBRETRO_DATABASE_COMMIT:-} ]]; then
  COMMIT=$LIBRETRO_DATABASE_COMMIT
else
  COMMIT=$(git ls-remote https://github.com/libretro/libretro-database.git refs/heads/master | awk 'NR == 1 { print $1 }')
fi
if [[ ! $COMMIT =~ ^[0-9a-f]{40}$ ]]; then
  echo "error: could not resolve libretro-database master commit" >&2
  exit 1
fi

SRC_DIR="$CACHE_DIR/libretro-database-$COMMIT"
ARCHIVE="$CACHE_DIR/$COMMIT.tar.gz"
URL=${LIBRETRO_DATABASE_URL:-"https://github.com/libretro/libretro-database/archive/$COMMIT.tar.gz"}

mkdir -p "$CACHE_DIR" "$RDB_OUT" "$CHT_OUT"
printf '%s\n' "$COMMIT" > "$OUT_DIR/libretro-database-commit.txt"

if [[ ! -d "$SRC_DIR" ]]; then
  if [[ ! -f "$ARCHIVE" ]]; then
    echo "Fetching $URL" >&2
    curl --fail --location --retry 3 --output "$ARCHIVE" "$URL"
  fi
  tar -xzf "$ARCHIVE" -C "$CACHE_DIR"
fi

python3 - "$ROOT/crates/config/consoles.release.json" <<'PY' > "$OUT_DIR/active-rdb-names.txt"
import json, sys
with open(sys.argv[1], encoding="utf-8") as f:
    consoles = json.load(f)
for entry in consoles.values():
    for name in entry.get("rdb_names", []):
        print(name)
PY

found=0
while IFS= read -r name; do
  [[ -z "$name" ]] && continue
  if [[ -f "$SRC_DIR/rdb/$name.rdb" ]]; then
    cp "$SRC_DIR/rdb/$name.rdb" "$RDB_OUT/"
    found=$((found + 1))
  else
    echo "warning: missing RDB: $name" >&2
  fi
  if [[ -d "$SRC_DIR/cht/$name" ]]; then
    rm -rf "$CHT_OUT/$name"
    cp -R "$SRC_DIR/cht/$name" "$CHT_OUT/$name"
  else
    echo "warning: missing cheat folder: $name" >&2
  fi
done < "$OUT_DIR/active-rdb-names.txt"

if command -v zip >/dev/null 2>&1; then
  ( cd "$OUT_DIR" && zip -qr databases.zip databases )
  ( cd "$OUT_DIR" && zip -qr cheats.zip cheats )
fi

echo "Prepared $found RDB files in $RDB_OUT"
echo "Prepared cheat folders in $CHT_OUT"
