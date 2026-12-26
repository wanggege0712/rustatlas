//! 应用状态：文档 tab、选择、面板开关、状态栏。

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::Arc;

use atlas_core::vector::VectorLayer;
use atlas_core::{BBox, Layer, LayerId, Project, Rgba, SourceRef, Symbol, Symbology};
use atlas_io::read_shapefile;
use atlas_render::project;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DocKind {
    Map,
    Layout,
}

impl DocKind {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Map => atlas_ui::icons::MAP_TRIFOLD,
            Self::Layout => atlas_ui::icons::SQUARE,
        }
    }
}

pub struct DocTab {
    pub kind: DocKind,
    pub title: String,
    pub dirty: bool,
    /// 视图范围（Web Mercator 归一化坐标）。
    pub extent: BBox,
    pub show_graticule: bool,
}

impl DocTab {
    pub fn map(title: &str) -> Self {
        Self {
            kind: DocKind::Map,
            title: title.to_owned(),
            dirty: false,
            extent: world_extent(),
            show_graticule: true,
        }
    }
}

/// 世界全图（经度 -180..180，纬度 84..-58），留出顶部空间。
pub fn world_extent() -> BBox {
    let [x0, y0] = project(-180.0, 84.0);
    let [x1, y1] = project(180.0, -58.0);
    BBox::new(x0, y0, x1, y1)
}

#[derive(Clone, Debug)]
pub struct StatusInfo {
    pub scale_denominator: f64,
    pub zoom_level: f64,
    pub azimuth: f64,
    pub pitch: f64,
    pub lon: f64,
    pub lat: f64,
    pub crs: String,
    pub frame_ms: f32,
    pub fps: f32,
    pub gpu_jobs: usize,
    pub message: String,
}

impl Default for StatusInfo {
    fn default() -> Self {
        Self {
            scale_denominator: 0.0,
            zoom_level: 0.0,
            azimuth: 0.0,
            pitch: 0.0,
            lon: 0.0,
            lat: 0.0,
            crs: "WGS 84 / Web Mercator".to_owned(),
            frame_ms: 0.0,
            fps: 0.0,
            gpu_jobs: 0,
            message: "就绪".to_owned(),
        }
    }
}

/// 后台导出的消息：逐页进度 + 最终结果。
pub enum ExportMsg {
    Progress(usize, usize),
    Done(Result<String, String>),
}

pub struct ExportJob {
    pub rx: std::sync::mpsc::Receiver<ExportMsg>,
    pub label: String,
    pub done: usize,
    pub total: usize,
}

pub struct AppState {
    pub project: Project,
    pub tabs: Vec<DocTab>,
    pub active_tab: usize,
    pub active_ribbon: usize,
    /// 左栏 0 = 图层，1 = 浏览器
    pub left_tab: usize,
    pub selected_layer: Option<LayerId>,
    pub layer_filter: String,
    pub tool_filter: String,
    pub atlas_open: bool,
    pub plugin_open: bool,
    pub geo_open: bool,
    pub basemap: usize,
    /// 影像底图（一张，垫在所有图层下面）。
    pub basemap_image: Option<atlas_core::Basemap>,
    /// 本地瓦片底图。`Arc` 是为了能整块挪进导出线程，导出时要跨线程共享。
    pub tiles: Option<std::sync::Arc<atlas_render::tiles::TileSet>>,
    /// 瓦片纹理，按图片指针索引。换目录或换层级后要清空。
    pub tile_tex: std::collections::HashMap<usize, egui::TextureHandle>,
    /// 底图的 egui 纹理；`basemap_image` 变了就置空，下一帧重建。
    pub basemap_tex: Option<egui::TextureHandle>,
    pub basemap_open: bool,
    pub status: StatusInfo,
    pub log: VecDeque<String>,
    /// 运行时几何，不入项目文件。
    pub datasets: HashMap<LayerId, Arc<VectorLayer>>,
    pub next_layer_id: LayerId,
    pub last_aspect: f64,
    pub layout: crate::layout::LayoutState,
    pub export_request: bool,
    pub page_index: atlas_core::PageIndex,
    pub page_cursor: u32,
    /// 后台导出任务：导出 8 页要十几秒，不能让界面卡住。
    pub export_job: Option<ExportJob>,
    /// 面板里点了工具，等主循环统一派发（和 Ribbon 走同一条路）。
    pub pending_command: Option<&'static str>,
    /// 底部属性表是否展开。
    pub show_table: bool,
    /// 属性表排序：(图层, 列下标, 是否降序)。列 0 表示序号列。
    ///
    /// 带上图层 id 是为了换图层时自动失效 —— 否则换个图层还按上一层的列号排，
    /// 列数不够时会指到不存在的字段。
    pub table_sort: Option<(LayerId, usize, bool)>,
    /// 属性表筛选表达式（复用页面查询那套语法）。
    ///
    /// 记住它是为哪个图层写的。换图层后如果新图层没有这些字段，
    /// 筛选自动清空 —— 否则表格整片空白，用户只看到红字，不知道要手动删。
    pub table_filter: String,
    pub table_filter_layer: Option<LayerId>,
    /// 导出 CSV 时只导选中行。
    pub csv_only_selection: bool,
    /// 左栏 / 右栏宽度（自己管，见 app.rs 里的注释）
    pub left_w: f32,
    pub right_w: f32,
    /// 属性表高度（同上）
    pub table_h: f32,
    /// 点符号图标的像素数据。导出端按路径取用。
    pub icon_images: std::collections::HashMap<String, atlas_core::IconImage>,
    /// 同一批图标在屏幕端用的纹理。
    pub icon_textures: std::collections::HashMap<String, egui::TextureHandle>,
    /// 选中的要素：`图层 → 要素下标`。地图册的"仅选中要素出页"从这里取。
    pub selection:
        std::collections::BTreeMap<atlas_core::LayerId, std::collections::BTreeSet<usize>>,
    pub frame_times: VecDeque<f32>,
}

impl AppState {
    pub fn new() -> Self {
        // 默认空白：不加载任何图层/文件。示例世界数据只在 `RUSTATLAS_DEMO=1`
        // 时进来（截图与回归用），正常启动是干净的新建工程。
        let (mut project, datasets) = if std::env::var("RUSTATLAS_DEMO").is_ok() {
            let project = crate::demo::demo_project();
            let mut datasets: HashMap<LayerId, Arc<VectorLayer>> = HashMap::new();
            datasets.insert(1, Arc::new(atlas_io::builtin_layers::countries()));
            datasets.insert(2, Arc::new(atlas_io::builtin_layers::lakes()));
            datasets.insert(3, Arc::new(atlas_io::builtin_layers::rivers()));
            datasets.insert(4, Arc::new(atlas_io::builtin_layers::places()));
            (project, datasets)
        } else {
            (crate::demo::empty_project(), HashMap::new())
        };
        // 要素数只有一个来源：数据集。demo 里的 0 只是占位，这里回填。
        for layer in &mut project.layers {
            if let Some(ds) = datasets.get(&layer.id) {
                layer.feature_count = ds.features.len();
            }
        }
        let selected = project.layers.first().map(|l| l.id);
        Self {
            tabs: vec![DocTab::map("地图")],
            active_tab: 0,
            active_ribbon: 1,
            left_tab: 0,
            selected_layer: selected,
            layer_filter: String::new(),
            tool_filter: String::new(),
            atlas_open: true,
            plugin_open: false,
            geo_open: true,
            basemap: 1,
            basemap_open: false,
            status: StatusInfo::default(),
            log: VecDeque::new(),
            datasets,
            next_layer_id: 10,
            last_aspect: 1.6,
            layout: crate::layout::LayoutState::new(),
            export_request: false,
            page_index: atlas_core::PageIndex::default(),
            page_cursor: 1,
            export_job: None,
            pending_command: None,
            show_table: false,
            table_sort: None,
            table_filter: String::new(),
            table_filter_layer: None,
            csv_only_selection: false,
            left_w: 250.0,
            table_h: 190.0,
            right_w: std::env::var("RUSTATLAS_RIGHT_W")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(304.0),
            icon_images: std::collections::HashMap::new(),
            icon_textures: std::collections::HashMap::new(),
            selection: std::collections::BTreeMap::new(),
            basemap_image: None,
            tiles: None,
            tile_tex: std::collections::HashMap::new(),
            basemap_tex: None,
            frame_times: VecDeque::with_capacity(64),
            project,
        }
    }

    pub fn doc(&self) -> &DocTab {
        &self.tabs[self.active_tab.min(self.tabs.len() - 1)]
    }

    pub fn doc_mut(&mut self) -> &mut DocTab {
        let i = self.active_tab.min(self.tabs.len() - 1);
        &mut self.tabs[i]
    }

    pub fn layer(&self, id: LayerId) -> Option<&atlas_core::Layer> {
        self.project.layers.iter().find(|l| l.id == id)
    }

    pub fn push_log(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        // 日志面板在界面上，装看不到就得靠这个：RUSTATLAS_LOG=1 直接打到 stderr
        if std::env::var_os("RUSTATLAS_LOG").is_some() {
            eprintln!("[rustatlas] {msg}");
        }
        self.log.push_front(msg);
        while self.log.len() > 200 {
            self.log.pop_back();
        }
    }

    /// 图层在面板里的显示顺序：绘制顺序的逆序（上层在上）。
    pub fn layers_top_down(&self) -> Vec<LayerId> {
        self.project.layers.iter().rev().map(|l| l.id).collect()
    }

    pub fn move_layer(&mut self, id: LayerId, dir: i32) {
        let Some(idx) = self.project.layers.iter().position(|l| l.id == id) else {
            return;
        };
        let n = self.project.layers.len();
        let target = match dir {
            -1 => idx + 1,
            1 => idx.saturating_sub(1),
            _ => return,
        };
        if target < n && target != idx {
            self.project.layers.swap(idx, target);
        }
    }

    pub fn layer_to_top(&mut self, id: LayerId) {
        if let Some(idx) = self.project.layers.iter().position(|l| l.id == id) {
            let l = self.project.layers.remove(idx);
            self.project.layers.push(l);
        }
    }

    pub fn layer_to_bottom(&mut self, id: LayerId) {
        if let Some(idx) = self.project.layers.iter().position(|l| l.id == id) {
            let l = self.project.layers.remove(idx);
            self.project.layers.insert(0, l);
        }
    }
}

impl AppState {
    /// 读一个矢量文件并加入图层树。成功时选中新图层并缩放到它的范围。
    pub fn load_vector(&mut self, path: &Path) -> Result<LayerId, String> {
        let ds = read_shapefile(path).map_err(|e| e.to_string())?;
        if ds.features.is_empty() {
            return Err(format!("{} 里没有可用的要素", path.display()));
        }
        let id = self.next_layer_id;
        self.next_layer_id += 1;

        let symbology = default_symbology(&ds);
        let layer = Layer {
            id,
            name: ds.name.clone(),
            kind: ds.kind,
            visible: true,
            expanded: ds.features.len() <= 12,
            symbology,
            // 存绝对路径：工程文件常和数据不在同一个目录，存相对路径的话
            // 换个工作目录打开就找不到 shp，地图框是空的还不报错。
            source: SourceRef::File(
                std::path::absolute(path)
                    .unwrap_or_else(|_| path.to_path_buf())
                    .display()
                    .to_string(),
            ),
            feature_count: ds.features.len(),
            min_scale: None,
            max_scale: None,
            label_spans: demo_labels(&ds),
        };

        // 打开自己的数据时把编译进来的世界底图收起来：留着它，
        // "全部图层"的范围会变成整个世界，几百公里的一条管线缩成一个点。
        for l in &mut self.project.layers {
            if matches!(l.source, atlas_core::SourceRef::Builtin(_)) {
                l.visible = false;
            }
        }

        self.push_log(format!(
            "已加载 {}：{} 个{}要素，{} 个字段{}",
            ds.name,
            ds.features.len(),
            ds.kind.label(),
            ds.fields.len(),
            if ds.crs_wkt.is_some() {
                format!("，CRS {}", ds.crs_name)
            } else {
                "，无 .prj（按经纬度处理）".to_string()
            }
        ));

        self.datasets.insert(id, Arc::new(ds));
        self.project.layers.push(layer);
        self.selected_layer = Some(id);
        self.zoom_to_layer(id);
        Ok(id)
    }

    /// 把工程存成 JSON。
    ///
    /// 只存"工程"，不存要素几何 —— 图层用 `source` 记着 shp 路径，打开时重新读。
    /// 存几何会让文件从几十 KB 涨到几百 MB，而且几何本来就是外部数据的副本。
    pub fn save_project(&self, path: &Path) -> Result<(), String> {
        // 落盘的那一份把 shp 路径换成相对工程文件的写法，内存里的不动 ——
        // 存绝对路径的话，工程搬到别的目录或别的机器就全都指不着。
        let mut out = self.project.clone();
        let base = path.parent().unwrap_or(Path::new("."));
        for layer in &mut out.layers {
            if let atlas_core::SourceRef::File(p) = &layer.source
                && let Some(rel) = to_relative(base, Path::new(p))
            {
                layer.source = atlas_core::SourceRef::File(rel);
            }
        }
        // 瓦片目录同理：和工程放一起就能整包搬走，跨盘才落绝对路径
        out.tiles = self.tiles.as_ref().map(|t| {
            let raw = t.dir.display().to_string();
            atlas_core::TileBasemapRef {
                dir: to_relative(base, Path::new(&raw)).unwrap_or(raw),
                z: t.z,
            }
        });
        let json = serde_json::to_string_pretty(&out).map_err(|e| format!("序列化失败：{e}"))?;
        std::fs::write(path, json).map_err(|e| format!("写入 {} 失败：{e}", path.display()))?;
        Ok(())
    }

    /// 读工程，并按 `source` 把矢量数据重新装回来。
    ///
    /// 数据按**原来图层的 id** 挂回去，而不是让 `load_vector` 新开一层 ——
    /// 否则打开一次工程就多出一套同名图层，样式全都挂在没人看的那份上。
    pub fn open_project(&mut self, path: &Path) -> Result<(), String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
        let mut project: atlas_core::Project =
            serde_json::from_str(&text).map_err(|e| format!("解析工程失败：{e}"))?;

        self.datasets.clear();
        self.selection.clear();
        self.page_index = atlas_core::PageIndex::default();
        self.page_cursor = 1;

        let mut loaded = 0usize;
        let mut failed = Vec::new();
        for layer in &mut project.layers {
            let id = layer.id;
            let atlas_core::SourceRef::File(p) = &layer.source else {
                // 内建示例数据不进工程文件：用户存下来的一定是自己的 shp。
                continue;
            };
            // 相对路径按工程文件所在目录解析；跨盘时存的是绝对路径，原样用。
            let full = {
                let raw = Path::new(p);
                if raw.is_absolute() {
                    raw.to_path_buf()
                } else {
                    path.parent().unwrap_or(Path::new(".")).join(raw)
                }
            };
            match read_shapefile(&full) {
                Ok(ds) => {
                    self.datasets.insert(id, Arc::new(ds));
                    loaded += 1;
                }
                Err(e) => failed.push(format!("{p}：{e}")),
            }
            // 解析结果写回内存：工程里存相对路径，内存里存绝对路径。
            // 不写回的话，下次「另存为」到别的目录时，这批相对路径还按老位置
            // 解析，而 to_relative 看到它已经是相对路径也不会再改写，静默出错。
            layer.source = atlas_core::SourceRef::File(normalize(&full).display().to_string());
        }

        self.next_layer_id = project.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        self.selected_layer = project.layers.first().map(|l| l.id);
        self.project = project;
        // 打开工程后立刻装图标：无头导出不走 ui()，等不到每帧那次 ensure_icons，
        // 而缺图标的点会整颗画不出来
        self.ensure_icon_images();
        // 瓦片目录：先挂上再按存下来的层级定死。`open_tiles` 会自己挑一个
        // "够用又不至于卡死"的层级，但工程里记的是用户当时选的那个。
        self.tiles = None;
        self.tile_tex.clear();
        if let Some(t) = self.project.tiles.clone() {
            let raw = Path::new(&t.dir);
            let full = if raw.is_absolute() {
                raw.to_path_buf()
            } else {
                path.parent().unwrap_or(Path::new(".")).join(raw)
            };
            if full.is_dir() {
                self.open_tiles(full);
                self.set_tiles_zoom(t.z);
            } else {
                self.push_log(format!("工程里的瓦片目录找不到：{}", full.display()));
            }
        }
        self.rebuild_pages();

        self.push_log(format!(
            "已打开工程：{} 个图层，{} 份数据{}",
            self.project.layers.len(),
            loaded,
            if failed.is_empty() {
                String::new()
            } else {
                format!("（{} 份没读到：{}）", failed.len(), failed.join("；"))
            }
        ));
        if !failed.is_empty() {
            return Err(format!("{} 份数据没读到", failed.len()));
        }
        Ok(())
    }

    /// 把工程里引用到的图标都加载进来（缺哪个补哪个）。
    ///
    /// 每帧调一次，代价只是一次图层遍历 + HashMap 查表 —— 比在渲染路径上
    /// 反复读文件便宜得多。
    /// 把工程里引用到的图标像素读进来（不涉及纹理）。
    ///
    /// 导出和打开工程都只需要像素；只有屏幕预览才需要纹理。分开是因为无头导出
    /// 根本跑不到 `ui()`，那里没有 `egui::Context` 可用。
    pub fn ensure_icon_images(&mut self) {
        let mut need: Vec<String> = Vec::new();
        for layer in &self.project.layers {
            match &layer.symbology {
                atlas_core::Symbology::Single(s) => {
                    if let Some(p) = &s.icon {
                        need.push(p.clone());
                    }
                }
                atlas_core::Symbology::Categorized { classes, .. } => {
                    for c in classes {
                        if let Some(p) = &c.symbol.icon {
                            need.push(p.clone());
                        }
                    }
                }
                atlas_core::Symbology::Graduated { .. } => {}
            }
        }
        for path in need {
            if self.icon_images.contains_key(&path) {
                continue;
            }
            match atlas_io::icon::read_icon(Path::new(&path)) {
                Ok(img) => {
                    self.icon_images.insert(path, img);
                }
                Err(e) => self.push_log(e),
            }
        }
    }

    /// 补上缺失的图标纹理。每帧调一次：只遍历图层和两张表，比读文件便宜得多。
    pub fn ensure_icons(&mut self, ctx: &egui::Context) {
        self.ensure_icon_images();
        let missing: Vec<String> = self
            .icon_images
            .keys()
            .filter(|p| !self.icon_textures.contains_key(*p))
            .cloned()
            .collect();
        for path in missing {
            let Some(img) = self.icon_images.get(&path) else {
                continue;
            };
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [img.w as usize, img.h as usize],
                &img.rgba,
            );
            let tex = ctx.load_texture(&path, color, egui::TextureOptions::LINEAR);
            self.icon_textures.insert(path, tex);
        }
    }

    /// 复制图层：连同符号、标注一起复制一份，名字加"副本"。
    pub fn duplicate_layer(&mut self, id: LayerId) {
        let Some(pos) = self.project.layers.iter().position(|l| l.id == id) else {
            return;
        };
        let mut copy = self.project.layers[pos].clone();
        copy.id = self.next_layer_id;
        self.next_layer_id += 1;
        copy.name = format!("{} 副本", copy.name);
        // 数据原来是 Arc，clone 是引用计数 +1，不复制几何
        if let Some(ds) = self.datasets.get(&id).cloned() {
            self.datasets.insert(copy.id, ds);
        }
        let new_id = copy.id;
        self.project.layers.insert(pos, copy);
        self.selected_layer = Some(new_id);
        self.push_log(format!("已复制图层：{new_id}"));
    }

    pub fn remove_layer(&mut self, id: LayerId) {
        let Some(pos) = self.project.layers.iter().position(|l| l.id == id) else {
            return;
        };
        // 覆盖层被删掉的话，地图系列得一起关掉，否则会按一个不存在的图层出页
        if self.project.series.coverage == Some(id) {
            self.project.series.coverage = None;
            self.project.series.enabled = false;
        }
        for el in &mut self.project.elements {
            if let atlas_core::ElementKind::MapFrame(mf) = &mut el.kind
                && mf.focus == Some(id)
            {
                mf.focus = None;
            }
        }
        self.project.layers.remove(pos);
        self.datasets.remove(&id);
        self.selection.remove(&id);
        if self.selected_layer == Some(id) {
            self.selected_layer = self.project.layers.first().map(|l| l.id);
        }
        self.rebuild_pages();
    }

    pub fn zoom_to_layer(&mut self, id: LayerId) {
        let Some(ds) = self.datasets.get(&id) else {
            return;
        };
        let b = ds.bbox;
        if !b.is_valid() {
            return;
        }
        let [x0, y0] = atlas_render::project(b.min_x, b.max_y);
        let [x1, y1] = atlas_render::project(b.max_x, b.min_y);
        let e = BBox::new(x0, y0, x1, y1)
            .padded(0.05)
            .fit_aspect(self.last_aspect.max(0.2));
        self.doc_mut().extent = e;
    }
}

/// `RUSTATLAS_STYLE=1` 时把符号调成高后果区出图的样子（管线橙色粗线、
/// 范围面红色粗虚线、点标注名称），用来对照 ArcGIS 的成品版面。
fn demo_style() -> bool {
    std::env::var("RUSTATLAS_STYLE").is_ok()
}

fn demo_labels(ds: &VectorLayer) -> Vec<atlas_core::TextSpan> {
    if !demo_style() || ds.kind != atlas_core::GeometryKind::Point {
        return Vec::new();
    }
    // 第一个文本字段当标注内容；没有就退回第一个字段。
    let name = ds
        .fields
        .iter()
        .find(|f| f.ty == atlas_core::vector::FieldType::Text)
        .or_else(|| ds.fields.first())
        .map(|f| f.name.clone());
    match name {
        Some(n) => vec![atlas_core::TextSpan::Expr(n)],
        None => Vec::new(),
    }
}

/// 新图层的默认符号化：
/// - 面且要素不多、有整型/文本字段 → 按该字段分类，图例才有信息量
/// - 其余 → 单符号
fn default_symbology(ds: &VectorLayer) -> Symbology {
    // 演示样式排在最前：它要压过下面的分色逻辑，否则多边形永远走调色板。
    if demo_style() {
        match ds.kind {
            // 成品油管道：橙色粗实线
            atlas_core::GeometryKind::Line => {
                return Symbology::Single(Symbol::line(Rgba::rgb(0xE8, 0x5D, 0x1E), 3.2));
            }
            // 高后果区：红色粗虚线，不填充
            atlas_core::GeometryKind::Polygon => {
                return Symbology::Single(Symbol {
                    fill: Rgba::new(0, 0, 0, 0),
                    stroke: Rgba::rgb(0xD1, 0x2B, 0x2B),
                    width: 2.0,
                    radius: 0.0,
                    shape: atlas_core::PointShape::Circle,
                    icon: None,
                    hatch: None,
                    dash: Some([10.0, 5.0]),
                });
            }
            atlas_core::GeometryKind::Point => {}
        }
    }

    // 默认分类色直接用核心色板 —— 这里原本自己存了一份十色表，
    // 和 palette::CATEGORICAL 各调各的，改一处另一处就不一致。
    let palette = atlas_core::palette::CATEGORICAL;

    if ds.kind == atlas_core::GeometryKind::Polygon
        && ds.features.len() <= palette.len()
        && let Some(field) = ds.fields.iter().find(|f| {
            matches!(
                f.ty,
                atlas_core::vector::FieldType::Int | atlas_core::vector::FieldType::Text
            )
        })
    {
        let values = ds.unique_values(&field.name, palette.len());
        if values.len() > 1 {
            let classes = values
                .iter()
                .enumerate()
                .map(|(i, v)| atlas_core::Category {
                    value: v.clone(),
                    label: v.clone(),
                    symbol: Symbol {
                        fill: palette[i % palette.len()],
                        stroke: Rgba::rgb(0x5A, 0x64, 0x70),
                        width: 1.0,
                        radius: 0.0,
                        shape: atlas_core::PointShape::Circle,
                        icon: None,
                        hatch: None,
                        dash: None,
                    },
                })
                .collect();
            return Symbology::Categorized {
                field: field.name.clone(),
                classes,
            };
        }
    }

    if ds.kind == atlas_core::GeometryKind::Point {
        return Symbology::Single(Symbol::point(Rgba::rgb(0xC4, 0x5F, 0x33), 3.5));
    }
    if ds.kind == atlas_core::GeometryKind::Line {
        return Symbology::Single(Symbol::line(Rgba::rgb(0x4A, 0x7D, 0xA8), 1.4));
    }
    Symbology::Single(Symbol {
        fill: Rgba::rgb(0xE9, 0xDF, 0xC8),
        stroke: Rgba::rgb(0x6B, 0x75, 0x80),
        width: 0.8,
        radius: 0.0,
        shape: atlas_core::PointShape::Circle,
        icon: None,
        hatch: None,
        dash: None,
    })
}

impl AppState {
    /// 挂上一个本地瓦片目录。
    ///
    /// 默认层级按"整幅数据在该层占多少张瓦片"挑，避免一打开就是空白或者卡死。
    pub fn open_tiles(&mut self, dir: std::path::PathBuf) {
        let levels = atlas_render::tiles::TileSet::zoom_levels(&dir);
        if levels.is_empty() {
            self.push_log(format!("{} 里没有按层级编号的子目录", dir.display()));
            return;
        }
        // 用所有图层的外包算，没图层就退回全球，至少不 panic
        let mut extent = atlas_core::BBox::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for ds in self.datasets.values() {
            extent.union(&atlas_render::lonlat_bbox_to_merc(&ds.bbox));
        }
        if !extent.is_valid() {
            extent = atlas_core::BBox::new(0.0, 0.0, 1.0, 1.0);
        }
        let z = atlas_render::tiles::best_zoom(&levels, &extent, 64);
        self.tiles = Some(std::sync::Arc::new(atlas_render::tiles::TileSet::new(
            dir.clone(),
            z,
        )));
        self.tile_tex.clear();
        // 瓦片和影像底图叠在一起只会互相遮挡，挂瓦片就把影像收起来
        self.basemap = 0;
        self.basemap_image = None;
        self.basemap_tex = None;
        self.push_log(format!(
            "瓦片底图：{}（z={z}，可选 {levels:?}）",
            dir.display()
        ));
    }

    pub fn set_tiles_zoom(&mut self, z: u8) {
        if let Some(t) = &self.tiles {
            let dir = t.dir.clone();
            self.tiles = Some(std::sync::Arc::new(atlas_render::tiles::TileSet::new(
                dir.clone(),
                z,
            )));
            self.tile_tex.clear();
            // 目录里没有这一层，地图就是一片空白。不说一声，用户只会以为是
            // 瓦片没加载 —— 和"表格筛空了只剩空表"是同一类问题。
            if !atlas_render::tiles::TileSet::zoom_levels(&dir).contains(&z) {
                self.push_log(format!(
                    "{} 里没有 z={z} 这一层，地图会是空白",
                    dir.display()
                ));
            }
        }
    }

    /// 读一张 GeoTIFF 当底图。失败时返回错误给调用方记日志。
    pub fn load_basemap(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bm = atlas_io::raster::read_geotiff(path)?;
        let ext = bm.extent;
        self.push_log(format!(
            "已加载底图 {}：{}×{}，{:.4}–{:.4}°E / {:.4}–{:.4}°N",
            bm.name, bm.width, bm.height, ext.min_x, ext.max_x, ext.min_y, ext.max_y
        ));
        self.basemap_image = Some(bm);
        self.basemap_tex = None;
        Ok(())
    }

    /// 选中/取消一个要素。`additive` 为假时先清空（普通单击）。
    pub fn select_feature(&mut self, layer: atlas_core::LayerId, index: usize, additive: bool) {
        if !additive {
            self.selection.clear();
        }
        let set = self.selection.entry(layer).or_default();
        if additive && set.contains(&index) {
            set.remove(&index);
            if set.is_empty() {
                self.selection.remove(&layer);
            }
        } else {
            set.insert(index);
        }
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    pub fn selection_count(&self) -> usize {
        self.selection.values().map(|s| s.len()).sum()
    }

    /// 某图层的选中要素，按升序（页面会有固定顺序）。
    /// 选中要素的属性，供右栏「要素属性」显示。
    ///
    /// 多选时只给第一个 —— 面板是拿来核对"我点中的这块地是什么"，
    /// 列一堆属性反而看不出是哪一个。总数由调用方另外显示。
    pub fn selected_feature_attrs(&self) -> Option<(&str, Vec<(String, String)>)> {
        let (lid, idxs) = self.selection.iter().find(|(_, s)| !s.is_empty())?;
        let idx = *idxs.iter().next()?;
        let ds = self.datasets.get(lid)?;
        let name = self
            .project
            .layers
            .iter()
            .find(|l| l.id == *lid)
            .map(|l| l.name.as_str())
            .unwrap_or("");
        let f = ds.features.get(idx)?;
        let attrs = ds
            .fields
            .iter()
            .zip(f.attrs.iter())
            .map(|(fd, v)| (fd.name.clone(), v.as_str()))
            .collect();
        Some((name, attrs))
    }

    pub fn selection_of(&self, layer: atlas_core::LayerId) -> Vec<usize> {
        self.selection
            .get(&layer)
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default()
    }

    /// 当前页（1-based 游标）。
    pub fn current_page(&self) -> Option<&atlas_core::PageEntry> {
        let i = self.page_cursor.saturating_sub(1) as usize;
        self.page_index.pages.get(i)
    }

    /// 日志里的页数说明尾巴：有警告就连上，否则空串。
    ///
    /// 只写「0 页」等于没说 —— 原因（名称全空被跳过 / 条件太严）在 warning 里，
    /// 而日志正是无头诊断时唯一的出口。
    pub fn pages_note(&self) -> String {
        match &self.page_index.warning {
            Some(w) => format!("，{w}"),
            None => String::new(),
        }
    }

    pub fn page_total(&self) -> u32 {
        self.page_index.pages.len() as u32
    }

    pub fn coverage_dataset(&self) -> Option<&Arc<VectorLayer>> {
        self.project
            .series
            .coverage
            .and_then(|id| self.datasets.get(&id))
    }

    /// 由覆盖层重建页面索引，并把游标收回到有效范围。
    pub fn rebuild_pages(&mut self) {
        let series = self.project.series.clone();
        self.page_index = match series.coverage.and_then(|id| self.datasets.get(&id)) {
            Some(ds) if series.enabled => atlas_core::series::build_index(ds, &series),
            _ => atlas_core::PageIndex::default(),
        };
        let total = self.page_index.pages.len().max(1) as u32;
        self.page_cursor = self.page_cursor.clamp(1, total);
    }

    /// 新建布局时如果还没有系列配置，用当前选中图层当覆盖层。
    pub fn ensure_series(&mut self) {
        if self.project.series.enabled {
            return;
        }
        let Some(id) = self.selected_layer else {
            return;
        };
        let Some(ds) = self.datasets.get(&id) else {
            return;
        };
        let name = ds
            .fields
            .iter()
            .find(|f| f.ty == atlas_core::vector::FieldType::Text)
            .or_else(|| ds.fields.first())
            .map(|f| f.name.clone())
            .unwrap_or_default();

        self.project.series.enabled = true;
        self.project.series.coverage = Some(id);
        self.project.series.name_field = name;
        self.rebuild_pages();
        let note = self.pages_note();
        self.push_log(format!("地图系列已启用：{} 页{note}", self.page_total()));
    }
}

/// 消掉路径里的 `.` 和 `..`（纯字符串层面，不碰文件系统）。
///
/// `canonicalize` 也能做，但它会给 Windows 路径加上 `\\?\` 前缀，还会要求
/// 文件真实存在 —— 算相对路径不需要这两个条件。
fn normalize(p: &Path) -> std::path::PathBuf {
    let mut out = std::path::PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                // 已经到根了就弹不动，pop 会返回 false，路径保持不变
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// 把 `target` 写成相对 `base_dir` 的路径；不同盘符时返回 `None`。
///
/// 跨盘没有相对路径可言，调用方原样保留绝对路径。
fn to_relative(base_dir: &Path, target: &Path) -> Option<String> {
    // 先消掉 `.` 和 `..`：工程里存的相对路径回读后会拼成带 `..` 的完整路径，
    // 直接拿它算，会得出 `..\..\..\sub\..\..\samples\...` 这种绕路写法 ——
    // 能解析但没人看得懂。
    let nb = normalize(base_dir);
    let nt = normalize(target);
    let b: Vec<_> = nb.components().collect();
    let t: Vec<_> = nt.components().collect();
    // 首段是盘符（或根），不一样就没法相对
    if b.first() != t.first() {
        return None;
    }
    let common = b.iter().zip(t.iter()).take_while(|(x, y)| x == y).count();
    let mut out = std::path::PathBuf::new();
    for _ in common..b.len() {
        out.push("..");
    }
    for c in &t[common..] {
        out.push(c.as_os_str());
    }
    if out.as_os_str().is_empty() {
        return None;
    }
    Some(out.display().to_string())
}

#[cfg(test)]
mod path_tests {
    use super::to_relative;
    use std::path::Path;

    /// 按「路径分段」比较，不按字符串：Windows 分隔符是 `\`，直接比字符串
    /// 在别的平台上就是另一回事了。
    fn segs(p: Option<String>) -> Vec<String> {
        p.map(|s| {
            Path::new(&s)
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
    }

    #[test]
    fn relative_within_same_drive() {
        // base 有 D:/work/proj 三段、target 有 D:/data/... 四段，公共前缀只有盘符，
        // 所以要退两层才回到根
        let got = segs(to_relative(
            Path::new("D:/work/proj"),
            Path::new("D:/data/samples/a.shp"),
        ));
        assert_eq!(got, vec!["..", "..", "data", "samples", "a.shp"]);
    }

    #[test]
    fn relative_sibling() {
        let got = segs(to_relative(
            Path::new("D:/work"),
            Path::new("D:/work/data/a.shp"),
        ));
        assert_eq!(got, vec!["data", "a.shp"]);
    }

    #[test]
    fn dotted_input_is_normalized_first() {
        // 工程存的是相对路径，回读拼出来是带 .. 的完整路径；直接算会绕远路
        let got = segs(to_relative(
            Path::new("D:/work"),
            Path::new("D:/work/x/../data/a.shp"),
        ));
        assert_eq!(got, vec!["data", "a.shp"]);
    }

    #[test]
    fn different_drive_gives_none() {
        assert!(
            to_relative(Path::new("D:/work"), Path::new("E:/data/a.shp")).is_none(),
            "跨盘没有相对路径可言"
        );
    }
}
