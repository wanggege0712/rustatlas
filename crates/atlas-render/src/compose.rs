//! 版面合成：把一页画到任意 `Canvas` 上。
//!
//! 预览和导出都调这一个函数，只有 `px_per_mm` 不同（屏幕 ~3.8，300 dpi ~11.8）。
//! `guides` 只在预览时为真，导出不会带上参考线。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use atlas_core::vector::{Geom, VectorLayer};
use atlas_core::{
    Element, ElementKind, LegendElement, MapFit, MapFrame, Orientation, PageEntry, PageSetup,
    Project, Rgba, TextAlign, TextElement, TextSpan,
};

use crate::canvas::{Anchor, Canvas, RectPx, pt_to_px};
use crate::mapview::{self, Drawn, MapOptions};

/// 出图时经纬网线的颜色：比屏幕那版深一点，纸上才看得清
const GRID_LINE: Rgba = Rgba::new(0x9F, 0xAA, 0xB8, 200);
use crate::{ScreenRect, View, project};

pub struct ComposeInput<'a> {
    pub page: &'a PageSetup,
    pub project: &'a Project,
    pub datasets: &'a HashMap<atlas_core::LayerId, Arc<VectorLayer>>,
    pub page_no: u32,
    pub page_count: u32,
    pub atlas_name: &'a str,
    pub page_name: Option<&'a str>,
    /// 预览时画页边距/出血参考线。
    pub guides: bool,
    /// 当前页对应的覆盖层要素；`None` 表示单页模式。
    pub page_entry: Option<&'a PageEntry>,
    /// 覆盖层所在图层，字段表达式从这里取值。
    pub coverage: Option<&'a Arc<VectorLayer>>,
    /// 影像底图（垫在地图框最下面）。
    pub basemap: Option<&'a atlas_core::Basemap>,
    /// 本地 XYZ 瓦片底图。和 `basemap` 互斥使用：同时给会叠着画。
    pub tiles: Option<&'a crate::tiles::TileSet>,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct ComposeStats {
    pub elements: usize,
    pub features: usize,
}

const BORDER: Rgba = Rgba::rgb(0x8A, 0x93, 0x9C);
const TEXT: Rgba = Rgba::rgb(0x1F, 0x23, 0x28);
const GUIDE: Rgba = Rgba::new(0x1A, 0x6F, 0xD4, 120);

pub fn compose(input: &ComposeInput, c: &mut dyn Canvas) -> ComposeStats {
    let (w_mm, h_mm) = input.page.size_mm();
    c.clear(Rgba::WHITE);

    let mut elements: Vec<&Element> = input
        .project
        .elements
        .iter()
        .filter(|e| e.visible)
        .collect();
    elements.sort_by_key(|e| e.z);

    // 页面外框先画：它是最底层，地图与文字都压在上面。
    draw_page_border(c, w_mm as f32, h_mm as f32, input.page.border);

    let mut stats = ComposeStats::default();

    // 图例与比例尺跟随页面主地图框的图层，否则它们会按"所有图层"算，
    // 和地图框里画的东西对不上。
    let main_frame = input.project.elements.iter().find_map(|e| match &e.kind {
        ElementKind::MapFrame(mf) if e.visible => {
            let r = RectPx::from_mm(e.rect.x, e.rect.y, e.rect.w, e.rect.h, c.px_per_mm());
            let aspect = f64::from(r.w / r.h.max(1.0));
            Some((mf.focus, frame_extent(input, mf, aspect), r.w))
        }
        _ => None,
    });
    let page_focus = main_frame.and_then(|(f, _, _)| f);
    // 动态图例的判据：主地图框的 Mercator 范围。图例只列这个范围里出现的类别。
    let main_extent = main_frame.map(|(_, e, _)| e);

    for el in elements {
        let r = RectPx::from_mm(el.rect.x, el.rect.y, el.rect.w, el.rect.h, c.px_per_mm());
        match &el.kind {
            ElementKind::MapFrame(mf) => {
                stats.features += draw_map_frame(c, input, mf, r).features;
            }
            ElementKind::Text(t) => draw_text(c, input, t, r),
            ElementKind::Legend(l) => {
                let limit = legend_bottom_limit(input, el, c.px_per_mm(), h_mm as f32);
                draw_legend(c, input, l, r, page_focus, main_extent, limit)
            }
            ElementKind::ScaleBar => {
                let info = main_frame.map(|(_, e, w)| (e, w));
                draw_scale_bar(c, input, r, info);
            }
            ElementKind::NorthArrow => draw_north_arrow(c, r),
            ElementKind::Overview => draw_overview(c, input, r, main_extent, page_focus, el),
        }
        stats.elements += 1;
    }

    if input.guides {
        let m = input.page.margin_mm as f32 * c.px_per_mm();
        let page = RectPx::new(
            0.0,
            0.0,
            w_mm as f32 * c.px_per_mm(),
            h_mm as f32 * c.px_per_mm(),
        );
        c.dashed_rect(page.shrink(m.max(2.0)), GUIDE, 0.8, 6.0);
    }

    stats
}

// ------------------------------------------------------------------ 地图框

fn focus_layers(
    input: &ComposeInput,
    focus: Option<atlas_core::LayerId>,
) -> Vec<atlas_core::Layer> {
    match focus {
        Some(id) => input
            .project
            .layers
            .iter()
            .filter(|l| l.id == id)
            .cloned()
            .collect(),
        None => input.project.layers.clone(),
    }
}

fn draw_map_frame(
    c: &mut dyn Canvas,
    input: &ComposeInput,
    mf: &MapFrame,
    r: RectPx,
) -> mapview::Drawn {
    c.push_clip(r);
    c.fill_rect(r, Rgba::rgb(0xE8, 0xF0, 0xF8));

    let aspect = f64::from(r.w / r.h.max(1.0));
    let extent = frame_extent(input, mf, aspect);
    let view: View = mapview::view_for(extent, ScreenRect::new(r.x, r.y, r.w, r.h));

    let unit_scale = c.px_per_mm() * 25.4 / 96.0;
    // 只有画的是覆盖层本身时才淡化邻居：别的图层不该跟着变灰。
    let focus_feature = match (
        input.page_entry,
        input.coverage,
        input.project.series.coverage,
    ) {
        (Some(entry), Some(_), Some(lid)) => Some((lid, entry.feature)),
        _ => None,
    };
    let opts = MapOptions {
        // 标注开就是开。这里原本是 `unit_scale < 3.5`（300 dpi 以上自动关），
        // 但标注字号本来就跟着 unit_scale 缩放，600 dpi 下比例一模一样 ——
        // 那条阈值只会让用户配好的标注在导出时无声消失。
        labels: true,
        unit_scale,
        graticule: None,
        focus_feature,
        ..MapOptions::default()
    };
    if let Some(bm) = input.basemap {
        draw_basemap(c, bm, &view);
    }
    if let Some(ts) = input.tiles {
        draw_tiles(c, ts, &view);
    }
    // 锁定了图层时，先把**其余可见图层**淡着铺一层当环境，再正常画锁定层。
    // 只画锁定层的话，高后果区页面上就只剩一个色块 —— 管线、敏感点全没了，
    // 而"这片区在管线哪一侧、附近有什么"正是图册要回答的事。
    // 顺序有讲究：先画锁定的那一层，再把其余可见图层**淡着压在上面**。
    // 反过来（环境层在下）时，管线会被相邻面的填充整个盖住 —— 图册页面上就
    // 只剩一片色块，看不出这条管线在区的哪一侧。
    let mut drawn = Drawn::default();
    let layers = focus_layers(input, mf.focus);
    let front = mapview::draw(c, &view, &layers, input.datasets, &opts, &[]);
    drawn.features += front.features;
    if let Some(focus) = mf.focus.filter(|_| mf.context_layers) {
        let others: Vec<atlas_core::Layer> = input
            .project
            .layers
            .iter()
            .filter(|l| l.visible && l.id != focus)
            .cloned()
            .collect();
        if !others.is_empty() {
            let bg = MapOptions {
                dim_all: true,
                ..opts
            };
            let r = mapview::draw(c, &view, &others, input.datasets, &bg, &[]);
            drawn.features += r.features;
        }
    }
    // 网格压在矢量之上：画在下面会被面填充整个盖住，只剩空白处的几根线。
    // 注记也在这一层，所以不会被色块吃掉。
    if mf.grid {
        mapview::graticule(c, &view, GRID_LINE);
    }
    c.pop_clip();

    if mf.border {
        c.stroke_rect(r, BORDER, (0.4 * unit_scale).max(0.4));
    }

    // 标出当前页的要素。8 页版面一模一样，光看色块分不清这页讲的是哪一块；
    // 描一圈深蓝，邻居仍是原色，主次一眼就分开了。
    // 只有画的就是覆盖层那个框才描：版面里若加了"位置示意图"之类的小框，
    // 那里也会跟着画出一圈错位的框。
    if let (Some(entry), Some(cov), Some(lid)) = (
        input.page_entry,
        input.coverage,
        input.project.series.coverage,
    ) && (mf.focus.is_none() || mf.focus == Some(lid))
        && let Some(f) = cov.features.get(entry.feature)
    {
        c.push_clip(r);
        highlight_geom(c, &view, &f.geom, unit_scale);
        c.pop_clip();
    }
    drawn
}

/// 页面外框。
///
/// 锯齿沿四条边画成三角波 —— 目标图那种图册边框就是这个做法，
/// 用折线拼，不依赖任何位图。
fn draw_page_border(c: &mut dyn Canvas, w_mm: f32, h_mm: f32, style: atlas_core::PageBorder) {
    use atlas_core::PageBorder;
    if style == PageBorder::None {
        return;
    }
    let k = c.px_per_mm();
    let inset = 4.0 * k;
    let w = w_mm * k;
    let h = h_mm * k;
    let outer = RectPx::new(inset, inset, w - 2.0 * inset, h - 2.0 * inset);
    const INK: Rgba = Rgba::rgb(0x3A, 0x40, 0x48);

    match style {
        PageBorder::None => {}
        PageBorder::Rule => {
            c.stroke_rect(outer, INK, 0.9 * k);
            c.stroke_rect(outer.shrink(1.8 * k), INK, 0.4 * k);
        }
        PageBorder::Zigzag => {
            c.stroke_rect(outer, INK, 1.0 * k);
            let band = outer.shrink(0.4 * k);
            zigzag_ring(
                c,
                band.x,
                band.y,
                band.x + band.w,
                band.y + band.h,
                2.4 * k,
                8.5 * k,
                INK,
                0.8 * k,
            );
        }
    }
}

/// 把一段文字压进给定的宽度。
///
/// 图例是分列的，列宽固定而类别名长度不定 —— `0 – 1000` 这种区间标签在窄图例里
/// 会直接压到下一列上。先缩字号（不低于 0.8 倍，再小就看不清了），
/// 还放不下就从尾部截断并加省略号。
fn fit_text(c: &dyn Canvas, text: &str, size: f32, max_w: f32) -> (String, f32) {
    if max_w <= 0.0 {
        return (String::new(), size);
    }
    let (w, _) = c.measure(text, size);
    if w <= max_w {
        return (text.to_string(), size);
    }
    let scaled = (size * max_w / w).max(size * 0.8);
    let (w2, _) = c.measure(text, scaled);
    if w2 <= max_w {
        return (text.to_string(), scaled);
    }
    let ell_w = c.measure("…", scaled).0;
    let mut out = String::new();
    for ch in text.chars() {
        let mut probe = out.clone();
        probe.push(ch);
        if c.measure(&probe, scaled).0 + ell_w > max_w {
            break;
        }
        out = probe;
    }
    out.push('…');
    (out, scaled)
}

/// 页面外框的锯齿，整圈一次画完。
///
/// 早先四条边各画各的，每条边都从自己的角点重新数齿，角上就会撞出两个半齿，
/// 四个角看着各缺一块。改成沿整圈周长参数化之后，齿距只按周长算一次，
/// 角上落在哪里就是哪里，接缝自然对齐。
#[allow(clippy::too_many_arguments)]
fn zigzag_ring(
    c: &mut dyn Canvas,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    amp: f32,
    step: f32,
    color: Rgba,
    width: f32,
) {
    let (w, h) = (x1 - x0, y1 - y0);
    let per = 2.0 * (w + h);
    let mut n = (per / step).round().max(8.0) as usize;
    // 齿数是偶数：回到起点时相位才和第一点一致，闭合处不会多出半颗齿。
    if n % 2 == 1 {
        n += 1;
    }
    let mut pts: Vec<[f32; 2]> = Vec::with_capacity(n + 1);
    for i in 0..n {
        let t = (i as f32 / n as f32) * per;
        // 沿周长定位：上 → 右 → 下 → 左，法线一律朝页面外
        let (base, normal) = if t < w {
            ([x0 + t, y0], [0.0, -1.0])
        } else if t < w + h {
            ([x1, y0 + (t - w)], [1.0, 0.0])
        } else if t < 2.0 * w + h {
            ([x1 - (t - w - h), y1], [0.0, 1.0])
        } else {
            ([x0, y1 - (t - 2.0 * w - h)], [-1.0, 0.0])
        };
        // 0 / 1 交替：从基线上凸出去再回来，形成一连串三角齿。
        // 用 ±1 会变成内外摆动的波浪，视觉上完全不是图册边框的样子。
        let s = if i % 2 == 1 { 1.0 } else { 0.0 };
        pts.push([base[0] + normal[0] * amp * s, base[1] + normal[1] * amp * s]);
    }
    pts.push(pts[0]);
    c.stroke_line(&pts, color, width);
}

/// 把影像铺进地图框。
///
/// 影像与视图多半只部分重叠：先求交，再把交集映射成源图的 uv 与屏幕矩形，
/// 这样"影像只盖住视野一角"也不会被拉伸到整个框。
fn draw_basemap(c: &mut dyn Canvas, bm: &atlas_core::Basemap, view: &View) {
    let img = crate::lonlat_bbox_to_merc(&bm.extent);
    let Some((uv, dst)) = crate::basemap_uv(&img, view) else {
        return;
    };
    c.image(&bm.rgb, bm.width, bm.height, uv, dst);
}

/// 按瓦片逐张贴进地图框。
///
/// 每张瓦片当作一张独立影像铺：`basemap_uv` 已经把"只部分重叠"处理好了，
/// 边缘瓦片会被裁到框内，不必自己做裁剪。
fn draw_tiles(c: &mut dyn Canvas, set: &crate::tiles::TileSet, view: &View) {
    for piece in set.pieces(&view.extent) {
        if let Some((uv, dst)) = crate::basemap_uv(&piece.bbox, view) {
            // 指针当 key：TileSet 里每张图只解码一次，指针稳定，正好当纹理 id
            let key = std::sync::Arc::as_ptr(&piece.img) as usize;
            c.image_keyed(key, &piece.img.rgb, piece.img.w, piece.img.h, uv, dst);
        }
    }
}

/// 当前页要素的轮廓。只描边、不填充，颜色取与分类色板明显区分的一档。
fn highlight_geom(c: &mut dyn Canvas, view: &View, geom: &Geom, unit: f32) {
    const HL: Rgba = Rgba::rgb(0x2A, 0x5F, 0x8F);
    // 复用 `mapview` 的投影：轮廓必须和地图上那块面落在同一位置。
    match mapview::to_screen_geom(view, geom) {
        mapview::ScreenGeom::Polygons(rings) => {
            // 用 stroke_poly 而不是 stroke_line：它会把每个环闭合，
            // 逐段描边会漏掉首尾那条边。
            c.stroke_poly(&rings, HL, 2.0 * unit);
        }
        mapview::ScreenGeom::Line(pts) => {
            if pts.len() >= 2 {
                c.stroke_line(&pts, HL, 2.0 * unit);
            }
        }
        mapview::ScreenGeom::Point(p) => {
            c.stroke_circle(p, 3.0 * unit, HL, 1.6 * unit);
        }
    }
}

/// 地图框的范围。M2 还没有页面索引，`FeatureExtent` 先退回整个覆盖层范围。
fn frame_extent(input: &ComposeInput, mf: &MapFrame, aspect: f64) -> atlas_core::BBox {
    match &mf.fit {
        MapFit::FixedExtent { bbox } => *bbox,
        MapFit::FeatureExtent { margin_pct } => {
            // 地图册的正题：每页围着当前要素展开。
            if let (Some(entry), Some(ds)) = (input.page_entry, input.coverage)
                && let Some(f) = ds.features.get(entry.feature)
            {
                return mapview::extent_for_bbox(&f.bbox.padded(*margin_pct), aspect);
            }
            coverage_bbox(input, mf.focus, *margin_pct, aspect)
        }
        MapFit::FixedScale { center, .. } => {
            let c = center.map_or([0.0, 0.0], |c| c);
            let [x, y] = project(c[0], c[1]);
            let half = 0.5;
            atlas_core::BBox::new(x - half, y - half, x + half, y + half).fit_aspect(aspect)
        }
        MapFit::WholeCoverage { margin_pct } => coverage_bbox(input, mf.focus, *margin_pct, aspect),
    }
}

fn coverage_bbox(
    input: &ComposeInput,
    focus: Option<atlas_core::LayerId>,
    margin_pct: f64,
    aspect: f64,
) -> atlas_core::BBox {
    let mut b = atlas_core::BBox::EMPTY;
    for layer in &input.project.layers {
        if !layer.visible || focus.is_some_and(|f| f != layer.id) {
            continue;
        }
        if let Some(ds) = input.datasets.get(&layer.id) {
            b.union(&ds.bbox);
        }
    }
    if !b.is_valid() {
        let [x0, y0] = project(-180.0, 80.0);
        let [x1, y1] = project(180.0, -55.0);
        b = atlas_core::BBox::new(x0, y0, x1, y1);
    }
    mapview::extent_for_bbox(&b.padded(margin_pct), aspect)
}

// ------------------------------------------------------------------ 文本

fn draw_text(c: &mut dyn Canvas, input: &ComposeInput, t: &TextElement, r: RectPx) {
    let text = resolve_spans(&t.spans, input);
    if text.is_empty() {
        return;
    }
    let size = pt_to_px(t.font_size_pt, c.px_per_mm());
    let (w, _) = c.measure(&text, size);
    let x = match t.align {
        TextAlign::Left => r.x,
        TextAlign::Center => r.x + (r.w - w) * 0.5,
        TextAlign::Right => r.x + r.w - w,
    };
    let color = if t.color.a == 0 { TEXT } else { t.color };
    c.text(&text, [x, r.y], size, color, Anchor::Start);
}

fn resolve_spans(spans: &[TextSpan], input: &ComposeInput) -> String {
    let mut out = String::new();
    for sp in spans {
        match sp {
            TextSpan::Literal(s) => out.push_str(s),
            TextSpan::Expr(e) => out.push_str(&eval_expr(e, input)),
        }
    }
    out
}

fn eval_expr(expr: &str, input: &ComposeInput) -> String {
    match expr.trim() {
        "@page_number" => input.page_no.to_string(),
        "@page_count" => input.page_count.to_string(),
        "@atlas_name" => input.atlas_name.to_string(),
        "@page_name" => input.page_name.unwrap_or("").to_string(),
        other => {
            // 覆盖层字段：`[% 名称 %]`
            if let (Some(entry), Some(ds)) = (input.page_entry, input.coverage)
                && let Some(idx) = ds.field_index(other)
                && let Some(f) = ds.features.get(entry.feature)
            {
                return f.attrs.get(idx).map(|v| v.as_str()).unwrap_or_default();
            }
            // 未支持的表达式原样保留，方便在预览里一眼看出没接上。
            format!("[{other}]")
        }
    }
}

// ------------------------------------------------------------------ 图例

/// 落在给定 Mercator 范围内的要素用到了哪些图例 key。
///
/// 用 bbox 相交而不是精确裁剪：图例判断"这个类在不在图上"，
/// 边缘擦过就该算在内，精确相交反而会把压边的类漏掉。
fn classes_in_extent(
    ds: &VectorLayer,
    layer: &atlas_core::Layer,
    extent: &atlas_core::BBox,
) -> HashSet<String> {
    let mut set = HashSet::new();
    for f in &ds.features {
        let [x0, y0] = project(f.bbox.min_x, f.bbox.max_y);
        let [x1, y1] = project(f.bbox.max_x, f.bbox.min_y);
        let (lx, hx) = (x0.min(x1), x0.max(x1));
        let (ly, hy) = (y0.min(y1), y0.max(y1));
        if hx < extent.min_x || lx > extent.max_x || hy < extent.min_y || ly > extent.max_y {
            continue;
        }
        set.insert(layer.symbology.key_for(ds, f));
    }
    set
}

/// 图例的一行：文字、符号（带几何类型）、字色、行高。
///
/// 标题不在这个序列里 —— 它居中画在框顶，不参与分列。
type LegendRow = (
    String,
    Option<(atlas_core::Symbol, atlas_core::GeometryKind)>,
    Rgba,
    f32,
);

/// 图例最多能画到哪。
///
/// 取两者较小：页面可用底边，以及"图例正下方最近的可见元素"的上沿。
/// 只看页面底边是不够的 —— 图例长高会直接压到比例尺和页脚上。
fn legend_bottom_limit(input: &ComposeInput, el: &Element, k: f32, page_h_mm: f32) -> f32 {
    // 版面是毫米的 f64，画布是像素的 f32，只在这一处换算
    let my_bottom = (el.rect.y + el.rect.h) as f32;
    let mut limit_mm = page_h_mm - input.page.margin_mm as f32;
    for other in &input.project.elements {
        if !other.visible || other.id == el.id {
            continue;
        }
        // 两个条件都要：整块在图例底边之下，且横向有重叠。
        // 只按纵向判断的话，右下角一个不相干的小标签也会把图例按住不放，
        // 于是明明有空间却去缩字号，字越缩越小。
        let below = other.rect.y >= (my_bottom - 0.01) as f64;
        let overlaps_x =
            other.rect.x < el.rect.x + el.rect.w && other.rect.x + other.rect.w > el.rect.x;
        if below && overlaps_x {
            limit_mm = limit_mm.min(other.rect.y as f32);
        }
    }
    limit_mm * k
}

fn draw_legend(
    c: &mut dyn Canvas,
    input: &ComposeInput,
    l: &LegendElement,
    r: RectPx,
    focus: Option<atlas_core::LayerId>,
    extent: Option<atlas_core::BBox>,
    bottom_limit: f32,
) {
    let k = c.px_per_mm();
    let size = pt_to_px(l.font_size_pt, k);
    let title_size = size * 1.1;
    let pad = 3.0 * k;
    let scale = l.symbol_scale.clamp(0.5, 3.0);
    let swatch = [10.0 * k * scale, 6.0 * k * scale];

    // 先量后画：两遍测量，避免边画边改高度。
    // 只是个防爆上限（防止病态的成千上万类），不是排版上限 ——
    // 能显示多少行由框高和下面的等比缩放决定。设成 14 的话，缩放明明还能
    // 挤出空间，却先被这个常量截掉了。
    const MAX_ROWS: usize = 64;
    // 每行连高度一起存下来：`c.measure` 借的是 `&self`，留到绘制阶段再量
    // 就会和 `&mut self` 的落笔打架。
    let mut rows: Vec<LegendRow> = Vec::new();
    // 标题不参与分列：它是整张图例的表头，压到左列第一行会让右列凭空矮一截，
    // 而且看起来像"图例"这个词只属于左列那几个图层。
    // 空串等同于「不要标题」：界面上清空输入框后不该还留一条空行占高度
    let title = l.title.as_ref().filter(|t| !t.trim().is_empty()).map(|t| {
        let h = c.measure(t, title_size).1 * 1.35;
        (t.clone(), h)
    });
    // 行高统一，并且不小于符号块 —— 符号放大到 2 倍时，若还按文字高度排行高，
    // 相邻两个色块会上下叠在一起。
    let row_h = (c.measure("栅", size).1 * 1.35).max(swatch[1] + 1.6 * k);
    let mut omitted = 0usize;
    for layer in &input.project.layers {
        if !layer.visible || focus.is_some_and(|f| f != layer.id) {
            continue;
        }
        let kind = layer.kind;
        let h = c.measure(&layer.name, size).1 * 1.35;
        rows.push((layer.name.clone(), None, TEXT, h));
        // 只列本页地图框里真出现的类别；数据集缺失或范围未知时退回全量。
        let items = layer.legend_items();
        let visible: Option<Vec<_>> = extent.and_then(|ext| {
            input.datasets.get(&layer.id).map(|ds| {
                let seen = classes_in_extent(ds, layer, &ext);
                items
                    .iter()
                    .filter(|it| seen.contains(&it.key))
                    .cloned()
                    .collect()
            })
        });
        // 过滤后一条不剩时退回全量：宁可多列，也不给一个空图例。
        let items = match visible {
            Some(v) if !v.is_empty() => v,
            _ => items,
        };
        for it in &items {
            if rows.len() >= MAX_ROWS {
                omitted += 1;
                continue;
            }
            let sw = (it.symbol.clone(), kind);
            let text = format!("  {}", it.label);
            rows.push((text, Some(sw), TEXT, row_h));
        }
    }
    if omitted > 0 {
        let text = format!("  … 其余 {omitted} 项");
        let h = c.measure(&text, size).1 * 1.35;
        rows.push((text, None, TEXT, h));
    }

    // 按「图层」分块：一个图层的名字和它的类别必须待在同一列，
    // 否则两列排版会把图层的标题留在左列底部、类别跑到右列顶部。
    let mut blocks: Vec<Vec<LegendRow>> = Vec::new();
    for row in rows {
        let starts_block = row.1.is_none();
        if starts_block || blocks.is_empty() {
            blocks.push(Vec::new());
        }
        blocks.last_mut().expect("block").push(row);
    }
    let block_h = |b: &Vec<LegendRow>| -> f32 { b.iter().map(|r| r.3).sum() };

    let cols = usize::from(l.columns.clamp(1, 4));
    let total: f32 = blocks.iter().map(block_h).sum();
    let mut columns: Vec<Vec<Vec<LegendRow>>> = vec![Vec::new()];
    if cols <= 1 || blocks.len() <= 1 {
        columns[0] = blocks;
    } else {
        // 贪心：填到平均高度就换列，块不拆开。
        let target = total / cols as f32;
        let mut cur = 0.0f32;
        for b in blocks {
            let bh = block_h(&b);
            let last_filled = !columns.last().map(|c| c.is_empty()).unwrap_or(true);
            if last_filled && cur + bh > target && columns.len() < cols {
                columns.push(Vec::new());
                cur = 0.0;
            }
            cur += bh;
            columns.last_mut().expect("col").push(b);
        }
    }

    let col_h: Vec<f32> = columns
        .iter()
        .map(|col| col.iter().map(block_h).sum::<f32>())
        .collect();
    let content_h = col_h.iter().cloned().fold(0.0f32, f32::max);
    let title_h = title.as_ref().map(|(_, h)| *h).unwrap_or(0.0);
    // 内容装得下就贴着内容收缩，装不下就往下长，最多长到下方元素的上沿。
    // 早先是 .min(r.h)，内容一多就把后几个图层压没了。
    let grow_to = (bottom_limit - r.y).max(r.h);
    let need_h = content_h + title_h + pad * 2.0;
    // 长到顶还装不下，就整体等比缩小（字号、行距、色块一起缩）。
    // 13 行（8 类 + 线 + 点）在 56mm 的框里本来装不下，靠截断的话后两个图层
    // 直接消失；缩到 0.62 倍仍放得下，只是小一号。
    let sc = if need_h > grow_to {
        (grow_to / need_h).clamp(0.62, 1.0)
    } else {
        1.0
    };
    let box_h = (need_h * sc).min(grow_to);
    // 下面所有度量都乘 sc：缩放在这一处生效，其余绘制代码不必知道
    let size = size * sc;
    let title_size = title_size * sc;
    let title_h = title_h * sc;
    let pad = pad * sc;
    let swatch = [swatch[0] * sc, swatch[1] * sc];
    let rect = RectPx::new(r.x, r.y, r.w, box_h);
    c.fill_rect(rect, Rgba::new(255, 255, 255, 235));
    c.stroke_rect(rect, BORDER, 0.6);

    let usable_w = rect.w - pad * 2.0;
    // 列间留一条 gutter。不留的话，左列的文字正好顶到右列起点上，
    // 两列内容看起来是连着的 —— 图例越窄越明显。
    let ncol = columns.len() as f32;
    let gap = if columns.len() > 1 { 3.0 * k } else { 0.0 };
    let col_w = (usable_w - gap * (ncol - 1.0)) / ncol;
    if let Some((t, h)) = &title {
        c.text(
            t,
            [rect.x + rect.w * 0.5, rect.y + pad],
            title_size,
            TEXT,
            Anchor::Middle,
        );
        let _ = h;
    }
    for (ci, col) in columns.iter().enumerate() {
        let mut y = rect.y + pad + title_h;
        let col_x = rect.x + pad + ci as f32 * (col_w + gap);
        let mut hit_bottom = false;
        for block in col {
            for (text, sw, color, h) in block {
                let h = *h * sc;
                if y + h > rect.bottom() - pad * 0.5 {
                    // 装不下就留个记号。直接 break 的话后面几个图层凭空消失，
                    // 看图的人会以为这版数据里根本没有那些图层。
                    hit_bottom = true;
                    break;
                }
                let mut x = col_x;
                if let Some((sym, kind)) = sw {
                    // 图例符号要能对上图上的东西：线画成线、点画成点、
                    // 面画成框。一律画方块的话，图例里的"线"看起来像一块面。
                    let sy = y + (h - swatch[1]) * 0.5;
                    let box_ = RectPx::new(x, sy, swatch[0], swatch[1]);
                    match kind {
                        atlas_core::GeometryKind::Line => {
                            let mid = sy + swatch[1] * 0.5;
                            c.stroke_line(
                                &[[x, mid], [x + swatch[0], mid]],
                                sym.stroke,
                                (sym.width * k * 0.6).clamp(0.8, swatch[1]),
                            );
                        }
                        atlas_core::GeometryKind::Point => {
                            crate::shape::draw_point(
                                c,
                                sym.shape,
                                sym.icon.as_deref(),
                                [x + swatch[0] * 0.5, sy + swatch[1] * 0.5],
                                (swatch[1] * 0.45).max(1.5),
                                sym.fill,
                                sym.stroke,
                                (0.6 * k).max(0.3),
                            );
                        }
                        atlas_core::GeometryKind::Polygon => {
                            match sym.hatch {
                                // 图例必须和图上一致：图上斜线、图例实心的话，
                                // 看的人会以为这是两种不同的东西
                                Some(h) => {
                                    let ring = vec![vec![
                                        [box_.x, box_.y],
                                        [box_.right(), box_.y],
                                        [box_.right(), box_.bottom()],
                                        [box_.x, box_.bottom()],
                                    ]];
                                    let sp = (h.spacing_mm * k * sc).max(2.0);
                                    let w = (0.5 * k * sc).max(0.4);
                                    let color = if sym.stroke.a > 0 { sym.stroke } else { BORDER };
                                    crate::mapview::hatch_fill(c, &ring, color, h.angle, sp, w);
                                    if h.cross {
                                        crate::mapview::hatch_fill(
                                            c,
                                            &ring,
                                            color,
                                            h.angle + 90.0,
                                            sp,
                                            w,
                                        );
                                    }
                                }
                                None => {
                                    if sym.fill.a > 0 {
                                        c.fill_rect(box_, sym.fill);
                                    }
                                }
                            }
                            c.stroke_rect(
                                box_,
                                if sym.stroke.a > 0 { sym.stroke } else { BORDER },
                                0.8,
                            );
                        }
                    }
                    x += swatch[0] + 2.0 * k;
                } else {
                    // 图层名行：靠缩进与色块区分层次
                    let (t, ts) = fit_text(c, text, size, col_x + col_w - x - gap * 0.5);
                    c.text(&t, [x, y], ts, *color, Anchor::Start);
                    y += h;
                    continue;
                }
                // 符号行：类别名或分箱区间，长度不定，同样要收进列宽
                let (t, ts) = fit_text(c, text, size, col_x + col_w - x - gap * 0.5);
                c.text(&t, [x, y], ts, *color, Anchor::Start);
                y += h;
            }
            if hit_bottom {
                break;
            }
        }
        if hit_bottom {
            // 省略号落在被截断的位置，提示"这里还有内容，框不够高"
            c.text("…", [col_x, y], size, TEXT, Anchor::Start);
        }
    }
}

// ------------------------------------------------------------------ 比例尺

fn draw_scale_bar(
    c: &mut dyn Canvas,
    _input: &ComposeInput,
    r: RectPx,
    frame: Option<(atlas_core::BBox, f32)>,
) {
    // 比例尺的分母由**地图框**决定，不是由自己那个窄长条的宽高比决定。
    // 早先用元素自身的 aspect 去算 extent，结果比例尺显示 5000 km。
    let Some((extent, frame_w)) = frame else {
        return;
    };
    let k = c.px_per_mm();
    let view = View {
        extent,
        screen: ScreenRect::new(r.x, r.y, frame_w.max(1.0), frame_w.max(1.0)),
    };
    let center = extent.center();
    let lat = crate::unproject(center[0], center[1])[1];
    let mpp = view.meters_per_pixel(lat);
    if mpp <= 0.0 {
        return;
    }
    let (meters, px) = mapview::nice_length(mpp, r.w.max(40.0) * 0.9);
    if px <= 1.0 {
        return;
    }
    let px = px.min(r.w * 0.95);
    let h = 1.6 * k;
    let x0 = r.x;
    let y0 = r.y + r.h - h;

    // 四段黑白相间，和纸质地图的比例尺一个样子：两段太像"进度条"，
    // 读图时没法用它估中间距离。
    const SEGS: usize = 4;
    let seg = px / SEGS as f32;
    for i in 0..SEGS {
        let x = x0 + i as f32 * seg;
        let cell = RectPx::new(x, y0, seg, h);
        if i % 2 == 0 {
            c.fill_rect(cell, TEXT);
        } else {
            c.fill_rect(cell, Rgba::rgb(255, 255, 255));
            c.stroke_rect(cell, TEXT, 0.5);
        }
    }
    c.stroke_rect(RectPx::new(x0, y0, px, h), TEXT, 0.5);

    let size = pt_to_px(7.0, k);
    let ty = y0 - size * 1.5;
    c.text("0", [x0, ty], size, TEXT, Anchor::Start);
    // 中点标签：四段的意义就在于能读出一半是多少
    c.text(
        &mapview::format_distance(meters * 0.5),
        [x0 + px * 0.5, ty],
        size,
        TEXT,
        Anchor::Middle,
    );
    c.text(
        &mapview::format_distance(meters),
        [x0 + px, ty],
        size,
        TEXT,
        Anchor::End,
    );
}

// ------------------------------------------------------------------ 指北针

fn draw_north_arrow(c: &mut dyn Canvas, r: RectPx) {
    let k = c.px_per_mm();
    let radius = (r.w.min(r.h) * 0.5).max(4.0 * k);
    let ctr = r.center();
    c.fill_circle(ctr, radius, Rgba::new(255, 255, 255, 220));
    c.stroke_circle(ctr, radius, BORDER, 0.6);
    let tip = radius * 0.62;
    c.fill_poly(
        &vec![vec![
            [ctr[0], ctr[1] - tip],
            [ctr[0] - tip * 0.42, ctr[1] + tip * 0.7],
            [ctr[0], ctr[1] + tip * 0.2],
            [ctr[0] + tip * 0.42, ctr[1] + tip * 0.7],
        ]],
        TEXT,
    );
    let size = radius * 0.45;
    c.text(
        "N",
        [ctr[0] - size * 0.3, ctr[1] + tip * 0.72],
        size,
        TEXT,
        Anchor::Start,
    );
}

/// 定位指示器：整层轮廓 + 当前页红框。
///
/// 数据本身是源坐标（可能是 3 度带），地图框的 extent 是 Mercator —— 两者不能
/// 直接混算，所以先把每个顶点转到 Mercator，再统一缩放。顶点数只有几十上百个，
/// 逐点转的开销可以忽略。
fn draw_overview(
    c: &mut dyn Canvas,
    input: &ComposeInput,
    r: RectPx,
    main_extent: Option<atlas_core::BBox>,
    focus: Option<atlas_core::LayerId>,
    el: &atlas_core::Element,
) {
    let k = c.px_per_mm();
    c.fill_rect(r, Rgba::rgb(0xFC, 0xFB, 0xF8));
    c.stroke_rect(r, BORDER, 0.6);

    // 索引图要回答的是"这一页在整条线上的哪一段"，所以画**所有可见矢量图层**：
    // 只画地图框里那一个图层，管线本身反而看不见了 —— 而管线才是定位的参照物。
    // 地图框的 focus 排最后画，保证它压在最上面。
    let allowed = el.overview_layers.as_deref();
    let mut layers: Vec<&std::sync::Arc<atlas_core::vector::VectorLayer>> = Vec::new();
    for l in input
        .project
        .layers
        .iter()
        .filter(|l| l.visible)
        .filter(|l| allowed.is_none_or(|a| a.contains(&l.id)))
    {
        if let Some(ds) = input.datasets.get(&l.id)
            && !layers.iter().any(|x| std::ptr::eq(x.as_ref(), ds.as_ref()))
        {
            layers.push(ds);
        }
    }
    if layers.is_empty()
        && let Some(cov) = input.coverage
    {
        layers.push(cov);
    }
    if layers.is_empty() {
        return;
    }
    if let Some(id) = focus
        && let Some(ds) = input.datasets.get(&id)
        && let Some(pos) = layers
            .iter()
            .position(|x| std::ptr::eq(x.as_ref(), ds.as_ref()))
    {
        let focused = layers.remove(pos);
        layers.push(focused);
    }

    // atlas-io 载入时已经把每个顶点转成经纬度了（`crs_wkt` 只作元信息保留），
    // 这里不能再 to_lonlat 一次 —— 那等于把经纬度当投影坐标再转一遍，得到
    // 一堆非有限值，包围盒判定直接失败，指示器就成了一个空框。
    let to_merc = |p: [f64; 2]| -> [f32; 2] {
        let [x, y] = crate::project(p[0], p[1]);
        [x as f32, y as f32]
    };

    // 先转一遍存下来，第二遍算包围盒和落笔时不必重复投影
    let mut shapes: Vec<(atlas_core::GeometryKind, Vec<Vec<[f32; 2]>>)> = Vec::new();
    let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
    let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
    // 个别顶点反投影后会变成 inf（跨带点最常见），留着会把整个包围盒撑成
    // ±inf，指示器就只剩一个空框。画不出来的顶点直接丢掉。
    let finite = |p: [f32; 2]| p[0].is_finite() && p[1].is_finite();
    // 顶点预算：索引图是缩略图，画不下那么多细节，堆上去只是拖慢每页导出
    const MAX_VERTS: usize = 60_000;
    let mut verts = 0usize;
    'layers: for ds in &layers {
        for f in &ds.features {
            if verts > MAX_VERTS {
                break 'layers;
            }
            let rings: Vec<Vec<[f32; 2]>> = match &f.geom {
                atlas_core::vector::Geom::Point(p) => {
                    let q = to_merc(*p);
                    if finite(q) { vec![vec![q]] } else { Vec::new() }
                }
                atlas_core::vector::Geom::Line(pts) => {
                    let r: Vec<[f32; 2]> = pts
                        .iter()
                        .map(|p| to_merc(*p))
                        .filter(|q| finite(*q))
                        .collect();
                    if r.len() >= 2 { vec![r] } else { Vec::new() }
                }
                atlas_core::vector::Geom::Polygon(rings) => rings
                    .iter()
                    .map(|ring| {
                        ring.iter()
                            .map(|p| to_merc(*p))
                            .filter(|q| finite(*q))
                            .collect::<Vec<_>>()
                    })
                    .filter(|ring| ring.len() >= 3)
                    .collect(),
            };
            if rings.is_empty() {
                continue;
            }
            for ring in &rings {
                for p in ring {
                    min_x = min_x.min(p[0]);
                    min_y = min_y.min(p[1]);
                    max_x = max_x.max(p[0]);
                    max_y = max_y.max(p[1]);
                }
            }
            verts += rings.iter().map(|r| r.len()).sum::<usize>();
            shapes.push((ds.kind, rings));
        }
    }
    // 把当前页视野也并进包围盒：只画某个子集图层时，页框可能比这些要素还大，
    // 不并进来的话红框会被裁到只剩两条边 —— 那正是"这一页在哪"的关键信息。
    if let Some(e) = main_extent
        && e.is_valid()
    {
        min_x = min_x.min(e.min_x as f32);
        min_y = min_y.min(e.min_y as f32);
        max_x = max_x.max(e.max_x as f32);
        max_y = max_y.max(e.max_y as f32);
    }
    if !min_x.is_finite() || max_x <= min_x || max_y <= min_y {
        return;
    }

    // 等比缩放并居中：指示器要能一眼看出形状，拉伸变形就失去意义
    let pad = 1.6 * k;
    let inner = RectPx::new(
        r.x + pad,
        r.y + pad,
        (r.w - 2.0 * pad).max(1.0),
        (r.h - 2.0 * pad).max(1.0),
    );
    let sx = inner.w / (max_x - min_x);
    let sy = inner.h / (max_y - min_y);
    let s = sx.min(sy);
    let ox = inner.x + (inner.w - (max_x - min_x) * s) * 0.5;
    let oy = inner.y + (inner.h - (max_y - min_y) * s) * 0.5;
    // Mercator 的 y 往上，屏幕往下
    let map = |p: [f32; 2]| -> [f32; 2] { [ox + (p[0] - min_x) * s, oy + (max_y - p[1]) * s] };

    c.push_clip(inner);
    // 0.6 的细线在 300 dpi 下只有万分之一毫米级别，印出来几乎看不见；
    // 定位指示器是缩小看的图，线要略粗于"正常地图线"
    let line = Rgba::rgb(0x6E, 0x78, 0x85);
    for (kind, rings) in &shapes {
        match kind {
            atlas_core::GeometryKind::Point => {
                if let Some(p) = rings.first().and_then(|r| r.first()) {
                    c.fill_circle(map(*p), 1.2 * k, Rgba::rgb(0x51, 0x5C, 0x6B));
                }
            }
            atlas_core::GeometryKind::Line => {
                let pts: Vec<[f32; 2]> = rings[0].iter().map(|p| map(*p)).collect();
                c.stroke_line(&pts, line, 1.0);
            }
            atlas_core::GeometryKind::Polygon => {
                let rings: Vec<Vec<[f32; 2]>> = rings
                    .iter()
                    .map(|r| r.iter().map(|p| map(*p)).collect())
                    .collect();
                c.stroke_poly(&rings, line, 0.9);
            }
        }
    }

    // 当前页视野：红框，和地图上的"选中"用同一个色，不另造一套语义
    if let Some(e) = main_extent {
        let a = map([e.min_x as f32, e.max_y as f32]);
        let b = map([e.max_x as f32, e.min_y as f32]);
        let box_r = RectPx::new(a[0], a[1], (b[0] - a[0]).max(1.0), (b[1] - a[1]).max(1.0));
        c.stroke_rect(box_r, Rgba::rgb(0xC0, 0x39, 0x2B), 1.4);
    }
    c.pop_clip();
}

/// 页面尺规：给版式视图画 mm 刻度用。
pub fn page_size_px(page: &PageSetup, px_per_mm: f32) -> (f32, f32) {
    let (w, h) = page.size_mm();
    (w as f32 * px_per_mm, h as f32 * px_per_mm)
}

/// 页面方向的中文名，供属性面板显示。
pub fn orientation_label(o: Orientation) -> &'static str {
    match o {
        Orientation::Portrait => "纵向",
        Orientation::Landscape => "横向",
    }
}

#[cfg(test)]
mod tests {
    use crate::mapview::deg_label;

    #[test]
    fn degree_labels_follow_step() {
        // 整度：不带分秒
        assert_eq!(deg_label(102.0, 1.0, 'E', 'W'), "102°E");
        assert_eq!(deg_label(-45.0, 1.0, 'E', 'W'), "45°W");
        // 到分：补两位分
        assert_eq!(deg_label(102.1, 1.0 / 60.0, 'E', 'W'), "102°06′E");
        assert_eq!(deg_label(23.0, 1.0 / 60.0, 'N', 'S'), "23°00′N");
        // 到秒：分秒都补两位
        let v = 102.0 + 6.0 / 60.0 + 30.0 / 3600.0;
        assert_eq!(deg_label(v, 1.0 / 3600.0, 'E', 'W'), "102°06′30″E");
    }
}
