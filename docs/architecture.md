# 架构说明

仓库提供五种全景浏览器实现：`rust/`、`c/`、`assembly/` 三种 CPU WebAssembly 实现，`webgl2/` Rust + WebGL2 实现，以及 `js/` 原生 JavaScript + WebGL2 实现。前三种实现共享 CPU 逐像素采样思路；`webgl2/` 与 `js/` 都把球面采样交给 WebGL2 fragment shader。

## 公共管线（CPU 实现）

1. 解码等距柱状图到 RGBA/RGBE 像素缓冲
2. 对输出画布的每个像素计算球面射线方向
3. 将方向换算为经纬度 UV，纹理采样
4. 色调映射（HDR/EXR）后写入帧缓冲
5. 通过 Canvas 2D `putImageData` 呈现

CPU 实现的 Web 端均使用 `requestAnimationFrame` 驱动逐帧渲染，且完全在 CPU 上计算。`webgl2/` 与 `js/` 不走这条 CPU 管线：全景图上传为 GPU 纹理后，每帧只更新相机 uniform 并绘制一次全屏三角形。

## 实现差异

| 方面 | Rust | C | 汇编 | WebGL2 | JS | wgpu |
|---|---|---|---|---|---|---|
| 图像解码 | Rust `image` crate | `stb_image` + `tinyexr` + `miniz` | JS 壳调用 `createImageBitmap`，HDR 用 JS 解码 | 浏览器 `fetch` + `createImageBitmap` | LDR 用 `createImageBitmap`；HDR/EXR 用 JS 解码，Worker 中执行 | Rust `image` crate；Web LDR 走浏览器解码 |
| 球面数学 | Rust 代码编译到 wasm | C 代码编译到 wasm | 手写 WAT，三角函数导入 JS | GLSL ES 3.00 fragment shader | GLSL ES 3.00 fragment shader | WGSL fragment shader |
| 采样 | 双线性 | 双线性 | 最近邻 | GPU 纹理采样，`LINEAR` | GPU 纹理采样，`LINEAR` | GPU 纹理采样，`LINEAR` |
| HDR 色调映射 | 自动曝光 + ACES | 自动曝光 + ACES | 简化 JS 处理 | 未实现，见 `webgl2/docs/architecture.md` 路线 | 自动曝光 + ACES，CPU 预映射为 RGBA8 | 自动曝光 + ACES，CPU 预映射为 RGBA8 |
| EXR | 支持 | 支持 | 不支持 | 未实现 | 仅未压缩扫描线 HALF/FLOAT | 支持 |
| 触摸 / 双指缩放 | 支持 | 未实现 | 未实现 | 未实现 | 支持（Pointer Events） | 支持（原生手势 + Web Pointer Events） |
| 桌面后端 | winit + softbuffer | Win32 GDI，其他平台为占位 | Win64 GDI，仅程序化测试图 | Rust WebView2 宿主 + 本地静态服务器 | 无，仅浏览器 / PWA | winit + wgpu 原生窗口 |
| 运行时体积 | ~573 KB | ~230 KB | ~8 KB | 见 `webgl2/README.md` | 源码即静态站点，新增解码模块合计约十余 KB | 见 `wgpu/README.md`，wasm 体积随 WebGPU 依赖变化 |

## 性能取舍

汇编版把渲染核心压到 586 B，但每个像素的三角函数都要跨 wasm/JS 边界调用，分辨率升高后开销明显。C 版渲染核心与 Rust 版同级（基准中约 106 vs 107 ms/MP），帧缓冲直接输出 RGBA byte buffer，Web 端用零拷贝 `Uint8ClampedArray` 视图交给 `ImageData`，省去了逐像素重排；HDR/EXR 的 alpha 通道按实际通道数取 stride。体积约为 Rust 的四成，是功能、性能与体积之间较均衡的选择。

`webgl2/`、`js/` 与 `wgpu/` 不参与逐像素 CPU 基准：它们把整张全景图上传为 GPU 纹理，每帧只更新相机 uniform 并绘制一次全屏三角形。`js/` 直接用原生 JS 模块承担 WebGL2 资源管理与事件绑定，去掉 wasm 胶水，源码即静态站点。博客场景可使用 `js/embed.html`：它复用同一套模块，隐藏工具栏、提供全屏按钮与覆盖层提示；HDR/EXR 解码在加载阶段由 module Worker 完成，转换为 RGBA8 后再上传纹理，渲染阶段仍只做一次 GPU 绘制。`wgpu/` 把同一套 Rust 核心编译到桌面、Android/iOS 与 wasm，各平台只保留窗口、文件选择和输入适配；Web 端仅使用 WebGPU，不支持时显示降级提示。

详细基准数据见根目录 `README.md` 与 `benchmarks/`。
