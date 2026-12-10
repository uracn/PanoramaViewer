#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "未找到 cargo-ndk，请先安装：cargo install cargo-ndk" >&2
  exit 1
fi

export ANDROID_HOME="${ANDROID_HOME:-C:/Program Files (x86)/Android/android-sdk}"
export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"
export JAVA_HOME="${JAVA_HOME:-C:/Program Files (x86)/Android/openjdk/jdk-21.0.8}"
export NDK_HOME="${NDK_HOME:-$ANDROID_HOME/ndk/27.0.12077973}"

rustup target add aarch64-linux-android
mkdir -p android/app/src/main/jniLibs release

cargo ndk -t arm64-v8a \
  -o android/app/src/main/jniLibs build --release --lib

cd android
if [ -f ./gradlew.bat ]; then
  ./gradlew.bat assembleRelease --no-daemon
else
  ./gradlew assembleRelease --no-daemon
fi

cd ..
cp android/app/build/outputs/apk/release/app-release.apk release/wgpu-panorama-release.apk
echo "Release APK 已生成：release/wgpu-panorama-release.apk"
