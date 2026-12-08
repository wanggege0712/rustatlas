//! 版面合成：把一页画到任意 `Canvas` 上。
//!
//! 预览和导出都调这一个函数，只有 `px_per_mm` 不同（屏幕 ~3.8，300 dpi ~11.8）。
//! `guides` 只在预览时为真，导出不会带上参考线。

use std::collections::HashMap;
use std::sync::Arc;

use atlas_core::vector::VectorLayer;
use atlas_core::{
    Element, ElementKind, LegendElement, MapFit, MapFrame, Orientation, PageSetup, Project, Rgba,
    TextAlign, TextElement, TextSpan,
};

use crate::canvas::{Anchor, Canvas, RectPx, pt_to_px};
use crate::mapview::{self, MapOptions};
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

    for el in elements {
        let r = RectPx::from_mm(el.rect.x, el.rect.y, el.rect.w, el.rect.h, c.px_per_mm());
        match &el.kind {
            ElementKind::MapFrame(mf) => {
                if draw_map_frame(c, input, mf, r) > 0 {
                    stats.features += 1;
                }
            }
            ElementKind::Text(t) => draw_text(c, input, t, r),
            ElementKind::Legend(l) => draw_legend(c, input, l, r, page_focus),
            ElementKind::ScaleBar => {
                let info = main_frame.map(|(_, e, w)| (e, w));
                draw_scale_bar(c, input, r, info);
            }
            ElementKind::NorthArrow => draw_north_arrow(c, r),
            ElementKind::Overview => draw_overview_placeholder(c, r),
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

fn draw_map_frame(c: &mut dyn Canvas, input: &ComposeInput, mf: &MapFrame, r: RectPx) -> usize {
    c.push_clip(r);
    c.fill_rect(r, Rgba::rgb(0xE8, 0xF0, 0xF8));

    let aspect = f64::from(r.w / r.h.max(1.0));
    let extent = frame_extent(input, mf, aspect);
    let view: View = mapview::view_for(extent, ScreenRect::new(r.x, r.y, r.w, r.h));

    let unit_scale = c.px_per_mm() * 25.4 / 96.0;
    let opts = MapOptions {
        labels: unit_scale < 3.5,
        unit_scale,
        graticule: None,
        ..MapOptions::default()
    };
    let layers = focus_layers(input, mf.focus);
    let n = mapview::draw(c, &view, &layers, input.datasets, &opts);
    c.pop_clip();

    if mf.border {
        c.stroke_rect(r, BORDER, (0.4 * unit_scale).max(0.4));
    }
    n
}

/// 地图框的范围。M2 还没有页面索引，`FeatureExtent` 先退回整个覆盖层范围。
fn frame_extent(input: &ComposeInput, mf: &MapFrame, aspect: f64) -> atlas_core::BBox {
    match &mf.fit {
        MapFit::FixedExtent { bbox } => *bbox,
        MapFit::FixedScale { center, .. } => {
            let c = center.map_or([0.0, 0.0], |c| c);
            let [x, y] = project(c[0], c[1]);
            let half = 0.5;
            atlas_core::BBox::new(x - half, y - half, x + half, y + half).fit_aspect(aspect)
        }
        MapFit::WholeCoverage { margin_pct } | MapFit::FeatureExtent { margin_pct } => {
            coverage_bbox(input, mf.focus, *margin_pct, aspect)
        }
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
        // 未支持的表达式原样保留，方便在预览里一眼看出没接上。
        other => format!("[{other}]"),
    }
}

// ------------------------------------------------------------------ 图例

fn draw_legend(
    c: &mut dyn Canvas,
    input: &ComposeInput,
    l: &LegendElement,
    r: RectPx,
    focus: Option<atlas_core::LayerId>,
) {
    let k = c.px_per_mm();
    let size = pt_to_px(l.font_size_pt, k);
    let title_size = size * 1.1;
    let pad = 3.0 * k;
    let swatch = [10.0 * k, 6.0 * k];

    // 先量后画：两遍测量，避免边画边改高度。
    const MAX_ROWS: usize = 14;
    let mut rows: Vec<(String, Option<Rgba>, Rgba)> = Vec::new();
    if let Some(t) = &l.title {
        rows.push((t.clone(), None, TEXT));
    }
    let mut omitted = 0usize;
    for layer in &input.project.layers {
        if !layer.visible || focus.is_some_and(|f| f != layer.id) {
            continue;
        }
        let is_point = layer.kind == atlas_core::GeometryKind::Point;
        let is_line = layer.kind == atlas_core::GeometryKind::Line;
        rows.push((layer.name.clone(), None, TEXT));
        for it in layer.legend_items() {
            if rows.len() >= MAX_ROWS {
                omitted += 1;
                continue;
            }
            let sw = if is_line {
                it.symbol.stroke
            } else {
                it.symbol.fill
            };
            let _ = is_point;
            rows.push((format!("  {}", it.label), Some(sw), TEXT));
        }
    }

    if omitted > 0 {
        rows.push((format!("  … 其余 {omitted} 项"), None, TEXT));
    }

    let mut height = pad;
    for (text, _, _) in &rows {
        let (_, h) = c.measure(text, size);
        height += h * 1.35;
    }
    height += pad;

    let box_h = height.min(r.h);
    let rect = RectPx::new(r.x, r.y, r.w, box_h);
    c.fill_rect(rect, Rgba::new(255, 255, 255, 235));
    c.stroke_rect(rect, BORDER, 0.6);

    let mut y = rect.y + pad;
    for (text, sw, color) in rows {
        let (_, h) = c.measure(&text, size);
        let mut x = rect.x + pad;
        if let Some(sw_color) = sw {
            let sy = y + (h - swatch[1]) * 0.5;
            c.fill_rect(RectPx::new(x, sy, swatch[0], swatch[1]), sw_color);
            c.stroke_rect(RectPx::new(x, sy, swatch[0], swatch[1]), BORDER, 0.4);
            x += swatch[0] + 2.0 * k;
        }
        c.text(&text, [x, y], size, color, Anchor::Start);
        y += h * 1.35;
    }
    let _ = title_size;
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
    let (meters, px) = nice_length(mpp, r.w.max(40.0) * 0.9);
    if px <= 1.0 {
        return;
    }
    let px = px.min(r.w * 0.95);
    let h = 1.6 * k;
    let x0 = r.x;
    let y0 = r.y + r.h - h;
    c.fill_rect(RectPx::new(x0, y0, px * 0.5, h), TEXT);
    c.stroke_rect(RectPx::new(x0 + px * 0.5, y0, px * 0.5, h), TEXT, 0.5);

    let size = 7.0 * k;
    c.text("0", [x0, y0 - size * 1.2], size, TEXT, Anchor::Start);
    let label = format_distance(meters);
    c.text(&label, [x0 + px, y0 - size * 1.2], size, TEXT, Anchor::End);
}

fn nice_length(mpp: f64, target_px: f32) -> (f64, f32) {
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

fn format_distance(m: f64) -> String {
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

fn draw_overview_placeholder(c: &mut dyn Canvas, r: RectPx) {
    let k = c.px_per_mm();
    c.fill_rect(r, Rgba::new(255, 255, 255, 200));
    c.stroke_rect(r, BORDER, 0.6);
    let size = 7.0 * k;
    c.text(
        "定位指示器（M6）",
        [r.x + 2.0 * k, r.y + 2.0 * k],
        size,
        BORDER,
        Anchor::Start,
    );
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
