//! 浅色主题。强调色只有一个，只用在：活动 tab 下划线、选中行左边条、
//! 主按钮填充、焦点环。

use egui::{Color32, FontId, Stroke, TextStyle, Visuals};

use crate::fonts;

pub const ACCENT: Color32 = Color32::from_rgb(0x1A, 0x6F, 0xD4);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xE6, 0xEF, 0xFB);
pub const BORDER: Color32 = Color32::from_rgb(0xDC, 0xE0, 0xE6);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(0xEA, 0xED, 0xF1);
pub const PANEL: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const RIBBON_BG: Color32 = Color32::from_rgb(0xFA, 0xFB, 0xFC);
pub const CANVAS_BG: Color32 = Color32::from_rgb(0xF1, 0xF4, 0xF8);
pub const HOVER: Color32 = Color32::from_rgb(0xEC, 0xF1, 0xF8);
pub const TEXT: Color32 = Color32::from_rgb(0x1F, 0x23, 0x28);
pub const TEXT_WEAK: Color32 = Color32::from_rgb(0x6E, 0x77, 0x81);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x9A, 0xA2, 0xAC);
pub const OK: Color32 = Color32::from_rgb(0x1F, 0x88, 0x4C);
pub const WARN: Color32 = Color32::from_rgb(0xC9, 0x7A, 0x0A);

pub fn install(ctx: &egui::Context) -> crate::fonts::FontReport {
    let report = fonts::install(ctx);

    ctx.set_theme(egui::Theme::Light);

    ctx.all_styles_mut(|style| {
        style.visuals = light_visuals();

        style.text_styles = [
            (TextStyle::Small, FontId::proportional(10.5)),
            (TextStyle::Body, FontId::proportional(13.0)),
            (TextStyle::Button, FontId::proportional(12.5)),
            (TextStyle::Heading, FontId::proportional(15.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ]
        .into();

        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.spacing.interact_size.y = 22.0;
        style.spacing.indent = 14.0;
        style.spacing.scroll.bar_width = 8.0;
        style.animation_time = 0.08;
    });

    report
}

fn light_visuals() -> Visuals {
    let mut v = Visuals::light();
    v.dark_mode = false;
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.faint_bg_color = Color32::from_rgb(0xF6, 0xF8, 0xFA);
    v.extreme_bg_color = Color32::WHITE;
    v.override_text_color = Some(TEXT);
    v.weak_text_color = Some(TEXT_WEAK);
    v.hyperlink_color = ACCENT;
    v.window_corner_radius = 6.into();
    v.menu_corner_radius = 4.into();
    v.window_stroke = Stroke::new(1.0, BORDER);

    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.weak_bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);

    v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);

    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);

    v.widgets.active.bg_fill = ACCENT_SOFT;
    v.widgets.active.weak_bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.5, TEXT);

    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v
}
