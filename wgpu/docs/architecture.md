# 架构说明 · wgpu

本目录是父仓库的 Rust + wgpu GPU 全景实现。设计目标是“一份 Rust 核心，多端薄壳发布”：桌面、Android、iOS 与 Web 共享状态、解码、色调映射和渲染代码，各平台只处理窗口/Activity、文件选择、生命周期和输入事件。

## 渲染管线

```mermaid
flowchart LR
  A[本地文件 / URL] --> B[Decode + Tonemap]
  B --> C[RGBA8 Texture]
  D[ViewerState] --> E[Uniform Buffer]
  C --> F[wgpu RenderPipeline]
  E --> F
  F --> G[Native Surface / WebGPU Canvas]
```

- 全屏三角形覆盖裁剪空间。
- WGSL fragment shader 按 yaw/pitch/fov/aspect 计算球面方向并采样 2:1 等距柱状纹理。
- 经度方向 `REPEAT`，纬度方向 `CLAMP_TO_EDGE`，采样使用 `LINEAR`。
- HDR/EXR 在加载阶段一次性 CPU 色调映射为 RGBA8，避免浮点纹理兼容性问题。
- 脏标记控制绘制；静止时不提交命令。

## 平台矩阵

| 平台 | 窗口/画布 | 文件选择 | 输入 | GPU 后端 |
|---|---|---|---|---|
| Windows/Linux/macOS | `winit` | `rfd` 系统对话框 | 鼠标/键盘/拖放 | Vulkan/DX12/Metal/GL |
| Android | `SurfaceView` + JNI + `ANativeWindow` | `ACTION_OPEN_DOCUMENT` | 单指拖动/双指缩放 | Vulkan/GLES |
| iOS | `UIViewController` + C ABI | `UIDocumentPicker` | Pan/Pinch 手势 | Metal |
| Web | `HtmlCanvasElement` | `input[type=file]` / fetch | Pointer Events | WebGPU |

## 模块职责

| 模块 | 职责 |
|---|---|
| `core/state.rs` | FOV、yaw/pitch、自动旋转与脏标记 |
| `core/decode.rs` | 格式识别与统一 RGBA8 输出 |
| `core/tonemap.rs` | 自动曝光、ACES、sRGB |
| `renderer/wgpu.rs` | device/queue/surface/pipeline/texture/uniform |
| `renderer/shader.wgsl` | 球面采样 shader |
| `platform/desktop.rs` | 桌面窗口与系统交互 |
| `platform/android.rs` | JNI 桥接、`ANativeWindow` surface 与 `Choreographer` 帧回调 |
| `platform/ios.rs` | C ABI 桥接 |
| `platform/web.rs` | wasm-bindgen 暴露给 JS 的接口 |

## 与仓库其他实现的关系

- `rust/`：CPU raytrace，体积与画质基准。
- `webgl2/`：Rust + WebGL2 GPU 实现，多端构建但 Web 端不是 WebGPU。
- `js/`：纯前端 WebGL2 实现，无 Rust。
- `wgpu/`：Rust + wgpu，一份核心覆盖桌面/移动/WebGPU，是本项目的新 GPU 技术栈路线。
