# Android 构建说明

Android 产物通过 Capacitor 将 `web-dist/` 包装为 WebView 应用。

## 环境要求

- Android SDK（`ANDROID_HOME` 或 `ANDROID_SDK_ROOT`）
- JDK（`java` 在 PATH 中）
- Node.js / npm

## 构建

```bash
cd webgl2
bash scripts/build-android.sh
```

产物：

```text
android/app/build/outputs/apk/release/app-release-unsigned.apk
```

首次构建会生成 `android/` 工程目录。后续 `build-web.sh` 后只需重新运行脚本，Capacitor 会同步最新 `web-dist/`。

## 签名

脚本产出的是未签名 APK。发布前使用 `jarsigner` / `apksigner` 或 Android Studio 生成正式签名包。
