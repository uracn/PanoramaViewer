#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -z "${ANDROID_HOME:-}" ] && [ -z "${ANDROID_SDK_ROOT:-}" ]; then
  for d in "/c/Program Files (x86)/Android/android-sdk" "/c/Program Files/Android/android-sdk" "$HOME/AppData/Local/Android/Sdk"; do
    if [ -d "$d" ]; then
      export ANDROID_HOME="$d"
      export ANDROID_SDK_ROOT="$d"
      echo "==> autodetected Android SDK: $d"
      break
    fi
  done
fi
if [ -z "${ANDROID_HOME:-}" ] && [ -z "${ANDROID_SDK_ROOT:-}" ]; then
  echo "ERROR: Android SDK not found. Set ANDROID_HOME or ANDROID_SDK_ROOT." >&2
  exit 2
fi

if ! command -v java >/dev/null 2>&1; then
  for j in /c/Program\ Files\ \(x86\)/Android/openjdk/*/bin /c/Program\ Files/Android/openjdk/*/bin; do
    if [ -x "$j/java" ]; then
      export JAVA_HOME="$(cd "$j/.." && pwd)"
      export PATH="$JAVA_HOME/bin:$PATH"
      echo "==> autodetected JDK: $JAVA_HOME"
      break
    fi
  done
fi
if ! command -v java >/dev/null 2>&1; then
  echo "ERROR: java not found. Install JDK and add it to PATH." >&2
  exit 2
fi

echo "==> [1/4] build web-dist"
bash scripts/build-web.sh

echo "==> [2/4] install Capacitor"
npm install --no-save --no-audit --no-fund \
  @capacitor/core @capacitor/cli @capacitor/android

if [ ! -f android/build.gradle ]; then
  echo "==> [3/4] cap add android"
  npx cap add android
else
  echo "==> [3/4] android platform already exists"
fi

echo "==> [4/5] cap sync"
npx cap sync android

echo "==> [5/5] patch SDK versions + assembleRelease"
bash scripts/patch-android.sh
cd android
./gradlew assembleRelease

echo "==> APK:"
echo "    android/app/build/outputs/apk/release/app-release-unsigned.apk"
