//! 导出：把版面光栅化成 PNG。
//!
//! 走的是 `compose`，和屏幕预览同一段代码 —— 这是"导出与屏幕一致"的实现依据，
//! 不是靠事后比对调出来的。

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use atlas_core::vector::VectorLayer;
use atlas_core::{LayerId, PageEntry, PageIndex, Project};

use crate::compose::{ComposeInput, compose};
use crate::font::TextEngine;
use crate::pdf::{PdfBuilder, PdfPage};
use crate::raster::SkiaCanvas;

#[derive(Clone, Debug)]
pub struct ExportReport {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub millis: u64,
}

/// 导出哪一页、以及这一页绑定的要素。
#[derive(Default)]
pub struct ExportPage<'a> {
    pub page_no: u32,
    pub page_count: u32,
    pub page_entry: Option<&'a PageEntry>,
    pub coverage: Option<&'a Arc<VectorLayer>>,
    pub basemap: Option<&'a atlas_core::Basemap>,
    /// 本地 XYZ 瓦片底图；与 `basemap` 二选一。
    pub tiles: Option<&'a crate::tiles::TileSet>,
    /// 点符号图标（按文件路径索引）。
    pub icons: Option<&'a std::collections::HashMap<String, atlas_core::IconImage>>,
}

/// 页面在给定 dpi 下的像素尺寸。PNG 与 PDF 必须共用这一份算法 ——
/// 差一个像素就够让两种导出的版面错位。
fn page_raster_size(project: &Project, dpi: f32) -> (u32, u32, f32) {
    let (w_mm, h_mm) = project.page.size_mm();
    let px_per_mm = dpi / 25.4;
    let width = (w_mm as f32 * px_per_mm).round().max(1.0) as u32;
    let height = (h_mm as f32 * px_per_mm).round().max(1.0) as u32;
    (width, height, px_per_mm)
}

/// 多页导出的结果。
#[derive(Clone, Debug)]
pub struct PdfReport {
    pub path: String,
    pub pages: usize,
    pub millis: u64,
}

/// 导出一页版面为 PNG。`dpi` 一般取 `project.page.dpi`。
pub fn export_png(
    project: &Project,
    datasets: &HashMap<LayerId, Arc<VectorLayer>>,
    dpi: f32,
    path: &Path,
    page: ExportPage<'_>,
) -> Result<ExportReport, String> {
    let started = std::time::Instant::now();
    let (width, height, px_per_mm) = page_raster_size(project, dpi);

    let text =
        TextEngine::from_system().ok_or_else(|| "找不到可用的中文字体，无法导出".to_string())?;
    let mut canvas = SkiaCanvas::new(width, height, px_per_mm, &text)
        .map(|c| c.with_icons(page.icons))
        .ok_or_else(|| format!("无法创建 {width}×{height} 的画布"))?;

    let input = ComposeInput {
        page: &project.page,
        project,
        datasets,
        page_no: if page.page_no == 0 { 1 } else { page.page_no },
        page_count: if page.page_count == 0 {
            1
        } else {
            page.page_count
        },
        atlas_name: &project.meta.title,
        page_name: page.page_entry.map(|e| e.label.as_str()),
        guides: false,
        page_entry: page.page_entry,
        coverage: page.coverage,
        basemap: page.basemap,
        tiles: page.tiles,
    };
    compose(&input, &mut canvas);
    canvas.save_png(path)?;

    Ok(ExportReport {
        path: path.display().to_string(),
        width,
        height,
        millis: started.elapsed().as_millis() as u64,
    })
}

/// 逐页导出成一本多页 PDF。
///
/// 页序就是 `PageIndex` 的顺序（页面查询与排序已在建索引时做完）；索引为空时
/// 出一张单页，方便"还没配系列"的版面也能交付。
// 参数多是因为它要拿到一页所需的全部上下文：工程、数据、页序、底图、进度回调。
// 打成一个结构体只是把复杂度挪个地方，调用方反而要写更多样板。
#[allow(clippy::too_many_arguments)]
pub fn export_pdf(
    project: &Project,
    datasets: &HashMap<LayerId, Arc<VectorLayer>>,
    dpi: f32,
    path: &Path,
    pages: &PageIndex,
    coverage: Option<&Arc<VectorLayer>>,
    basemap: Option<&atlas_core::Basemap>,
    tiles: Option<&crate::tiles::TileSet>,
    icons: Option<&HashMap<String, atlas_core::IconImage>>,
    mut on_page: impl FnMut(usize, usize),
) -> Result<PdfReport, String> {
    let started = std::time::Instant::now();
    let (width, height, px_per_mm) = page_raster_size(project, dpi);

    let text =
        TextEngine::from_system().ok_or_else(|| "找不到可用的中文字体，无法导出".to_string())?;
    let mut canvas = SkiaCanvas::new(width, height, px_per_mm, &text)
        .map(|c| c.with_icons(icons))
        .ok_or_else(|| format!("无法创建 {width}×{height} 的画布"))?;

    // MediaBox 用 pt：1 pt = 1/72 in。
    let (w_mm, h_mm) = project.page.size_mm();
    let page_w_pt = w_mm as f32 * 72.0 / 25.4;
    let page_h_pt = h_mm as f32 * 72.0 / 25.4;

    let entries: Vec<Option<&PageEntry>> = if pages.pages.is_empty() {
        vec![None]
    } else {
        pages.pages.iter().map(Some).collect()
    };
    let count = entries.len() as u32;

    let mut pdf = PdfBuilder::new();
    for (i, entry) in entries.iter().enumerate() {
        let input = ComposeInput {
            page: &project.page,
            project,
            datasets,
            page_no: i as u32 + 1,
            page_count: count,
            atlas_name: &project.meta.title,
            page_name: entry.map(|e| e.label.as_str()),
            guides: false,
            page_entry: *entry,
            coverage,
            basemap,
            tiles,
        };
        // 不再自己 clear：compose 开头会清屏。页面底色只留一处定义，
        // 否则哪天改成米色，这里和 compose 里必须同步改，漏一处就出白边。
        compose(&input, &mut canvas);

        let mut jpeg: Vec<u8> = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92);
        enc.encode(
            &canvas.to_rgb(),
            canvas.width(),
            canvas.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| format!("JPEG 编码失败（第 {} 页）：{e}", i + 1))?;

        pdf.push(PdfPage {
            jpeg,
            px_w: canvas.width(),
            px_h: canvas.height(),
            width_pt: page_w_pt,
            height_pt: page_h_pt,
        });
        // 一页画完就报一次：16 秒的导出没有任何反馈，用户会以为卡死了。
        on_page(i + 1, count as usize);
    }

    pdf.write(path)?;
    Ok(PdfReport {
        path: path.display().to_string(),
        pages: pdf.len(),
        millis: started.elapsed().as_millis() as u64,
    })
}
