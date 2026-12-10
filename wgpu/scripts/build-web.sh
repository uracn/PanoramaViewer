#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown --no-default-features --features web --lib

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "未找到 wasm-bindgen-cli，请先安装：cargo install wasm-bindgen-cli" >&2
  exit 1
fi

wasm-bindgen --target web --out-dir web \
  target/wasm32-unknown-unknown/release/wgpu_panorama.wasm

if command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -Oz --strip-debug --strip-producers \
    web/wgpu_panorama_bg.wasm -o web/wgpu_panorama_bg.wasm
fi

echo "Web/PWA 构建完成：web/"
