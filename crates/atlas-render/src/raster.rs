//! `Canvas` 的 tiny-skia 实现：把版面光栅化成位图，用于导出 PNG（以及将来的 PDF）。

use std::collections::HashMap;
use std::path::Path;

use atlas_core::Rgba;
use tiny_skia::{FillRule, IntSize, Paint, PathBuilder, Pixmap, Shader, Stroke, Transform};

use crate::canvas::{Anchor, Canvas, RectPx, Rings};
use crate::font::TextEngine;

pub struct SkiaCanvas<'a> {
    pixmap: Pixmap,
    px_per_mm: f32,
    text: &'a TextEngine,
    /// 裁剪栈。tiny-skia 的 `Pixmap` 没有 clip API，所以这里自己记矩形，
    /// 在落笔前把几何裁到框内 —— 否则地图会画满整页，压住标题和图例。
    clips: Vec<RectPx>,
    /// 点符号图标。由调用方预加载后挂上。
    icons: Option<&'a HashMap<String, atlas_core::IconImage>>,
}

impl<'a> SkiaCanvas<'a> {
    /// 挂上图标表；不挂时 `icon_image` 静默跳过。
    pub fn with_icons(mut self, icons: Option<&'a HashMap<String, atlas_core::IconImage>>) -> Self {
        self.icons = icons;
        self
    }

    pub fn new(width: u32, height: u32, px_per_mm: f32, text: &'a TextEngine) -> Option<Self> {
        let pixmap = Pixmap::new(width.max(1), height.max(1))?;
        Some(Self {
            pixmap,
            px_per_mm,
            text,
            clips: Vec::new(),
            icons: None,
        })
    }

    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    pub fn height(&self) -> u32 {
        self.pixmap.height()
    }

    /// 去预乘的 RGB 字节，供 JPEG/PDF 编码用。
    ///
    /// tiny-skia 的 `data()` 是**预乘** RGBA：半透明像素的 RGB 已经被 alpha 乘过。
    /// 直接当 RGB 用会让抗锯齿边缘发黑，所以要除掉 alpha。
    pub fn to_rgb(&self) -> Vec<u8> {
        let data = self.pixmap.data();
        let mut out = Vec::with_capacity(data.len() / 4 * 3);
        for px in data.chunks_exact(4) {
            let a = px[3] as u32;
            if a == 255 {
                out.extend_from_slice(&px[..3]);
            } else if a == 0 {
                out.extend_from_slice(&[255, 255, 255]);
            } else {
                for c in &px[..3] {
                    let v = (*c as u32 * 255 + a / 2).checked_div(a).unwrap_or(255);
                    out.push(v.min(255) as u8);
                }
            }
        }
        out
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

    fn clip(&self) -> Option<&RectPx> {
        self.clips.last()
    }

    /// 圆是否与裁剪框相交（保守判断，边界上的一律保留）。
    fn circle_visible(&self, c: [f32; 2], r: f32) -> bool {
        let Some(cl) = self.clip() else {
            return true;
        };
        c[0] + r >= cl.x && c[0] - r <= cl.x + cl.w && c[1] + r >= cl.y && c[1] - r <= cl.y + cl.h
    }

    /// 文字锚点是否落在裁剪框内（按字号估一个安全边）。
    fn text_visible(&self, at: [f32; 2], size_px: f32) -> bool {
        let Some(cl) = self.clip() else {
            return true;
        };
        let pad = size_px;
        at[0] + pad >= cl.x
            && at[0] - pad <= cl.x + cl.w
            && at[1] + pad >= cl.y
            && at[1] - pad <= cl.y + cl.h
    }
}

/// Sutherland–Hodgman：把多边形环裁到矩形内。孔洞靠 even-odd 保留，每环单独裁。
fn clip_ring(ring: &[[f32; 2]], r: &RectPx) -> Vec<[f32; 2]> {
    let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
    let mut out: Vec<[f32; 2]> = ring.to_vec();
    for edge in 0..4u8 {
        if out.len() < 3 {
            return Vec::new();
        }
        let inside = |p: [f32; 2]| match edge {
            0 => p[0] >= x0,
            1 => p[0] <= x1,
            2 => p[1] >= y0,
            _ => p[1] <= y1,
        };
        let cut = |a: [f32; 2], b: [f32; 2]| -> [f32; 2] {
            match edge {
                0 | 1 => {
                    let x = if edge == 0 { x0 } else { x1 };
                    let d = b[0] - a[0];
                    let t = if d.abs() < 1e-9 { 0.0 } else { (x - a[0]) / d };
                    [x, a[1] + t * (b[1] - a[1])]
                }
                _ => {
                    let y = if edge == 2 { y0 } else { y1 };
                    let d = b[1] - a[1];
                    let t = if d.abs() < 1e-9 { 0.0 } else { (y - a[1]) / d };
                    [a[0] + t * (b[0] - a[0]), y]
                }
            }
        };
        let n = out.len();
        let mut next: Vec<[f32; 2]> = Vec::with_capacity(n + 4);
        for i in 0..n {
            let cur = out[i];
            let prev = out[(i + n - 1) % n];
            match (inside(cur), inside(prev)) {
                (true, true) => next.push(cur),
                (true, false) => {
                    next.push(cut(prev, cur));
                    next.push(cur);
                }
                (false, true) => next.push(cut(prev, cur)),
                (false, false) => {}
            }
        }
        out = next;
    }
    if out.len() < 3 { Vec::new() } else { out }
}

/// Liang–Barsky：线段裁到矩形内。`None` 表示完全在外。
fn clip_segment(a: [f32; 2], b: [f32; 2], r: &RectPx) -> Option<([f32; 2], [f32; 2])> {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let d = [b[0] - a[0], b[1] - a[1]];
    let p = [-d[0], d[0], -d[1], d[1]];
    let q = [a[0] - r.x, r.x + r.w - a[0], a[1] - r.y, r.y + r.h - a[1]];
    for i in 0..4 {
        if p[i].abs() < 1e-9 {
            if q[i] < 0.0 {
                return None;
            }
        } else {
            let t = q[i] / p[i];
            if p[i] < 0.0 {
                if t > t1 {
                    return None;
                }
                t0 = t0.max(t);
            } else {
                if t < t0 {
                    return None;
                }
                t1 = t1.min(t);
            }
        }
    }
    Some((
        [a[0] + t0 * d[0], a[1] + t0 * d[1]],
        [a[0] + t1 * d[0], a[1] + t1 * d[1]],
    ))
}

fn build_rings(rings: &Rings) -> Option<tiny_skia::Path> {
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

fn build_segments(segs: &[([f32; 2], [f32; 2])]) -> Option<tiny_skia::Path> {
    if segs.is_empty() {
        return None;
    }
    let mut pb = PathBuilder::new();
    for (a, b) in segs {
        pb.move_to(a[0], a[1]);
        pb.line_to(b[0], b[1]);
    }
    pb.finish()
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
        let clipped: Rings = match self.clip() {
            Some(r) => rings.iter().map(|ring| clip_ring(ring, r)).collect(),
            None => rings.to_vec(),
        };
        let Some(path) = build_rings(&clipped) else {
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
        // 逐边裁剪再描边：整体做 SH 裁剪会在框边留下沿边的人工直线段。
        let segs = match self.clip() {
            Some(r) => {
                let mut v = Vec::new();
                for ring in rings.iter() {
                    for w in ring.windows(2) {
                        if let Some(s) = clip_segment(w[0], w[1], r) {
                            v.push(s);
                        }
                    }
                    if ring.len() > 2
                        && let Some(s) = clip_segment(ring[ring.len() - 1], ring[0], r)
                    {
                        v.push(s);
                    }
                }
                v
            }
            None => {
                let mut v = Vec::new();
                for ring in rings.iter() {
                    for w in ring.windows(2) {
                        v.push((w[0], w[1]));
                    }
                }
                v
            }
        };
        let Some(path) = build_segments(&segs) else {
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
        let segs: Vec<([f32; 2], [f32; 2])> = match self.clip() {
            Some(r) => pts
                .windows(2)
                .filter_map(|w| clip_segment(w[0], w[1], r))
                .collect(),
            None => pts.windows(2).map(|w| (w[0], w[1])).collect(),
        };
        let Some(path) = build_segments(&segs) else {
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
        if !self.circle_visible(c, r) {
            return;
        }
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
        if !self.circle_visible(c, r) {
            return;
        }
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
        if !self.text_visible(at, size_px) {
            return;
        }
        self.text
            .draw(&mut self.pixmap, text, at, size_px, color, anchor);
    }

    fn measure(&self, text: &str, size_px: f32) -> (f32, f32) {
        self.text.measure(text, size_px)
    }

    /// 逐像素双线性采样填到目标矩形。
    ///
    /// tiny-skia 的 `draw_pixmap` 不支持缩放，底图又必须缩放到地图框，
    /// 所以自己采样。影像是不透明的，直接写像素即可（不做 alpha 混合）。
    fn icon_image(&mut self, key: &str, dst: RectPx) {
        let Some(icons) = self.icons else { return };
        let Some(img) = icons.get(key) else { return };
        let w = dst.w.round().max(1.0) as u32;
        let h = dst.h.round().max(1.0) as u32;
        // 图标是几十像素的小图，超过 2048 说明半径设错了，别让它吃掉内存
        if w == 0 || h == 0 || w > 2048 || h > 2048 {
            return;
        }
        let Some(src) = image::RgbaImage::from_raw(img.w, img.h, img.rgba.clone()) else {
            return;
        };
        // 用 Lanczos 缩到目标尺寸再落笔：tiny-skia 的 draw_pixmap 不做缩放，
        // 而图标多是往下缩，缩完再画比在大图上逐像素采样稳。
        let scaled = image::imageops::resize(&src, w, h, image::imageops::FilterType::Lanczos3);
        let Some(pm) = Pixmap::from_vec(scaled.into_raw(), IntSize::from_wh(w, h).unwrap()) else {
            return;
        };
        self.pixmap.draw_pixmap(
            dst.x.round() as i32,
            dst.y.round() as i32,
            pm.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    fn image(&mut self, rgb: &[u8], w: u32, h: u32, uv: [f32; 4], dst: RectPx) {
        if w == 0 || h == 0 || rgb.len() < (w as usize * h as usize * 3) {
            return;
        }
        let (pw, ph) = (self.pixmap.width(), self.pixmap.height());
        let x0 = dst.x.max(0.0).floor() as i32;
        let y0 = dst.y.max(0.0).floor() as i32;
        let x1 = ((dst.x + dst.w).ceil() as i32).min(pw as i32);
        let y1 = ((dst.y + dst.h).ceil() as i32).min(ph as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let dst_w = dst.w.max(1.0);
        let dst_h = dst.h.max(1.0);
        let (sw, sh) = (w as f32, h as f32);

        for py in y0..y1 {
            let ty = (py as f32 - dst.y + 0.5) / dst_h;
            let v = uv[1] + (uv[3] - uv[1]) * ty;
            let sy = (v * sh - 0.5).clamp(0.0, sh - 1.0);
            let y_a = sy.floor();
            let y_b = (y_a + 1.0).min(sh - 1.0);
            let fy = sy - y_a;
            for px in x0..x1 {
                let tx = (px as f32 - dst.x + 0.5) / dst_w;
                let u = uv[0] + (uv[2] - uv[0]) * tx;
                let sx = (u * sw - 0.5).clamp(0.0, sw - 1.0);
                let x_a = sx.floor();
                let x_b = (x_a + 1.0).min(sw - 1.0);
                let fx = sx - x_a;

                let at = |ix: f32, iy: f32| -> usize {
                    ((iy as usize) * (w as usize) + ix as usize) * 3
                };
                let (i00, i10) = (at(x_a, y_a), at(x_b, y_a));
                let (i01, i11) = (at(x_a, y_b), at(x_b, y_b));
                let mut out = [0u8; 3];
                for c in 0..3 {
                    let top = f32::from(rgb[i00 + c]) * (1.0 - fx) + f32::from(rgb[i10 + c]) * fx;
                    let bot = f32::from(rgb[i01 + c]) * (1.0 - fx) + f32::from(rgb[i11 + c]) * fx;
                    out[c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
                }
                let idx = (py as usize) * (pw as usize) + px as usize;
                if let Some(slot) = self.pixmap.pixels_mut().get_mut(idx) {
                    *slot = tiny_skia::PremultipliedColorU8::from_rgba(out[0], out[1], out[2], 255)
                        .unwrap_or_else(|| {
                            tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, 255).unwrap()
                        });
                }
            }
        }
    }

    fn push_clip(&mut self, r: RectPx) {
        // 与栈顶求交：嵌套裁剪（地图框里再裁子区域）才不会把范围放大。
        let merged = match self.clips.last() {
            Some(p) => {
                let x = r.x.max(p.x);
                let y = r.y.max(p.y);
                let x1 = (r.x + r.w).min(p.x + p.w);
                let y1 = (r.y + r.h).min(p.y + p.h);
                RectPx::new(x, y, (x1 - x).max(0.0), (y1 - y).max(0.0))
            }
            None => r,
        };
        self.clips.push(merged);
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_is_clipped_into_the_box() {
        let r = RectPx::new(0.0, 0.0, 10.0, 10.0);
        let ring = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 15.0], [-5.0, 15.0]];
        let out = clip_ring(&ring, &r);
        assert!(out.len() >= 3);
        for p in &out {
            assert!((-0.001..=10.001).contains(&p[0]), "x={}", p[0]);
            assert!((-0.001..=10.001).contains(&p[1]), "y={}", p[1]);
        }
    }

    #[test]
    fn segment_outside_is_dropped() {
        let r = RectPx::new(0.0, 0.0, 10.0, 10.0);
        assert!(clip_segment([20.0, 20.0], [30.0, 30.0], &r).is_none());
        assert!(clip_segment([5.0, 5.0], [20.0, 5.0], &r).is_some());
    }
}
