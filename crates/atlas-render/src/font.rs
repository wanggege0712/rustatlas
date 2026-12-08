//! 文字光栅化。tiny-skia 只有路径，文字得自己排、自己合成。
//!
//! 关键点（都踩过）：
//! - 字形位图是**每像素一字节的覆盖率**，不是 RGBA，要按 premultiplied src-over 合成。
//! - `ymin` 对下伸部是负数，不能 clamp 到 0，否则 g/y/p/q 的尾巴被切掉。
//! - 字体只解析一次。20 MB 的 CJK `.ttc` 解析约 390 ms，每次导出都重建会明显变慢。

use atlas_core::Rgba;
use atlas_core::font::load_system_cjk;
use fontdue::{Font, FontSettings};
use tiny_skia::Pixmap;

use crate::canvas::Anchor;

pub struct TextEngine {
    font: Font,
    pub path: String,
}

impl TextEngine {
    pub fn from_system() -> Option<Self> {
        let (path, index, bytes) = load_system_cjk()?;
        let font = Font::from_bytes(
            bytes,
            FontSettings {
                collection_index: index,
                ..Default::default()
            },
        )
        .ok()?;
        Some(Self { font, path })
    }

    pub fn measure(&self, text: &str, px: f32) -> (f32, f32) {
        let mut w = 0.0;
        for ch in text.chars() {
            w += self.font.metrics(ch, px).advance_width;
        }
        let h = self
            .font
            .horizontal_line_metrics(px)
            .map(|m| m.ascent - m.descent)
            .unwrap_or(px);
        (w, h)
    }

    fn ascent(&self, px: f32) -> f32 {
        self.font
            .horizontal_line_metrics(px)
            .map(|m| m.ascent)
            .unwrap_or(px * 0.8)
    }

    pub fn draw(
        &self,
        pm: &mut Pixmap,
        text: &str,
        at: [f32; 2],
        px: f32,
        color: Rgba,
        anchor: Anchor,
    ) {
        let (tw, _) = self.measure(text, px);
        let x0 = match anchor {
            Anchor::Start => at[0],
            Anchor::Middle => at[0] - tw * 0.5,
            Anchor::End => at[0] - tw,
        };
        let baseline = at[1] + self.ascent(px);
        let mut pen = x0;

        for ch in text.chars() {
            let (m, bitmap) = self.font.rasterize(ch, px);
            if m.width > 0 && m.height > 0 {
                let gx = pen + m.xmin as f32;
                let gy = baseline - (m.ymin + m.height as i32) as f32;
                blend(pm, &bitmap, m.width, m.height, gx, gy, color);
            }
            pen += m.advance_width;
        }
    }
}

/// 把覆盖率位图按 premultiplied src-over 混到目标上。
fn blend(pm: &mut Pixmap, cov: &[u8], w: usize, h: usize, x0: f32, y0: f32, color: Rgba) {
    let pw = pm.width() as i32;
    let ph = pm.height() as i32;
    let ix = x0.round() as i32;
    let iy = y0.round() as i32;
    let data = pm.data_mut();

    for row in 0..h {
        let y = iy + row as i32;
        if y < 0 || y >= ph {
            continue;
        }
        for col in 0..w {
            let x = ix + col as i32;
            if x < 0 || x >= pw {
                continue;
            }
            let c = cov[row * w + col];
            if c == 0 {
                continue;
            }
            let sa = u16::from(c) * u16::from(color.a) / 255;
            if sa == 0 {
                continue;
            }
            let inv = 255 - sa;
            let i = ((y * pw + x) * 4) as usize;
            let sr = u16::from(color.r) * sa / 255;
            let sg = u16::from(color.g) * sa / 255;
            let sb = u16::from(color.b) * sa / 255;
            data[i] = (sr + u16::from(data[i]) * inv / 255) as u8;
            data[i + 1] = (sg + u16::from(data[i + 1]) * inv / 255) as u8;
            data[i + 2] = (sb + u16::from(data[i + 2]) * inv / 255) as u8;
            data[i + 3] = (sa + u16::from(data[i + 3]) * inv / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_cjk_without_panicking() {
        let Some(engine) = TextEngine::from_system() else {
            eprintln!("跳过：没有可用中文字体");
            return;
        };
        let (w, h) = engine.measure("中国云南 123", 24.0);
        assert!(w > 40.0, "width {w}");
        assert!(h > 8.0, "height {h}");
    }

    #[test]
    fn draws_ink_into_pixmap() {
        let Some(engine) = TextEngine::from_system() else {
            return;
        };
        let mut pm = Pixmap::new(200, 60).unwrap();
        pm.fill(tiny_skia::Color::WHITE);
        engine.draw(
            &mut pm,
            "测试 A",
            [4.0, 4.0],
            28.0,
            Rgba::BLACK,
            Anchor::Start,
        );
        let dark = pm.data().chunks_exact(4).filter(|p| p[0] < 128).count();
        assert!(dark > 50, "只有 {dark} 个暗像素，可能没画上");
    }
}
