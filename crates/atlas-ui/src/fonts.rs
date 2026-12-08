//! 字体装配。
//!
//! - CJK：按候选路径列表逐个尝试，全部失败时返回 `None`，由界面明确提示。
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

/// 候选：`(路径, .ttc 内的 face index)`。
const CJK_CANDIDATES: &[(&str, u32)] = &[
    (r"C:\Windows\Fonts\msyh.ttc", 0),
    (r"C:\Windows\Fonts\msyh.ttf", 0),
    (r"C:\Windows\Fonts\Deng.ttf", 0),
    (r"C:\Windows\Fonts\simhei.ttf", 0),
    (r"C:\Windows\Fonts\simsun.ttc", 0),
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
    (
        "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
        0,
    ),
    ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
    ("/System/Library/Fonts/PingFang.ttc", 0),
    ("/System/Library/Fonts/STHeiti Light.ttc", 0),
];

pub fn install(ctx: &egui::Context) -> FontReport {
    let mut fonts = egui::FontDefinitions::default();
    let mut report = FontReport::default();

    if let Some((path, index, bytes)) = load_cjk() {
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

fn load_cjk() -> Option<(String, u32, Vec<u8>)> {
    for (path, index) in CJK_CANDIDATES {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(((*path).to_owned(), *index, bytes));
        }
    }
    None
}

/// 图标字体的 `FontId`。
pub fn icon_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(ICON_FAMILY.into()))
}
