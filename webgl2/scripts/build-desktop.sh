#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET_DIR="${CARGO_TARGET_DIR:-target}"

echo "==> [1/3] build web-dist for the desktop host"
bash scripts/build-web.sh

echo "==> [2/3] cargo build --release --features desktop"
cargo build --release --features desktop --color never

echo "==> [3/3] package release"
mkdir -p release
cp -f "$TARGET_DIR/release/webgl2.exe" release/webgl2.exe
rm -rf release/web-dist
cp -R web-dist release/web-dist
echo "    release/webgl2.exe"
echo "    release/web-dist/"
