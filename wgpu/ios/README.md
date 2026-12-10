# iOS 构建

依赖 macOS、Xcode、iOS SDK 与 Rust `aarch64-apple-ios` target。

```bash
rustup target add aarch64-apple-ios
cd wgpu
cargo build --release --target aarch64-apple-ios --lib
```

在 Xcode 中创建 App 工程， Copy `Panorama/AppDelegate.swift`、`Panorama/ViewController.swift`、`Panorama/Info.plist`，把上一步生成的静态库链接到工程，并添加 C 桥接声明：

```c
int pano_load_path(const char *path);
void pano_drag(float dx, float dy);
void pano_zoom(float ratio);
void pano_reset(void);
int pano_has_image(void);
```

`ViewController.swift` 使用 `@_silgen_name` 直接声明这些符号，无需额外桥接头。当前工程文件提供 Swift 源码与plist；wgpu surface 与 `MTKView` 的最终绑定需要在 Xcode/Metal 环境中做实机构建验证。
