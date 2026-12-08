# RustAtlas

Rust + egui 的地图册制作与轻量 GIS 制图工具。

对标 ArcGIS Pro **Map Series** / QGIS **Atlas**：在版式上放地图框、图例、文本、指北针，
用一条"覆盖层"数据的每个要素生成一页，批量导出成一本多页 PDF。
单进程、无 webview、无 Python/GDAL/Qt 运行时。

![RustAtlas 界面](docs/screenshot.png)

## 当前状态：M0（外壳）

界面骨架已按参考形态落地，地图视图可以直接读内置的 Natural Earth 110m 示例数据出图。

**已实现**

- Ribbon：12 个 tab、分组、大/小按钮，全部走 `Cmd` 派发
- 三栏布局：左侧图层树（含内联图例）、中间多视图文档区、右侧工具箱，宽度可拖拽
- 地图视图：Web Mercator、分级设色、点/线/面符号化、经纬网、指北针、比例尺、署名
- 视图交互：拖动平移、滚轮缩放、双击全图、右上三个缩放按钮
- 状态栏：比例尺、缩放级别、方位/俯仰、经纬度、CRS、选中数、帧耗时、fps
- CJK 字体按候选路径列表加载；图标用 Phosphor `.ttf` 独立 family
- 多 tab 文档区：地图视图与版式视图（版式编辑器目前是占位）

**未实现**（按里程碑推进）

| 里程碑 | 内容 |
|---|---|
| M1 | SHP / GeoJSON / GPKG 读取、投影、真实图层树与样式面板 |
| M2 | 版式编辑器：页面、元素树、拖拽吸附、`compose` 单一渲染入口、PNG 导出 |
| M3 | 动态图例（两遍测量）、动态文本与表达式、比例尺/指北针元素 |
| M4 | 地图系列：布局向导、覆盖层、页面查询、排序、页面导航 |
| M5 | 刷新地图册与差异报告 |
| M6 | 定位指示器 |
| M7 | 多页 PDF 导出（300 dpi、并行、进度/取消） |
| M8 | 地理处理工具箱（注册表 + 参数 schema 自动面板） |
| M9 | 在线瓦片与本地栅格底图、导出前瓦片预热 |

## 运行

```bash
cargo run --release
```

首次编译约 2–4 分钟（wgpu + egui 依赖较多）。调试构建可直接 `cargo run`，但地图绘制在
debug 下会明显变慢——测帧率请用 `--release`。

开发检查：

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## 项目结构

```
crates/
├── atlas-core/     数据模型、页面索引、表达式、通用格式化。不依赖 GUI
├── atlas-io/       数据源读取（M0：内置示例数据集）
├── atlas-render/   投影、视图变换、比例尺（M2 接入 tiny-skia 光栅化）
├── atlas-export/   批量导出（M7）
├── atlas-tools/    地理处理工具注册表与参数 schema
├── atlas-ui/       Ribbon、面板、图标、主题
└── app/            eframe 外壳：文档区、面板组装、命令派发
```

依赖单向：`app → {ui, tools, export, render}`，`export → render → core`，`io → core`。
`core` 不依赖 egui —— 页面索引和图例求值要能在无窗口环境里测。

## 几个刻意的决定

**预览和导出共用一个 `compose()`。** 不用"egui 画预览、另一套画导出"的路子，否则第一次
导出就会和屏幕对不上。版式元素全部由渲染层绘制，egui 只画编辑态装饰（手柄、参考线、网格）。

**`Canvas` trait 先行，V1 只实现光栅后端。** 多页 PDF 第一版是 300 dpi 光栅 + 手写 PDF
编码器；矢量 PDF（krilla）是后续新增一个 trait 实现，不是重写渲染层。

**图例条目只有一个来源。** 图层面板的内联图例、版式里的图例元素、导出 PDF 的图例，全部走
`Symbology::items()`。否则改一次分类颜色，三处不同步。

**图标只取 `.ttf`，不用图标 crate 的 egui 绑定。** `egui-phosphor` / `egui-remixicon` 与 egui
主版本强绑定，升级时会卡住；字体文件本身没有这个问题。

**字体只解析一次。** 一份 20 MB 的 CJK `.ttc` 解析约 390 ms，每帧构造会让"缩放卡顿"变成假象。

## 数据与许可

- 示例数据：[Natural Earth](https://www.naturalearthdata.com/) 110m（公有领域），已降采样到
  2 位小数，打包在 `assets/data/world_110m.json`
- 图标：[Phosphor Icons](https://phosphoricons.com/)（MIT），字体文件在 `assets/icons/`
- 中文字体不随仓库分发，运行时从系统候选路径加载

代码以 MIT 许可发布，见 `LICENSE`。
