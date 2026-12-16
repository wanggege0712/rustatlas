//! 通用地图绘制：把图层数据画到任意 `Canvas` 上。
//!
//! 地图视图和版式地图框都走这一个函数。差别只有 view 的 extent 和
//! `unit_scale`（屏幕 1.0，300 dpi 约 3.1），所以导出不会比预览多出或少掉符号。

use std::collections::HashMap;
use std::sync::Arc;

use atlas_core::vector::{Feature, Geom, VectorLayer};
use atlas_core::{GeometryKind, Layer, LayerId, Rgba, Symbol, Symbology};

use crate::canvas::{Anchor, Canvas, RectPx, Rings};
use crate::{ScreenRect, View, project};

#[derive(Clone, Copy, Debug)]
pub struct MapOptions {
    pub ocean: Rgba,
    pub graticule: Option<Rgba>,
    pub labels: bool,
    /// 点半径、线宽、字号的比例。屏幕预览 1.0，300 dpi 约 3.13。
    pub unit_scale: f32,
    pub label_color: Rgba,
    /// 地图册的"这一页讲谁"：`(图层, 要素下标)`。其余要素淡化，
    /// 让当前要素从一群同色块里跳出来。
    pub focus_feature: Option<(LayerId, usize)>,
    /// 整体淡化这一遍。地图框里用它把"周围环境图层"压下去：正片只留给
    /// 锁定的那一层，但页面上仍能看到管线和敏感点。
    pub dim_all: bool,
}

impl Default for MapOptions {
    fn default() -> Self {
        Self {
            ocean: Rgba::rgb(0xE8, 0xF0, 0xF8),
            graticule: Some(Rgba::new(0xD3, 0xDD, 0xE8, 255)),
            labels: true,
            unit_scale: 1.0,
            label_color: Rgba::rgb(0x54, 0x5F, 0x6B),
            focus_feature: None,
            dim_all: false,
        }
    }
}

/// 一次绘制的统计。
///
/// 动态图例不靠这里收集：`compose` 用地图框 extent 与要素 bbox 求交，
/// 比"画的时候顺手记一笔"更直接，也不受绘制顺序影响。
#[derive(Default)]
pub struct Drawn {
    pub features: usize,
}

/// 画所有可见图层。
pub fn draw(
    c: &mut dyn Canvas,
    view: &View,
    layers: &[Layer],
    datasets: &HashMap<LayerId, Arc<VectorLayer>>,
    opts: &MapOptions,
    // 选中的要素，画在所有图层之上（点选后要能一眼看见选中了谁）。
    selection: &[(LayerId, usize)],
) -> Drawn {
    let mut drawn = Drawn::default();

    if let Some(g) = opts.graticule {
        graticule(c, view, g);
    }

    for layer in layers {
        if !layer.visible {
            continue;
        }
        let Some(ds) = datasets.get(&layer.id) else {
            continue;
        };
        for (i, f) in ds.features.iter().enumerate() {
            let mut st = resolve_style(layer, ds, f, opts.unit_scale);
            if opts.dim_all {
                // 填充压得很淡（它是背景），线/点只压一半：图上要看得见管线
                st.fill = dimmed_keep(st.fill, 0.18);
                st.stroke = dimmed_keep(st.stroke, 0.55);
            } else if opts
                .focus_feature
                .is_some_and(|(lid, fi)| lid == layer.id && i != fi)
            {
                st.fill = dimmed(st.fill);
                st.stroke = dimmed(st.stroke);
            }
            draw_geom(c, view, &f.geom, st, opts.unit_scale);
            drawn.features += 1;
        }
        // 三种几何都能挂标注了，不再按几何类型筛
        if opts.labels {
            label_features(c, view, layer, ds, opts);
        }
    }

    // 选中框画在最上层：被别的图层盖住的话，点选就没有反馈了。
    const SELECT: Rgba = Rgba::rgb(0xE0, 0x7B, 0x1F);
    for (lid, fi) in selection {
        let Some(ds) = datasets.get(lid) else {
            continue;
        };
        let Some(f) = ds.features.get(*fi) else {
            continue;
        };
        match to_screen_geom(view, &f.geom) {
            ScreenGeom::Polygons(rings) => c.stroke_poly(&rings, SELECT, 1.8 * opts.unit_scale),
            ScreenGeom::Line(pts) => {
                if pts.len() >= 2 {
                    c.stroke_line(&pts, SELECT, 1.8 * opts.unit_scale);
                }
            }
            ScreenGeom::Point(p) => {
                c.stroke_circle(p, 5.0 * opts.unit_scale, SELECT, 1.6 * opts.unit_scale)
            }
        }
    }
    drawn
}

/// 面填充图案：按角度旋转后做扫描线，逐行取交点两两成段。
///
/// 环是外环内环混排的，正好符合奇偶规则：交点排序后第 1-2、3-4… 段在面内，
/// 内环自然被挖空，不必单独判断包含关系。
fn hatch_segments(
    rings: &[Vec<[f32; 2]>],
    angle_deg: f32,
    spacing: f32,
) -> Vec<([f32; 2], [f32; 2])> {
    let mut out = Vec::new();
    if rings.is_empty() || spacing < 1.0 {
        return out;
    }
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    // 旋转 -angle：让扫描线在旋转后的坐标系里是水平的
    let rot = |p: [f32; 2]| [p[0] * cos + p[1] * sin, -p[0] * sin + p[1] * cos];
    let unrot = |p: [f32; 2]| [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos];
    let rot_rings: Vec<Vec<[f32; 2]>> = rings
        .iter()
        .map(|r| r.iter().map(|p| rot(*p)).collect())
        .collect();

    let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
    for r in &rot_rings {
        for p in r {
            min_y = min_y.min(p[1]);
            max_y = max_y.max(p[1]);
        }
    }
    if !min_y.is_finite() || max_y <= min_y {
        return out;
    }

    let mut y = (min_y / spacing).ceil() * spacing;
    while y <= max_y {
        let mut xs: Vec<f32> = Vec::new();
        for r in &rot_rings {
            for i in 0..r.len() {
                let a = r[i];
                let b = r[(i + 1) % r.len()];
                // 半开区间判据，顶点正好落在扫描线上时不会算两次
                if (a[1] <= y) != (b[1] <= y) {
                    let t = (y - a[1]) / (b[1] - a[1]);
                    xs.push(a[0] + (b[0] - a[0]) * t);
                }
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks_exact(2) {
            out.push((unrot([pair[0], y]), unrot([pair[1], y])));
        }
        y += spacing;
    }
    out
}

pub(crate) fn hatch_fill(
    c: &mut dyn Canvas,
    rings: &[Vec<[f32; 2]>],
    color: Rgba,
    angle_deg: f32,
    spacing: f32,
    width: f32,
) {
    for (a, b) in hatch_segments(rings, angle_deg, spacing) {
        c.stroke_line(&[a, b], color, width);
    }
}

/// 把折线按虚线模式切成一段段实线段。
///
/// tiny-skia 没有 dash 的路径效果，egui 的 `dashed_line` 又只在 painter 上，
/// 所以统一在几何层切 —— 两个后端拿到的是同一批线段，屏幕与出图不会不一样。
fn dash_segments(pts: &[[f32; 2]], dash: [f32; 2], closed: bool) -> Vec<([f32; 2], [f32; 2])> {
    let on = dash[0].max(0.5);
    let off = dash[1].max(0.5);
    let mut out: Vec<([f32; 2], [f32; 2])> = Vec::new();
    let n = pts.len();
    if n < 2 {
        return out;
    }
    let mut drawing = true;
    let mut left = on;
    let edges = if closed { n } else { n - 1 };
    for i in 0..edges {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let seg = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if seg <= f32::EPSILON {
            continue;
        }
        let mut t = 0.0;
        while t < seg {
            let step = left.min(seg - t);
            if drawing {
                let t0 = t / seg;
                let t1 = (t + step) / seg;
                out.push((
                    [a[0] + (b[0] - a[0]) * t0, a[1] + (b[1] - a[1]) * t0],
                    [a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1],
                ));
            }
            t += step;
            left -= step;
            if left <= 1e-4 {
                drawing = !drawing;
                left = if drawing { on } else { off };
            }
        }
    }
    out
}

/// 经纬网 + 度分注记。屏幕地图视图与出图共用这一份。
///
/// 为什么是经纬网不是方里网：整条管线跑在 Web Mercator 上，经线纬线在这里都是
/// 直线，画出来跟投影严格一致；公里网在 Mercator 里是弯的，逐条反算既慢又会跟
/// 矢量层错位。
///
/// 边界取 `view.screen` —— 调用方（地图框或地图视图）自己决定画在哪块区域上。
pub fn graticule(c: &mut dyn Canvas, view: &View, line: Rgba) {
    let k = c.px_per_mm();
    let r = RectPx::new(view.screen.x, view.screen.y, view.screen.w, view.screen.h);
    // Mercator 的 y 向下：min_y 是北边、max_y 是南边，别把两极弄反
    let (lon_w, lat_n) = {
        let [lo, la] = crate::unproject(view.extent.min_x, view.extent.min_y);
        (lo, la)
    };
    let (lon_e, lat_s) = {
        let [lo, la] = crate::unproject(view.extent.max_x, view.extent.max_y);
        (lo, la)
    };
    if !lon_e.is_finite() || !lat_n.is_finite() || lon_e <= lon_w || lat_n <= lat_s {
        return;
    }

    // 步长从一张"好看的刻度表"里挑：度数整、分整，比按 1/6 自适应出个
    // 0.0731° 强得多
    const STEPS: [f64; 11] = [
        1.0 / 3600.0, // 1″
        10.0 / 3600.0,
        30.0 / 3600.0,
        1.0 / 60.0, // 1′
        5.0 / 60.0,
        10.0 / 60.0,
        0.5,
        1.0,
        2.0,
        5.0,
        10.0,
    ];
    let pick = |span: f64| -> f64 {
        for s in STEPS {
            if span / s <= 6.5 {
                return s;
            }
        }
        *STEPS.last().expect("steps")
    };
    let (sx, sy) = (pick(lon_e - lon_w), pick(lat_n - lat_s));

    let ink = Rgba::rgb(0x46, 0x50, 0x5D);
    let size = crate::canvas::pt_to_px(6.0, k).max(6.0);
    let mut x = (lon_w / sx).ceil() * sx;
    while x <= lon_e {
        let [px, _] = view.to_screen(project(x, 0.0)[0], view.extent.min_y);
        c.stroke_line(&[[px, r.y], [px, r.bottom()]], line, 0.35 * k);
        // 左下角的经度注记会和纬度注记挤在一起，让开一个字的宽度
        if px > r.x + 5.0 * k {
            let label = deg_label(x, sx, 'E', 'W');
            c.text(
                &label,
                [px, r.bottom() - 1.0 * k],
                size,
                ink,
                Anchor::Middle,
            );
        }
        x += sx;
    }
    // 从南往北扫：起点取南边界向上取整到最近的刻度
    let mut y = (lat_s / sy).ceil() * sy;
    while y <= lat_n {
        let [_, py] = view.to_screen(view.extent.min_x, project(0.0, y)[1]);
        c.stroke_line(&[[r.x, py], [r.right(), py]], line, 0.35 * k);
        if py < r.bottom() - 3.0 * k {
            let label = deg_label(y, sy, 'N', 'S');
            c.text(
                &label,
                [r.x + 1.2 * k, py - 1.0 * k],
                size,
                ink,
                Anchor::Start,
            );
        }
        y += sy;
    }
}

/// 按步长决定注记精度：整度写 `102°E`，到分写 `102°06′E`，到秒再补秒。
pub fn deg_label(v: f64, step: f64, pos: char, neg: char) -> String {
    let hemi = if v >= 0.0 { pos } else { neg };
    let a = v.abs();
    let d = a.floor();
    if step >= 1.0 - 1e-9 {
        return format!("{:.0}°{hemi}", d);
    }
    let m = (a - d) * 60.0;
    if step >= 1.0 / 60.0 - 1e-9 {
        return format!("{:.0}°{:02.0}′{hemi}", d, m);
    }
    let mm = m.floor();
    let ss = (m - mm) * 60.0;
    format!("{:.0}°{:02.0}′{:02.0}″{hemi}", d, mm, ss)
}

/// 旧的固定 30° 版本已被上面那份取代：30° 步长在小比例尺图上等于没画网格。

#[derive(Clone)]
pub struct Style {
    pub fill: Rgba,
    pub stroke: Rgba,
    pub width: f32,
    pub radius: f32,
    /// 点符号形状；面和线忽略。
    pub shape: atlas_core::PointShape,
    /// 点符号图标路径；有值时优先于形状。
    pub icon: Option<String>,
    /// 虚线 `(实线, 空白)`，此处已经是像素（乘过 unit_scale）。
    pub dash: Option<[f32; 2]>,
    /// 面填充图案：`(角度, 间距像素, 是否交叉)`。
    pub hatch: Option<(f32, f32, bool)>,
}

pub fn resolve_style(layer: &Layer, ds: &VectorLayer, f: &Feature, unit_scale: f32) -> Style {
    let from_symbol = |s: &Symbol| Style {
        fill: s.fill,
        stroke: s.stroke,
        width: (s.width * unit_scale).max(0.35),
        radius: (s.radius * unit_scale).max(1.2),
        shape: s.shape,
        icon: s.icon.clone(),
        dash: s.dash.map(|d| [d[0] * unit_scale, d[1] * unit_scale]),
        hatch: s.hatch.map(|h| {
            // 间距按 pt 存（1 pt ≈ 0.353 mm），乘 unit_scale 才是屏幕/打印像素
            (
                h.angle,
                (h.spacing_mm * 2.8346 * unit_scale).max(3.0),
                h.cross,
            )
        }),
    };

    match &layer.symbology {
        Symbology::Single(s) => from_symbol(s),
        Symbology::Categorized { field, classes } => {
            let key = ds.attr(f, field).map(|v| v.key()).unwrap_or_default();
            match classes.iter().find(|c| c.value == key) {
                Some(c) => from_symbol(&c.symbol),
                None => from_symbol(
                    &classes.first().map(|c| c.symbol.clone()).unwrap_or(Symbol {
                        dash: None,
                        fill: Rgba::rgb(0xD8, 0xDD, 0xE3),
                        stroke: Rgba::rgb(0x8A, 0x93, 0x9C),
                        width: 0.6,
                        radius: 3.0,
                        shape: atlas_core::PointShape::Circle,
                        icon: None,
                        hatch: None,
                    }),
                ),
            }
        }
        Symbology::Graduated {
            field,
            breaks,
            colors,
        } => {
            let v = ds.attr(f, field).and_then(|a| a.as_f64()).unwrap_or(0.0);
            let fill = bin_color(breaks, colors, v);
            Style {
                fill,
                stroke: Rgba::rgb(0x92, 0x9C, 0xA6),
                width: 0.5 * unit_scale,
                dash: None,
                hatch: None,
                shape: atlas_core::PointShape::Circle,
                icon: None,
                radius: if layer.kind == GeometryKind::Point {
                    (1.5 + (v.max(0.0) / 4.0e7).sqrt() as f32 * 3.2) * unit_scale
                } else {
                    0.0
                },
            }
        }
    }
}

pub fn bin_color(breaks: &[f64], colors: &[Rgba], v: f64) -> Rgba {
    if colors.is_empty() {
        return Rgba::rgb(200, 200, 200);
    }
    // 分箱规则只有 `atlas_core::bin_index` 一份：图例的 key（`binN`）和这里的
    // 颜色必须落在同一个箱里，否则会出现"图上是第 3 档、图例标成第 2 档"。
    let i = atlas_core::bin_index(breaks, v).min(colors.len() - 1);
    colors[i]
}

/// 几何投影到屏幕后的形态。
///
/// `lon/lat → Mercator → 像素` 这条链只在这里走一次。高亮、标注之类如果自己
/// 再拼一遍 `project` + `to_screen`，很容易漏掉"to_screen 收的是投影后坐标"
/// 这一步（描边就此画到几千万像素之外）。
pub(crate) enum ScreenGeom {
    Polygons(Rings),
    Line(Vec<[f32; 2]>),
    Point([f32; 2]),
}

pub(crate) fn to_screen_geom(view: &View, geom: &Geom) -> ScreenGeom {
    match geom {
        Geom::Polygon(rings) => ScreenGeom::Polygons(
            rings
                .iter()
                .map(|ring| {
                    ring.iter()
                        .map(|p| view.lonlat_to_screen(p[0], p[1]))
                        .collect()
                })
                .collect(),
        ),
        Geom::Line(pts) => ScreenGeom::Line(
            pts.iter()
                .map(|p| view.lonlat_to_screen(p[0], p[1]))
                .collect(),
        ),
        Geom::Point(p) => ScreenGeom::Point(view.lonlat_to_screen(p[0], p[1])),
    }
}

/// 淡化：降饱和并向纸色靠，保留一点原色，邻居才不会被当成"没有数据"。
fn dimmed(c: Rgba) -> Rgba {
    dimmed_keep(c, 0.30)
}

/// 淡化但保留给定比例的原色。环境图层的**线**用更高的保留率：线本来就细，
/// 压到 30% 在 300 dpi 下几乎看不见，管线就白画了。
fn dimmed_keep(c: Rgba, keep: f32) -> Rgba {
    const PAPER: [u8; 3] = [0xF7, 0xF7, 0xF5];
    let mix =
        |v: u8, p: u8| -> u8 { (f32::from(v) * keep + f32::from(p) * (1.0 - keep)).round() as u8 };
    Rgba::new(
        mix(c.r, PAPER[0]),
        mix(c.g, PAPER[1]),
        mix(c.b, PAPER[2]),
        c.a,
    )
}

fn draw_geom(c: &mut dyn Canvas, view: &View, geom: &Geom, st: Style, unit_scale: f32) {
    match to_screen_geom(view, geom) {
        ScreenGeom::Polygons(screen) => {
            match st.hatch {
                // 有图案时只画线：实心底色会把底图整块盖住，那就失去"范围"的意义了
                Some((angle, spacing, cross)) => {
                    // 用描边色而不是填充色：填充色多半很淡（米白、浅灰），画成细线
                    // 几乎看不见；描边色本来就是这类要素的线色，高后果区的红正合适。
                    let w = (st.width * 0.6).max(0.4 * unit_scale);
                    hatch_fill(c, &screen, st.stroke, angle, spacing, w);
                    if cross {
                        hatch_fill(c, &screen, st.stroke, angle + 90.0, spacing, w);
                    }
                }
                None => c.fill_poly(&screen, st.fill),
            }
            if st.width > 0.0 {
                match st.dash {
                    Some(d) => {
                        for ring in &screen {
                            for (a, b) in dash_segments(ring, d, true) {
                                c.stroke_line(&[a, b], st.stroke, st.width);
                            }
                        }
                    }
                    None => c.stroke_poly(&screen, st.stroke, st.width),
                }
            }
        }
        ScreenGeom::Line(screen) => {
            if screen.len() < 2 {
                return;
            }
            let w = st.width.max(0.5 * unit_scale);
            match st.dash {
                Some(d) => {
                    for (a, b) in dash_segments(&screen, d, false) {
                        c.stroke_line(&[a, b], st.stroke, w);
                    }
                }
                None => c.stroke_line(&screen, st.stroke, w),
            }
        }
        ScreenGeom::Point(c2) => {
            crate::shape::draw_point(
                c,
                st.shape,
                st.icon.as_deref(),
                c2,
                st.radius * unit_scale,
                st.fill,
                st.stroke,
                (0.8 * unit_scale).max(0.4),
            );
        }
    }
}

/// 点标注：文字由 `layer.label_spans` 拼出（可含字段），带白描边压在影像上也看得清。
fn label_features(
    c: &mut dyn Canvas,
    view: &View,
    layer: &Layer,
    ds: &VectorLayer,
    opts: &MapOptions,
) {
    if layer.label_spans.is_empty() {
        return;
    }
    let size = 9.5 * opts.unit_scale;
    let halo = (size * 0.16).max(1.0);
    let mut placed: Vec<[f32; 4]> = Vec::new();
    for f in ds.features.iter().take(60) {
        let text = label_text(&layer.label_spans, ds, f);
        if text.trim().is_empty() {
            continue;
        }
        let (w, h) = c.measure(&text, size);
        // 点和面各自找位置：点挂在符号右侧，面写在质心上居中。
        let box_ = match (&f.geom, layer.kind) {
            (Geom::Point(p), _) => {
                let [x, y] = project(p[0], p[1]);
                let [sx, sy] = view.to_screen(x, y);
                // 标签放点的右侧偏上，避免压住符号本身。
                [
                    sx + 5.0 * opts.unit_scale,
                    sy - h - 2.0 * opts.unit_scale,
                    w,
                    h,
                ]
            }
            (Geom::Polygon(rings), _) => {
                let Some([mx, my]) = polygon_center(rings) else {
                    continue;
                };
                let [sx, sy] = view.to_screen(mx, my);
                [sx - w * 0.5, sy - h * 0.5, w, h]
            }
            (Geom::Line(pts), _) => {
                let Some([mx, my]) = line_midpoint(pts) else {
                    continue;
                };
                let [x, y] = project(mx, my);
                let [sx, sy] = view.to_screen(x, y);
                // 水平放置：Canvas 还没有文字旋转能力。桩号、区段名这类短标注
                // 水平放在线中点上方已经够用，不会像斜排那样压住线路走向。
                [sx - w * 0.5, sy - h - 2.4 * opts.unit_scale, w, h]
            }
        };
        if placed.iter().any(|o| overlaps(o, &box_)) {
            continue;
        }
        placed.push(box_);
        // 四向偏移画白字当描边：tiny-skia 与 egui 都没有文字描边，
        // 用几何偏移换取两端一致的表现。
        for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
            c.text(
                &text,
                [box_[0] + dx * halo, box_[1] + dy * halo],
                size,
                Rgba::rgb(255, 255, 255),
                crate::canvas::Anchor::Start,
            );
        }
        c.text(
            &text,
            [box_[0], box_[1]],
            size,
            opts.label_color,
            crate::canvas::Anchor::Start,
        );
    }
}

/// 折线上按长度算的中点（经纬度）。空线或零长度返回 `None`。
///
/// 按**长度**而不是顶点序号：多段线的顶点疏密不均，取中间那个顶点会偏到
/// 拐点上去。
fn line_midpoint(pts: &[[f64; 2]]) -> Option<[f64; 2]> {
    if pts.len() < 2 {
        return None;
    }
    let mut total = 0.0;
    for w in pts.windows(2) {
        total += ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
    }
    if total <= f64::EPSILON {
        return None;
    }
    let half = total * 0.5;
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let seg = ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
        if acc + seg >= half {
            let t = if seg > f64::EPSILON {
                (half - acc) / seg
            } else {
                0.0
            };
            return Some([
                w[0][0] + (w[1][0] - w[0][0]) * t,
                w[0][1] + (w[1][1] - w[0][1]) * t,
            ]);
        }
        acc += seg;
    }
    pts.last().copied()
}

/// 面标注的落点：面积最大那一环的质心（投影到 Mercator 之后再算，
/// 屏幕上是线性的，算出来的点就落在视觉中心）。
///
/// 凹多边形的质心可能落到图形外，但高后果区这类沿管线的带状面实际上都是
/// 凸或近似凸的；真落到外面时标注会偏，比完全不标还是好认。
fn polygon_center(rings: &[Vec<[f64; 2]>]) -> Option<[f64; 2]> {
    let area = |ring: &[[f64; 2]]| -> f64 {
        let mut a = 0.0;
        for i in 0..ring.len() {
            let [x0, y0] = ring[i];
            let [x1, y1] = ring[(i + 1) % ring.len()];
            a += x0 * y1 - x1 * y0;
        }
        a * 0.5
    };
    let ring = rings
        .iter()
        .max_by(|a, b| {
            area(a)
                .abs()
                .partial_cmp(&area(b).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?
        .clone();
    if ring.len() < 3 {
        return None;
    }
    let pts: Vec<[f64; 2]> = ring.iter().map(|p| project(p[0], p[1])).collect();
    let a = area(&pts);
    if a.abs() < 1e-15 {
        return None;
    }
    let (mut cx, mut cy) = (0.0, 0.0);
    for i in 0..pts.len() {
        let [x0, y0] = pts[i];
        let [x1, y1] = pts[(i + 1) % pts.len()];
        let cross = x0 * y1 - x1 * y0;
        cx += (x0 + x1) * cross;
        cy += (y0 + y1) * cross;
    }
    Some([cx / (6.0 * a), cy / (6.0 * a)])
}

/// 按 span 拼标注文字：`Literal` 原样、`Expr` 取要素字段。
fn label_text(spans: &[atlas_core::TextSpan], ds: &VectorLayer, f: &Feature) -> String {
    let mut out = String::new();
    for sp in spans {
        match sp {
            atlas_core::TextSpan::Literal(t) => out.push_str(t),
            atlas_core::TextSpan::Expr(name) => {
                if let Some(i) = ds.field_index(name)
                    && let Some(v) = f.attrs.get(i)
                {
                    out.push_str(&v.as_str());
                }
            }
        }
    }
    out
}

fn overlaps(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// 从经纬度包围盒算一个 Web Mercator 视图范围。
pub fn extent_for_bbox(bbox: &atlas_core::BBox, aspect: f64) -> atlas_core::BBox {
    let [x0, y0] = project(bbox.min_x, bbox.max_y);
    let [x1, y1] = project(bbox.max_x, bbox.min_y);
    let mut b = atlas_core::BBox::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)).padded(0.04);
    // 点要素的 bbox 宽高都是 0，外扩 4% 还是 0 —— 地图框会退化成一条线，
    // 逐点出图就得到一页空白。给一个最小视野。
    // 4e-4 的归一化 Mercator 约合 0.14° 经度（赤道约 15 km），够看点位周边环境。
    const MIN_SPAN: f64 = 4e-4;
    let [cx, cy] = b.center();
    if b.width() < MIN_SPAN {
        b.min_x = cx - MIN_SPAN * 0.5;
        b.max_x = cx + MIN_SPAN * 0.5;
    }
    if b.height() < MIN_SPAN {
        b.min_y = cy - MIN_SPAN * 0.5;
        b.max_y = cy + MIN_SPAN * 0.5;
    }
    b.fit_aspect(aspect.max(0.05))
}

/// 由视口尺寸构造 `View`。
pub fn view_for(extent: atlas_core::BBox, screen: ScreenRect) -> View {
    let aspect = f64::from(screen.w / screen.h.max(1.0));
    View {
        extent: extent.fit_aspect(aspect),
        screen,
    }
}

/// 1/2/5 × 10ⁿ 里最接近目标像素长度的那个，返回（米, 像素）。
pub fn nice_length(mpp: f64, target_px: f32) -> (f64, f32) {
    let target_m = mpp * f64::from(target_px);
    if !target_m.is_finite() || target_m <= 0.0 {
        return (0.0, 0.0);
    }
    let exp = target_m.log10().floor();
    let base = 10f64.powf(exp);
    let n = target_m / base;
    let mult = if n < 1.5 {
        1.0
    } else if n < 3.5 {
        2.0
    } else if n < 7.5 {
        5.0
    } else {
        10.0
    };
    let meters = mult * base;
    (meters, (meters / mpp) as f32)
}

pub fn format_distance(m: f64) -> String {
    if m >= 1000.0 {
        let km = m / 1000.0;
        if km >= 100.0 {
            format!("{km:.0} km")
        } else {
            format!("{km:.1} km")
        }
    } else {
        format!("{m:.0} m")
    }
}

#[cfg(test)]
mod tests {
    use super::{hatch_segments, line_midpoint, polygon_center};

    /// 轴对齐矩形的质心 = 投影后两个对角点的平均。
    ///
    /// 注意**不是** `project(中心纬度)`：Mercator 的 y 对纬度是非线性的，
    /// 矩形投影后仍居中，但"中心纬度"投影出来的点并不在中间。
    fn rect_center(lon0: f64, lat0: f64, lon1: f64, lat1: f64) -> [f64; 2] {
        let [x0, y0] = crate::project(lon0, lat0);
        let [x1, y1] = crate::project(lon1, lat1);
        [(x0 + x1) * 0.5, (y0 + y1) * 0.5]
    }

    #[test]
    fn polygon_center_of_square_is_its_middle() {
        let ring = vec![[102.0, 23.0], [102.1, 23.0], [102.1, 23.1], [102.0, 23.1]];
        let [cx, cy] = polygon_center(&[ring]).expect("质心");
        let [ex, ey] = rect_center(102.0, 23.0, 102.1, 23.1);
        assert!((cx - ex).abs() < 1e-6, "{cx} vs {ex}");
        assert!((cy - ey).abs() < 1e-6, "{cy} vs {ey}");
    }

    #[test]
    fn polygon_center_takes_the_largest_ring() {
        // 外环大、内环小：标注该落在外环的质心上，不能被内环带跑
        let outer = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let hole = vec![[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]];
        let [cx, cy] = polygon_center(&[hole, outer]).expect("质心");
        let [ex, ey] = rect_center(0.0, 0.0, 10.0, 10.0);
        assert!((cx - ex).abs() < 1e-6, "{cx} vs {ex}");
        assert!((cy - ey).abs() < 1e-6, "{cy} vs {ey}");
    }

    #[test]
    fn hatch_fills_square_with_expected_line_count() {
        let square = vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]];
        // 水平线、间距 10：y = 0,10,…,90 共 10 条。
        // y=100 正好落在外环顶边上，两条边同时"在线上"，半开判据不算交点 ——
        // 这是有意的，否则每条正好压边的扫描线都会重复计数。
        let segs = hatch_segments(&square, 0.0, 10.0);
        assert_eq!(segs.len(), 10);
        // 每条都横跨整个正方形
        for (a, b) in &segs {
            assert!((a[0] - 0.0).abs() < 1e-3, "起点 x 应在 0：{a:?}");
            assert!((b[0] - 100.0).abs() < 1e-3, "终点 x 应在 100：{b:?}");
        }
    }

    #[test]
    fn hatch_skips_holes() {
        let outer = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
        // 内环 40..60：y=50 那条线会被切成两段
        let hole = vec![[40.0, 40.0], [60.0, 40.0], [60.0, 60.0], [40.0, 60.0]];
        // 间距 25 → y = 0/25/50/75/100；只有 y=50 穿过内环，被切成两段
        let segs = hatch_segments(&[outer, hole], 0.0, 25.0);
        assert_eq!(segs.len(), 5, "四条整段 + y=50 的两段");
        let mid: Vec<_> = segs
            .iter()
            .filter(|(a, _)| (a[1] - 50.0).abs() < 1e-3)
            .collect();
        assert_eq!(mid.len(), 2, "y=50 应是两段");
    }

    #[test]
    fn line_midpoint_is_measured_by_length() {
        // 三段等长：中点在正中央 (5,0)
        let pts = [[0.0, 0.0], [5.0, 0.0], [10.0, 0.0]];
        let [x, y] = line_midpoint(&pts).expect("中点");
        assert!((x - 5.0).abs() < 1e-9 && y.abs() < 1e-9, "{x},{y}");
    }

    #[test]
    fn line_midpoint_does_not_land_on_vertex_count() {
        // 顶点疏密不均：按顶点序号取"中间那个"是 (1,0)；按长度应是 (5,0)
        // —— 总长 10，一半落在第二段（1→10）的 4/9 处。
        let pts = [[0.0, 0.0], [1.0, 0.0], [10.0, 0.0]];
        let [x, _] = line_midpoint(&pts).expect("中点");
        assert!((x - 5.0).abs() < 1e-9, "应为 5，实际 {x}");
    }

    #[test]
    fn degenerate_line_has_no_midpoint() {
        assert!(line_midpoint(&[[0.0, 0.0]]).is_none());
        assert!(line_midpoint(&[[1.0, 1.0], [1.0, 1.0]]).is_none());
    }

    #[test]
    fn degenerate_ring_has_no_center() {
        // 两个点连不成面
        assert!(polygon_center(&[vec![[0.0, 0.0], [1.0, 1.0]]]).is_none());
    }
}

#[cfg(test)]
mod extent_tests {
    use super::extent_for_bbox;
    use atlas_core::BBox;

    #[test]
    fn point_bbox_gets_a_usable_extent() {
        // 点要素：宽高皆为 0
        let e = extent_for_bbox(&BBox::new(102.1, 23.0, 102.1, 23.0), 1.0);
        assert!(e.is_valid());
        assert!(e.width() > 1e-5, "宽度退化：{}", e.width());
        assert!(e.height() > 1e-5, "高度退化：{}", e.height());
        // 中心仍落在原来的点上
        let [cx, _] = e.center();
        let [x, _] = crate::project(102.1, 23.0);
        assert!((cx - x).abs() < 1e-6);
    }

    #[test]
    fn normal_bbox_keeps_its_shape() {
        let e = extent_for_bbox(&BBox::new(102.0, 23.0, 102.2, 23.2), 1.0);
        assert!(e.width() > 0.0 && e.height() > 0.0);
    }
}
