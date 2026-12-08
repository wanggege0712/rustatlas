//! 批量导出：逐页调度、并行渲染、多页 PDF 与 PNG。
//!
//! M7 落地。当前保留 crate 位置，让依赖图从第一天起就是最终形状：
//! `app → export → render → core`。

/// 导出格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Pdf,
    Png,
}

/// 一次导出任务的进度事件（M7 由后台线程发送）。
#[derive(Clone, Debug)]
pub enum ExportMsg {
    Start { total: u32 },
    PageDone { no: u32, millis: u64 },
    PageFailed { no: u32, error: String },
    Done { pages: u32, millis: u64 },
}
