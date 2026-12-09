#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET_DIR="${CARGO_TARGET_DIR:-target}"
WASM_RAW="$TARGET_DIR/wasm32-unknown-unknown/release/webgl2.wasm"

echo "==> [1/4] cargo build --release --target wasm32-unknown-unknown"
cargo build --release --target wasm32-unknown-unknown --color never

echo "==> raw wasm: $(wc -c < "$WASM_RAW") bytes"

echo "==> [2/4] wasm-bindgen --target web"
mkdir -p web-dist
wasm-bindgen --target web --out-dir web-dist "$WASM_RAW"
cp -f web/index.html web/app.js web/style.css web/manifest.webmanifest web/sw.js web/icon-192.png web/icon-512.png web-dist/

echo "==> [3/4] optional wasm-opt"
WASM_OPT="${WASM_OPT:-wasm-opt}"
WASM="web-dist/webgl2_bg.wasm"
WASM_OPT_FLAGS=(
  --enable-bulk-memory --enable-bulk-memory-opt --enable-mutable-globals
  --enable-sign-ext --enable-nontrapping-float-to-int
  --enable-reference-types --enable-multivalue --enable-tail-call
  --enable-extended-const --enable-simd
)
if command -v "$WASM_OPT" >/dev/null 2>&1; then
  "$WASM_OPT" -o "${WASM}.tmp" -Oz --strip-debug --strip-producers \
    "${WASM_OPT_FLAGS[@]}" "$WASM" 2>/dev/null && mv -f "${WASM}.tmp" "$WASM" || rm -f "${WASM}.tmp"
  echo "==> optimized wasm: $(wc -c < "$WASM") bytes"
else
  echo "==> wasm-opt not found; keeping wasm-bindgen output"
fi

echo "==> [4/4] artifacts"
for f in web-dist/index.html web-dist/app.js web-dist/webgl2.js web-dist/webgl2_bg.wasm; do
  echo "    $f: $(wc -c < "$f") bytes"
done
