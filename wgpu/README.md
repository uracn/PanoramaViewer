# wgpu

Rust + wgpu 的跨平台 GPU 全景浏览器。共享一套 Rust 核心（视角状态、解码、色调映射、wgpu 渲染与 WGSL shader），分别构建桌面原生程序、Android/iOS 原生 App 和 WebGPU PWA。

## 架构

- `src/core/`：视角状态、JPG/PNG/WebP/HDR/EXR 解码、自动曝光 + ACES + sRGB 色调映射。
- `src/renderer/`：wgpu 设备、全屏三角形管线、纹理上传与球面采样 shader。
- `src/platform/desktop.rs`：winit 窗口、键鼠、拖放、系统文件对话框与全屏。
- `src/platform/android.rs` / `ios.rs`：JNI / C ABI 桥接与手势入口。
- `src/platform/web.rs`：wasm-bindgen 入口，供 `web/app.js` 调用。

原生端使用平台系统控件；Web 端使用独立的 HTML/CSS 覆盖层。全景渲染和交互逻辑只写一次。

## 支持格式

- JPG / PNG / WebP：原生端由 `image` crate 解码，Web 端由浏览器 `createImageBitmap` 解码后传入 wasm。
- HDR：Radiance RGBE，自动曝光 + ACES filmic + sRGB。
- EXR：`image` crate 的 EXR 解码，浮点图像走同一套色调映射。

静止时通过脏标记跳过绘制，交互或自动旋转时才提交 GPU 命令。

## 构建

```bash
bash scripts/build-desktop.sh
bash scripts/build-web.sh
bash scripts/build-android.sh
bash scripts/build-ios.sh
```

产物：

- 桌面：`wgpu/release/wgpu-panorama(.exe)`
- Web：`wgpu/web/`（含 `wgpu_panorama.js` 与 `wgpu_panorama_bg.wasm`）
- Android：`wgpu/android/app/src/main/jniLibs/` 下的 `.so`，再由 Gradle 打 APK
- iOS：`target/aarch64-apple-ios/release/libwgpu_panorama.a`，再由 Xcode 链接

Web 本地预览：

```bash
cd wgpu
python -m http.server 8080
```

打开 `http://localhost:8080/web/index.html?pano=<图片URL>`。

## 博客嵌入

把整个 `web/` 目录放到博客静态资源目录，例如 `static/wgpu/`，全景图放同目录。文章中使用：

```html
<iframe
  src="/wgpu/embed.html?pano=%2Fwgpu%2Fscene.jpg"
  style="width:100%; aspect-ratio:16/9; border:0;"
  loading="lazy"
  allow="fullscreen"
  allowfullscreen
  title="全景浏览"></iframe>
```

- Web 端仅支持 WebGPU；浏览器不支持时显示可见降级提示，不回退 WebGL2。
- 远程图片需要同源或开启 CORS。
- 可用 `?pano=`、`?url=`、`?glb=` 传入地址，仅允许 `http`、`https`、`blob`、`data`。

## 操作

- 鼠标 / 单指拖动：旋转
- 滚轮 / 双指捏合：缩放
- 方向键：旋转
- `+` / `-`：缩放
- 空格：自动旋转
- `R`：重置
- `F`：桌面全屏

## 已知限制

- Android Release APK 已在本机 Windows + Android SDK/NDK 环境中构建并用 `apksigner` 验证签名；仍建议在真机上确认 GPU 后端与触摸体验。
- iOS 工程提供 Swift 与 C ABI 桥接，但 IPA 构建仍需要 macOS + Xcode，未在 Windows 上验证。
- WebGPU 浏览器兼容性窄于 WebGL2；不支持时不会自动降级到 WebGL2。
- Web 页的 PWA Service Worker 缓存版本为 `wgpu-v1`。

## Android 产物

```text
wgpu/release/wgpu-panorama-release.apk
```

签名 keystore 与密码说明见 `android/README.md`；keystore 和 `local.properties` 不提交到仓库。
