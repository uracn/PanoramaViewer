# JS

纯前端全景浏览器实现：原生 JavaScript ES modules + WebGL2，无 Rust、无 wasm、无 npm 依赖、无构建步骤。

## 运行

用任意静态 HTTP 服务器托管仓库根目录即可：

```bash
python -m http.server 8080
```

打开：

```text
http://localhost:8080/js/index.html?pano=<图片URL>
```

也可以直接打开 `js/index.html` 后用工具栏选择本地 JPG/PNG/WebP 图片。

## 功能

- WebGL2 fragment shader 球面采样
- 鼠标拖拽旋转、滚轮缩放
- 方向键旋转、空格自动旋转、`R` 重置
- `?pano=`、`?url=`、`?glb=` 远程加载
- 本地文件选择与 object URL 释放
- PWA manifest 与 Service Worker

## 与 `webgl2/` 的关系

`webgl2/` 使用 Rust + wasm-bindgen 管理 WebGL2 资源与交互状态；本目录用纯 JS 实现同样的管线，便于直接阅读、调试和静态托管。两者共用相同的 GLSL ES 3.00 shader 逻辑与交互参数。

## 文件

```text
js/
├── index.html
├── style.css
├── app.js         页面入口、URL/文件加载、事件绑定与帧循环
├── renderer.js    WebGL2 资源、纹理上传、绘制
├── shaders.js     顶点与片元 shader 字符串
├── state.js       视角状态与交互参数
├── sw.js
├── manifest.webmanifest
└── icon-*.png
```

本项目使用 MIT 许可证，见仓库根目录 `LICENSE`。
