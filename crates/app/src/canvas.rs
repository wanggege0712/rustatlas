//! 地图视图的画布。
//!
//! 渲染只有一条路径：`AppState.datasets` 里的 `VectorLayer`（经纬度几何）→
//! Web Mercator → 屏幕。内置示例数据和 Shapefile 走同一段代码，
//! 所以换数据源不会改变观感。

use atlas_core::vector::{Feature, Geom, VectorLayer};
use atlas_core::{GeometryKind, Layer, Rgba, Symbol, Symbology};
use atlas_render::{ScreenRect, View, project, unproject};
use atlas_ui::fonts::icon_font;
use atlas_ui::icons;
use atlas_ui::{ACCENT, BORDER, TEXT, TEXT_WEAK};
use egui::{
    Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2,
};

use crate::state::AppState;

const OCEAN: Color32 = Color32::from_rgb(0xE8, 0xF0, 0xF8);
const GRATICULE: Color32 = Color32::from_rgb(0xD3, 0xDD, 0xE8);
const LAND_BORDER: Color32 = Color32::from_rgb(0x92, 0x9C, 0xA6);
const LABEL: Color32 = Color32::from_rgb(0x54, 0x5F, 0x6B);

#[derive(Clone, Copy)]
struct Style {
    fill: Color32,
    stroke: Color32,
    width: f32,
    radius: f32,
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let rect = ui.available_rect_before_wrap();
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());

    // 视图范围必须与视口同宽高比，否则墨卡托世界图会被拉伸。
    // 只在比例偏差超过 1% 时修正，所以拖动和缩放不会反复触发。
    let aspect = f64::from(rect.width() / rect.height().max(1.0));
    state.last_aspect = aspect;
    {
        let e = state.doc().extent;
        let cur = if e.height() > 0.0 {
            e.width() / e.height()
        } else {
            aspect
        };
        if (cur - aspect).abs() > 0.01 {
            let fitted = e.fit_aspect(aspect);
            state.doc_mut().extent = fitted;
        }
    }

    interact(ui, state, &resp, rect);

    let doc = state.doc();
    let extent = doc.extent;
    let graticule = doc.show_graticule;
    let view = View {
        extent,
        screen: ScreenRect::new(
            rect.min.x,
            rect.min.y,
            rect.width().max(1.0),
            rect.height().max(1.0),
        ),
    };

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, OCEAN);

    if graticule {
        draw_graticule(&painter, view, rect);
    }
    draw_layers(&painter, state, view);
    draw_overview_furniture(ui, &painter, state, view, rect);
    zoom_buttons(ui, state, rect);
}

fn interact(ui: &Ui, state: &mut AppState, resp: &Response, rect: Rect) {
    if resp.dragged() {
        let d = resp.drag_delta();
        if d != Vec2::ZERO {
            let doc = state.doc_mut();
            let v = View {
                extent: doc.extent,
                screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
            };
            doc.extent = v.panned(d.x, d.y).extent;
        }
    }

    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
    if scroll.abs() > 0.5
        && let Some(hover) = resp.hover_pos()
        && rect.contains(hover)
    {
        let factor = (f64::from(scroll) * 0.0035).exp();
        let doc = state.doc_mut();
        let v = View {
            extent: doc.extent,
            screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
        };
        doc.extent = v.zoomed_at(hover.x, hover.y, factor).extent;
    }

    if let Some(pos) = resp.hover_pos()
        && rect.contains(pos)
    {
        let v = View {
            extent: state.doc().extent,
            screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
        };
        let [wx, wy] = v.to_world(pos.x, pos.y);
        let [lon, lat] = unproject(wx, wy);
        state.status.lon = lon;
        state.status.lat = lat;
        state.status.scale_denominator = v.scale_denominator(lat);
        state.status.zoom_level = -(v.meters_per_pixel(lat).max(1e-9) / 156_543.0).log2();
    } else if let Some(doc) = state.tabs.get(state.active_tab) {
        let v = View {
            extent: doc.extent,
            screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
        };
        let c = v.extent.center();
        let [lon, lat] = unproject(c[0], c[1]);
        state.status.lon = lon;
        state.status.lat = lat;
        state.status.scale_denominator = v.scale_denominator(lat);
        state.status.zoom_level = -(v.meters_per_pixel(lat).max(1e-9) / 156_543.0).log2();
    }

    if resp.double_clicked() {
        state.doc_mut().extent = crate::state::world_extent();
    }
}

fn draw_graticule(painter: &Painter, view: View, rect: Rect) {
    let stroke = Stroke::new(0.6, GRATICULE);
    let mut lon = -180;
    while lon <= 180 {
        let [x, _] = project(f64::from(lon), 0.0);
        let sx = view.to_screen(x, 0.0)[0];
        if sx >= rect.min.x && sx <= rect.max.x {
            painter.line_segment(
                [egui::pos2(sx, rect.min.y), egui::pos2(sx, rect.max.y)],
                stroke,
            );
        }
        lon += 30;
    }
    let mut lat = -60;
    while lat <= 80 {
        let [_, y] = project(0.0, f64::from(lat));
        let sy = view.to_screen(0.0, y)[1];
        if sy >= rect.min.y && sy <= rect.max.y {
            painter.line_segment(
                [egui::pos2(rect.min.x, sy), egui::pos2(rect.max.x, sy)],
                stroke,
            );
        }
        lat += 30;
    }
}

fn draw_layers(painter: &Painter, state: &AppState, view: View) {
    for layer in &state.project.layers {
        if !layer.visible {
            continue;
        }
        let Some(ds) = state.datasets.get(&layer.id) else {
            continue;
        };
        for f in &ds.features {
            let st = resolve_style(layer, ds, f);
            draw_geom(painter, view, &f.geom, st);
        }
        if layer.kind == GeometryKind::Point {
            label_points(painter, view, ds);
        }
    }
}

fn draw_geom(painter: &Painter, view: View, geom: &Geom, st: Style) {
    match geom {
        Geom::Polygon(rings) => {
            for ring in rings {
                fill_ring(
                    painter,
                    view,
                    ring,
                    st.fill,
                    Stroke::new(st.width, st.stroke),
                );
            }
        }
        Geom::Line(pts) => {
            if pts.len() < 2 {
                return;
            }
            let screen: Vec<Pos2> = pts
                .iter()
                .map(|p| {
                    let [x, y] = project(p[0], p[1]);
                    let [sx, sy] = view.to_screen(x, y);
                    egui::pos2(sx, sy)
                })
                .collect();
            painter.add(Shape::line(screen, Stroke::new(st.width, st.stroke)));
        }
        Geom::Point(p) => {
            let [x, y] = project(p[0], p[1]);
            let [sx, sy] = view.to_screen(x, y);
            let c = egui::pos2(sx, sy);
            painter.circle_filled(c, st.radius, st.fill);
            painter.circle_stroke(c, st.radius, Stroke::new(0.8, st.stroke));
        }
    }
}

fn resolve_style(layer: &Layer, ds: &VectorLayer, f: &Feature) -> Style {
    let from_symbol = |s: &Symbol| Style {
        fill: c32(s.fill),
        stroke: c32(s.stroke),
        width: s.width.max(0.4),
        radius: s.radius.max(2.0),
    };

    match &layer.symbology {
        Symbology::Single(s) => from_symbol(s),
        Symbology::Categorized { field, classes } => {
            let key = ds.attr(f, field).map(|v| v.key()).unwrap_or_default();
            match classes.iter().find(|c| c.value == key) {
                Some(c) => from_symbol(&c.symbol),
                None => from_symbol(&classes.first().map(|c| c.symbol).unwrap_or(Symbol {
                    fill: Rgba::rgb(0xD8, 0xDD, 0xE3),
                    stroke: Rgba::rgb(0x8A, 0x93, 0x9C),
                    width: 0.6,
                    radius: 3.0,
                })),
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
                stroke: LAND_BORDER,
                width: 0.5,
                radius: if layer.kind == GeometryKind::Point {
                    1.5 + (v.max(0.0) / 4.0e7).sqrt() as f32 * 3.2
                } else {
                    0.0
                },
            }
        }
    }
}

fn bin_color(breaks: &[f64], colors: &[Rgba], v: f64) -> Color32 {
    if colors.is_empty() {
        return Color32::GRAY;
    }
    for (i, c) in colors.iter().enumerate() {
        let hi = breaks.get(i + 1).copied().unwrap_or(f64::INFINITY);
        if v <= hi {
            return c32(*c);
        }
    }
    c32(*colors.last().unwrap_or(&Rgba::rgb(200, 200, 200)))
}

fn c32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

fn fill_ring(painter: &Painter, view: View, ring: &[[f64; 2]], fill: Color32, stroke: Stroke) {
    if ring.len() < 3 {
        return;
    }
    let mut pts = Vec::with_capacity(ring.len());
    let mut flat = Vec::with_capacity(ring.len() * 2);
    for p in ring {
        let [x, y] = project(p[0], p[1]);
        let [sx, sy] = view.to_screen(x, y);
        pts.push(egui::pos2(sx, sy));
        flat.push(f64::from(sx));
        flat.push(f64::from(sy));
    }
    let Ok(tris) = earcutr::earcut(&flat, &[], 2) else {
        return;
    };
    let mut mesh = Mesh::default();
    for p in &pts {
        mesh.colored_vertex(*p, fill);
    }
    // earcut 的输出长度一定是 3 的倍数；`as_chunks` 让这一点在类型上成立。
    let (tris, _) = tris.as_chunks::<3>();
    for t in tris {
        mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
    }
    painter.add(Shape::mesh(mesh));

    let mut outline = pts;
    outline.push(outline[0]);
    painter.add(Shape::line(outline, stroke));
}

/// 点图层的名称标注。只标前若干个，用矩形做最简避让。
fn label_points(painter: &Painter, view: View, ds: &VectorLayer) {
    let Some(idx) = ds.field_index("name") else {
        return;
    };
    let mut placed: Vec<Rect> = Vec::new();
    for f in ds.features.iter().take(40) {
        let Geom::Point(p) = &f.geom else { continue };
        let Some(name) = f.attrs.get(idx).map(|v| v.as_str()) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let [x, y] = project(p[0], p[1]);
        let [sx, sy] = view.to_screen(x, y);
        let galley = painter.layout_no_wrap(name, FontId::proportional(9.5), LABEL);
        let r = Rect::from_min_size(
            egui::pos2(sx + 4.0, sy - galley.size().y * 0.5),
            galley.size(),
        );
        if placed.iter().any(|o| o.intersects(r)) {
            continue;
        }
        placed.push(r);
        painter.galley(r.min, galley, LABEL);
    }
}

fn draw_overview_furniture(_ui: &Ui, painter: &Painter, state: &AppState, view: View, rect: Rect) {
    // 指北针
    let c = egui::pos2(rect.min.x + 30.0, rect.min.y + 30.0);
    painter.circle_filled(c, 15.0, Color32::from_white_alpha(210));
    painter.circle_stroke(c, 15.0, Stroke::new(1.0, BORDER));
    painter.add(Shape::convex_polygon(
        vec![
            egui::pos2(c.x, c.y - 9.0),
            egui::pos2(c.x - 4.5, c.y + 7.0),
            egui::pos2(c.x, c.y + 2.5),
            egui::pos2(c.x + 4.5, c.y + 7.0),
        ],
        TEXT,
        Stroke::NONE,
    ));
    painter.text(
        egui::pos2(c.x, c.y + 8.0),
        Align2::CENTER_TOP,
        "N",
        FontId::proportional(7.0),
        TEXT_WEAK,
    );

    // 比例尺
    let lat = state.status.lat;
    let mpp = view.meters_per_pixel(if lat.abs() < 0.01 { 0.0 } else { lat });
    if mpp > 0.0 {
        let (meters, px) = nice_length(mpp, 130.0);
        let px = px.clamp(24.0, rect.width() * 0.45);
        let x0 = rect.min.x + 22.0;
        let y0 = rect.max.y - 28.0;
        let h = 6.0;
        painter.rect_filled(
            Rect::from_min_size(egui::pos2(x0, y0), Vec2::new(px * 0.5, h)),
            0.0,
            TEXT,
        );
        painter.rect_stroke(
            Rect::from_min_size(egui::pos2(x0 + px * 0.5, y0), Vec2::new(px * 0.5, h)),
            0.0,
            Stroke::new(1.0, TEXT),
            egui::StrokeKind::Middle,
        );
        painter.text(
            egui::pos2(x0, y0 - 2.0),
            Align2::LEFT_BOTTOM,
            "0",
            FontId::proportional(9.0),
            TEXT_WEAK,
        );
        painter.text(
            egui::pos2(x0 + px, y0 - 2.0),
            Align2::CENTER_BOTTOM,
            format_distance(meters),
            FontId::proportional(9.0),
            TEXT_WEAK,
        );
    }

    painter.text(
        egui::pos2(rect.max.x - 12.0, rect.max.y - 10.0),
        Align2::RIGHT_BOTTOM,
        "WGS 84 / Web Mercator",
        FontId::proportional(9.0),
        TEXT_WEAK,
    );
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

fn zoom_buttons(ui: &mut Ui, state: &mut AppState, rect: Rect) {
    let size = Vec2::splat(26.0);
    let x = rect.max.x - 16.0 - size.x;
    let mut y = rect.min.y + 16.0;
    let items = [
        (icons::ZOOM_IN, "放大"),
        (icons::ZOOM_OUT, "缩小"),
        (icons::ARROWS_OUT, "全图"),
    ];
    for (i, (icon, tip)) in items.iter().enumerate() {
        let r = Rect::from_min_size(egui::pos2(x, y), size);
        let resp = ui.interact(r, ui.scope_id().with(("zoom", i)), Sense::click());
        let p = ui.painter();
        if resp.hovered() {
            p.circle_filled(r.center(), 13.0, Color32::WHITE);
            p.circle_stroke(r.center(), 13.0, Stroke::new(1.0, ACCENT));
        } else {
            p.circle_filled(r.center(), 13.0, Color32::from_white_alpha(235));
            p.circle_stroke(r.center(), 13.0, Stroke::new(1.0, BORDER));
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            *icon,
            icon_font(13.0),
            TEXT,
        );
        if resp.clicked() {
            let center = rect.center();
            match i {
                0 => {
                    let v = View {
                        extent: state.doc().extent,
                        screen: ScreenRect::new(
                            rect.min.x,
                            rect.min.y,
                            rect.width(),
                            rect.height(),
                        ),
                    };
                    state.doc_mut().extent = v.zoomed_at(center.x, center.y, 1.6).extent;
                }
                1 => {
                    let v = View {
                        extent: state.doc().extent,
                        screen: ScreenRect::new(
                            rect.min.x,
                            rect.min.y,
                            rect.width(),
                            rect.height(),
                        ),
                    };
                    state.doc_mut().extent = v.zoomed_at(center.x, center.y, 1.0 / 1.6).extent;
                }
                _ => state.doc_mut().extent = crate::state::world_extent(),
            }
        }
        resp.on_hover_text(*tip);
        y += 30.0;
    }
}
