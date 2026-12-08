//! `Canvas` 的 tiny-skia 实现：把版面光栅化成位图，用于导出 PNG（以及将来的 PDF）。

use std::path::Path;

use atlas_core::Rgba;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Shader, Stroke, Transform};

use crate::canvas::{Anchor, Canvas, RectPx, Rings};
use crate::font::TextEngine;

pub struct SkiaCanvas<'a> {
    pixmap: Pixmap,
    px_per_mm: f32,
    text: &'a TextEngine,
}

impl<'a> SkiaCanvas<'a> {
    pub fn new(width: u32, height: u32, px_per_mm: f32, text: &'a TextEngine) -> Option<Self> {
        let pixmap = Pixmap::new(width.max(1), height.max(1))?;
        Some(Self {
            pixmap,
            px_per_mm,
            text,
        })
    }

    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        let bytes = self
            .pixmap
            .encode_png()
            .map_err(|e| format!("PNG 编码失败：{e}"))?;
        if let Some(dir) = path.parent()
            && !dir.as_os_str().is_empty()
        {
            std::fs::create_dir_all(dir).map_err(|e| format!("创建目录失败：{e}"))?;
        }
        std::fs::write(path, bytes).map_err(|e| format!("写入失败：{e}"))
    }

    fn paint(color: Rgba) -> Paint<'static> {
        Paint {
            shader: Shader::SolidColor(tiny_skia::Color::from_rgba8(
                color.r, color.g, color.b, color.a,
            )),
            anti_alias: true,
            ..Default::default()
        }
    }
}

fn build_path(rings: &Rings) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    let mut any = false;
    for ring in rings {
        if ring.len() < 3 {
            continue;
        }
        pb.move_to(ring[0][0], ring[0][1]);
        for p in &ring[1..] {
            pb.line_to(p[0], p[1]);
        }
        pb.close();
        any = true;
    }
    any.then(|| pb.finish()).flatten()
}

impl Canvas for SkiaCanvas<'_> {
    fn px_per_mm(&self) -> f32 {
        self.px_per_mm
    }

    fn size_px(&self) -> (f32, f32) {
        (self.pixmap.width() as f32, self.pixmap.height() as f32)
    }

    fn clear(&mut self, color: Rgba) {
        self.pixmap.fill(tiny_skia::Color::from_rgba8(
            color.r, color.g, color.b, color.a,
        ));
    }

    fn fill_poly(&mut self, rings: &Rings, color: Rgba) {
        let Some(path) = build_path(rings) else {
            return;
        };
        self.pixmap.fill_path(
            &path,
            &Self::paint(color),
            FillRule::EvenOdd,
            Transform::identity(),
            None,
        );
    }

    fn stroke_poly(&mut self, rings: &Rings, color: Rgba, width: f32) {
        let Some(path) = build_path(rings) else {
            return;
        };
        self.pixmap.stroke_path(
            &path,
            &Self::paint(color),
            &Stroke {
                width: width.max(0.2),
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }

    fn stroke_line(&mut self, pts: &[[f32; 2]], color: Rgba, width: f32) {
        if pts.len() < 2 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0][0], pts[0][1]);
        for p in &pts[1..] {
            pb.line_to(p[0], p[1]);
        }
        let Some(path) = pb.finish() else {
            return;
        };
        self.pixmap.stroke_path(
            &path,
            &Self::paint(color),
            &Stroke {
                width: width.max(0.2),
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }

    fn fill_circle(&mut self, c: [f32; 2], r: f32, color: Rgba) {
        let mut pb = PathBuilder::new();
        pb.push_circle(c[0], c[1], r.max(0.3));
        let Some(path) = pb.finish() else {
            return;
        };
        self.pixmap.fill_path(
            &path,
            &Self::paint(color),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    fn stroke_circle(&mut self, c: [f32; 2], r: f32, color: Rgba, width: f32) {
        let mut pb = PathBuilder::new();
        pb.push_circle(c[0], c[1], r.max(0.3));
        let Some(path) = pb.finish() else {
            return;
        };
        self.pixmap.stroke_path(
            &path,
            &Self::paint(color),
            &Stroke {
                width: width.max(0.2),
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }

    fn text(&mut self, text: &str, at: [f32; 2], size_px: f32, color: Rgba, anchor: Anchor) {
        self.text
            .draw(&mut self.pixmap, text, at, size_px, color, anchor);
    }

    fn measure(&self, text: &str, size_px: f32) -> (f32, f32) {
        self.text.measure(text, size_px)
    }

    fn push_clip(&mut self, _r: RectPx) {
        // tiny-skia 的 Pixmap 没有裁剪栈；M2 的版面元素都在页面内，
        // 地图框自己做了边界处理（extent 按框宽高比算）。M3 需要时再上 Mask。
    }

    fn pop_clip(&mut self) {}
}
