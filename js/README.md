# JS

纯前端全景浏览器实现：原生 JavaScript ES modules + WebGL2，无 Rust、无 wasm、无 npm 依赖、无构建步骤。

## 运行

用任意静态 HTTP 服务器托管仓库根目录即可：

```bash
python -m http.server 8080
```

打开完整演示页：

```text
http://localhost:8080/js/index.html?pano=<图片URL>
```

打开博客嵌入精简页：

```text
http://localhost:8080/js/embed.html?pano=<图片URL>
```

`index.html` 保留工具栏与本地文件选择；`embed.html` 只保留画布、加载/错误覆盖层与全屏按钮，适合放进博客文章。

## 博客嵌入

把整个 `js/` 目录复制到博客静态资源目录，例如 `static/pano/`；全景图也放同一目录，例如 `static/pano/scene.jpg`。在 Markdown 中直接用 HTML：

```html
<iframe
  src="/pano/embed.html?pano=%2Fpano%2Fscene.jpg"
  style="width:100%; aspect-ratio:16/9; border:0;"
  loading="lazy"
  allow="fullscreen"
  allowfullscreen
  title="全景浏览"></iframe>
```

- 图片建议与页面同源；跨域图片需要服务端开启 CORS，否则 `fetch` 会失败。
- 需要浏览器支持 WebGL2；不支持时会显示可见的降级提示。
- 可用 `?pano=`、`?url=`、`?glb=` 传入地址，仅允许 `http`、`https`、`blob`、`data` 协议。

## 功能

- WebGL2 fragment shader 球面采样，静止时不提交绘制命令
- 鼠标拖拽 / 单指拖动旋转，滚轮 / 双指捏合缩放
- 方向键旋转、空格自动旋转、`R` 重置、全屏按钮
- JPG / PNG / WebP：浏览器原生 `createImageBitmap` 解码
- HDR：Radiance RGBE 解码 + 自动曝光 + ACES filmic + sRGB
- EXR：支持版本 2、未压缩扫描线、HALF/FLOAT 的 RGB(A) 通道；压缩或分块 EXR 会给出明确不支持提示
- 解码优先在 module Worker 中执行，Worker 不可用时回退主线程
- 加载占位、错误原因卡片、WebGL2 初始化失败与上下文丢失提示
- 高 DPI 自适应渲染，最大渲染像素数限制为 4 MP，避免高分屏卡顿
- PWA manifest 与 Service Worker（缓存版本 `js-v2`）

## 与 `webgl2/` 的关系

`webgl2/` 使用 Rust + wasm-bindgen 管理 WebGL2 资源与交互状态；本目录用纯 JS 实现同样的管线，便于直接阅读、调试和静态托管。两者共用相同的 GLSL ES 3.00 shader 逻辑与交互参数。

## 文件

```text
js/
├── index.html         完整演示页：工具栏 + 画布
├── embed.html         博客嵌入页：画布 + 覆盖层 + 全屏按钮
├── style.css          深色玻璃感样式与移动端触控适配
├── app.js             页面入口、交互、覆盖层、Worker 调度与帧循环
├── renderer.js        WebGL2 资源、纹理上传、高 DPI 尺寸限制与绘制
├── shaders.js         顶点与片元 shader 字符串
├── state.js           视角状态、拖动与缩放参数
├── decode.js          统一解码入口与格式识别
├── decode.worker.js   模块 Worker 解码包装
├── hdr.js             Radiance RGBE 解码
├── exr.js             受限扫描线 EXR 解码
├── tonemap.js         自动曝光 + ACES + sRGB 转 RGBA8
├── sw.js
├── manifest.webmanifest
└── icon-*.png
```

本项目使用 MIT 许可证，见仓库根目录 `LICENSE`。
