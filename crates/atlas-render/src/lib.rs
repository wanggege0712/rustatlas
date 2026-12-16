//! 渲染管线的纯几何部分：投影、视图变换、比例尺。
//!
//! M2 才接入 tiny-skia 光栅化。这里保持零 GUI 依赖，方便在地图视图和
//! 版式视图之间共用同一套坐标计算。

use atlas_core::BBox;

use crate::canvas::RectPx;

pub mod canvas;
pub mod compose;
pub mod crs;
pub mod export;
pub mod font;
pub mod mapview;
pub mod pdf;
pub mod raster;
pub mod shape;
pub mod tiles;

/// 地球赤道周长（米），Web Mercator 的比例基准。
pub const EQUATOR_M: f64 = 40_075_016.685_578_5;

/// 经纬度（度）→ Web Mercator 归一化坐标，x/y ∈ [0, 1]，y 向下。
pub fn project(lon: f64, lat: f64) -> [f64; 2] {
    let lat = lat.clamp(-85.051_128_78, 85.051_128_78);
    let x = (lon + 180.0) / 360.0;
    let s = lat.to_radians().sin();
    let y = 0.5 - ((1.0 + s) / (1.0 - s)).ln() / (4.0 * std::f64::consts::PI);
    [x, y]
}

/// 反投影：归一化坐标 → 经纬度（度）。
pub fn unproject(x: f64, y: f64) -> [f64; 2] {
    let lon = x * 360.0 - 180.0;
    let n = std::f64::consts::PI * (1.0 - 2.0 * y);
    let lat = n.sinh().atan().to_degrees();
    [lon, lat]
}

/// 屏幕矩形（像素）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl ScreenRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px <= self.x + self.w && py <= self.y + self.h
    }
}

/// 经纬度范围 → Mercator 归一化范围。
///
/// `MapFit::FixedExtent` 和底图都要这一步；直接把经纬度当 Mercator 用会得到
/// `102..107` 这种量级的视野，画面全空（踩过一次）。
pub fn lonlat_bbox_to_merc(b: &BBox) -> BBox {
    let [x0, y0] = project(b.min_x, b.max_y);
    let [x1, y1] = project(b.max_x, b.min_y);
    BBox::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1))
}

/// 影像在地图框里的落笔方式：源图 uv + 目标矩形。
///
/// 地图视图与版面各要一份、屏幕与导出又各要一份 —— 这份换算只能有一处，
/// 否则影像和矢量的相对位置迟早会在某一种输出里错开。
pub fn basemap_uv(img: &BBox, view: &View) -> Option<([f32; 4], RectPx)> {
    let inter = img.intersect(&view.extent);
    if !inter.is_valid() || img.width() <= 0.0 || img.height() <= 0.0 {
        return None;
    }
    let uv = [
        ((inter.min_x - img.min_x) / img.width()) as f32,
        ((inter.min_y - img.min_y) / img.height()) as f32,
        ((inter.max_x - img.min_x) / img.width()) as f32,
        ((inter.max_y - img.min_y) / img.height()) as f32,
    ];
    let p0 = view.to_screen(inter.min_x, inter.min_y);
    let p1 = view.to_screen(inter.max_x, inter.max_y);
    Some((
        uv,
        RectPx::new(
            p0[0],
            p0[1],
            (p1[0] - p0[0]).max(0.0),
            (p1[1] - p0[1]).max(0.0),
        ),
    ))
}

/// 世界（投影后）→ 屏幕的变换。
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub extent: BBox,
    pub screen: ScreenRect,
}

impl View {
    pub fn to_screen(&self, wx: f64, wy: f64) -> [f32; 2] {
        let sx = if self.extent.width() > 0.0 {
            (wx - self.extent.min_x) / self.extent.width()
        } else {
            0.5
        };
        let sy = if self.extent.height() > 0.0 {
            (wy - self.extent.min_y) / self.extent.height()
        } else {
            0.5
        };
        [
            self.screen.x + (sx as f32) * self.screen.w,
            self.screen.y + (sy as f32) * self.screen.h,
        ]
    }

    /// 经纬度 → 屏幕。`to_screen` 收的是**投影后**的世界坐标，
    /// 直接喂经纬度会得到一个几千万像素的坐标（踩过一次）。
    pub fn lonlat_to_screen(&self, lon: f64, lat: f64) -> [f32; 2] {
        let [x, y] = project(lon, lat);
        self.to_screen(x, y)
    }

    pub fn to_world(&self, px: f32, py: f32) -> [f64; 2] {
        let sx = if self.screen.w > 0.0 {
            f64::from((px - self.screen.x) / self.screen.w)
        } else {
            0.5
        };
        let sy = if self.screen.h > 0.0 {
            f64::from((py - self.screen.y) / self.screen.h)
        } else {
            0.5
        };
        [
            self.extent.min_x + sx * self.extent.width(),
            self.extent.min_y + sy * self.extent.height(),
        ]
    }

    /// 屏幕像素与米的比例（在纬度 `lat` 处）。
    pub fn meters_per_pixel(&self, lat: f64) -> f64 {
        if self.extent.width() <= 0.0 || self.screen.w <= 0.0 {
            return 0.0;
        }
        EQUATOR_M * lat.to_radians().cos() * self.extent.width() / f64::from(self.screen.w)
    }

    /// 比例尺分母：图上 1 米对应实地多少米（按 96 dpi 计算）。
    pub fn scale_denominator(&self, lat: f64) -> f64 {
        let mpp = self.meters_per_pixel(lat);
        if mpp <= 0.0 {
            return 0.0;
        }
        mpp * 96.0 / 0.0254
    }

    /// 以屏幕像素为中心缩放，`factor > 1` 表示放大。
    pub fn zoomed_at(&self, px: f32, py: f32, factor: f64) -> Self {
        let [wx, wy] = self.to_world(px, py);
        let nw = (self.extent.width() / factor).clamp(1e-9, 4.0);
        let nh = (self.extent.height() / factor).clamp(1e-9, 4.0);
        let mut e = BBox::new(wx - nw * 0.5, wy - nh * 0.5, wx + nw * 0.5, wy + nh * 0.5);
        e = e.fit_aspect(f64::from(self.screen.w / self.screen.h.max(1.0)));
        Self {
            extent: e,
            screen: self.screen,
        }
    }

    /// 把视野夹回世界范围（Web Mercator 归一化 [0,1]²）。
    ///
    /// 在光标处连续放大时，锚点可能越来越靠近边缘，算出的视野会跑到世界外面 ——
    /// 界面上就是"画面突然滚到找不着的地方"。夹一下就不用担心这种状态。
    pub fn clamped_to_world(&self) -> Self {
        const W: f64 = 1.0;
        let mut w = self.extent.width();
        let mut h = self.extent.height();
        // 比世界还大就居中（缩小到极限时会出现）
        let min_x;
        let min_y;
        if w >= W {
            w = W;
            min_x = 0.0;
        } else {
            min_x = self.extent.min_x.clamp(0.0, W - w);
        }
        if h >= W {
            h = W;
            min_y = 0.0;
        } else {
            min_y = self.extent.min_y.clamp(0.0, W - h);
        }
        Self {
            extent: BBox::new(min_x, min_y, min_x + w, min_y + h),
            screen: self.screen,
        }
    }

    pub fn panned(&self, dx_px: f32, dy_px: f32) -> Self {
        if self.screen.w <= 0.0 || self.screen.h <= 0.0 {
            return *self;
        }
        let dx = f64::from(dx_px) / f64::from(self.screen.w) * self.extent.width();
        let dy = f64::from(dy_px) / f64::from(self.screen.h) * self.extent.height();
        Self {
            extent: BBox::new(
                self.extent.min_x - dx,
                self.extent.min_y - dy,
                self.extent.max_x - dx,
                self.extent.max_y - dy,
            ),
            screen: self.screen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mercator_is_normalized() {
        let [x, y] = project(-180.0, 0.0);
        assert!((x - 0.0).abs() < 1e-9);
        assert!((y - 0.5).abs() < 1e-9);
        let [x, y] = project(180.0, 0.0);
        assert!((x - 1.0).abs() < 1e-9);
        assert!((y - 0.5).abs() < 1e-9);
    }

    #[test]
    fn unproject_roundtrips() {
        for (lon, lat) in [(116.4, 39.9), (-74.0, 40.7), (0.0, 0.0)] {
            let [x, y] = project(lon, lat);
            let [lo, la] = unproject(x, y);
            assert!((lo - lon).abs() < 1e-9, "{lo} vs {lon}");
            assert!((la - lat).abs() < 1e-9, "{la} vs {lat}");
        }
    }

    #[test]
    fn screen_transform_maps_extent_corners() {
        let v = View {
            extent: BBox::new(0.0, 0.0, 1.0, 1.0),
            screen: ScreenRect::new(10.0, 20.0, 100.0, 50.0),
        };
        assert_eq!(v.to_screen(0.0, 0.0), [10.0, 20.0]);
        assert_eq!(v.to_screen(1.0, 1.0), [110.0, 70.0]);
    }
}

#[cfg(test)]
mod view_tests {
    use super::{ScreenRect, View};
    use atlas_core::BBox;

    fn view(min_x: f64, min_y: f64, w: f64, h: f64) -> View {
        View {
            extent: BBox::new(min_x, min_y, min_x + w, min_y + h),
            screen: ScreenRect::new(0.0, 0.0, 800.0, 600.0),
        }
    }

    #[test]
    fn zooming_at_a_corner_never_leaves_the_world() {
        // 一直在左上角放大：锚点越来越靠边，视野会往外跑
        let mut v = view(0.0, 0.0, 0.5, 0.5);
        for _ in 0..20 {
            v = v.zoomed_at(0.0, 0.0, 1.6).clamped_to_world();
            assert!(v.extent.min_x >= -1e-9, "跑到世界左边：{}", v.extent.min_x);
            assert!(v.extent.min_y >= -1e-9, "跑到世界上边：{}", v.extent.min_y);
            assert!(v.extent.max_x <= 1.0 + 1e-9);
            assert!(v.extent.max_y <= 1.0 + 1e-9);
        }
    }

    #[test]
    fn bigger_than_world_is_centered() {
        let v = view(-0.2, -0.2, 1.6, 1.6).clamped_to_world();
        assert!((v.extent.min_x).abs() < 1e-9 && (v.extent.max_x - 1.0).abs() < 1e-9);
        assert!((v.extent.min_y).abs() < 1e-9 && (v.extent.max_y - 1.0).abs() < 1e-9);
    }
}
