//! 字体装配。
//!
//! - CJK：候选路径在 `atlas_core::font`，导出端用同一份 —— 字体不同，字宽就不同，
//!   图例的换行位置会在屏幕和导出版里不一致。
//! - 图标：只取 Phosphor 的 `.ttf`，注册成独立的 `FontFamily::Name("icons")`。
//!   不用 `egui-phosphor` 的 egui 绑定 —— 它和 egui 主版本强绑定，升级会卡住。

use std::sync::Arc;

pub const ICON_FAMILY: &str = "icons";
pub const CJK_FAMILY: &str = "cjk";

const PHOSPHOR: &[u8] = include_bytes!("../../../assets/icons/Phosphor.ttf");

#[derive(Clone, Debug, Default)]
pub struct FontReport {
    pub cjk_path: Option<String>,
    pub cjk_loaded: bool,
    pub icon_loaded: bool,
}

pub fn install(ctx: &egui::Context) -> FontReport {
    let mut fonts = egui::FontDefinitions::default();
    let mut report = FontReport::default();

    if let Some((path, index, bytes)) = atlas_core::font::load_system_cjk() {
        let blob: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(bytes);
        fonts.font_data.insert(
            CJK_FAMILY.to_owned(),
            Arc::new(egui::FontData::from_blob(blob, index)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, CJK_FAMILY.to_owned());
        }
        report.cjk_loaded = true;
        report.cjk_path = Some(path);
    }

    let icon_blob: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(PHOSPHOR);
    fonts.font_data.insert(
        ICON_FAMILY.to_owned(),
        Arc::new(
            egui::FontData::from_blob(icon_blob, 0).tweak(egui::FontTweak {
                y_offset_factor: 0.08,
                scale: 1.0,
                ..Default::default()
            }),
        ),
    );
    fonts.families.insert(
        egui::FontFamily::Name(ICON_FAMILY.into()),
        vec![ICON_FAMILY.to_owned()],
    );
    report.icon_loaded = true;

    ctx.set_fonts(fonts);
    report
}

/// 图标字体的 `FontId`。
pub fn icon_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(ICON_FAMILY.into()))
}
