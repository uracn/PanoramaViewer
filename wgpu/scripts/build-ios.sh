#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
if [ "$(uname)" != "Darwin" ]; then
  echo "iOS 构建需要 macOS + Xcode" >&2
  exit 1
fi

rustup target add aarch64-apple-ios
cargo build --release --target aarch64-apple-ios --lib
echo "静态库已生成：target/aarch64-apple-ios/release/libwgpu_panorama.a"
echo "请在 Xcode 工程中链接该库，详见 ios/README.md"
