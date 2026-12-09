//! 点符号图标的读取。
//!
//! 只做"把文件读成 RGBA8"这一件事 —— 缩放交给画布按目标尺寸做，
//! 这里不预设用户会用多大的符号。

use std::path::Path;

use atlas_core::IconImage;

/// 读一张图片当图标。支持 PNG / JPEG / BMP 等 `image` crate 认识的格式。
pub fn read_icon(path: &Path) -> Result<IconImage, String> {
    let img = image::open(path).map_err(|e| format!("读不了 {}：{e}", path.display()))?;
    // 统一成 RGBA8：PNG 带透明、JPEG 不带，后端只处理一种像素格式最省事
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return Err(format!("{} 是空图", path.display()));
    }
    // 图标是点符号，几百像素就够；再大的图等比缩到长边 512，省内存也省缩放时间。
    // 注意按**同一个比例**缩，分别 clamp 会把 1024×256 压成 512×256，直接变形。
    let (w, h, rgba) = if w.max(h) > 512 {
        let scale = 512.0 / w.max(h) as f32;
        let nw = ((w as f32 * scale).round() as u32).clamp(1, 512);
        let nh = ((h as f32 * scale).round() as u32).clamp(1, 512);
        let scaled = image::imageops::resize(&rgba, nw, nh, image::imageops::FilterType::Lanczos3);
        (scaled.width(), scaled.height(), scaled.into_raw())
    } else {
        (w, h, rgba.into_raw())
    };
    Ok(IconImage { w, h, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_reports_path() {
        let e = read_icon(Path::new("no_such_icon.png")).unwrap_err();
        assert!(e.contains("no_such_icon.png"), "错误信息要带上路径：{e}");
    }
}
