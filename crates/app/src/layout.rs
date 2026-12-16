//! 版式视图：页面画布 + 元素拖拽。
//!
//! 渲染走 `atlas_render::compose`，和导出 PNG/PDF 是同一段代码；
//! 这里只负责把 mm 变成屏幕点、处理选择与拖拽。

use atlas_core::{ElementId, ElementKind, RectMm};
use atlas_render::compose::{ComposeInput, compose};
use atlas_ui::fonts::icon_font;
use atlas_ui::icons;
use atlas_ui::{ACCENT, BORDER, CANVAS_BG, HOVER, TEXT_FAINT, TEXT_WEAK};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::egui_canvas::EguiCanvas;
use crate::state::AppState;

/// 96 dpi 下 1 mm 等于多少屏幕点。
pub const PX_PER_MM_100: f32 = 96.0 / 25.4;

#[derive(Default)]
pub struct LayoutState {
    pub selected: Option<ElementId>,
    pub zoom: f32,
    pub show_grid: bool,
}

impl LayoutState {
    pub fn new() -> Self {
        Self {
            selected: None,
            zoom: 1.0,
            show_grid: false,
        }
    }
}

pub struct PageGeom {
    pub origin: Pos2,
    pub px_per_mm: f32,
    pub w: f32,
    pub h: f32,
}

impl PageGeom {
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(self.origin, Vec2::new(self.w, self.h))
    }

    pub fn to_screen(&self, r: &RectMm) -> Rect {
        Rect::from_min_size(
            self.origin + Vec2::new(r.x as f32 * self.px_per_mm, r.y as f32 * self.px_per_mm),
            Vec2::new(r.w as f32 * self.px_per_mm, r.h as f32 * self.px_per_mm),
        )
    }
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, CANVAS_BG);

    let geom = page_geom(state, rect);
    // 页面阴影 + 纸张
    painter.rect_filled(
        geom.rect().translate(Vec2::new(2.0, 3.0)),
        0.0,
        Color32::from_black_alpha(20),
    );

    {
        // 底图纹理按需建一次：每帧重建 1600×1100 的纹理太贵。
        // 必须在 `current_page()` 借出 state 之前做完 —— 否则借用冲突。
        if state.basemap_image.is_some() && state.basemap_tex.is_none() {
            let img = state
                .basemap_image
                .as_ref()
                .map(|b| egui::ColorImage::from_rgb([b.width as usize, b.height as usize], &b.rgb));
            if let Some(img) = img {
                state.basemap_tex = Some(ui.ctx().load_texture("basemap", img, Default::default()));
            }
        }

        // 复制一份页面条目：下面要 `&mut state.tile_tex`，只要还借着 state
        // 整体，borrow checker 就不让动别的字段。
        let entry = state.current_page().cloned();
        let coverage = state.coverage_dataset().cloned();

        let input = ComposeInput {
            page: &state.project.page,
            project: &state.project,
            datasets: &state.datasets,
            page_no: state.page_cursor,
            page_count: state.page_total().max(1),
            atlas_name: &state.project.meta.title,
            page_name: entry.as_ref().map(|e| e.label.as_str()),
            guides: true,
            page_entry: entry.as_ref(),
            coverage: coverage.as_ref(),
            basemap: state.basemap_image.as_ref(),
            tiles: state.tiles.as_deref(),
        };
        // 纹理表 clone 一份再挂：TextureHandle 内部是 Arc，clone 很便宜，
        // 但能在 canvas 借用它的同时继续用 &mut state
        let icons = state.icon_textures.clone();
        let tile_tex = if state.tiles.is_some() {
            Some(&mut state.tile_tex)
        } else {
            None
        };
        let mut canvas = EguiCanvas::new(&painter, geom.origin, geom.px_per_mm, (geom.w, geom.h))
            .with_basemap(state.basemap_tex.as_ref())
            .with_tiles(Some(ui.ctx()), tile_tex)
            .with_icons(Some(&icons));
        compose(&input, &mut canvas);
    }

    if state.layout.show_grid {
        draw_grid(&painter, &geom);
    }

    // 滚轮缩放：地图视图里滚轮是缩放，版式里也应该是 —— 此前滚轮在这个视图
    // 完全没响应，用户只能去点左上角那几个按钮。用本帧原始事件，别用平滑余量
    // （否则一次滚轮会被逐帧连乘，尺寸一下冲过头）。
    let wheel: f32 = ui.input(|i| {
        i.raw
            .events
            .iter()
            .map(|e| match e {
                egui::Event::MouseWheel { unit, delta, .. } => match unit {
                    egui::MouseWheelUnit::Line => delta.y * 50.0,
                    egui::MouseWheelUnit::Page => delta.y * 400.0,
                    egui::MouseWheelUnit::Point => delta.y,
                },
                _ => 0.0,
            })
            .sum()
    });
    let over = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| rect.contains(p));
    if wheel.abs() > 0.5 && over {
        state.layout.zoom = zoom_after_wheel(state.layout.zoom, wheel);
    }

    element_interaction(ui, state, &geom);
    draw_selection(&painter, state, &geom);
    toolbar(ui, state, rect, &geom);
    page_nav(ui, state, rect);
    footer_hint(&painter, state, rect, &geom);
}

/// 滚轮量 → 新缩放。单次滚轮的倍率封顶，别让一只"高分辨率鼠标"一步把页面
/// 滚到只剩一角。
pub fn zoom_after_wheel(zoom: f32, wheel: f32) -> f32 {
    let step = (f64::from(wheel) * 0.0035).exp().clamp(1.0 / 2.0, 2.0) as f32;
    (zoom * step).clamp(0.2, 6.0)
}

fn page_geom(state: &AppState, rect: Rect) -> PageGeom {
    let (pw_mm, ph_mm) = state.project.page.size_mm();
    let pad = 64.0_f32;
    let fit = ((rect.width() - pad) / (pw_mm as f32 * PX_PER_MM_100))
        .min((rect.height() - pad) / (ph_mm as f32 * PX_PER_MM_100))
        .max(0.08);
    let zoom = fit * state.layout.zoom.max(0.05);
    let px_per_mm = PX_PER_MM_100 * zoom;
    let w = pw_mm as f32 * px_per_mm;
    let h = ph_mm as f32 * px_per_mm;
    PageGeom {
        origin: Pos2::new(rect.center().x - w * 0.5, rect.center().y - h * 0.5),
        px_per_mm,
        w,
        h,
    }
}

fn draw_grid(painter: &egui::Painter, geom: &PageGeom) {
    let step_mm = 10.0;
    let step = step_mm * geom.px_per_mm;
    let r = geom.rect();
    let stroke = Stroke::new(0.5, Color32::from_rgba_unmultiplied(0x1A, 0x6F, 0xD4, 28));
    let mut x = r.min.x + step;
    while x < r.max.x {
        painter.line_segment([Pos2::new(x, r.min.y), Pos2::new(x, r.max.y)], stroke);
        x += step;
    }
    let mut y = r.min.y + step;
    while y < r.max.y {
        painter.line_segment([Pos2::new(r.min.x, y), Pos2::new(r.max.x, y)], stroke);
        y += step;
    }
}

/// 吸附到 0.5 mm。
fn snap(v: f64) -> f64 {
    (v * 2.0).round() / 2.0
}

fn element_interaction(ui: &mut Ui, state: &mut AppState, geom: &PageGeom) {
    let ids: Vec<ElementId> = state.project.elements.iter().map(|e| e.id).collect();
    let mut clicked_any = false;

    for (i, id) in ids.iter().enumerate() {
        let Some(el) = state.project.elements.iter().find(|e| e.id == *id) else {
            continue;
        };
        if !el.visible {
            continue;
        }
        let r = geom.to_screen(&el.rect);
        let id_resp = ui.scope_id().with(("element", id));
        let resp = ui.interact(r, id_resp, Sense::click_and_drag());

        if resp.clicked() || resp.drag_started() {
            state.layout.selected = Some(*id);
            clicked_any = true;
        }
        if resp.dragged()
            && let Some(el) = state.project.elements.iter_mut().find(|e| e.id == *id)
            && !el.locked
        {
            let d = resp.drag_delta();
            el.rect.x = snap(el.rect.x + f64::from(d.x / geom.px_per_mm));
            el.rect.y = snap(el.rect.y + f64::from(d.y / geom.px_per_mm));
        }

        // 右下角缩放手柄
        let handle = Rect::from_min_size(r.max - Vec2::splat(8.0), Vec2::splat(10.0));
        let hresp = ui.interact(handle, ui.scope_id().with(("handle", i)), Sense::drag());
        if hresp.dragged()
            && let Some(el) = state.project.elements.iter_mut().find(|e| e.id == *id)
            && !el.locked
        {
            let d = hresp.drag_delta();
            el.rect.w = snap((el.rect.w + f64::from(d.x / geom.px_per_mm)).max(5.0));
            el.rect.h = snap((el.rect.h + f64::from(d.y / geom.px_per_mm)).max(5.0));
        }
    }

    if !clicked_any && ui.input(|i| i.pointer.primary_clicked()) {
        state.layout.selected = None;
    }
}

fn draw_selection(painter: &egui::Painter, state: &AppState, geom: &PageGeom) {
    let Some(id) = state.layout.selected else {
        return;
    };
    let Some(el) = state.project.elements.iter().find(|e| e.id == id) else {
        return;
    };
    let r = geom.to_screen(&el.rect);
    painter.rect_stroke(r, 0.0, Stroke::new(1.2, ACCENT), egui::StrokeKind::Outside);
    painter.rect_filled(
        Rect::from_min_size(r.max - Vec2::splat(4.0), Vec2::splat(8.0)),
        1.0,
        ACCENT,
    );
    if !el.locked {
        painter.text(
            r.min - Vec2::new(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            &el.name,
            FontId::proportional(9.5),
            ACCENT,
        );
    }
}

fn toolbar(ui: &mut Ui, state: &mut AppState, rect: Rect, geom: &PageGeom) {
    let bar = Rect::from_min_size(rect.min + Vec2::new(12.0, 10.0), Vec2::new(232.0, 26.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
    if icon_btn(&mut child, icons::ZOOM_OUT, "缩小") {
        state.layout.zoom = (state.layout.zoom / 1.2).max(0.2);
    }
    // 显示**真实屏幕比例**（适应页面 × 用户缩放）。此前只显示 `layout.zoom`，
    // 页面明明按 58% 画着，标签却说 100% —— 看到的尺寸和数字对不上。
    let shown = geom.px_per_mm / PX_PER_MM_100;
    child.label(
        egui::RichText::new(format!("{:.0}%", shown * 100.0))
            .size(10.0)
            .color(TEXT_WEAK),
    );
    if icon_btn(&mut child, icons::ZOOM_IN, "放大") {
        state.layout.zoom = (state.layout.zoom * 1.2).min(6.0);
    }
    if icon_btn(&mut child, icons::ARROWS_OUT, "适应页面") {
        state.layout.zoom = 1.0;
    }
    if icon_btn(&mut child, icons::GRID_FOUR, "网格") {
        state.layout.show_grid = !state.layout.show_grid;
    }
    let has_sel = state.layout.selected.is_some();
    if icon_btn(&mut child, icons::X, "删除选中元素")
        && let Some(id) = state.layout.selected
    {
        state.project.elements.retain(|e| e.id != id);
        state.layout.selected = None;
    }
    let _ = has_sel;
    if icon_btn(&mut child, icons::EXPORT, "导出 PNG") {
        state.export_request = true;
    }
}

/// 底部翻页条：8 个要素就是 8 页。
fn page_nav(ui: &mut Ui, state: &mut AppState, rect: Rect) {
    let total = state.page_total();
    if total == 0 {
        return;
    }
    let bar = Rect::from_min_size(
        Pos2::new(rect.center().x - 96.0, rect.max.y - 34.0),
        Vec2::new(200.0, 26.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);

    let mut cursor = state.page_cursor;
    if text_btn(&mut child, "‹", "上一页") {
        cursor = cursor.saturating_sub(1).max(1);
    }
    child.label(
        egui::RichText::new(format!("{cursor} / {total}"))
            .size(10.5)
            .color(TEXT_WEAK),
    );
    if text_btn(&mut child, "›", "下一页") {
        cursor = (cursor + 1).min(total);
    }
    state.page_cursor = cursor;
}

fn text_btn(ui: &mut Ui, label: &str, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 3.0, HOVER);
        p.rect_stroke(r, 3.0, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
    }
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(15.0),
        TEXT_WEAK,
    );
    resp.on_hover_text(tip).clicked()
}

fn icon_btn(ui: &mut Ui, icon: &str, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 3.0, HOVER);
        p.rect_stroke(r, 3.0, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
    }
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        icon,
        icon_font(12.0),
        TEXT_WEAK,
    );
    resp.on_hover_text(tip).clicked()
}

fn footer_hint(painter: &egui::Painter, state: &AppState, rect: Rect, geom: &PageGeom) {
    let (pw, ph) = state.project.page.size_mm();
    let text = format!(
        "{pw:.0} × {ph:.0} mm · {:.0} dpi · 拖动移动，右下角缩放，Delete 删除",
        state.project.page.dpi
    );
    painter.text(
        Pos2::new(rect.max.x - 12.0, rect.max.y - 8.0),
        Align2::RIGHT_BOTTOM,
        text,
        FontId::proportional(9.5),
        TEXT_FAINT,
    );
    // 页面尺寸角标
    painter.text(
        geom.rect().min + Vec2::new(0.0, -4.0),
        Align2::LEFT_BOTTOM,
        format!("{} × {}", pw.round(), ph.round()),
        FontId::proportional(9.0),
        TEXT_FAINT,
    );
}

/// 属性面板里用：元素类型名。
pub fn kind_label(k: &ElementKind) -> &'static str {
    match k {
        ElementKind::MapFrame(_) => "地图框",
        ElementKind::Legend(_) => "图例",
        ElementKind::Text(_) => "文本",
        ElementKind::ScaleBar => "比例尺",
        ElementKind::NorthArrow => "指北针",
        ElementKind::Overview => "定位指示器",
    }
}

#[cfg(test)]
mod tests {
    use super::zoom_after_wheel;

    #[test]
    fn wheel_up_zooms_in_and_down_zooms_out() {
        assert!(zoom_after_wheel(1.0, 100.0) > 1.0);
        assert!(zoom_after_wheel(1.0, -100.0) < 1.0);
    }

    #[test]
    fn one_big_wheel_event_cannot_jump_more_than_2x() {
        // 高分辨率鼠标一次能报上千，不封顶的话 exp(1000·0.0035) ≈ 33 倍
        assert!((zoom_after_wheel(1.0, 5000.0) - 2.0).abs() < 1e-6);
        assert!((zoom_after_wheel(1.0, -5000.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn zoom_stays_within_bounds() {
        assert_eq!(zoom_after_wheel(5.9, 5000.0), 6.0);
        assert_eq!(zoom_after_wheel(0.21, -5000.0), 0.2);
    }
}
