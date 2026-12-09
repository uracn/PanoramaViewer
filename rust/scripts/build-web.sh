#!/usr/bin/env bash
# Build the WebAssembly viewer: cargo -> wasm-bindgen -> optional wasm-opt.
set -euo pipefail
cd "$(dirname "$0")/.."

CARGO=(cargo)
if rustup toolchain list 2>/dev/null | grep -q '^nightly-x86_64-pc-windows-msvc'; then
  CARGO=(cargo +nightly-x86_64-pc-windows-msvc)
elif rustup toolchain list 2>/dev/null | grep -q '^nightly'; then
  CARGO=(cargo +nightly)
fi

echo "==> [1/4] cargo build --release --target wasm32-unknown-unknown (${CARGO[*]})"
# panic-immediate-abort removes panic formatting machinery from std (~88 KB raw).
# Passed via RUSTFLAGS so stable desktop builds are unaffected by cargo-features.
export RUSTFLAGS="${RUSTFLAGS:-} -Zunstable-options -Cpanic=immediate-abort"
"${CARGO[@]}" build --release --target wasm32-unknown-unknown --color never

TARGET_DIR="${CARGO_TARGET_DIR:-target}"
WASM_RAW="$TARGET_DIR/wasm32-unknown-unknown/release/panorama_viewer.wasm"
echo "==> raw wasm: $(wc -c < "$WASM_RAW") bytes"

echo "==> [2/4] wasm-bindgen --target web"
wasm-bindgen --target web --out-dir web-dist "$WASM_RAW"
cp -f web/index.html web-dist/index.html
for f in manifest.webmanifest sw.js icon-192.png icon-512.png; do
  cp -f "web/$f" "web-dist/$f"
done

echo "==> [3/4] optional wasm-opt / wasm-strip"
WASM_OPT="${WASM_OPT:-wasm-opt}"
WASM="web-dist/panorama_viewer_bg.wasm"
WASM_OPT_FLAGS=(
  --enable-bulk-memory --enable-bulk-memory-opt --enable-mutable-globals
  --enable-sign-ext --enable-nontrapping-float-to-int
  --enable-reference-types --enable-multivalue --enable-tail-call
  --enable-extended-const --enable-simd
)
if command -v "$WASM_OPT" >/dev/null 2>&1; then
  # Two -Oz passes squeeze out a few more bytes. Newer Binaryen (>=129) needs
  # --enable-bulk-memory-opt; older (117) does not recognize it, so retry
  # without that flag when validation fails.
  if "$WASM_OPT" -o "${WASM}.tmp" -Oz --strip-debug --strip-producers \
      "${WASM_OPT_FLAGS[@]}" "$WASM" 2>/dev/null; then
    mv -f "${WASM}.tmp" "$WASM"
    "$WASM_OPT" -o "${WASM}.tmp2" -Oz --strip-debug --strip-producers \
      "${WASM_OPT_FLAGS[@]}" "$WASM" 2>/dev/null && mv -f "${WASM}.tmp2" "$WASM" || rm -f "${WASM}.tmp2"
  elif "$WASM_OPT" -o "${WASM}.tmp" -Oz --strip-debug --strip-producers \
      --enable-bulk-memory --enable-mutable-globals --enable-sign-ext \
      --enable-nontrapping-float-to-int "$WASM" 2>/dev/null; then
    mv -f "${WASM}.tmp" "$WASM"
  else
    rm -f "${WASM}.tmp"
  fi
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
