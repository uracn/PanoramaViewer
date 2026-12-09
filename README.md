# Panorama Viewer

纯 CPU 渲染的等距柱状（equirectangular 2:1）全景浏览器。仓库同时提供 Rust、C、手写汇编三种 WebAssembly 实现，用于对比体积、加载速度和逐像素渲染性能。

每个屏幕像素投射一条射线到球面，换算成经纬度纹理坐标后做采样；HDR/EXR 走自动曝光与 ACES filmic 色调映射。渲染结果为 Canvas 2D `putImageData`，不依赖 GPU 后端。

## 三种实现

| 目录 | 技术 | 定位 |
|---|---|---|
| `rust/` | Rust + `wasm-bindgen` + `web-sys` | 功能完整、跨平台桌面端可运行 |
| `c/` | C + Emscripten | 体积与性能均衡，支持 JPG/PNG/HDR/EXR |
| `assembly/` | 手写 WAT + 约 7 KB JS 壳 | 体积下限参考，功能精简 |

仓库只保留本项目源码、必要的第三方图像解码库和构建脚本；不包含任何站点体积对比脚本、部署产物或旧仓库历史。

## 功能

- 鼠标拖拽旋转、滚轮缩放、方向键旋转、重置
- URL 查询参数 `?pano=`、`?url=`、`?glb=` 加载远程全景图
- JPG/PNG：浏览器端解码；HDR：内建 Radiance RGBE 解码；EXR：Rust/C 版支持
- 自动曝光与 ACES 色调映射（Rust/C 版）
- 纯 CPU 逐像素采样，Canvas 2D 呈现

## 目录结构

```text
.
├── rust/           Rust 实现、Cargo 工程、Web 壳与构建脚本
├── c/              C 实现、内置第三方解码库、Web 壳与 Makefile
├── assembly/       WAT 渲染核心、Win64 汇编入口、Web 壳
├── benchmarks/     统一测试图与可复跑的浏览器基准脚本
├── docs/           架构与构建说明
└── THIRD_PARTY_NOTICES.md
```

## 快速开始

每个实现都从源码构建，产物写入各自的 `web-dist/` 或 `web/` 目录（已加入 `.gitignore`）。用任意静态 HTTP 服务器托管仓库根目录即可打开：

```bash
python -m http.server 8080
```

然后在浏览器打开对应页面，例如：

```text
http://localhost:8080/rust/web-dist/index.html?pano=<图片URL>
http://localhost:8080/c/web/index.html?pano=<图片URL>
http://localhost:8080/assembly/web/index.html?pano=<图片URL>
```

构建命令：

```bash
cd rust && bash scripts/build-web.sh
cd ../c && make web
cd ../assembly && make wasm
```

桌面端构建：

```bash
cd rust && cargo build --release
cd ../c && make win
cd ../assembly && make win
```

工具链要求见 `docs/build.md`。

## 体积与性能

原始文件体积（构建产物不入库）：

| 实现 | wasm | JS 胶水/壳 | Web 合计 |
|---|---:|---:|---:|
| Rust | 492,630 B | 15,263 B | ~496 KB |
| C | 210,975 B | 19,438 B | ~230 KB |
| 汇编 | 586 B | ~7,000 B | ~8 KB |

Rust 版数据为 nightly + `panic=immediate-abort`（经 `RUSTFLAGS` 传入，不影响 stable 桌面构建）+ Binaryen 132 两轮 `wasm-opt -Oz`（含完整 feature flags）实测：raw wasm 1,374,029 B → bindgen 614,876 B → 单轮 492,903 B → 二次 492,630 B（gzip 223,674 B）。Web 端采用离屏 canvas 双缓冲，`putImageData` 后一次 `drawImage` 原子 blit 到可见画布，消除旋转时的撕裂。

C 版数据为 Emscripten 3.1.56 + LTO + `wasm-opt -Oz` 实测：wasm 210,975 B、JS 胶水 15,389 B、壳 3,529 B、index 520 B，原始合计 230,413 B，gzip 合计约 99 KB。渲染帧缓冲为 RGBA byte buffer，Web 端通过 `Uint8ClampedArray` 零拷贝视图交给 `ImageData`；HDR/EXR 的 alpha 通道按实际通道数（3 或 4）取 stride。

三个实现都只在视图变化时重绘（Web 用脏标记跳过 `requestAnimationFrame` 里的全屏采样，桌面用 `ControlFlow::Wait` + 按需 `request_redraw`），静止时 CPU 占用接近 0，只有按住空格自动旋转才会持续渲染。

性能基准：Edge headless，同一张 4096×2048 JPEG，devicePixelRatio=1，交错运行 4 轮，取每轮 p50 的中位数。数值为每帧渲染耗时（含 `putImageData`），越小越好：

| 实现 | 1280×800 | 1600×1000 |
|---|---:|---:|
| C | 59.0 ms | 166.7 ms |
| Rust | 61.8 ms | 185.1 ms |
| 汇编 | 62.0 ms | 298.3 ms |

复跑方式见 `benchmarks/`。

## 许可证

本项目使用 MIT 许可证，见 `LICENSE`。内置第三方库及其许可信息见 `THIRD_PARTY_NOTICES.md`。
