#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
mkdir -p release
cargo build --release --bin wgpu-panorama
if [ -f target/release/wgpu-panorama.exe ]; then
  cp target/release/wgpu-panorama.exe release/
elif [ -f target/release/wgpu-panorama ]; then
  cp target/release/wgpu-panorama release/
fi
echo "桌面构建完成：release/"
