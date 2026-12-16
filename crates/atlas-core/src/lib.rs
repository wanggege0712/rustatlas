//! 数据模型、页面索引与通用格式化。
//!
//! 这个 crate 刻意不依赖 egui、tiny-skia 或任何 I/O：页面索引、图例求值、表达式
//! 解析都要能在没有窗口的环境里跑单元测试。

pub mod expr;
pub mod font;
pub mod palette;
pub mod series;
pub mod vector;

pub type LayerId = u64;
pub type ElementId = u64;

// ------------------------------------------------------------------ 颜色

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub const fn to_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// 在 sRGB 空间做线性插值，`t` 会被夹到 `[0, 1]`。
    #[must_use]
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| {
            let a = f32::from(a);
            let b = f32::from(b);
            (a + (b - a) * t).round() as u8
        };
        Self {
            r: lerp(self.r, other.r),
            g: lerp(self.g, other.g),
            b: lerp(self.b, other.b),
            a: lerp(self.a, other.a),
        }
    }
}

// ------------------------------------------------------------------ 包围盒

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl BBox {
    pub const EMPTY: Self = Self {
        min_x: f64::INFINITY,
        min_y: f64::INFINITY,
        max_x: f64::NEG_INFINITY,
        max_y: f64::NEG_INFINITY,
    };

    pub const fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.min_x.is_finite()
            && self.min_y.is_finite()
            && self.max_x.is_finite()
            && self.max_y.is_finite()
            && self.min_x <= self.max_x
            && self.min_y <= self.max_y
    }

    pub fn width(&self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(&self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn center(&self) -> [f64; 2] {
        [
            (self.min_x + self.max_x) * 0.5,
            (self.min_y + self.max_y) * 0.5,
        ]
    }

    pub fn include(&mut self, x: f64, y: f64) {
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x);
        self.max_y = self.max_y.max(y);
    }

    pub fn union(&mut self, other: &Self) {
        if other.is_valid() {
            self.include(other.min_x, other.min_y);
            self.include(other.max_x, other.max_y);
        }
    }

    /// 四边各外扩 `pct`（相对于宽高）。
    #[must_use]
    /// 两个范围的交。空交集返回 `EMPTY`（`is_valid()` 为假）。
    pub fn intersect(&self, other: &Self) -> Self {
        let b = Self::new(
            self.min_x.max(other.min_x),
            self.min_y.max(other.min_y),
            self.max_x.min(other.max_x),
            self.max_y.min(other.max_y),
        );
        if b.is_valid() { b } else { Self::EMPTY }
    }

    pub fn padded(&self, pct: f64) -> Self {
        if !self.is_valid() {
            return *self;
        }
        let dx = self.width() * pct;
        let dy = self.height() * pct;
        Self::new(
            self.min_x - dx,
            self.min_y - dy,
            self.max_x + dx,
            self.max_y + dy,
        )
    }

    /// 把包围盒调成与目标宽高比一致（用于「按要素适应」保持留白均匀）。
    #[must_use]
    pub fn fit_aspect(&self, aspect: f64) -> Self {
        if !self.is_valid() || aspect <= 0.0 {
            return *self;
        }
        let mut b = *self;
        let cur = if self.height() > 0.0 {
            self.width() / self.height()
        } else {
            aspect
        };
        if cur < aspect {
            let target_w = self.height() * aspect;
            let cx = b.center()[0];
            b.min_x = cx - target_w * 0.5;
            b.max_x = cx + target_w * 0.5;
        } else {
            let target_h = self.width() / aspect;
            let cy = b.center()[1];
            b.min_y = cy - target_h * 0.5;
            b.max_y = cy + target_h * 0.5;
        }
        b
    }
}

/// 一张图标位图（RGBA8，行优先，无 padding）。
///
/// 点符号用图片时两个后端都按同一份像素落笔：屏幕端预上传成纹理，
/// 导出端直接缩成 pixmap。放在 core 是因为 atlas-io 要产出它。
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct IconImage {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

// ------------------------------------------------------------------ 符号

/// 点符号的形状。
///
/// 管线图上的起止点、告知牌、风向标、摄像头本来就该长得不一样 ——
/// 全是实心圆点的话，图例只能靠文字区分，看图的人得逐个回去对。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PointShape {
    #[default]
    Circle,
    Square,
    Triangle,
    Diamond,
    /// 警示三角：三角轮廓外加一个感叹号
    Warning,
    /// 十字：风向标、交叉口这类点位
    Cross,
    /// 房屋：建筑物、居民点
    House,
    /// 摄像头
    Camera,
    /// 旗帜：告知牌、标志点
    Flag,
}

impl PointShape {
    pub fn label(self) -> &'static str {
        match self {
            Self::Circle => "圆点",
            Self::Square => "方块",
            Self::Triangle => "三角",
            Self::Diamond => "菱形",
            Self::Warning => "警示",
            Self::Cross => "十字",
            Self::House => "房屋",
            Self::Camera => "摄像头",
            Self::Flag => "旗帜",
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Symbol {
    pub fill: Rgba,
    pub stroke: Rgba,
    pub width: f32,
    pub radius: f32,
    /// 只对点几何有意义；面、线忽略。
    ///
    /// `serde(default)`：这两个字段是后加的，早先存的工程文件里没有它们，
    /// 不给默认值就整个读不进来。
    #[serde(default)]
    pub shape: PointShape,
    /// 面填充改用线条图案（阴影线）。`None` = 实心填充。
    ///
    /// 高后果区、缓冲区这类"范围"在制图规范里普遍用斜线或交叉线填充：
    /// 实心色块会把底图遮死，而范围本身又必须有存在感。
    #[serde(default)]
    pub hatch: Option<Hatch>,
    /// 点符号的图标文件。有值时优先于 `shape`，按图片缩放绘制。
    ///
    /// 内置形状能覆盖管线图上的常见点位，但"告知牌"这类专用符号只能靠图片。
    #[serde(default)]
    pub icon: Option<String>,
    /// 虚线 `(实线段, 空白段)`，单位 pt（随 dpi 缩放）。`None` = 实线。
    /// 高后果区边界这类"范围线"普遍用粗虚线，实线会被当成管线本身。
    pub dash: Option<[f32; 2]>,
}

impl Symbol {
    pub fn polygon(fill: Rgba) -> Self {
        Self {
            fill,
            stroke: fill.with_alpha(200),
            width: 0.6,
            radius: 0.0,
            shape: PointShape::Circle,
            icon: None,
            dash: None,
            hatch: None,
        }
    }

    pub fn line(stroke: Rgba, width: f32) -> Self {
        Self {
            fill: stroke,
            stroke,
            width,
            radius: 0.0,
            shape: PointShape::Circle,
            icon: None,
            dash: None,
            hatch: None,
        }
    }

    pub fn point(fill: Rgba, radius: f32) -> Self {
        Self {
            fill,
            stroke: Rgba::rgb(255, 255, 255),
            width: 1.0,
            radius,
            shape: PointShape::Circle,
            icon: None,
            dash: None,
            hatch: None,
        }
    }

    /// 改成虚线（链式，便于在一处配置符号时顺手加）。
    pub fn dashed(mut self, on: f32, off: f32) -> Self {
        self.dash = Some([on, off]);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GeometryKind {
    Point,
    Line,
    Polygon,
}

impl GeometryKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Point => "点",
            Self::Line => "线",
            Self::Polygon => "面",
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Category {
    pub value: String,
    pub label: String,
    pub symbol: Symbol,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Symbology {
    Single(Symbol),
    Categorized {
        field: String,
        classes: Vec<Category>,
    },
    Graduated {
        field: String,
        breaks: Vec<f64>,
        colors: Vec<Rgba>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LegendKind {
    Point,
    Line,
    Polygon,
}

impl From<GeometryKind> for LegendKind {
    fn from(k: GeometryKind) -> Self {
        match k {
            GeometryKind::Point => Self::Point,
            GeometryKind::Line => Self::Line,
            GeometryKind::Polygon => Self::Polygon,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LegendItem {
    pub label: String,
    /// 与 `Symbology::key_for` 同源的标识，用来按"图上真有的类别"过滤图例。
    pub key: String,
    pub symbol: Symbol,
    pub kind: LegendKind,
}

impl Symbology {
    /// 图例条目。图层面板的内联图例、版式里的图例元素、导出 PDF 的图例
    /// 必须全部走这一个函数，否则改一次颜色三处不同步。
    pub fn items(&self, kind: GeometryKind) -> Vec<LegendItem> {
        let lk = LegendKind::from(kind);
        match self {
            Self::Single(sym) => vec![LegendItem {
                label: "全部要素".to_string(),
                key: "all".to_string(),
                symbol: sym.clone(),
                kind: lk,
            }],
            Self::Categorized { classes, .. } => classes
                .iter()
                .map(|c| LegendItem {
                    label: c.label.clone(),
                    key: c.value.clone(),
                    symbol: c.symbol.clone(),
                    kind: lk,
                })
                .collect(),
            Self::Graduated { breaks, colors, .. } => {
                let mut out = Vec::new();
                if breaks.len() < 2 || colors.is_empty() {
                    return out;
                }
                for (i, color) in colors.iter().enumerate() {
                    let Some((&lo, &hi)) = breaks.get(i..).and_then(|s| s.first().zip(s.get(1)))
                    else {
                        break;
                    };
                    out.push(LegendItem {
                        label: format!("{} – {}", compact_number(lo), compact_number(hi)),
                        key: format!("bin{i}"),
                        symbol: Symbol::polygon(*color),
                        kind: lk,
                    });
                }
                out
            }
        }
    }
}

impl Symbology {
    /// 某个要素落进哪个图例条目。与 `items()` 里的 `key` 必须一致 ——
    /// 图例过滤靠这两边对得上，否则会出现"图上有、图例没有"的情况。
    pub fn key_for(&self, ds: &crate::vector::VectorLayer, f: &crate::vector::Feature) -> String {
        match self {
            Self::Single(_) => "all".to_string(),
            Self::Categorized { field, .. } => {
                ds.attr(f, field).map(|v| v.key()).unwrap_or_default()
            }
            Self::Graduated { field, breaks, .. } => {
                let v = ds.attr(f, field).and_then(|a| a.as_f64()).unwrap_or(0.0);
                format!("bin{}", bin_index(breaks, v))
            }
        }
    }
}

/// 数值落在第几个分箱（0-based）。
pub fn bin_index(breaks: &[f64], v: f64) -> usize {
    if breaks.len() < 2 {
        return 0;
    }
    for i in 0..breaks.len() - 1 {
        if v <= breaks[i + 1] {
            return i;
        }
    }
    breaks.len() - 2
}

// ------------------------------------------------------------------ 数值格式

/// `140` / `23.6K` / `1.4B` —— 图例与状态栏共用。
pub fn compact_number(v: f64) -> String {
    let a = v.abs();
    let (scaled, suffix) = if a >= 1e12 {
        (v / 1e12, "T")
    } else if a >= 1e9 {
        (v / 1e9, "B")
    } else if a >= 1e6 {
        (v / 1e6, "M")
    } else if a >= 1e3 {
        (v / 1e3, "K")
    } else {
        (v, "")
    };
    if suffix.is_empty() {
        return format!("{}", v.round() as i64);
    }
    let s = format!("{scaled:.1}");
    let s = s.trim_end_matches(".0");
    format!("{s}{suffix}")
}

// ------------------------------------------------------------------ 图层

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SourceRef {
    /// 编译进二进制的示例数据集。
    Builtin(String),
    File(String),
    None,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub kind: GeometryKind,
    pub visible: bool,
    pub expanded: bool,
    pub symbology: Symbology,
    pub source: SourceRef,
    pub feature_count: usize,
    /// `1:min_scale` 之外不画（`None` = 无下限）。
    pub min_scale: Option<f64>,
    pub max_scale: Option<f64>,
    /// 点标注的字段组合，空表示不标。
    /// 例如 `["惠民新村", "（", 人数, "人）"]` —— `Expr` 取要素字段。
    pub label_spans: Vec<TextSpan>,
}

impl Layer {
    pub fn legend_items(&self) -> Vec<LegendItem> {
        self.symbology.items(self.kind)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LayerGroup {
    pub id: LayerId,
    pub name: String,
    pub visible: bool,
    pub expanded: bool,
    pub children: Vec<LayerId>,
}

// ------------------------------------------------------------------ 页面

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Orientation {
    Portrait,
    Landscape,
}

/// 页面外框。地图册成品普遍带一圈装饰边，纯白页面显得像草稿。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PageBorder {
    #[default]
    None,
    /// 双细线：克制，适合大部分正式出图
    Rule,
    /// 锯齿纹：图册常见的装饰边
    Zigzag,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PageSetup {
    pub width_mm: f64,
    pub height_mm: f64,
    pub orientation: Orientation,
    pub margin_mm: f64,
    pub dpi: u16,
    #[serde(default)]
    pub border: PageBorder,
}

impl Default for PageSetup {
    fn default() -> Self {
        Self {
            width_mm: 210.0,
            height_mm: 297.0,
            orientation: Orientation::Portrait,
            margin_mm: 12.0,
            border: PageBorder::None,
            dpi: 300,
        }
    }
}

impl PageSetup {
    /// 应用方向后的 (宽, 高)，单位 mm。
    pub fn size_mm(&self) -> (f64, f64) {
        let (w, h) = (self.width_mm, self.height_mm);
        match self.orientation {
            Orientation::Portrait => (w.min(h), w.max(h)),
            Orientation::Landscape => (w.max(h), w.min(h)),
        }
    }

    pub fn size_px(&self) -> (u32, u32) {
        let (w, h) = self.size_mm();
        let k = f64::from(self.dpi) / 25.4;
        ((w * k).round() as u32, (h * k).round() as u32)
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ProjectMeta {
    pub title: String,
    pub author: String,
    pub organization: String,
    pub date: String,
}

// ------------------------------------------------------------------ 地图系列

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MapFit {
    /// 按当前页要素的包围盒，`margin_pct` 为外扩比例。
    FeatureExtent {
        margin_pct: f64,
    },
    FixedScale {
        scale: f64,
        center: Option<[f64; 2]>,
    },
    FixedExtent {
        bbox: BBox,
    },
    WholeCoverage {
        margin_pct: f64,
    },
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PageQuery {
    All,
    Selection(Vec<usize>),
    Expression(String),
    ValueList(Vec<String>),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SortKey {
    pub field: String,
    pub ascending: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MapSeries {
    pub enabled: bool,
    pub coverage: Option<LayerId>,
    pub name_field: String,
    pub sort: Vec<SortKey>,
    pub query: PageQuery,
    pub page_name_template: String,
    pub skip_empty: bool,
}

impl Default for MapSeries {
    fn default() -> Self {
        Self {
            enabled: false,
            coverage: None,
            name_field: String::new(),
            sort: Vec::new(),
            query: PageQuery::All,
            page_name_template: "{atlas}_{num:03}_{name}".to_string(),
            skip_empty: true,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PageEntry {
    pub feature: usize,
    pub key: String,
    pub label: String,
    pub page_no: u32,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct PageIndex {
    pub pages: Vec<PageEntry>,
    /// 页面查询的告警（表达式写错之类）。界面直接显示这一句，
    /// 而不是让用户对着"0 页"猜。
    pub warning: Option<String>,
    pub source_rev: u64,
    pub hash: u64,
}

// ------------------------------------------------------------------ 元素

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RectMm {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl RectMm {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TextSpan {
    Literal(String),
    /// `[% ... %]` 里的表达式源文本。
    Expr(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TextElement {
    pub spans: Vec<TextSpan>,
    pub font_size_pt: f32,
    pub bold: bool,
    pub color: Rgba,
    pub align: TextAlign,
}

/// 面填充的线条图案。
fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hatch {
    /// 线角度（度）。0 = 水平，逆时针为正。
    pub angle: f32,
    /// 线间距（mm，按 A4 打印尺寸算，不随 dpi 变）。
    pub spacing_mm: f32,
    /// 再叠一组垂直方向的线，得到交叉网格。
    pub cross: bool,
}

impl Default for Hatch {
    fn default() -> Self {
        Self {
            angle: 45.0,
            spacing_mm: 2.0,
            cross: false,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MapFrame {
    pub fit: MapFit,
    pub border: bool,
    /// 画经纬网与边缘注记。默认关 —— 出图时多数人要干净底图，
    /// 要坐标的是规整的图幅产品，按需打开。
    #[serde(default)]
    pub grid: bool,
    /// 只画这个图层；`None` 表示所有可见图层。
    /// 地图册的每页地图框最终会用它锁定覆盖层。
    pub focus: Option<LayerId>,
    /// 锁定图层时，其余可见图层是否淡显为背景。
    ///
    /// 关掉的话，高后果区页面就只剩一个色块 —— 管线、敏感点全没了，
    /// 而"这片区在管线哪一侧"正是图册要回答的事。默认开。
    #[serde(default = "default_true")]
    pub context_layers: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LegendElement {
    pub title: Option<String>,
    pub font_size_pt: f32,
    pub columns: u8,
    /// 符号色块相对默认尺寸的倍数。
    ///
    /// 图例里 10×6 mm 的方块在 A4 上偏小，缩到 0.6 倍又会糊；给一个可调倍数
    /// 比再开几个字段直白。
    #[serde(default = "default_symbol_scale")]
    pub symbol_scale: f32,
}

/// 老工程文件里没有 `symbol_scale`，缺省按 1 倍读 —— `f32` 的 0.0 会让图例
/// 里的符号缩成一个点。
fn default_symbol_scale() -> f32 {
    1.0
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum ElementKind {
    MapFrame(MapFrame),
    Legend(LegendElement),
    Text(TextElement),
    ScaleBar,
    NorthArrow,
    Overview,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Element {
    pub id: ElementId,
    pub name: String,
    pub rect: RectMm,
    pub visible: bool,
    pub locked: bool,
    pub z: i32,
    pub kind: ElementKind,
    /// 定位指示器显示哪些图层；`None` = 全部可见图层。
    ///
    /// 工程图层一多，索引图会挤成一团线——管线图册里通常只留管线、高后果区和
    /// 敏感点三层，其余（如规划线、行政区界）在索引图上没有意义。
    #[serde(default)]
    pub overview_layers: Option<Vec<LayerId>>,
}

// ------------------------------------------------------------------ 工程

/// 影像底图：一张已配准的 RGB 影像 + 它的经纬度范围。
///
/// 底图不进图层树：它没有符号化、不参与图例，只是垫在最下面的背景。
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Basemap {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// 影像覆盖的经纬度范围。
    pub extent: BBox,
    /// RGB8，行优先，长度 = width × height × 3。
    pub rgb: Vec<u8>,
}

/// 工程里记住的瓦片底图。只存目录与层级 —— 瓦片本身是外部数据，
/// 存进工程文件既没意义也存不下。
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TileBasemapRef {
    /// 相对工程文件的路径（跨盘时是绝对路径），和 shp 一个规矩。
    pub dir: String,
    pub z: u8,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Project {
    pub version: u32,
    pub meta: ProjectMeta,
    pub page: PageSetup,
    pub layers: Vec<Layer>,
    pub groups: Vec<LayerGroup>,
    pub series: MapSeries,
    pub elements: Vec<Element>,
    /// 瓦片底图；`None` 表示没挂。加了 `serde(default)`，早先存的工程照样能开。
    #[serde(default)]
    pub tiles: Option<TileBasemapRef>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            version: 1,
            meta: ProjectMeta::default(),
            page: PageSetup::default(),
            layers: Vec::new(),
            groups: Vec::new(),
            series: MapSeries::default(),
            elements: Vec::new(),
            tiles: None,
        }
    }
}

// ------------------------------------------------------------------ 测试

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_number_formats() {
        assert_eq!(compact_number(140.0), "140");
        assert_eq!(compact_number(23_600_000.0), "23.6M");
        assert_eq!(compact_number(1_397_715_000.0), "1.4B");
        assert_eq!(compact_number(500.0), "500");
    }

    #[test]
    fn graduated_items_pair_breaks_and_colors() {
        let sym = Symbology::Graduated {
            field: "pop_est".into(),
            breaks: vec![140.0, 23.6e6, 1.4e9],
            colors: vec![Rgba::rgb(1, 2, 3), Rgba::rgb(4, 5, 6)],
        };
        let items = sym.items(GeometryKind::Polygon);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].label, "140 – 23.6M");
        assert_eq!(items[1].label, "23.6M – 1.4B");
    }

    #[test]
    fn bbox_fit_aspect_expands_the_shorter_side() {
        let b = BBox::new(0.0, 0.0, 10.0, 10.0);
        let f = b.fit_aspect(2.0);
        assert!((f.width() - 20.0).abs() < 1e-9);
        assert!((f.height() - 10.0).abs() < 1e-9);
    }
}
