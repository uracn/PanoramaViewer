# 构建说明

所有构建产物都写入各实现目录下的 `web-dist/`、`web/` 或 `build/`，并已被 `.gitignore` 排除。仓库不分发第三方工具链二进制。

## 通用依赖

- Git、Python 3（用于本地静态服务器）
- 可选：`upx`（压缩 Windows 可执行文件）、`wasm-opt` / `wasm-strip`（压缩 wasm）、`esbuild`（压缩 JS 胶水）

## Rust

依赖：

- Rust 稳定版或 nightly（nightly 会自动启用 `build-std`）
- `wasm32-unknown-unknown` target
- `wasm-bindgen-cli`

命令：

```bash
cd rust
cargo build --release            # 桌面端
bash scripts/build-web.sh        # Web 产物写入 rust/web-dist/
bash scripts/build-release.sh    # 桌面端 + UPX（可选）
bash scripts/build-release.sh --no-upx
```

`build-web.sh` 会优先使用 PATH 中的 `wasm-opt`；找不到时保留 wasm-bindgen 原始输出。

## C

依赖：

- C/C++ 编译器（`cc`、`c++`）
- Windows 交叉编译器 `x86_64-w64-mingw32-gcc`，或 `zig`
- Emscripten（`em++`）
- 可选：`wasm-opt`、`upx`、`esbuild`

命令：

```bash
cd c
make win           # MinGW 交叉编译 Windows 可执行文件
make win-zig       # 使用 zig 编译 Windows 可执行文件
make pack-win      # 使用 UPX 压缩
make web           # Emscripten + LTO 构建，产物写入 c/web/
make web-opt       # 额外执行 wasm-opt 压缩 + esbuild 压缩 JS 胶水
make size
make clean
```

`make web` 使用 `-flto -Oz`，`make web-opt` 再叠加 `wasm-opt -Oz` 与 esbuild minify。实测 wasm 约 211 KB、JS 胶水约 15 KB、Web 合计约 230 KB（gzip 约 99 KB）。

可通过环境变量覆盖工具位置，例如 `make ZIG=/path/to/zig`。在没有全局 Emscripten 的 Windows 上，可复用 .NET SDK 自带的工具链：设置 `EM_CONFIG` 指向自定义配置（`LLVM_ROOT` 指向 `tools/bin`、`BINARYEN_ROOT` 指向 `tools`、并设 `CACHE` 到可写目录），再用 `python <emscripten>/em++.py --em-config <config>` 代替 `em++`。

## 汇编

依赖：

- Binaryen（`wasm-as`、`wasm-opt`）
- `zig`（用于 Win64 汇编链接）
- 可选：`upx`

命令：

```bash
cd assembly
make wasm          # WAT -> assembly/web/pano.wasm
make win           # Win64 汇编可执行文件
make pack          # UPX 压缩
make size
make clean
```

## 本地预览

在仓库根目录启动静态服务器：

```bash
python -m http.server 8080
```

然后打开对应实现的 `index.html`，并通过 `?pano=`、`?url=` 或 `?glb=` 传入图片地址。远程图片需要允许跨域读取。
