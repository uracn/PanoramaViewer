# 架构说明

三种实现共享同一套渲染思路，但运行时边界不同。

## 公共管线

1. 解码等距柱状图到 RGBA/RGBE 像素缓冲
2. 对输出画布的每个像素计算球面射线方向
3. 将方向换算为经纬度 UV，纹理采样
4. 色调映射（HDR/EXR）后写入帧缓冲
5. 通过 Canvas 2D `putImageData` 呈现

Web 端均使用 `requestAnimationFrame` 驱动逐帧渲染，且完全在 CPU 上计算。

## 实现差异

| 方面 | Rust | C | 汇编 |
|---|---|---|---|
| 图像解码 | Rust `image` crate | `stb_image` + `tinyexr` + `miniz` | JS 壳调用 `createImageBitmap`，HDR 用 JS 解码 |
| 球面数学 | Rust 代码编译到 wasm | C 代码编译到 wasm | 手写 WAT，三角函数导入 JS |
| 采样 | 双线性 | 双线性 | 最近邻 |
| HDR 色调映射 | 自动曝光 + ACES | 自动曝光 + ACES | 简化 JS 处理 |
| EXR | 支持 | 支持 | 不支持 |
| 触摸 / 双指缩放 | 支持 | 未实现 | 未实现 |
| 桌面后端 | winit + softbuffer | Win32 GDI，其他平台为占位 | Win64 GDI，仅程序化测试图 |
| 运行时体积 | ~573 KB | ~230 KB | ~8 KB |

## 性能取舍

汇编版把渲染核心压到 586 B，但每个像素的三角函数都要跨 wasm/JS 边界调用，分辨率升高后开销明显。C 版渲染核心与 Rust 版同级（基准中约 106 vs 107 ms/MP），帧缓冲直接输出 RGBA byte buffer，Web 端用零拷贝 `Uint8ClampedArray` 视图交给 `ImageData`，省去了逐像素重排；HDR/EXR 的 alpha 通道按实际通道数取 stride。体积约为 Rust 的四成，是功能、性能与体积之间较均衡的选择。

详细基准数据见根目录 `README.md` 与 `benchmarks/`。
