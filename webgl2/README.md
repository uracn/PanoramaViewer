# WebGL2

GPU 加速的等距柱状（equirectangular 2:1）全景浏览器。本目录是父仓库的 WebGL2 GPU 实现，与 `rust/`、`c/`、`assembly/` 三种 CPU 实现以及 `js/` 纯前端实现并列，使用 MIT 许可证。

## 状态

- 渲染：WebGL2 fragment shader，球面采样完全在 GPU 完成
- 解码：浏览器原生 `fetch` + `createImageBitmap`
- 语言：Rust + wasm-bindgen + web-sys
- 许可：MIT，见 `LICENSE`

## 快速开始

```bash
cd webgl2
bash scripts/build-web.sh
python -m http.server 8080
```

打开：

```text
http://localhost:8080/web-dist/index.html?pano=<图片URL>
```

## 操作

- 鼠标拖拽：旋转
- 滚轮：缩放
- 方向键：旋转
- `+` / `-`：缩放
- 空格：自动旋转
- `R`：重置

## 目录

```text
webgl2/
├── src/            Rust 核心：解码、WebGL2 渲染、交互状态
├── web/            页面外壳与 PWA 文件
├── docs/           架构与 Android 构建说明
├── scripts/        Web、桌面、Android 构建脚本
└── LICENSE         MIT 许可证
```

## 构建产物

`web-dist/` 由 `scripts/build-web.sh` 生成，不入库：

- `index.html`
- `app.js`
- `webgl2.js`
- `webgl2_bg.wasm`
- `style.css`
- `manifest.webmanifest`
- `sw.js`

桌面与 Android 构建：

```bash
bash scripts/build-desktop.sh
bash scripts/build-android.sh
```

## 与父仓库的关系

父仓库中的 `rust/`、`c/`、`assembly/` 使用 CPU 逐像素 raytrace，用于对比体积、加载速度与渲染性能。`js/` 是原生 JS + WebGL2 纯前端实现。本目录 `webgl2/` 使用 Rust + WebGL2，不是 CPU 实现的替代品，而是同一全景查看器项目的 GPU 技术栈实现。
