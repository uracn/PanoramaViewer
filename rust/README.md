# Rust 实现

基于 `winit` + `softbuffer` 的跨平台全景浏览器。Web 端通过 `wasm-bindgen` 与 `web-sys` 操作 Canvas 2D，渲染核心与桌面端共享。

## 特性

- JPG / PNG / HDR / EXR 解码（HDR 使用专用解码器并做自动曝光）
- 双线性球面采样、ACES filmic 色调映射
- 桌面端逐行并行渲染，帧缓冲与窗口物理像素 1:1 对应
- 事件驱动重绘：静止时桌面端休眠、Web 端跳过全屏射线追踪，CPU 占用接近 0；只有拖拽/缩放/曝光/自动旋转/尺寸变化才重绘
- Web 端支持文件选择、拖放、键盘与滚轮

## 构建

```bash
cargo build --release
bash scripts/build-web.sh
bash scripts/build-release.sh
bash scripts/build-release.sh --no-upx
```

产物：

- 桌面：`release/panorama-viewer-win64.exe`
- Web：`web-dist/index.html`、`panorama_viewer.js`、`panorama_viewer_bg.wasm`

工具链要求见 `../docs/build.md`。

## Web 使用

将 `web-dist/` 放到静态 HTTP 服务器下，用 `?pano=`、`?url=` 或 `?glb=` 传入图片地址。远程地址需要允许跨域读取。
