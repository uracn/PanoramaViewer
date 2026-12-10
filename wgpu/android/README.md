# Android 构建

依赖 Android SDK、NDK 27、JDK 21、`cargo-ndk`、Gradle wrapper。

本机默认路径：

- SDK：`C:/Program Files (x86)/Android/android-sdk`
- JDK：`C:/Program Files (x86)/Android/openjdk/jdk-21.0.8`
- NDK：`C:/Program Files (x86)/Android/android-sdk/ndk/27.0.12077973`

这些路径写入 `local.properties`，该文件不提交。

## 构建 Release APK

```bash
cd wgpu
bash scripts/build-android.sh
```

产物：

```text
wgpu/release/wgpu-panorama-release.apk
```

Gradle 输出目录：

```text
wgpu/android/app/build/outputs/apk/release/app-release.apk
```

## 签名

新生成的 keystore 位于：

```text
wgpu/android/keystore/release.keystore
```

- alias：`wgpu`
- storePassword：`wgpu2026`
- keyPassword：`wgpu2026`

keystore 与 `local.properties` 均已在 `.gitignore` 中忽略，不会提交到仓库。请自行备份并保管；丢失后将无法用同一签名更新已安装应用。

## 桥接说明

Kotlin `MainActivity` 使用 `SurfaceView`，通过 JNI 把 `Surface` 生命周期传给 Rust：

- `nativeSurfaceCreated`：从 `Surface` 获取 `ANativeWindow`，创建 wgpu surface 与渲染器。
- `nativeSurfaceChanged`：调整渲染尺寸。
- `nativeSurfaceDestroyed`：释放渲染器与原生窗口。
- `nativeRenderFrame`：由 `Choreographer` 每帧调用，静止时跳过绘制。
- `nativeLoadPath`：解码本地图片并上传 RGBA8 纹理。
- `nativeDrag` / `nativeZoom` / `nativeReset`：处理触摸手势。
