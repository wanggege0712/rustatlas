//! 最小多页 PDF 写入器：每页一张 JPEG（`DCTDecode`），不引第三方 PDF 库。
//!
//! 地图册的每页都是光栅图，PDF 层面只需要「页面 + 一张图像 XObject + 一行
//! `cm` 缩放」。这点结构不值得为它引入 krilla 那样的完整 PDF 引擎，自己拼
//! 字节反而更好核对：出问题时用十六进制看 xref 就够了。

use std::path::Path;

/// 一页：JPEG 字节 + 页面尺寸（pt）。
pub struct PdfPage {
    pub jpeg: Vec<u8>,
    pub px_w: u32,
    pub px_h: u32,
    pub width_pt: f32,
    pub height_pt: f32,
}

#[derive(Default)]
pub struct PdfBuilder {
    pages: Vec<PdfPage>,
}

impl PdfBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, page: PdfPage) {
        self.pages.push(page);
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }

    /// 拼出完整 PDF 字节。
    pub fn bytes(&self) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::with_capacity(1 << 20);
        // 每个对象在文件里的起始偏移，xref 要用。
        let mut offsets: Vec<usize> = Vec::new();

        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

        let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| -> usize {
            let id = offsets.len() + 1;
            offsets.push(out.len());
            out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
            id
        };

        // 1: Catalog
        obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");

        // 2: Pages（占位，Kid 列表在下面算出后回填不行，所以先算好编号）
        let page_ids: Vec<usize> = (0..self.pages.len()).map(|i| 3 + i * 3).collect();
        let kids = page_ids
            .iter()
            .map(|id| format!("{id} 0 R"))
            .collect::<Vec<_>>()
            .join(" ");
        let count = self.pages.len();
        obj(
            &mut out,
            &mut offsets,
            format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>").as_bytes(),
        );

        for (i, p) in self.pages.iter().enumerate() {
            let content_id = page_ids[i] + 1;
            let image_id = page_ids[i] + 2;

            // Page
            obj(
                &mut out,
                &mut offsets,
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] \
                     /Resources << /XObject << /Im0 {image_id} 0 R >> >> /Contents {content_id} 0 R >>",
                    p.width_pt, p.height_pt
                )
                .as_bytes(),
            );

            // 内容流：把单位方块缩放到整页，再把图像画上去。
            let content = format!(
                "q\n{:.2} 0 0 {:.2} 0 0 cm\n/Im0 Do\nQ\n",
                p.width_pt, p.height_pt
            );
            obj(
                &mut out,
                &mut offsets,
                format!(
                    "<< /Length {} >>\nstream\n{}endstream",
                    content.len(),
                    content
                )
                .as_bytes(),
            );

            // 图像 XObject
            offsets.push(out.len());
            out.extend_from_slice(format!("{image_id} 0 obj\n").as_bytes());
            out.extend_from_slice(
                format!(
                    "<< /Type /XObject /Subtype /Image /Width {} /Height {} \
                     /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                    p.px_w,
                    p.px_h,
                    p.jpeg.len()
                )
                .as_bytes(),
            );
            out.extend_from_slice(&p.jpeg);
            out.extend_from_slice(b"\nendstream\nendobj\n");
        }

        // xref
        let xref_at = out.len();
        let total = offsets.len() + 1;
        out.extend_from_slice(format!("xref\n0 {total}\n").as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for off in &offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size {total} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n")
                .as_bytes(),
        );
        out
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let bytes = self.bytes();
        if let Some(dir) = path.parent()
            && !dir.as_os_str().is_empty()
        {
            std::fs::create_dir_all(dir).map_err(|e| format!("创建目录失败：{e}"))?;
        }
        std::fs::write(path, bytes).map_err(|e| format!("写入失败：{e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_page() -> PdfPage {
        PdfPage {
            jpeg: vec![0xFF, 0xD8, 0xFF, 0xD9],
            px_w: 16,
            px_h: 16,
            width_pt: 595.28,
            height_pt: 841.89,
        }
    }

    #[test]
    fn writes_three_pages_with_valid_xref() {
        let mut b = PdfBuilder::new();
        b.push(tiny_page());
        b.push(tiny_page());
        b.push(tiny_page());
        let bytes = b.bytes();
        let text = String::from_utf8_lossy(&bytes);

        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("/Count 3"));
        assert_eq!(text.matches("/Type /Page ").count(), 3);

        // xref 里的每个偏移都必须落在 "N 0 obj" 上。
        let xref_at: usize = text
            .rsplit("startxref")
            .next()
            .unwrap()
            .trim()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let tail = &text[xref_at..];
        for line in tail.lines().skip(3) {
            if line.len() < 18 || !line.ends_with(" n ") {
                break;
            }
            let off: usize = line[..10].parse().unwrap();
            assert!(
                bytes[off..].starts_with(b"1 0 obj")
                    || bytes[off..].starts_with(b"2 0 obj")
                    || (bytes[off..].len() > 4
                        && bytes[off..].iter().take(4).all(|c| c.is_ascii_digit())
                        && {
                            let s = std::str::from_utf8(&bytes[off..off + 8]).unwrap_or("");
                            s.contains(" 0 ob")
                        }),
                "offset {off} 不指向对象头"
            );
        }
    }
}
