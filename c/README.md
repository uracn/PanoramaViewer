# C 实现

用 C / Emscripten 实现的紧凑版全景浏览器。渲染核心为 `src/core.c`，图像解码使用 `third_party/` 内的 stb_image、tinyexr 与 miniz。

## 特性

- JPG / PNG / HDR / EXR
- 双线性球面采样、自动曝光、ACES 色调映射
- Web 端支持文件选择、拖放、URL 参数、键盘与滚轮
- 渲染帧缓冲直接输出 RGBA byte buffer，Web 用零拷贝 `Uint8ClampedArray` 视图交给 `ImageData`，Win32 GDI 端做 RGBA→BGRA 转换
- HDR/EXR 的 alpha 通道按实际通道数（3 或 4）取 stride，避免 3 通道数据错位
- Win32 GDI 桌面后端；X11 / Cocoa / Android / iOS 目前为占位实现

## 构建

```bash
make win           # 或 make win-zig
make pack-win
make web
make web-opt
make size
make clean
```

产物写入 `build/` 和 `web/`，工具位置可用 `WINCC`、`ZIG`、`UPX`、`EMPP`、`WASM_OPT` 环境变量覆盖。详细依赖见 `../docs/build.md`。

## Web 使用

将 `web/` 放到静态 HTTP 服务器下，用 `?pano=`、`?url=` 或 `?glb=` 传入图片地址。远程地址需要允许跨域读取。
