# 构建说明

除 `js/` 源码即静态站点外，所有构建产物都写入各实现目录下的 `web-dist/`、`web/` 或 `build/`，并已被 `.gitignore` 排除。仓库不分发第三方工具链二进制。

## 通用依赖

- Git、Python 3（用于本地静态服务器）
- 可选：`upx`（压缩 Windows 可执行文件）、`wasm-opt` / `wasm-strip`（压缩 wasm）、`esbuild`（压缩 JS 胶水）
- `js/` 版本只需要支持 ES modules 与 WebGL2 的现代浏览器，无需 Rust / Emscripten / npm 工具链

## JS（纯前端）

`js/` 是原生 JavaScript ES modules 项目，没有构建步骤：

```bash
python -m http.server 8080
```

打开 `http://localhost:8080/js/index.html?pano=<图片URL>` 即可。修改源码后刷新浏览器生效；PWA 的 `sw.js` 对 JS/CSS 采用网络优先策略，不会长期锁死旧代码。

## WebGL2

`webgl2/` 是 Rust + WebGL2 实现，Rust 负责解码、纹理上传和交互状态，球面采样在 GPU fragment shader 中完成。

依赖：

- Rust 稳定版（Windows 下使用 `stable-x86_64-pc-windows-msvc`）
- `wasm32-unknown-unknown` target
- `wasm-bindgen-cli`
- 桌面 exe：`wry` / `tao`，并需要 WebView2 Runtime
- Android APK：Node.js、Android SDK、JDK，Capacitor 由构建脚本安装

命令：

```bash
cd webgl2
bash scripts/build-web.sh        # Web/PWA 产物写入 webgl2/web-dist/
bash scripts/build-desktop.sh    # Windows exe + web-dist，写入 webgl2/release/
bash scripts/build-android.sh    # Capacitor 同步并构建 Android APK
```

本地预览：

```text
http://localhost:8080/webgl2/web-dist/index.html?pano=<图片URL>
```

`scripts/build-web.sh` 会查找 `wasm-opt`；找不到时保留 wasm-bindgen 输出。桌面构建脚本会先构建 `web-dist/`，再生成 `webgl2.exe`。Android 构建脚本会自动探测常见 Visual Studio 安装的 Android SDK / JDK，并用 `scripts/patch-android.sh` 适配本机已安装的平台与 build-tools 版本。

## Rust

依赖：

- Rust 稳定版或 nightly（nightly 会自动启用 `build-std`）
- `wasm32-unknown-unknown` target
- `wasm-bindgen-cli`

命令：

```bash
cd rust
cargo build --release            # 桌面端
bash scripts/build-web.sh        # Web 产物写入 rust/web-dist/
bash scripts/build-release.sh    # 桌面端 + UPX（可选）
bash scripts/build-release.sh --no-upx
```

`build-web.sh` 会优先使用 PATH 中的 `wasm-opt`；找不到时保留 wasm-bindgen 原始输出。极致压缩要点：
- 脚本通过 `RUSTFLAGS` 传入 `-Zunstable-options -Cpanic=immediate-abort`（仅 nightly，不影响 stable 桌面构建），从 std 中移除 panic 格式化代码，raw wasm 约省 88 KB。
- `wasm-opt` 跑两轮 `-Oz --strip-debug --strip-producers`，带完整 feature flags（`--enable-bulk-memory-opt` 等）。新版 Binaryen（>=129）需要这些 flag 才能通过 `memory.fill` 校验；旧版 117 不认识 `--enable-bulk-memory-opt`，脚本会自动回退到兼容 flag 组合。实测 Binaryen 129/132 单轮 492,903 B、二次 492,630 B，比 117 的 495,485 B 更优。
- 建议使用 Binaryen 129+：`npm install binaryen@132`，然后 `WASM_OPT="node <node_modules>/binaryen/bin/wasm-opt" bash scripts/build-web.sh`。

最终 wasm 约 493 KB（gzip 约 224 KB）。

## C

依赖：

- C/C++ 编译器（`cc`、`c++`）
- Windows 交叉编译器 `x86_64-w64-mingw32-gcc`，或 `zig`
- Emscripten（`em++`）
- 可选：`wasm-opt`、`upx`、`esbuild`

命令：

```bash
cd c
make win           # MinGW 交叉编译 Windows 可执行文件
make win-zig       # 使用 zig 编译 Windows 可执行文件
make pack-win      # 使用 UPX 压缩
make web           # Emscripten + LTO 构建，产物写入 c/web/
make web-opt       # 额外执行 wasm-opt 压缩 + esbuild 压缩 JS 胶水
make size
make clean
```

`make web` 使用 `-flto -Oz`，`make web-opt` 再叠加 `wasm-opt -Oz` 与 esbuild minify。实测 wasm 约 211 KB、JS 胶水约 15 KB、Web 合计约 230 KB（gzip 约 99 KB）。

可通过环境变量覆盖工具位置，例如 `make ZIG=/path/to/zig`。在没有全局 Emscripten 的 Windows 上，可复用 .NET SDK 自带的工具链：设置 `EM_CONFIG` 指向自定义配置（`LLVM_ROOT` 指向 `tools/bin`、`BINARYEN_ROOT` 指向 `tools`、并设 `CACHE` 到可写目录），再用 `python <emscripten>/em++.py --em-config <config>` 代替 `em++`。

## 汇编

依赖：

- Binaryen（`wasm-as`、`wasm-opt`）
- `zig`（用于 Win64 汇编链接）
- 可选：`upx`

命令：

```bash
cd assembly
make wasm          # WAT -> assembly/web/pano.wasm
make win           # Win64 汇编可执行文件
make pack          # UPX 压缩
make size
make clean
```

## wgpu

`wgpu/` 是 Rust + wgpu 的多端实现：桌面原生、Android/iOS 原生与 WebGPU PWA 共用同一套核心。

依赖：

- Rust 稳定版与 `wasm32-unknown-unknown` target
- `wasm-bindgen-cli`（Web 构建）
- 桌面：`winit` / `rfd`，无需 WebView2
- Android：Android SDK/NDK、JDK、`cargo-ndk`、Gradle
- iOS：macOS、Xcode、iOS SDK、`aarch64-apple-ios` target

命令：

```bash
cd wgpu
bash scripts/build-desktop.sh    # 桌面原生程序写入 wgpu/release/
bash scripts/build-web.sh        # wasm + wasm-bindgen 产物写入 wgpu/web/
bash scripts/build-android.sh    # cargo-ndk + Gradle 构建 Android APK
bash scripts/build-ios.sh        # Rust 静态库，需再用 Xcode 链接
```

Web 本地预览：

```text
http://localhost:8080/wgpu/web/index.html?pano=<图片URL>
```

Android Release APK 已在本机 Windows + Android SDK/NDK/JDK 21 环境中构建成功，并使用 `apksigner` 验证 v2 签名；产物为 `wgpu/release/wgpu-panorama-release.apk`。iOS 仍需 macOS + Xcode 构建。本机默认 SDK/JDK 路径写入 `wgpu/android/local.properties`，keystore 与该文件均不提交。

## 本地预览

在仓库根目录启动静态服务器：

```bash
python -m http.server 8080
```

然后打开对应实现的 `index.html`，并通过 `?pano=`、`?url=` 或 `?glb=` 传入图片地址。JS 版地址为 `http://localhost:8080/js/index.html?pano=<图片URL>`。远程图片需要允许跨域读取。
