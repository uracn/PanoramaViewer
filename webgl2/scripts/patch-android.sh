#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../android"

sed -i 's/^    compileSdkVersion = .*/    compileSdkVersion = 36/' variables.gradle
sed -i 's/^    targetSdkVersion = .*/    targetSdkVersion = 36/' variables.gradle
sed -i 's/^    androidxCoreVersion = .*/    androidxCoreVersion = "1.13.1"/' variables.gradle
if ! grep -q 'buildToolsVersion' variables.gradle; then
  sed -i '/minSdkVersion = 26/a\    buildToolsVersion = "37.0.0"' variables.gradle
fi

if ! grep -q 'buildToolsVersion rootProject.ext.buildToolsVersion' app/build.gradle; then
  sed -i '/compileSdk = rootProject.ext.compileSdkVersion/a\    buildToolsVersion rootProject.ext.buildToolsVersion' app/build.gradle
fi

if [ -f capacitor-cordova-android-plugins/build.gradle ] && ! grep -q 'buildToolsVersion rootProject.ext.buildToolsVersion' capacitor-cordova-android-plugins/build.gradle; then
  sed -i '/compileSdk = rootProject.hasProperty/a\    buildToolsVersion rootProject.ext.buildToolsVersion' capacitor-cordova-android-plugins/build.gradle
fi

CAP_LIB="../node_modules/@capacitor/android/capacitor/build.gradle"
if [ -f "$CAP_LIB" ] && ! grep -q 'buildToolsVersion rootProject.ext.buildToolsVersion' "$CAP_LIB"; then
  sed -i '/compileSdk = rootProject.hasProperty/a\    buildToolsVersion rootProject.ext.buildToolsVersion' "$CAP_LIB"
fi

echo "patched Android SDK versions: compileSdk=36, buildTools=37.0.0"
