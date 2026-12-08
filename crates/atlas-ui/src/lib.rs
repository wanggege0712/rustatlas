//! 通用 UI 组件：主题、字体、图标、Ribbon、面板控件。
//!
//! 只依赖 `atlas-core` 的模型与 egui，不含任何业务逻辑。

pub mod fonts;
pub mod icons;
pub mod ribbon;
pub mod theme;
pub mod widgets;

pub use theme::{
    ACCENT, ACCENT_SOFT, BORDER, BORDER_SOFT, CANVAS_BG, HOVER, OK, PANEL, RIBBON_BG, TEXT,
    TEXT_FAINT, TEXT_WEAK, WARN,
};
