#!/usr/bin/env bash
# Build the WebAssembly viewer: cargo -> wasm-bindgen -> optional wasm-opt.
set -euo pipefail
cd "$(dirname "$0")/.."

CARGO=(cargo)
if rustup toolchain list 2>/dev/null | grep -q '^nightly'; then
  CARGO=(cargo +nightly)
fi

echo "==> [1/4] cargo build --release --target wasm32-unknown-unknown (${CARGO[*]})"
"${CARGO[@]}" build --release --target wasm32-unknown-unknown --color never

WASM_RAW="target/wasm32-unknown-unknown/release/panorama_viewer.wasm"
echo "==> raw wasm: $(wc -c < "$WASM_RAW") bytes"

echo "==> [2/4] wasm-bindgen --target web"
wasm-bindgen --target web --out-dir web-dist "$WASM_RAW"
cp -f web/index.html web-dist/index.html

echo "==> [3/4] optional wasm-opt / wasm-strip"
WASM_OPT="${WASM_OPT:-wasm-opt}"
WASM="web-dist/panorama_viewer_bg.wasm"
if command -v "$WASM_OPT" >/dev/null 2>&1; then
  "$WASM_OPT" -Oz --strip-debug --strip-producers \
    --enable-bulk-memory-opt --enable-reference-types --enable-multivalue \
    --enable-tail-call --enable-extended-const --enable-simd \
    --enable-nontrapping-float-to-int \
    -o "${WASM}.tmp" "$WASM"
  mv -f "${WASM}.tmp" "$WASM"
  echo "==> wasm-opt wasm: $(wc -c < "$WASM") bytes"
else
  echo "==> wasm-opt not found; keeping wasm-bindgen output"
fi

if command -v wasm-strip >/dev/null 2>&1; then
  wasm-strip "$WASM"
fi

echo "==> [4/4] optional JS minify"
if command -v npx >/dev/null 2>&1; then
  JS="web-dist/panorama_viewer.js"
  if npx --yes esbuild "$JS" --minify --target=es2020 --outfile="${JS}.tmp" >/dev/null 2>&1; then
    mv -f "${JS}.tmp" "$JS"
  else
    rm -f "${JS}.tmp"
  fi
fi

echo "==> final artifacts:"
for f in web-dist/index.html web-dist/panorama_viewer.js web-dist/panorama_viewer_bg.wasm; do
  echo "    $f: $(wc -c < "$f") bytes"
done
