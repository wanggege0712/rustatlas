# RustAtlas

Rust + egui 的地图册制作与轻量 GIS 制图工具。

对标 ArcGIS Pro **Map Series** / QGIS **Atlas**：在版式上放地图框、图例、文本、指北针，
用一条"覆盖层"数据的每个要素生成一页，批量导出成一本多页 PDF。
单进程、无 webview、无 Python/GDAL/Qt 运行时。

![RustAtlas 加载 Shapefile](docs/screenshot-m1.png)

![版式视图](docs/screenshot-m2.png)

![300 dpi 导出](docs/export-a4.png)

第 5 页（地图框随页缩放到该要素）：

![第 5 页](docs/export-page5.png)

8 页整本：[docs/atlas-sample.pdf](docs/atlas-sample.pdf)

上面这本 PDF 用 MuPDF 独立渲染出来的第 4 页（每页围着一个覆盖层要素，图例按视野过滤）：

![MuPDF 渲染的第 4 页](docs/pdf-mupdf-render.png)

## 已验证

- **多页 PDF**：用 pymupdf（MuPDF，独立的第三方实现）严格模式检查——`is_repaired=False`，
  每页 595.28×841.89 pt 正好是 A4，每页一张 DCTDecode 图，解出的像素与矢量排版一致。
  自写的 PDF 早先只在本机 Adobe/Chrome 打开过，那等于拿自己的实现验自己。
- **图例自适应**：13 行（8 类 + 线 + 点）在 56 mm 的框里缩到 0.78 倍全部装下。
- **屏幕与导出一致**：两边共用同一份 `compose()`，不存在"预览好看导出错位"。
- **整本出图速度**：release 下 8 页 A4 @300 dpi 共 1.2 s（debug 是 17 s，别拿 debug 的数字估性能）。
- **瓦片对齐**：合成瓦片（顶行深灰、左列浅蓝）在导出与屏幕视图里分别落在北侧和西侧，
  排除了 y 轴翻转；拼缝无重叠无缝隙。
- **经纬网**：横竖线都在、98°E–102°E / 20°N–24°N，与视野一致，压在矢量之上不被色块盖住。

## 当前状态：1.0

界面骨架 + 真实的矢量数据链路已经打通：读 `.shp`、按 `.prj` 解算投影、
分级/分类设色、自动缩放到图层范围。

**已实现**

- Ribbon：12 个 tab、分组、大/小按钮，全部走 `Cmd` 派发
- 三栏布局：左侧图层树（含内联图例）、中间多视图文档区、右侧工具箱，宽度可拖拽
- **数据**：Shapefile（`.shp/.dbf/.prj`），Z/M 值丢弃，字段顺序取自 dbf 头
- **投影**：从 Esri WKT 解 Gauss-Kruger / Transverse Mercator / Web Mercator / 地理坐标系；
  横轴墨卡托用 Snyder 级数 + 三步牛顿修正，与 pyproj 对表，3° 带内毫米级
- **面填充图案**：斜线 / 交叉线（间距可调），地图与图例共用同一套画法
- **符号化**：单符号、唯一值分类、数值分级；新面图层按第一个整数/文本字段自动分类
- **交互**：导入对话框、拖放文件、命令行 `rustatlas 面.shp`、
  图层右键"缩放至图层"、拖动平移、滚轮缩放、双击全图
- 地图装饰：经纬网（内图廓 + 度分注记，步长自适应）、指北针、比例尺、署名
- **瓦片底图**：本地 `{z}/{x}/{y}.png|jpg` 金字塔，层级可调、缺图跳过、目录随工程保存
- **定位指示器**：整层轮廓 + 当前页红框，可按元素勾选只画哪几层
- 状态栏：比例尺、缩放级别、方位/俯仰、经纬度、CRS、帧耗时、fps
- **版式视图**：A4/A3 页面、mm 坐标系、元素选中/拖动/右下角缩放、属性面板改 X/Y/宽/高、
  网格参考线、缩放工具条
- **`compose` 单一渲染入口**：`Canvas` trait 两个实现 —— egui（屏幕）与 tiny-skia（导出），
  同一份版面代码，屏幕与 300 dpi PNG 不会不一致
- **PNG 导出**：A4 @300 dpi（2480×3508），文字用 fontdue 逐字光栅化 + premultiplied 合成
- **地图系列**：覆盖层每个要素一页；可按字段排序页序（升/降）、按值列表/表达式筛页；
  页面索引一次构建，翻页只移游标
- **地图框跟随页**：`MapFit::FeatureExtent` 让每页围着当前要素展开（默认 4% 外扩）
- **要素标注**：点挂右侧、面写质心、线放中点（按长度算），都带白描边；线标注**不旋转**（见局限）
- **字段表达式**：`[% 名称 %]` 取覆盖层字段，`@page_number` / `@page_count` / `@page_name`
- **多页 PDF**：自写最小 PDF 写入器（每页一张 JPEG / `DCTDecode`），8 页 A4 约 3.1 MB；
  导出放后台线程，状态栏显示 `正在导出 PDF… 3/8`，不阻塞界面
- **页面查询**：全部要素 / 按值列表（勾选框）/ 仅选中 / 表达式；表达式写错时退回全部并在面板上红字提示
- **点选要素**：地图上单击选中（Shift 追加、空白处清空），选中项画橙色粗框；
  查询切到"仅选中"就只出这几页
- **表达式**：`面积 > 1000 and 类型 = "耕地"`，支持 `and/or/not`、括号、`[带空格的字段名]`
- **动态图例**：按主地图框范围与要素 bbox 求交，只列这一页图上真出现的类别
- **当前要素描边 + 邻居灰显**：当前要素保留原色并加一圈深蓝轮廓，其余要素按 30%
  向纸色混合淡化 —— 既看得出那里有地物，又不抢主次
- 地图框按元素锁定图层（`MapFrame.focus`），图例与比例尺跟随它，不会和框里的内容对不上
- 文本支持 `@atlas_name` / `@page_number` / `@page_count` 动态替换
- CJK 字体按候选路径加载；图标用 Phosphor `.ttf` 独立 family

**里程碑**（全部完成）

| 里程碑 | 内容 |
|---|---|
| M2 | ✅ 版式编辑器 + `compose` + PNG 导出 |
| M3 | ✅ 页面索引、翻页、地图框跟随 |
| M4 | ✅ 多页 PDF 导出（逐页 `compose` → JPEG → PDF），后台线程 |
| M5 | ✅ 页面查询（按值）、动态图例、当前要素描边 |
| M6 | ✅ 邻居要素灰显、默认版面元素不再重叠 |
| M7 | ✅ 表达式查询（自写解析器，含错误提示） |
| M8 | ✅ 导出逐页进度 |
| M9 | ✅ 点选要素出页；右栏工具面板接上真实命令 |
| M10 | ✅ 范围线虚线、点标注拼字段 + 白描边 |
| M11 | ✅ GeoTIFF 影像底图（经纬度配准） |
| M12 | ✅ 图层符号编辑（单符号） |
| M13 | ✅ 图例多列、图例符号按几何类型绘制 |
| M14 | ✅ 分类/分级符号逐项改色 |
| M15 | ✅ 页面装饰边框（双线 / 锯齿） |
| M16 | ✅ 图例标题居中跨列 |
| M17 | ✅ 比例尺四段黑白 + 中点标签 |
| M18 | ✅ 配色预设（色板一键整体换色） |
| M19 | ✅ 选中要素的属性面板 |
| M20 | ✅ 点符号形状（圆/方块/三角/菱形） |
| M21 | ✅ 图例框按内容自适应高度 |
| M22 | ✅ 点符号警示三角、十字 |
| M23 | ✅ 房屋 / 摄像头 / 旗帜（多环图形符号） |
| M24 | ✅ 工程保存 / 打开（`.rustatlas`） |
| M25 | ✅ 工程内 shp 路径存相对写法 |
| M26 | ✅ 底部属性表（虚拟滚动、点行选中） |
| M27 | ✅ 点符号支持外部图片图标 |
| M28 | ✅ 属性表按列排序 |
| M29 | ✅ 属性表表达式筛选、图例标题可改 |
| M30 | ✅ 图例符号倍数可调 |
| M31 | ✅ 本地 XYZ 瓦片底图、定位指示器 |
| M32 | ✅ 面 / 线标注（面写质心、线放中点） |
| M33 | ✅ 地图框经纬网与度分注记 |
| M34 | ✅ 面填充图案（斜线 / 交叉线） |
| M35 | ✅ 属性表导出 CSV（所见即所导） |
| M36 | ✅ 地图系列页序排序（界面接上 `MapSeries.sort`） |

**已知局限**（有意不做或暂缓）

- **矢量 PDF 不做**：交付物就是 300 dpi 光栅 PDF，一本文件直接发。矢量输出要嵌字体、
  走 CID 映射，投入远超收益，且与本项目"单一 `compose` 出图"的架构冲突。
- **线标注不旋转**：文字水平放在线段中点上方。沿线旋转要在两个 `Canvas` 后端各写一套
  文字变换，一旦不一致就破"预览=导出"，暂不做。
- **瓦片只读本地**：`{z}/{x}/{y}.png|jpg` 目录，不联网。在线瓦片服务基本都要密钥，
  而沿线出图多半在无网环境。
- **只有要素编辑不做**：属性表只读、无拓扑编辑、无三维、无协作。这是个出图工具。
- **面积/长度字段依赖源数据**：不会替你算几何面积。

## 运行

**双击 `启动地图册.bat`** 即可（优先用 `target\release`，没有则退回 debug）。
把任意 `.shp` 拖到 bat 上，就直接用那份数据启动。

命令行：

```bash
cargo run --release
cargo run --release -- "samples/ArcGIS_Resource/ArcGIS Pro批量出图示例数据/面.shp"
# 矢量 + 影像底图一起加载（.tif 自动认作底图）
cargo run --release -- 面.shp 线.shp 点.shp samples/demo_imagery.tif
```

首次编译约 2–4 分钟（wgpu + egui 依赖较多）。地图绘制在 debug 下明显变慢——
测帧率请用 `--release`，`启动地图册.bat` 也会优先挑 release 版。

注意 `cargo` 必须在 PATH 里（Windows 安装时默认加到
`%USERPROFILE%\.cargo\bin`）；git-bash 里若报 `cargo: command not found`，
先 `export PATH="$HOME/.cargo/bin:$PATH"`。

开发检查：

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

### 自截图

界面回归不必靠抓屏：

```bash
RUSTATLAS_SNAPSHOT=out.png cargo run -- 面.shp
```

第 45 帧用 egui 自己的截图回调存 PNG 后退出。不依赖窗口是否在前台，也不受 DWM 合成影响。
`README` 里那张图就是这么生成的。

## 测试数据

`samples/ArcGIS_Resource/` 来自 [baixixi2020/ArcGIS_Resource](https://github.com/baixixi2020/ArcGIS_Resource)
（ArcGIS Pro 批量出图示例），三个图层都是 **CGCS2000 / 3-degree Gauss-Kruger zone 38**
（中央经线 114°E，东坐标带 38 前缀）：

| 图层 | 要素 | 字段 |
|---|---|---|
| 面.shp | 8 个面 | `Shape_Leng`、`Shape_Area`、`顺序`(C) |
| 点.shp | 7 个点 | `顺序`(N) |
| 线.shp | 5 条线 | `Shape_Leng`、`顺序`(N) |

8 个面正好是一本地图册的 8 页，M4 的覆盖层可以直接用它。

注意：`.prj` 只声明了 38 带，但数据里混有 97°E 附近的点（属 33 带）。出图无影响，
投影测试里对这类跨带点放宽到米级，并在注释里写明了原因。

## 项目结构

```
crates/
├── atlas-core/     数据模型、图例求解、通用格式化。不依赖 GUI
├── atlas-io/       Shapefile 读取、矢量数据模型、内置示例转 VectorLayer
├── atlas-render/   投影（WKT / tmerc / mercator）、视图变换、比例尺
├── atlas-export/   批量导出（M7）
├── atlas-tools/    地理处理工具注册表与参数 schema
├── atlas-ui/       Ribbon、面板、图标、主题
└── app/            eframe 外壳：文档区、面板组装、命令派发
```

依赖单向：`app → {ui, tools, export, render}`，`export → render → core`，`io → {core, render}`。
`core` 不依赖 egui —— 页面索引和图例求值要能在无窗口环境里测。

## 几个刻意的决定

**预览和导出共用一个 `compose()`。** 不用"egui 画预览、另一套画导出"的路子，否则第一次
导出就会和屏幕对不上。版式元素全部由渲染层绘制，egui 只画编辑态装饰。

**`Canvas` trait 先行，第一版只实现光栅后端。** 多页 PDF 第一版是 300 dpi 光栅 + 手写 PDF
编码器；矢量 PDF（krilla）是后续新增一个 trait 实现，不是重写渲染层。

**图例条目只有一个来源。** 图层面板的内联图例、版式里的图例元素、导出 PDF 的图例，全部走
`Symbology::items()`。否则改一次分类颜色，三处不同步。

**渲染只有一条路径。** 内置 Natural Earth 数据和读进来的 Shapefile 都先转成
`VectorLayer`（经纬度几何），画布不区分数据来源。换数据源不会改变观感。

**投影读 WKT 而不是 EPSG 码。** ArcGIS 导出的 `.prj` 里通常没有 `AUTHORITY` 段，
只能从 `PROJECTION` 和 `PARAMETER` 反推。认不出来时降级为"按经纬度处理"并在界面明示，
不猜一个错的。

**图标只取 `.ttf`，不用图标 crate 的 egui 绑定。** `egui-phosphor` / `egui-remixicon` 与 egui
主版本强绑定，升级时会卡住；字体文件本身没有这个问题。

## 数据与许可

- 内置示例：[Natural Earth](https://www.naturalearthdata.com/) 110m（公有领域），
  降到 2 位小数后打包在 `assets/data/world_110m.json`
- 测试数据：[baixixi2020/ArcGIS_Resource](https://github.com/baixixi2020/ArcGIS_Resource)
- 图标：[Phosphor Icons](https://phosphoricons.com/)（MIT），字体文件在 `assets/icons/`
- 中文字体不随仓库分发，运行时从系统候选路径加载

代码以 MIT 许可发布，见 `LICENSE`。
