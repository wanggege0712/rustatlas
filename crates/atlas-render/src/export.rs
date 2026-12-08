//! 导出：把版面光栅化成 PNG。
//!
//! 走的是 `compose`，和屏幕预览同一段代码 —— 这是"导出与屏幕一致"的实现依据，
//! 不是靠事后比对调出来的。

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use atlas_core::vector::VectorLayer;
use atlas_core::{LayerId, Project};

use crate::compose::{ComposeInput, compose};
use crate::font::TextEngine;
use crate::raster::SkiaCanvas;

#[derive(Clone, Debug)]
pub struct ExportReport {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub millis: u64,
}

/// 导出当前版面为 PNG。`dpi` 一般取 `project.page.dpi`。
pub fn export_png(
    project: &Project,
    datasets: &HashMap<LayerId, Arc<VectorLayer>>,
    dpi: f32,
    path: &Path,
) -> Result<ExportReport, String> {
    let started = std::time::Instant::now();
    let (w_mm, h_mm) = project.page.size_mm();
    let px_per_mm = dpi / 25.4;
    let width = (w_mm as f32 * px_per_mm).round().max(1.0) as u32;
    let height = (h_mm as f32 * px_per_mm).round().max(1.0) as u32;

    let text =
        TextEngine::from_system().ok_or_else(|| "找不到可用的中文字体，无法导出".to_string())?;
    let mut canvas = SkiaCanvas::new(width, height, px_per_mm, &text)
        .ok_or_else(|| format!("无法创建 {width}×{height} 的画布"))?;

    let input = ComposeInput {
        page: &project.page,
        project,
        datasets,
        page_no: 1,
        page_count: 1,
        atlas_name: &project.meta.title,
        page_name: None,
        guides: false,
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
