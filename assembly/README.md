# 汇编实现

体积下限实现：手写 WAT 渲染核心（586 B）加约 7 KB 的 JS 壳。它用于验证“不用 libc / Rust std / C++ 运行时时，全景查看功能可以压到多小”，不是功能完整版本。

## 特性

- 手写 WAT 逐像素球面采样，三角函数通过 JS 导入
- 最近邻纹理采样
- JPG / PNG 由浏览器 `createImageBitmap` 解码；HDR 使用 JS 内的最小 Radiance 解码器
- 鼠标拖拽、滚轮缩放、键盘旋转与重置
- URL 查询参数 `?pano=`、`?url=`、`?glb=`

## 未实现

- EXR 解码
- 触摸与双指缩放
- 双线性采样
- 完整桌面图像解码（Win64 版本使用程序化测试图）

## 构建

```bash
make wasm
make win
make pack
make size
make clean
```

依赖 Binaryen、Zig 与可选 UPX，见 `../docs/build.md`。Web 产物为 `web/pano.wasm`，由 `web/index.html` 与 `web/shell.js` 加载。
