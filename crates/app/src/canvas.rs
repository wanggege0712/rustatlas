//! 地图视图。
//!
//! 数据绘制全部走 `atlas_render::mapview`，和版式里的地图框是同一段代码；
//! 这里只处理交互（平移/缩放/坐标读数）和屏幕浮层（指北针、比例尺、缩放钮）。

use atlas_core::Rgba;
use atlas_render::mapview::{self, MapOptions};
use atlas_render::{ScreenRect, View, unproject};
use atlas_ui::fonts::icon_font;
use atlas_ui::icons;
use atlas_ui::{ACCENT, BORDER, TEXT, TEXT_WEAK};
use egui::{Align2, Color32, FontId, Painter, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

use crate::egui_canvas::EguiCanvas;
use crate::state::AppState;

const OCEAN: Color32 = Color32::from_rgb(0xE8, 0xF0, 0xF8);

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let rect = ui.available_rect_before_wrap();
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());

    // 视图范围必须与视口同宽高比，否则墨卡托世界图会被拉伸。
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
            state.doc_mut().extent = e.fit_aspect(aspect);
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

    // 底图纹理按需建一次（与版式视图共用同一份 state.basemap_tex）。
    if state.basemap_image.is_some() && state.basemap_tex.is_none() {
        let img = state
            .basemap_image
            .as_ref()
            .map(|b| egui::ColorImage::from_rgb([b.width as usize, b.height as usize], &b.rgb));
        if let Some(img) = img {
            state.basemap_tex = Some(ui.ctx().load_texture("basemap", img, Default::default()));
        }
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, OCEAN);

    // 地图视图的底图：直接铺在整个视图上（版式那边由 compose 负责）。
    if let Some(bm) = &state.basemap_image
        && let Some(tex) = state.basemap_tex.as_ref()
    {
        let v = View {
            extent: state.doc().extent,
            screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
        };
        let [x0, y0] = atlas_render::project(bm.extent.min_x, bm.extent.max_y);
        let [x1, y1] = atlas_render::project(bm.extent.max_x, bm.extent.min_y);
        let img = atlas_core::BBox::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
        let inter = img.intersect(&v.extent);
        if inter.is_valid() && img.width() > 0.0 && img.height() > 0.0 {
            let uv = [
                ((inter.min_x - img.min_x) / img.width()) as f32,
                ((inter.min_y - img.min_y) / img.height()) as f32,
                ((inter.max_x - img.min_x) / img.width()) as f32,
                ((inter.max_y - img.min_y) / img.height()) as f32,
            ];
            let p0 = v.to_screen(inter.min_x, inter.min_y);
            let p1 = v.to_screen(inter.max_x, inter.max_y);
            let r = egui::Rect::from_min_max(egui::pos2(p0[0], p0[1]), egui::pos2(p1[0], p1[1]));
            painter.image(
                tex.id(),
                r,
                egui::Rect::from_min_max(egui::pos2(uv[0], uv[1]), egui::pos2(uv[2], uv[3])),
                egui::Color32::WHITE,
            );
        }
    }

    // 只用 `Default` 加需要变的那一项：这里原本把海色、标签色、unit_scale 又抄了一遍，
    // 默认值一改，地图视图就会和出图悄悄不一致。
    let opts = MapOptions {
        graticule: graticule.then_some(Rgba::rgb(0xD3, 0xDD, 0xE8)),
        ..MapOptions::default()
    };
    {
        // 画布原点取 (0,0)、px_per_mm 取 1：`View::to_screen` 已经给出绝对屏幕坐标。
        let mut canvas = EguiCanvas::new(
            &painter,
            egui::Pos2::ZERO,
            1.0,
            (rect.width(), rect.height()),
        )
        .with_basemap(state.basemap_tex.as_ref());
        let picked: Vec<(atlas_core::LayerId, usize)> = state
            .selection
            .iter()
            .flat_map(|(lid, set)| set.iter().map(move |i| (*lid, *i)))
            .collect();
        mapview::draw(
            &mut canvas,
            &view,
            &state.project.layers,
            &state.datasets,
            &opts,
            &picked,
        );
    }

    draw_overview_furniture(&painter, state, view, rect);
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

    // 单击选要素（Shift 追加），空白处单击清空。
    if resp.clicked()
        && let Some(pos) = resp.interact_pointer_pos()
        && rect.contains(pos)
    {
        let v = View {
            extent: state.doc().extent,
            screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
        };
        let [wx, wy] = v.to_world(pos.x, pos.y);
        let [lon, lat] = unproject(wx, wy);
        // 容差按屏幕像素折算：放大后点到边线附近也算选中。
        let tol = (v.meters_per_pixel(lat) * 6.0 / 111_320.0).max(1e-6);
        let additive = ui.input(|i| i.modifiers.shift);
        match pick(state, lon, lat, tol) {
            Some((layer, index)) => {
                state.select_feature(layer, index, additive);
                state.push_log(format!("选中要素：图层 {layer} 第 {} 个", index + 1));
            }
            None => {
                if !additive {
                    state.clear_selection();
                }
            }
        }
    }

    if resp.double_clicked() {
        state.doc_mut().extent = crate::state::world_extent();
    }
}

/// 从上层图层往下找第一个被点中的要素。
///
/// 图层按绘制顺序反着找（后画的在上），要素也同样反着找，
/// 否则叠在一起时选中的永远是最底下那个。
fn pick(state: &AppState, lon: f64, lat: f64, tol: f64) -> Option<(atlas_core::LayerId, usize)> {
    for layer in state.project.layers.iter().rev() {
        if !layer.visible {
            continue;
        }
        let Some(ds) = state.datasets.get(&layer.id) else {
            continue;
        };
        for i in (0..ds.features.len()).rev() {
            let f = &ds.features[i];
            if lon < f.bbox.min_x - tol
                || lon > f.bbox.max_x + tol
                || lat < f.bbox.min_y - tol
                || lat > f.bbox.max_y + tol
            {
                continue;
            }
            if f.geom.contains_point(lon, lat, tol) {
                return Some((layer.id, i));
            }
        }
    }
    None
}

fn draw_overview_furniture(painter: &Painter, state: &AppState, view: View, rect: Rect) {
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
    let mpp = view.meters_per_pixel(lat);
    if mpp > 0.0 {
        let (meters, px) = mapview::nice_length(mpp, 130.0);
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
            mapview::format_distance(meters),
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
