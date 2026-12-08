//! 面板里反复出现的小控件。

use egui::{Color32, FontId, RichText, Sense, Stroke, Ui, Vec2};

use crate::fonts::icon_font;
use crate::{ACCENT, BORDER, HOVER, TEXT, TEXT_FAINT, TEXT_WEAK};

/// 可折叠分组标题（工具箱、图层面板共用）。
pub fn section_header(ui: &mut Ui, icon: &str, title: &str, open: &mut bool, count: Option<usize>) {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
    if resp.clicked() {
        *open = !*open;
    }
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 0.0, HOVER);
    }
    let caret = if *open {
        crate::icons::CARET_DOWN
    } else {
        crate::icons::CARET_RIGHT
    };
    p.text(
        egui::pos2(rect.min.x + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        caret,
        icon_font(11.0),
        TEXT_FAINT,
    );
    if !icon.is_empty() {
        p.text(
            egui::pos2(rect.min.x + 20.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            icon,
            icon_font(13.0),
            TEXT_WEAK,
        );
    }
    let label = match count {
        Some(n) => format!("{title} ({n})"),
        None => title.to_owned(),
    };
    p.text(
        egui::pos2(rect.min.x + 38.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        TEXT_WEAK,
    );
}

/// 工具箱里的一行工具：图标 + 标题 + 一行灰字。返回是否被点击。
pub fn tool_row(ui: &mut Ui, icon: &str, title: &str, desc: &str, enabled: bool) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let color = if enabled { TEXT } else { TEXT_FAINT };
    {
        let p = ui.painter();
        if resp.hovered() && enabled {
            p.rect_filled(rect, 3.0, HOVER);
        }
        p.text(
            egui::pos2(rect.min.x + 20.0, rect.center().y),
            egui::Align2::CENTER_CENTER,
            icon,
            icon_font(15.0),
            if enabled { ACCENT } else { TEXT_FAINT },
        );
        p.text(
            egui::pos2(rect.min.x + 34.0, rect.min.y + 6.0),
            egui::Align2::LEFT_TOP,
            title,
            FontId::proportional(11.5),
            color,
        );
        p.text(
            egui::pos2(rect.min.x + 34.0, rect.min.y + 22.0),
            egui::Align2::LEFT_TOP,
            ellipsize(desc, 42),
            FontId::proportional(10.0),
            TEXT_FAINT,
        );
    }
    let clicked = resp.clicked() && enabled;
    if enabled {
        resp.on_hover_text(desc);
    } else {
        resp.on_hover_text("尚未实现，见里程碑");
    }
    clicked
}

/// 按字符截断，中文按 1 个宽度算。够用且不引依赖。
pub fn ellipsize(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(c);
    }
    out
}

/// 小图标按钮，用于图层顺序那四个箭头。
pub fn icon_tip(ui: &mut Ui, icon: &str, tip: &str, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let color = if enabled {
        TEXT_WEAK
    } else {
        Color32::from_rgb(0xC8, 0xCE, 0xD6)
    };
    {
        let p = ui.painter();
        if resp.hovered() && enabled {
            p.rect_filled(rect, 3.0, HOVER);
        }
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            icon_font(12.0),
            color,
        );
    }
    let clicked = resp.clicked() && enabled;
    resp.on_hover_text(tip);
    clicked
}

/// 搜索框。
pub fn search_box(ui: &mut Ui, hint: &str, text: &mut String) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
    {
        let p = ui.painter();
        p.rect(
            rect,
            4.0,
            Color32::from_rgb(0xF6, 0xF8, 0xFA),
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        p.text(
            egui::pos2(rect.min.x + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            crate::icons::MAGNIFYING_GLASS,
            icon_font(11.0),
            TEXT_FAINT,
        );
    }
    let edit_rect = rect.shrink2(Vec2::new(24.0, 3.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(edit_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.add(
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).size(11.0).color(TEXT_FAINT))
            .frame(egui::Frame::NONE)
            .desired_width(edit_rect.width()),
    );
}

/// 统计标签。
pub fn badge(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(10.0), color);
    let size = Vec2::new(galley.size().x + 8.0, galley.size().y + 1.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, 3.0, color.gamma_multiply(0.12));
    ui.painter()
        .galley(egui::pos2(rect.min.x + 4.0, rect.min.y), galley, color);
}

/// 选中行的左边条。
pub fn accent_bar(ui: &Ui, rect: egui::Rect) {
    ui.painter().rect_filled(
        egui::Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
        0.0,
        ACCENT,
    );
}
