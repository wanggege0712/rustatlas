//! 渲染管线的纯几何部分：投影、视图变换、比例尺。
//!
//! M2 才接入 tiny-skia 光栅化。这里保持零 GUI 依赖，方便在地图视图和
//! 版式视图之间共用同一套坐标计算。

use atlas_core::BBox;

pub mod canvas;
pub mod compose;
pub mod crs;
pub mod export;
pub mod font;
pub mod mapview;
pub mod pdf;
pub mod raster;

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
