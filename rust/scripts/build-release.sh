#!/usr/bin/env bash
# Build the Windows executable, optionally packed with UPX.
set -euo pipefail
cd "$(dirname "$0")/.."

NO_UPX=0
[ "${1:-}" = "--no-upx" ] && NO_UPX=1

CARGO=(cargo)
if rustup toolchain list 2>/dev/null | grep -q '^nightly-x86_64-pc-windows-msvc'; then
  CARGO=(cargo +nightly-x86_64-pc-windows-msvc)
elif rustup toolchain list 2>/dev/null | grep -q '^nightly'; then
  CARGO=(cargo +nightly)
fi

echo "==> [1/3] cargo build --release (${CARGO[*]})"
"${CARGO[@]}" build --release --color never

TARGET_DIR="${CARGO_TARGET_DIR:-target}"
RAW="$TARGET_DIR/release/panorama-viewer.exe"
OUT="release/panorama-viewer-win64.exe"
mkdir -p release
cp -f "$RAW" "$OUT"
echo "==> raw exe: $(wc -c < "$OUT") bytes"

if [ "$NO_UPX" -eq 1 ]; then
  echo "==> --no-upx given, skipping compression"
  exit 0
fi

UPX="${UPX:-upx}"
if ! command -v "$UPX" >/dev/null 2>&1; then
  echo "==> UPX not found. Install upx or set UPX=/path/to/upx" >&2
  exit 1
fi

echo "==> [2/3] UPX variant matrix"
bash scripts/upx-variants.sh "$RAW" "$OUT" "$UPX"

echo "==> [3/3] result"
echo "    $OUT: $(wc -c < "$OUT") bytes"
