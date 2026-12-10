# Panorama Viewer

等距柱状（equirectangular 2:1）全景浏览器。仓库提供六种实现：`rust/`、`c/`、`assembly/` 三种 CPU WebAssembly 实现，`webgl2/` Rust + WebGL2 实现，`js/` 原生 JavaScript 纯前端实现，以及 `wgpu/` Rust + wgpu 多端 GPU 实现，用于对比体积、加载速度、逐像素渲染性能和 GPU 加速路线。

前三种 CPU 实现把每个屏幕像素投射一条射线到球面，换算成经纬度纹理坐标后做采样；HDR/EXR 走自动曝光与 ACES filmic 色调映射。渲染结果为 Canvas 2D `putImageData`，不依赖 GPU 后端。`webgl2/` 与 `js/` 都把球面采样交给 WebGL2 fragment shader，像素处理在 GPU 完成；`js/` 没有 wasm 层，源码即静态站点，并提供博客嵌入页、触摸手势与加载阶段的 HDR/EXR 解码。`wgpu/` 用一份 Rust 核心覆盖桌面原生、Android/iOS 原生与 WebGPU PWA，是本项目的新 GPU 技术栈路线。

## 六种实现

| 目录 | 技术 | 定位 |
|---|---|---|
| `rust/` | Rust + `wasm-bindgen` + `web-sys` | 功能完整、跨平台桌面端可运行 |
| `c/` | C + Emscripten | 体积与性能均衡，支持 JPG/PNG/HDR/EXR |
| `assembly/` | 手写 WAT + 约 7 KB JS 壳 | 体积下限参考，功能精简 |
| `webgl2/` | Rust + WebGL2 | GPU 球面采样，Web/PWA/桌面/Android 多端构建 |
| `js/` | 原生 JS ES modules + WebGL2 | 纯前端、无依赖、无构建步骤，源码即静态站点；支持触摸、HDR 与受限 EXR |
| `wgpu/` | Rust + wgpu + WGSL | 一份核心多端发布：桌面原生、Android/iOS 原生、WebGPU PWA |

仓库只保留本项目源码、必要的第三方图像解码库和构建脚本；不包含任何站点体积对比脚本、部署产物或旧仓库历史。

## 功能

- 鼠标拖拽 / 单指拖动旋转、滚轮 / 双指捏合缩放、方向键旋转、重置
- URL 查询参数 `?pano=`、`?url=`、`?glb=` 加载远程全景图
- JPG/PNG/WebP：浏览器端解码；HDR：Radiance RGBE 解码（Rust/C/JS/wgpu 版）；EXR：Rust/C/wgpu 版完整支持，JS 版支持未压缩扫描线 HALF/FLOAT
- 自动曝光与 ACES 色调映射（Rust/C/JS/wgpu 版）
- `js/embed.html` 与 `wgpu/web/embed.html` 提供博客 iframe 嵌入页，含全屏按钮与加载/错误提示
- `wgpu/` 用共享 Rust 核心发布桌面原生、Android/iOS 原生与 WebGPU PWA
- CPU 实现：逐像素采样，Canvas 2D 呈现；`webgl2/` / `js/` / `wgpu/`：fragment shader 采样

## 目录结构

```text
.
├── rust/           Rust 实现、Cargo 工程、Web 壳与构建脚本
├── c/              C 实现、内置第三方解码库、Web 壳与 Makefile
├── assembly/       WAT 渲染核心、Win64 汇编入口、Web 壳
├── webgl2/         Rust + WebGL2 实现、PWA/桌面/Android 构建
├── js/             原生 JS + WebGL2 实现、源码即静态站点
├── wgpu/           Rust + wgpu 实现、多端原生/WebGPU 工程与构建脚本
├── benchmarks/     统一测试图与可复跑的浏览器基准脚本
├── docs/           架构与构建说明
└── THIRD_PARTY_NOTICES.md
```

## 快速开始

除 `js/` 源码即静态站点外，其余实现都从源码构建，产物写入各自的 `web-dist/` 或 `web/` 目录（已加入 `.gitignore`）。用任意静态 HTTP 服务器托管仓库根目录即可打开：

```bash
python -m http.server 8080
```

然后在浏览器打开对应页面，例如：

```text
http://localhost:8080/rust/web-dist/index.html?pano=<图片URL>
http://localhost:8080/c/web/index.html?pano=<图片URL>
http://localhost:8080/assembly/web/index.html?pano=<图片URL>
http://localhost:8080/webgl2/web-dist/index.html?pano=<图片URL>
http://localhost:8080/js/index.html?pano=<图片URL>
http://localhost:8080/js/embed.html?pano=<图片URL>
http://localhost:8080/wgpu/web/index.html?pano=<图片URL>
http://localhost:8080/wgpu/web/embed.html?pano=<图片URL>
```

构建命令：

```bash
cd rust && bash scripts/build-web.sh
cd ../c && make web
cd ../assembly && make wasm
cd ../webgl2 && bash scripts/build-web.sh
cd ../wgpu && bash scripts/build-web.sh
# js/ 无需构建，直接静态托管
```

桌面端构建：

```bash
cd rust && cargo build --release
cd ../c && make win
cd ../assembly && make win
cd ../webgl2 && bash scripts/build-desktop.sh
# js/ 仅浏览器，无桌面端构建
```

工具链要求见 `docs/build.md`。

## 体积与性能

下表与基准只统计三种 CPU 实现；WebGL2 与 JS 实现的产物与体积分别见 `webgl2/README.md` 与 `js/README.md`。

原始文件体积（构建产物不入库）：

| 实现 | wasm | JS 胶水/壳 | Web 合计 |
|---|---:|---:|---:|
| Rust | 492,630 B | 15,263 B | ~496 KB |
| C | 210,975 B | 19,438 B | ~230 KB |
| 汇编 | 586 B | ~7,000 B | ~8 KB |

Rust 版数据为 nightly + `panic=immediate-abort`（经 `RUSTFLAGS` 传入，不影响 stable 桌面构建）+ Binaryen 132 两轮 `wasm-opt -Oz`（含完整 feature flags）实测：raw wasm 1,374,029 B → bindgen 614,876 B → 单轮 492,903 B → 二次 492,630 B（gzip 223,674 B）。Web 端采用离屏 canvas 双缓冲，`putImageData` 后一次 `drawImage` 原子 blit 到可见画布，消除旋转时的撕裂。

C 版数据为 Emscripten 3.1.56 + LTO + `wasm-opt -Oz` 实测：wasm 210,975 B、JS 胶水 15,389 B、壳 3,529 B、index 520 B，原始合计 230,413 B，gzip 合计约 99 KB。渲染帧缓冲为 RGBA byte buffer，Web 端通过 `Uint8ClampedArray` 零拷贝视图交给 `ImageData`；HDR/EXR 的 alpha 通道按实际通道数（3 或 4）取 stride。

三个 CPU 实现都只在视图变化时重绘（Web 用脏标记跳过 `requestAnimationFrame` 里的全屏采样，桌面用 `ControlFlow::Wait` + 按需 `request_redraw`），静止时 CPU 占用接近 0，只有按住空格自动旋转才会持续渲染。`webgl2/` 与 `js/` 同样使用脏标记，静止时不提交 GPU 绘制命令。

性能基准：Edge headless，同一张 4096×2048 JPEG，devicePixelRatio=1，交错运行 4 轮，取每轮 p50 的中位数。数值为每帧渲染耗时（含 `putImageData`），越小越好：

| 实现 | 1280×800 | 1600×1000 |
|---|---:|---:|
| C | 59.0 ms | 166.7 ms |
| Rust | 61.8 ms | 185.1 ms |
| 汇编 | 62.0 ms | 298.3 ms |

复跑方式见 `benchmarks/`。

## 许可证

本项目使用 MIT 许可证，见 `LICENSE`。内置第三方库及其许可信息见 `THIRD_PARTY_NOTICES.md`。
