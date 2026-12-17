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

    // 只用 `Default` 加需要变的那一项：这里原本把海色、标签色、unit_scale 又抄了一遍，
    // 默认值一改，地图视图就会和出图悄悄不一致。
    let opts = MapOptions {
        graticule: graticule.then_some(Rgba::rgb(0xD3, 0xDD, 0xE8)),
        ..MapOptions::default()
    };

    // 地图视图的底图：换算与版面共用 `basemap_uv`，两边不会画出不同的位置。
    if let Some(bm) = &state.basemap_image
        && let Some(tex) = state.basemap_tex.as_ref()
    {
        let v = View {
            extent: state.doc().extent,
            screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
        };
        let img = atlas_render::lonlat_bbox_to_merc(&bm.extent);
        if let Some((uv, dst)) = atlas_render::basemap_uv(&img, &v) {
            let r = egui::Rect::from_min_size(egui::pos2(dst.x, dst.y), egui::vec2(dst.w, dst.h));
            painter.image(
                tex.id(),
                r,
                egui::Rect::from_min_max(egui::pos2(uv[0], uv[1]), egui::pos2(uv[2], uv[3])),
                egui::Color32::WHITE,
            );
        }
    }

    // 瓦片底图：位置换算复用 `TileSet::pieces` + `basemap_uv`，和导出一模一样。
    // 纹理按图片指针缓存，否则每帧都要重传几十张。
    if let Some(ts) = state.tiles.clone() {
        let v = View {
            extent: state.doc().extent,
            screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
        };
        for piece in ts.pieces(&v.extent) {
            let Some((uv, dst)) = atlas_render::basemap_uv(&piece.bbox, &v) else {
                continue;
            };
            let key = std::sync::Arc::as_ptr(&piece.img) as usize;
            let tex = state.tile_tex.entry(key).or_insert_with(|| {
                let img = egui::ColorImage::from_rgb(
                    [piece.img.w as usize, piece.img.h as usize],
                    &piece.img.rgb,
                );
                ui.ctx()
                    .load_texture(format!("tile-{key:x}"), img, Default::default())
            });
            let r = egui::Rect::from_min_size(
                egui::pos2(dst.x, dst.y),
                egui::vec2(dst.w.max(0.0), dst.h.max(0.0)),
            );
            painter.image(
                tex.id(),
                r,
                egui::Rect::from_min_max(egui::pos2(uv[0], uv[1]), egui::pos2(uv[2], uv[3])),
                egui::Color32::WHITE,
            );
        }
    }

    {
        // 画布原点取 (0,0)、px_per_mm 取 1：`View::to_screen` 已经给出绝对屏幕坐标。
        // 地图视图里也可能有图片点符号，纹理表同样 clone 一份挂上
        let icon_map = state.icon_textures.clone();
        let mut canvas = EguiCanvas::new(
            &painter,
            egui::Pos2::ZERO,
            1.0,
            (rect.width(), rect.height()),
        )
        .with_basemap(state.basemap_tex.as_ref())
        .with_tiles(
            Some(ui.ctx()),
            if state.tiles.is_some() {
                Some(&mut state.tile_tex)
            } else {
                None
            },
        )
        .with_icons(Some(&icon_map));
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

    draw_overview_furniture(&painter, view, rect);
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
            doc.extent = v.panned(d.x, d.y).clamped_to_world().extent;
        }
    }

    // 滚轮缩放。
    //
    // 早先读的是 `smooth_scroll_delta` —— 那是被 egui 平滑过的余量，会在随后
    // 好几帧里持续非零。每帧都乘一次 `exp(scroll·k)`，一次滚轮就被放大成连乘，
    // 手感是"越滚越冲、尺寸一下跳过头"。改用 `raw_scroll_delta`（只含本帧事件），
    // 一次事件只应用一次。
    //
    // 触控板捏合与 Ctrl+滚轮走 `zoom_delta()`，和滚轮分开处理，别互相叠加。
    let hover_in = resp.hover_pos().filter(|p| rect.contains(*p));
    if let Some(hover) = hover_in {
        let v = View {
            extent: state.doc().extent,
            screen: ScreenRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
        };
        let pinch = ui.input(|i| i.zoom_delta());
        // 直接从本帧的原始事件里取滚轮量：`smooth_scroll_delta` 是平滑后的余量，
        // 会在随后几帧里持续非零，每帧乘一次就成了连乘。
        let scroll: f32 = ui.input(|i| {
            i.raw
                .events
                .iter()
                .map(|e| match e {
                    egui::Event::MouseWheel { unit, delta, .. } => match unit {
                        // 行/页单位折成像素，和默认行高对齐
                        egui::MouseWheelUnit::Line => delta.y * 50.0,
                        egui::MouseWheelUnit::Page => delta.y * 400.0,
                        egui::MouseWheelUnit::Point => delta.y,
                    },
                    _ => 0.0,
                })
                .sum()
        });
        let factor = if (pinch - 1.0).abs() > 1e-4 {
            f64::from(pinch)
        } else if scroll.abs() > 0.5 {
            (f64::from(scroll) * 0.0035).exp()
        } else {
            1.0
        };
        if (factor - 1.0).abs() > 1e-6 {
            // 单次事件的倍率封顶：有些鼠标/触控板一次能报几百，不封会把视野
            // 一步滚到地球另一边
            let factor = factor.clamp(1.0 / 2.5, 2.5);
            let doc = state.doc_mut();
            doc.extent = v
                .zoomed_at(hover.x, hover.y, factor)
                .clamped_to_world()
                .extent;
        }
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
        // 比例尺按**视野中心**算：跟着鼠标算的话，鼠标一横向移动纬度就变，
        // 每像素米数随之变，"好看刻度"的长度和数字都会跳。
        let [_, c_lat] = unproject(v.extent.center()[0], v.extent.center()[1]);
        state.status.scale_denominator = v.scale_denominator(c_lat);
        state.status.zoom_level = -(v.meters_per_pixel(c_lat).max(1e-9) / 156_543.0).log2();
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

fn draw_overview_furniture(painter: &Painter, view: View, rect: Rect) {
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

    // 比例尺：中心纬度，不是鼠标纬度（鼠标一动比例尺就跳，见 interact 里的注释）
    let [_, lat] = atlas_render::unproject(view.extent.center()[0], view.extent.center()[1]);
    let mpp = view.meters_per_pixel(lat);
    if mpp > 0.0 {
        let (meters, px) = mapview::nice_length(mpp, 130.0);
        // 地图视图被压得很窄时（右栏拖宽、窗口缩小），0.45*宽度 可能比下限 24 还小，
        // `f32::clamp` 会直接 panic（min > max）—— 整个界面就此崩一帧。
        let max_px = (rect.width() * 0.45).max(24.0);
        let px = px.clamp(24.0, max_px);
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
