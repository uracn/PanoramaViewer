# 架构说明 · WebGL2

本目录是父仓库全景查看器的 WebGL2 GPU 实现 `webgl2/`，使用 MIT 许可证。与 `rust/`、`c/`、`assembly/` 三种 CPU 实现以及 `js/` 原生 JS 实现不同，本项目使用 Rust 管理 WebGL2 资源、纹理上传与交互状态，每帧球面采样交给 GPU。

## 渲染管线

```mermaid
flowchart LR
  A[图片 URL / 本地文件] --> B[fetch + createImageBitmap]
  B --> C[Rust: ImageBitmap 上传为 WebGL 纹理]
  C --> D[WebGL2 Fragment Shader: 球面 -> 经纬度 UV]
  D --> E[Canvas 默认帧缓冲]
  F[鼠标/键盘/滚轮] --> G[Rust: yaw/pitch/fov 状态]
  G --> H[每帧更新 uniform]
  H --> D
```

## 模块划分

| 模块 | 职责 |
|---|---|
| `src/decode.rs` | 使用浏览器原生 `fetch` / `createImageBitmap` 解码 JPG/PNG/WebP |
| `src/renderer.rs` | 编译 GLSL ES 3.00 shader、管理 WebGL2 资源、上传纹理、绘制全屏三角形 |
| `src/state.rs` | 视角状态、拖拽/缩放/自动旋转、FOV 限制 |
| `src/lib.rs` | wasm-bindgen 入口、事件绑定、`requestAnimationFrame` 循环 |
| `src/desktop.rs` | Windows WebView2 宿主与本地静态服务器 |
| `web/` | 页面外壳、PWA manifest 与 Service Worker |

## 关键设计

- **全屏三角形**：用一个覆盖裁剪空间的大三角形代替两个三角形，减少顶点与光栅化接缝。
- **纹理环绕**：经度方向 `REPEAT`，纬度方向 `CLAMP_TO_EDGE`，采样使用 `LINEAR`。
- **脏标记**：静止帧不提交绘制命令；自动旋转或输入变化时每帧更新 uniform。
- **FOV**：默认 70°，范围 12°–140°。140° 是拉远上限，兼顾拉远感与边缘畸变。
- **无每帧像素拷贝**：像素只从 `ImageBitmap` 上传到纹理一次，之后完全留在 GPU 侧。

## 与父仓库实现的关系

| 路径 | 定位 |
|---|---|
| `../rust/` | Rust CPU raytrace 实现，开源参考 |
| `../c/` | C CPU raytrace 实现，体积与性能对照 |
| `../assembly/` | 手写 WAT 实现，体积下限参考 |
| `../webgl2/`（本目录） | Rust + WebGL2 GPU 实现，Web/PWA/桌面/Android 多端构建 |

## 后续路线

1. HDR/EXR：Rust 侧一次性色调映射为 RGBA8 后上传纹理
2. 多级瓦片：按视野加载不同分辨率纹理，降低显存与首屏带宽
3. WebGPU 后端：在支持设备上替换 WebGL2
4. Worker 解码：把文件读取与格式探测移入 Worker，主线程只接收 `ImageBitmap`
