//! GeoTIFF 底图读取。
//!
//! 只做"当底图用"这一件事：拿到像素、拿到经纬度范围。不解释投影——
//! 地理配准只认 `ModelPixelScale + ModelTiepoint` 这套"北向上、经纬度"的写法，
//! 遇到投影坐标系或旋转的仿射就明确报错，而不是拿错位的图去糊弄。

use std::path::Path;

use atlas_core::{BBox, Basemap};
use tiff::decoder::{Decoder, DecodingResult};
use tiff::tags::Tag;

/// 读一张 GeoTIFF 当底图。
pub fn read_geotiff(path: &Path) -> Result<Basemap, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("打开失败：{e}"))?;
    let mut dec =
        Decoder::new(std::io::BufReader::new(file)).map_err(|e| format!("不是可读的 TIFF：{e}"))?;

    let (width, height) = dec.dimensions().map_err(|e| format!("读尺寸失败：{e}"))?;
    if width == 0 || height == 0 {
        return Err("影像尺寸为 0".to_string());
    }

    // 地理配准：ModelPixelScale = 每像素的经纬度跨度；ModelTiepoint 给出锚点。
    let scale = dec
        .get_tag_f64_vec(Tag::ModelPixelScaleTag)
        .map_err(|_| "缺少 ModelPixelScale：这不是地理配准过的 TIFF".to_string())?;
    let tie = dec
        .get_tag_f64_vec(Tag::ModelTiepointTag)
        .map_err(|_| "缺少 ModelTiepoint：无法定位影像".to_string())?;
    if scale.len() < 2 || tie.len() < 6 {
        return Err("地理配准标签不完整".to_string());
    }
    let (sx, sy) = (scale[0], scale[1]);
    // Tiepoint 是 (像素 i, 像素 j, 0, X, Y, 0)；只支持左上角锚点。
    let (px, py) = (tie[0], tie[1]);
    if px.abs() > 0.5 || py.abs() > 0.5 {
        return Err("只支持左上角锚点的 GeoTIFF（tiepoint 应为 0,0）".to_string());
    }
    let lon0 = tie[3];
    let lat_top = tie[4];
    let lon1 = lon0 + sx * f64::from(width);
    let lat_bottom = lat_top - sy * f64::from(height);

    // 4326 之外一律拒绝：投影坐标系的数字当成经纬度会画到地图之外。
    let is_lonlat = lon0.abs() <= 180.0
        && lon1.abs() <= 180.0
        && lat_top.abs() <= 90.0
        && lat_bottom.abs() <= 90.0;
    if !is_lonlat {
        return Err(
            "只支持经纬度坐标（EPSG:4326）的 GeoTIFF；请先在 QGIS/ArcGIS 里转成 4326".to_string(),
        );
    }

    let img = dec.read_image().map_err(|e| format!("读像素失败：{e}"))?;
    let (rgb, channels) = match img {
        DecodingResult::U8(v) => {
            let ch = v.len() / (width as usize * height as usize);
            (v, ch)
        }
        DecodingResult::U16(v) => {
            // 16 位影像按高位截断到 8 位：底图用途不需要原精度。
            let ch = v.len() / (width as usize * height as usize);
            (v.into_iter().map(|p| (p >> 8) as u8).collect(), ch)
        }
        _ => return Err("只支持 8/16 位整型波段".to_string()),
    };

    let px_count = width as usize * height as usize;
    let rgb = match channels {
        3 => rgb,
        4 => {
            // 丢掉 alpha
            let mut out = Vec::with_capacity(px_count * 3);
            for chunk in rgb.chunks_exact(4) {
                out.extend_from_slice(&chunk[..3]);
            }
            out
        }
        1 => {
            // 单波段复制成 RGB（灰度/单波段影像也能当底图）
            let mut out = Vec::with_capacity(px_count * 3);
            for v in rgb.iter().take(px_count) {
                out.extend_from_slice(&[*v, *v, *v]);
            }
            out
        }
        n => return Err(format!("不支持的波段数：{n}")),
    };
    if rgb.len() != px_count * 3 {
        return Err(format!(
            "像素数据长度不符：{} 字节，期望 {}",
            rgb.len(),
            px_count * 3
        ));
    }

    Ok(Basemap {
        width,
        height,
        extent: BBox::new(lon0, lat_bottom, lon1, lat_top),
        rgb,
        name: path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "影像".to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_bundled_demo_imagery() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/demo_imagery.tif");
        if !p.exists() {
            return; // 演示数据不在时跳过，不让 CI 因缺文件变红
        }
        let bm = read_geotiff(&p).expect("应能读取演示影像");
        assert_eq!((bm.width, bm.height), (1800, 900));
        assert_eq!(bm.rgb.len(), 1800 * 900 * 3);
        // 生成脚本用的是 102.05–107.05E / 24.80–27.10N（对齐演示矢量的范围）
        assert!((bm.extent.min_x - 102.05).abs() < 1e-6, "{:?}", bm.extent);
        assert!((bm.extent.max_x - 107.05).abs() < 1e-6, "{:?}", bm.extent);
        assert!((bm.extent.min_y - 24.80).abs() < 1e-6, "{:?}", bm.extent);
        assert!((bm.extent.max_y - 27.10).abs() < 1e-6, "{:?}", bm.extent);
    }
}
