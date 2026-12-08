//! Ribbon：egui 没有原生实现，这里手写。
//!
//! 三条硬规则：
//! 1. 大按钮用 `allocate_exact_size` 自绘，不用 `Button` —— 否则 padding 与
//!    行高随字号漂移，13 个 tab 切一遍就能看出高度不齐。
//! 2. tab 区与分组区是两条 `Panel`，高度固定；内容宽度超出不换行、不挤压。
//! 3. 所有动作返回 `Cmd`，由 app 的 `dispatch` 统一处理，按钮不直接改状态。

use egui::{Align2, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::fonts::icon_font;
use crate::{ACCENT, HOVER, PANEL, TEXT, TEXT_FAINT, TEXT_WEAK};

pub type Cmd = &'static str;

pub const TAB_BAR_HEIGHT: f32 = 27.0;
pub const BODY_HEIGHT: f32 = 90.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Large,
    Small,
}

#[derive(Clone, Copy)]
pub struct Item {
    pub icon: &'static str,
    pub label: &'static str,
    pub cmd: Cmd,
    pub enabled: bool,
    pub size: Size,
}

impl Item {
    pub const fn large(icon: &'static str, label: &'static str, cmd: Cmd) -> Self {
        Self {
            icon,
            label,
            cmd,
            enabled: true,
            size: Size::Large,
        }
    }

    pub const fn small(icon: &'static str, label: &'static str, cmd: Cmd) -> Self {
        Self {
            icon,
            label,
            cmd,
            enabled: true,
            size: Size::Small,
        }
    }

    pub const fn large_disabled(icon: &'static str, label: &'static str, cmd: Cmd) -> Self {
        Self {
            icon,
            label,
            cmd,
            enabled: false,
            size: Size::Large,
        }
    }
}

pub struct Group {
    pub title: &'static str,
    pub larges: Vec<Item>,
    pub rows: Vec<Vec<Item>>,
}

impl Group {
    pub fn new(title: &'static str) -> Self {
        Self {
            title,
            larges: Vec::new(),
            rows: Vec::new(),
        }
    }

    #[must_use]
    pub fn large(mut self, item: Item) -> Self {
        self.larges.push(item);
        self
    }

    #[must_use]
    pub fn large_disabled(mut self, icon: &'static str, label: &'static str, cmd: Cmd) -> Self {
        self.larges.push(Item::large_disabled(icon, label, cmd));
        self
    }

    #[must_use]
    pub fn row(mut self, items: &[Item]) -> Self {
        self.rows.push(items.to_vec());
        self
    }
}

/// 画 tab 条，返回被点击的 tab 下标。
pub fn tabs(ui: &mut Ui, labels: &[&str], active: usize) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
        ui.add_space(4.0);
        for (i, label) in labels.iter().enumerate() {
            let galley =
                ui.painter()
                    .layout_no_wrap((*label).to_owned(), FontId::proportional(12.5), TEXT);
            let w = galley.size().x + 22.0;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, TAB_BAR_HEIGHT), Sense::click());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let p = ui.painter();
            if i == active {
                p.rect_filled(rect, 0.0, PANEL);
                p.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(rect.min.x + 6.0, rect.max.y - 2.0),
                        Vec2::new((rect.width() - 12.0).max(4.0), 2.0),
                    ),
                    0.0,
                    ACCENT,
                );
            } else if resp.hovered() {
                p.rect_filled(rect, 0.0, HOVER);
            }
            p.galley(
                egui::pos2(
                    rect.center().x - galley.size().x * 0.5,
                    rect.center().y - galley.size().y * 0.5,
                ),
                galley,
                TEXT,
            );
            if resp.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// 画当前 tab 的分组行，返回被点击的命令。
pub fn body(ui: &mut Ui, groups: &[Group]) -> Option<Cmd> {
    let mut clicked = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
        ui.add_space(4.0);
        for (gi, group) in groups.iter().enumerate() {
            if gi > 0 {
                let h = BODY_HEIGHT - 16.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, h), Sense::hover());
                let x = rect.center().x;
                ui.painter().line_segment(
                    [egui::pos2(x, rect.min.y + 2.0), egui::pos2(x, rect.max.y)],
                    Stroke::new(1.0, crate::BORDER_SOFT),
                );
            }
            if let Some(c) = draw_group(ui, group) {
                clicked = Some(c);
            }
        }
    });
    clicked
}

fn draw_group(ui: &mut Ui, group: &Group) -> Option<Cmd> {
    let mut clicked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
        ui.horizontal_top(|ui| {
            for item in &group.larges {
                if let Some(c) = large_button(ui, item) {
                    clicked = Some(c);
                }
            }
            if !group.rows.is_empty() {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 1.0);
                    for row in &group.rows {
                        ui.horizontal(|ui| {
                            for item in row {
                                if let Some(c) = small_button(ui, item) {
                                    clicked = Some(c);
                                }
                            }
                        });
                    }
                });
            }
        });
        ui.add_space(1.0);
        ui.label(RichText::new(group.title).size(9.0).color(TEXT_FAINT));
    });
    clicked
}

fn large_button(ui: &mut Ui, item: &Item) -> Option<Cmd> {
    let size = Vec2::new(56.0, 62.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let color = if item.enabled { TEXT } else { TEXT_FAINT };
    {
        let p = ui.painter();
        if resp.hovered() && item.enabled {
            p.rect_filled(rect.expand(1.0), 3.0, HOVER);
            p.rect_stroke(
                rect.expand(1.0),
                3.0,
                Stroke::new(1.0, crate::BORDER),
                egui::StrokeKind::Inside,
            );
        }
        p.text(
            egui::pos2(rect.center().x, rect.min.y + 8.0),
            Align2::CENTER_TOP,
            item.icon,
            icon_font(24.0),
            color,
        );
        let galley = p.layout_no_wrap(item.label.to_owned(), FontId::proportional(10.0), color);
        p.galley(
            egui::pos2(
                rect.center().x - galley.size().x * 0.5,
                rect.max.y - 6.0 - galley.size().y,
            ),
            galley,
            color,
        );
    }
    let hover = resp.on_hover_text(item.label);
    if hover.clicked() && item.enabled {
        return Some(item.cmd);
    }
    None
}

fn small_button(ui: &mut Ui, item: &Item) -> Option<Cmd> {
    let color = if item.enabled { TEXT } else { TEXT_FAINT };
    let icon_galley = ui
        .painter()
        .layout_no_wrap(item.icon.to_owned(), icon_font(13.0), color);
    let text_galley =
        ui.painter()
            .layout_no_wrap(item.label.to_owned(), FontId::proportional(11.0), color);
    let w = icon_galley.size().x + text_galley.size().x + 12.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w.max(52.0), 20.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return None;
    }
    {
        let p = ui.painter();
        if resp.hovered() && item.enabled {
            p.rect_filled(rect, 3.0, HOVER);
        }
        p.galley(
            egui::pos2(
                rect.min.x + 5.0,
                rect.center().y - icon_galley.size().y * 0.5,
            ),
            icon_galley.clone(),
            color,
        );
        p.galley(
            egui::pos2(
                rect.min.x + 6.0 + icon_galley.size().x,
                rect.center().y - text_galley.size().y * 0.5,
            ),
            text_galley,
            color,
        );
    }
    if resp.clicked() && item.enabled {
        return Some(item.cmd);
    }
    None
}

/// 未实现项的 tooltip 统一口径。
pub const NOT_YET: &str = "尚未实现，见里程碑";
pub const _WEAK: egui::Color32 = TEXT_WEAK;
