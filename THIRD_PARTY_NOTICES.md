# Third-party notices

本项目 C 实现内置以下第三方源码。它们保留各自的许可声明，不属于本项目 MIT 许可证覆盖范围。

| 文件 | 用途 | 许可 |
|---|---|---|
| `c/third_party/stb_image.h` | JPG/PNG 解码 | Public domain（文件头声明） |
| `c/third_party/tinyexr.h` | EXR 解码 | BSD-3-Clause |
| `c/third_party/exr_reader.hh` | EXR 安全读取 | BSD-3-Clause |
| `c/third_party/streamreader.hh` | 流读取辅助 | BSD-3-Clause |
| `c/third_party/miniz.*` | EXR 压缩解压 | MIT |

完整的版权与许可文本保留在对应源码文件头部。构建工具链（Rust nightly、wasm-bindgen、Binaryen、Emscripten、Zig、UPX）不由本仓库分发，需按 `docs/build.md` 自行安装。
