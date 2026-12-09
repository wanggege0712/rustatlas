//! 绘图抽象。
//!
//! 预览（egui）和导出（tiny-skia）实现同一个 trait，`compose` 只对 trait 编程。
//! 这是"屏幕和 PDF 不可能不一致"的唯一保证 —— 只要没有第二套绘制代码。

use atlas_core::Rgba;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectPx {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectPx {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn from_mm(x: f64, y: f64, w: f64, h: f64, px_per_mm: f32) -> Self {
        Self {
            x: x as f32 * px_per_mm,
            y: y as f32 * px_per_mm,
            w: w as f32 * px_per_mm,
            h: h as f32 * px_per_mm,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> [f32; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }

    /// 内缩（负值外扩）。
    pub fn shrink(&self, d: f32) -> Self {
        Self {
            x: self.x + d,
            y: self.y + d,
            w: (self.w - d * 2.0).max(0.0),
            h: (self.h - d * 2.0).max(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// 多边形环集合。外环与内环混排，按 even-odd 填充，所以不需要判断绕向。
pub type Rings = Vec<Vec<[f32; 2]>>;

/// 页面坐标系里的画布。所有坐标是**像素**，`px_per_mm` 决定缩放。
pub trait Canvas {
    fn px_per_mm(&self) -> f32;
    fn size_px(&self) -> (f32, f32);

    fn clear(&mut self, color: Rgba);

    fn fill_poly(&mut self, rings: &Rings, color: Rgba);
    fn stroke_poly(&mut self, rings: &Rings, color: Rgba, width: f32);
    fn stroke_line(&mut self, pts: &[[f32; 2]], color: Rgba, width: f32);
    fn fill_circle(&mut self, c: [f32; 2], r: f32, color: Rgba);

    /// 按图标键画一张位图。没有这个图标时静默跳过 —— 缺一张图不该让整页画不出来。
    fn icon_image(&mut self, _key: &str, _dst: RectPx) {}
    fn stroke_circle(&mut self, c: [f32; 2], r: f32, color: Rgba, width: f32);

    fn fill_rect(&mut self, r: RectPx, color: Rgba) {
        let rings = vec![vec![
            [r.x, r.y],
            [r.right(), r.y],
            [r.right(), r.bottom()],
            [r.x, r.bottom()],
        ]];
        self.fill_poly(&rings, color);
    }

    fn stroke_rect(&mut self, r: RectPx, color: Rgba, width: f32) {
        let rings = vec![vec![
            [r.x, r.y],
            [r.right(), r.y],
            [r.right(), r.bottom()],
            [r.x, r.bottom()],
            [r.x, r.y],
        ]];
        self.stroke_poly(&rings, color, width);
    }

    /// 虚线矩形：M2 用来画页边距参考线。
    fn dashed_rect(&mut self, r: RectPx, color: Rgba, width: f32, dash: f32) {
        let corners = [
            [r.x, r.y],
            [r.right(), r.y],
            [r.right(), r.bottom()],
            [r.x, r.bottom()],
            [r.x, r.y],
        ];
        for pair in corners.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len = (dx * dx + dy * dy).sqrt();
            if len <= 0.0 {
                continue;
            }
            let steps = (len / dash).ceil() as i32;
            for i in (0..steps).step_by(2) {
                let t0 = (i as f32 * dash / len).min(1.0);
                let t1 = (((i + 1) as f32 * dash) / len).min(1.0);
                if t1 <= t0 {
                    continue;
                }
                self.stroke_line(
                    &[
                        [a[0] + dx * t0, a[1] + dy * t0],
                        [a[0] + dx * t1, a[1] + dy * t1],
                    ],
                    color,
                    width,
                );
            }
        }
    }

    /// `at` 是文字框的左上角；`anchor` 决定水平对齐。
    fn text(&mut self, text: &str, at: [f32; 2], size_px: f32, color: Rgba, anchor: Anchor);

    /// 返回 (宽, 高)。
    fn measure(&self, text: &str, size_px: f32) -> (f32, f32);

    /// 画一张 RGB 影像。
    ///
    /// `uv` 是源图内的归一化取用范围（`[u0, v0, u1, v1]`），`dst` 是落笔矩形。
    /// 地图框常常只覆盖影像的一部分，靠 uv 裁剪，不必先切图。
    fn image(&mut self, rgb: &[u8], w: u32, h: u32, uv: [f32; 4], dst: RectPx);

    /// 同一张图会被反复画（瓦片底图每帧几十上百次），屏幕端需要按 `key`
    /// 复用纹理，否则每帧都要重新上传。导出端直接画像素，忽略 `key`。
    fn image_keyed(&mut self, key: usize, rgb: &[u8], w: u32, h: u32, uv: [f32; 4], dst: RectPx) {
        let _ = key;
        self.image(rgb, w, h, uv, dst);
    }

    fn push_clip(&mut self, r: RectPx);
    fn pop_clip(&mut self);
}

/// pt → 像素。`px_per_mm` 由画布给出，所以 300 dpi 和屏幕预览自动一致。
pub fn pt_to_px(pt: f32, px_per_mm: f32) -> f32 {
    pt * px_per_mm * 25.4 / 72.0
}
