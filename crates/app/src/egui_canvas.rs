//! `Canvas` 的 egui 实现：把版面画到屏幕。
//!
//! 坐标是「页面像素」，`px_per_mm` 由版式缩放决定（100% 时 1 mm = 3.78 屏幕点）。
//! 导出用的是同一个 `compose`，只是换了另一个 `Canvas` 实现。

use atlas_core::Rgba;
use atlas_render::canvas::{Anchor, Canvas, RectPx, Rings};
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};

pub struct EguiCanvas<'a> {
    base: &'a Painter,
    stack: Vec<Painter>,
    origin: Pos2,
    px_per_mm: f32,
    size: (f32, f32),
    /// 影像底图的纹理。由调用方在绘制前准备好（每帧重建太贵）。
    basemap_tex: Option<&'a egui::TextureHandle>,
    /// 点符号图标的纹理，按文件路径索引。
    icons: Option<&'a std::collections::HashMap<String, egui::TextureHandle>>,
}

impl<'a> EguiCanvas<'a> {
    pub fn new(base: &'a Painter, origin: Pos2, px_per_mm: f32, size_px: (f32, f32)) -> Self {
        Self {
            base,
            stack: Vec::new(),
            origin,
            px_per_mm,
            size: size_px,
            basemap_tex: None,
            icons: None,
        }
    }

    /// 挂上图标纹理表；没挂时 `icon_image` 静默跳过。
    pub fn with_icons(
        mut self,
        icons: Option<&'a std::collections::HashMap<String, egui::TextureHandle>>,
    ) -> Self {
        self.icons = icons;
        self
    }

    /// 挂上影像纹理；没有纹理时 `image()` 静默跳过。
    pub fn with_basemap(mut self, tex: Option<&'a egui::TextureHandle>) -> Self {
        self.basemap_tex = tex;
        self
    }

    fn painter(&self) -> &Painter {
        self.stack.last().unwrap_or(self.base)
    }

    fn pos(&self, p: [f32; 2]) -> Pos2 {
        self.origin + Vec2::new(p[0], p[1])
    }
}

fn c32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

impl Canvas for EguiCanvas<'_> {
    /// 屏幕端的影像是预上传好的纹理：`raster` 参数不用，靠 `basemap_tex` 落笔。
    /// 两个后端的语义一致（同一块 uv、同一个目标矩形），只是取像素的路径不同。
    fn icon_image(&mut self, key: &str, dst: RectPx) {
        let Some(map) = self.icons else { return };
        let Some(tex) = map.get(key) else { return };
        let r = egui::Rect::from_min_size(
            self.origin + egui::vec2(dst.x, dst.y),
            egui::vec2(dst.w, dst.h),
        );
        self.painter().image(
            tex.id(),
            r,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }

    fn image(&mut self, _rgb: &[u8], _w: u32, _h: u32, uv: [f32; 4], dst: RectPx) {
        let Some(tex) = self.basemap_tex else {
            return;
        };
        let r = egui::Rect::from_min_size(
            self.pos([dst.x, dst.y]),
            egui::vec2(dst.w.max(0.0), dst.h.max(0.0)),
        );
        let uvr = egui::Rect::from_min_max(egui::pos2(uv[0], uv[1]), egui::pos2(uv[2], uv[3]));
        self.painter().image(tex.id(), r, uvr, egui::Color32::WHITE);
    }

    fn px_per_mm(&self) -> f32 {
        self.px_per_mm
    }

    fn size_px(&self) -> (f32, f32) {
        self.size
    }

    fn clear(&mut self, color: Rgba) {
        let r = Rect::from_min_size(self.origin, Vec2::new(self.size.0, self.size.1));
        self.base.rect_filled(r, 0.0, c32(color));
    }

    fn fill_poly(&mut self, rings: &Rings, color: Rgba) {
        let color = c32(color);
        for ring in rings {
            if ring.len() < 3 {
                continue;
            }
            let mut pts: Vec<Pos2> = Vec::with_capacity(ring.len());
            let mut flat: Vec<f64> = Vec::with_capacity(ring.len() * 2);
            for p in ring {
                let sp = self.pos(*p);
                pts.push(sp);
                flat.push(f64::from(sp.x));
                flat.push(f64::from(sp.y));
            }
            let Ok(tris) = earcutr::earcut(&flat, &[], 2) else {
                continue;
            };
            let mut mesh = Mesh::default();
            for p in &pts {
                mesh.colored_vertex(*p, color);
            }
            let (chunks, _) = tris.as_chunks::<3>();
            for t in chunks {
                mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
            }
            self.painter().add(Shape::mesh(mesh));
        }
    }

    fn stroke_poly(&mut self, rings: &Rings, color: Rgba, width: f32) {
        let stroke = Stroke::new(width, c32(color));
        for ring in rings {
            if ring.len() < 2 {
                continue;
            }
            let mut pts: Vec<Pos2> = ring.iter().map(|p| self.pos(*p)).collect();
            if let (Some(a), Some(b)) = (pts.first().copied(), pts.last().copied())
                && a != b
            {
                pts.push(a);
            }
            self.painter().add(Shape::line(pts, stroke));
        }
    }

    fn stroke_line(&mut self, pts: &[[f32; 2]], color: Rgba, width: f32) {
        if pts.len() < 2 {
            return;
        }
        let screen: Vec<Pos2> = pts.iter().map(|p| self.pos(*p)).collect();
        self.painter()
            .add(Shape::line(screen, Stroke::new(width, c32(color))));
    }

    fn fill_circle(&mut self, c: [f32; 2], r: f32, color: Rgba) {
        self.painter()
            .circle_filled(self.pos(c), r.max(0.4), c32(color));
    }

    fn stroke_circle(&mut self, c: [f32; 2], r: f32, color: Rgba, width: f32) {
        self.painter()
            .circle_stroke(self.pos(c), r.max(0.4), Stroke::new(width, c32(color)));
    }

    fn text(&mut self, text: &str, at: [f32; 2], size_px: f32, color: Rgba, anchor: Anchor) {
        let align = match anchor {
            Anchor::Start => Align2::LEFT_TOP,
            Anchor::Middle => Align2::CENTER_TOP,
            Anchor::End => Align2::RIGHT_TOP,
        };
        self.painter().text(
            self.pos(at),
            align,
            text,
            FontId::proportional(size_px.max(1.0)),
            c32(color),
        );
    }

    fn measure(&self, text: &str, size_px: f32) -> (f32, f32) {
        let galley = self.painter().layout_no_wrap(
            text.to_owned(),
            FontId::proportional(size_px.max(1.0)),
            Color32::WHITE,
        );
        (galley.size().x, galley.size().y)
    }

    fn push_clip(&mut self, r: RectPx) {
        let screen =
            Rect::from_min_size(self.pos([r.x, r.y]), Vec2::new(r.w.max(0.0), r.h.max(0.0)));
        let next = self
            .painter()
            .with_clip_rect(screen.intersect(self.painter().clip_rect()));
        self.stack.push(next);
    }

    fn pop_clip(&mut self) {
        self.stack.pop();
    }
}
