#!/usr/bin/env bash
# Pick the smallest UPX-packed artifact from several variants.
# Usage: bash scripts/upx-variants.sh <raw-exe> <output-exe> [upx-binary]
set -uo pipefail

RAW="$1"
OUT="$2"
UPX="${3:-upx}"
CAND="${OUT}.candidate"

cp -f "$RAW" "$OUT"
best_size=$(wc -c < "$OUT")
best_args="(unpacked)"

for args in \
  "--best --ultra-brute" \
  "--lzma --best --ultra-brute" \
  "--brute --best" \
  "--best"
do
  rm -f "$CAND"
  if $UPX $args -f -o "$CAND" "$RAW" >/dev/null 2>&1; then
    size=$(wc -c < "$CAND")
    echo "    $args -> $size bytes"
    if [ "$size" -lt "$best_size" ]; then
      cp -f "$CAND" "$OUT"
      best_size=$size
      best_args=$args
    fi
  else
    echo "    $args -> failed"
  fi
done
rm -f "$CAND"
echo "==> best variant: $best_args ($best_size bytes)"
