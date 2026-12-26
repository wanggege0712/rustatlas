//! Ribbon 定义与三栏面板。

use atlas_tools::{ATLAS_TOOLS, GEO_TOOLS, PLUGINS, ToolGroup, ToolMeta};
use atlas_ui::fonts::icon_font;
use atlas_ui::icons;
use atlas_ui::ribbon::{Group, Item};
use atlas_ui::widgets;
use atlas_ui::{ACCENT, ACCENT_SOFT, BORDER, HOVER, PANEL, TEXT, TEXT_FAINT, TEXT_WEAK};
use egui::{Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::state::{AppState, DocKind};

pub const RIBBON_TABS: [&str; 12] = [
    "工程", "主页", "数据", "样式", "标注", "编辑", "分析", "视图", "发布", "插件", "设置", "帮助",
];

// ------------------------------------------------------------------ Ribbon

pub fn ribbon_groups(tab: usize) -> Vec<Group> {
    match tab {
        0 => engineering(),
        1 => home(),
        2 => data(),
        3 => style(),
        4 => label(),
        5 => edit(),
        6 => analysis(),
        7 => view(),
        8 => publish(),
        9 => plugins(),
        10 => settings(),
        _ => help(),
    }
}

fn engineering() -> Vec<Group> {
    let create = Group::new("新建")
        .large(Item::large(icons::FILE_PLUS, "新建", "project.new"))
        .large(Item::large(icons::FOLDER_OPEN, "打开", "project.open"))
        .row(&[
            Item::small(icons::MAP_TRIFOLD, "地图文件", "project.new_map"),
            Item::small(icons::STACK, "图层文件", "project.new_layer"),
        ]);
    let save = Group::new("保存")
        .large(Item::large(icons::FLOPPY_DISK, "保存", "project.save"))
        .large(Item::large(icons::COPY, "另存为", "project.save_as"))
        .row(&[Item::small(icons::NOTEBOOK, "打包工程", "project.pack")]);
    let recent = Group::new("工程")
        .row(&[Item::small(icons::LIST_BULLETS, "打开工程", "project.open")])
        .row(&[Item::small(icons::GEAR, "选项", "app.options")]);
    vec![create, save, recent]
}

fn home() -> Vec<Group> {
    let atlas = Group::new("地图册")
        .large(Item::large(icons::MAGIC_WAND, "布局向导", "atlas.wizard"))
        .large(Item::large(icons::SQUARE, "新建布局", "layout.new"))
        .row(&[
            Item::small(icons::BOOK, "地图系列", "atlas.series"),
            Item::small(icons::FUNNEL, "页面查询", "atlas.query"),
        ])
        .row(&[
            Item::small(icons::ARROWS_CLOCKWISE, "刷新", "atlas.refresh"),
            Item::small(icons::EXPORT, "导出", "atlas.export"),
        ]);
    let import = Group::new("数据")
        .large(Item::large(icons::DATABASE, "导入数据", "data.add"))
        .row(&[
            Item::small(icons::FILE, "矢量", "data.add_vector"),
            Item::small(icons::IMAGE, "栅格", "data.add_raster"),
        ])
        .row(&[
            Item::small(icons::GLOBE, "瓦片", "data.add_tile"),
            Item::small(icons::TABLE, "表格", "data.add_table"),
        ]);
    let output = Group::new("输出")
        .large(Item::large(icons::PRINTER, "打印地图", "print.map"))
        .large(Item::large(icons::EXPORT, "导出地图", "export.map"))
        .row(&[
            Item::small(icons::CLIPBOARD, "剪贴板", "export.clipboard"),
            Item::small(icons::FILE_PDF, "PDF", "export.pdf"),
        ])
        .row(&[
            Item::small(icons::IMAGE, "图片", "export.image"),
            Item::small(icons::NOTEBOOK, "报表", "export.report"),
        ]);
    let view = Group::new("视图")
        .large(Item::large(icons::ARROWS_OUT, "全图", "view.zoom_all"))
        .large(Item::large(icons::TABLE, "属性表", "view.table"))
        .row(&[
            Item::small(icons::ZOOM_IN, "放大", "view.zoom_in"),
            Item::small(icons::ZOOM_OUT, "缩小", "view.zoom_out"),
        ])
        .row(&[
            Item::small(icons::GRID_FOUR, "参考线", "view.graticule"),
            Item::small(icons::SIDEBAR, "面板", "view.panels"),
        ]);
    vec![atlas, import, output, view]
}

fn data() -> Vec<Group> {
    vec![
        Group::new("添加数据")
            .large(Item::large(icons::DATABASE, "添加数据", "data.add"))
            .row(&[
                Item::small(icons::FILE, "矢量文件", "data.add_vector"),
                Item::small(icons::GLOBE, "瓦片服务", "data.add_tile"),
            ]),
        Group::new("查询与字段")
            .row(&[Item::small(
                icons::FUNNEL,
                "定义查询",
                "data.definition_query",
            )])
            .row(&[Item::small(icons::TABLE, "字段", "data.fields")])
            .row(&[Item::small(icons::ARROWS_LEFT_RIGHT, "连接", "data.join")]),
        Group::new("地理处理").large(Item::large(icons::TOOLBOX, "工具箱", "analysis.toolbox")),
    ]
}

fn style() -> Vec<Group> {
    vec![
        Group::new("符号化")
            .large(Item::large(icons::PALETTE, "符号库", "style.gallery"))
            .large(Item::large(icons::LIST, "分类", "style.categorized"))
            .row(&[
                Item::small(icons::GRID_FOUR, "分级", "style.graduated"),
                Item::small(icons::FUNNEL, "规则", "style.rules"),
            ]),
        Group::new("色带")
            .row(&[Item::small(icons::SQUARE, "色带库", "style.ramps")])
            .row(&[Item::small(icons::MAGIC_WAND, "随机配色", "style.random")]),
        Group::new("注记").row(&[Item::small(
            icons::TEXT_T,
            "标注转注记",
            "label.to_annotation",
        )]),
    ]
}

fn label() -> Vec<Group> {
    vec![
        Group::new("标注")
            .large(Item::large(icons::TEXT_T, "标注开关", "label.toggle"))
            .row(&[
                Item::small(icons::GEAR, "标注属性", "label.properties"),
                Item::small(icons::TEXT_T, "表达式", "label.expression"),
            ]),
        Group::new("避让")
            .row(&[Item::small(icons::ARROWS_OUT, "避让设置", "label.conflict")])
            .row(&[Item::small(icons::LIST, "优先级", "label.priority")]),
    ]
}

fn edit() -> Vec<Group> {
    vec![
        Group::new("选择")
            .large(Item::large(icons::CURSOR_CLICK, "点选", "select.point"))
            .large(Item::large(icons::SELECTION, "矩形", "select.rect"))
            .row(&[
                Item::small(icons::WAVE_SINE, "套索", "select.lasso"),
                Item::small(icons::FUNNEL, "按属性", "select.by_attribute"),
            ]),
        Group::new("属性")
            .large_disabled(icons::TABLE, "属性表", "edit.attribute_table")
            .row(&[Item::small(icons::X, "清除选择", "select.clear")]),
        Group::new("编辑")
            .large_disabled(icons::PENCIL_RULER, "数字化", "edit.digitize")
            .row(&[Item::small(icons::COPY, "复制要素", "edit.copy_feature")]),
    ]
}

fn analysis() -> Vec<Group> {
    vec![
        Group::new("工具")
            .large(Item::large(icons::TOOLBOX, "工具箱", "analysis.toolbox"))
            .row(&[
                Item::small(icons::SELECTION, "缓冲区", "analysis.buffer"),
                Item::small(icons::STACK, "叠加", "analysis.overlay"),
            ]),
        Group::new("几何")
            .row(&[Item::small(icons::WAVE_SINE, "简化", "vector.simplify")])
            .row(&[Item::small(icons::COMPASS, "投影", "analysis.project")]),
    ]
}

fn view() -> Vec<Group> {
    vec![
        Group::new("导航")
            .large(Item::large(icons::ARROWS_OUT, "全图", "view.zoom_all"))
            .row(&[
                Item::small(icons::ZOOM_IN, "放大", "view.zoom_in"),
                Item::small(icons::ZOOM_OUT, "缩小", "view.zoom_out"),
            ])
            .row(&[
                Item::small(icons::ARROW_UP, "上一视图", "view.prev"),
                Item::small(icons::ARROW_DOWN, "下一视图", "view.next"),
            ]),
        Group::new("显示")
            .row(&[Item::small(icons::GRID_FOUR, "经纬网", "view.graticule")])
            .row(&[Item::small(icons::SIDEBAR, "面板", "view.panels")]),
        Group::new("文档")
            .row(&[Item::small(icons::SQUARE, "新建布局", "layout.new")])
            .row(&[Item::small(icons::X, "关闭文档", "doc.close")]),
    ]
}

fn publish() -> Vec<Group> {
    vec![
        Group::new("布局输出")
            .large(Item::large(icons::FILE_PDF, "导出 PDF", "atlas.export"))
            .large(Item::large(icons::IMAGE, "导出图片", "export.image"))
            .row(&[Item::small(icons::PRINTER, "打印", "print.map")]),
        Group::new("报表").large_disabled(icons::NOTEBOOK, "报表", "export.report"),
    ]
}

fn plugins() -> Vec<Group> {
    vec![
        Group::new("插件")
            .large(Item::large(icons::TOOLBOX, "插件管理", "plugin.manager"))
            .row(&[Item::small(icons::LIST, "已安装", "plugin.installed")]),
        Group::new("开发").row(&[Item::small(icons::FILE, "开发文档", "plugin.docs")]),
    ]
}

fn settings() -> Vec<Group> {
    vec![
        Group::new("程序")
            .large(Item::large(icons::GEAR, "选项", "app.options"))
            .row(&[
                Item::small(icons::FOLDER, "缓存目录", "app.cache_dir"),
                Item::small(icons::TEXT_T, "字体", "app.fonts"),
            ]),
        Group::new("显示")
            .row(&[Item::small(icons::RULER, "坐标单位", "app.units")])
            .row(&[Item::small(icons::GRID_FOUR, "渲染质量", "app.quality")]),
    ]
}

fn help() -> Vec<Group> {
    vec![
        Group::new("帮助")
            .large(Item::large(icons::BOOK_OPEN, "文档", "help.docs"))
            .row(&[Item::small(icons::LIST, "快捷键", "help.shortcuts")]),
        Group::new("关于").row(&[Item::small(icons::GLOBE, "关于 RustAtlas", "help.about")]),
    ]
}

// ------------------------------------------------------------------ 左栏

pub fn left(ui: &mut Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, label) in ["图层", "浏览器"].iter().enumerate() {
            let galley =
                ui.painter()
                    .layout_no_wrap((*label).to_owned(), FontId::proportional(11.5), TEXT);
            let w = galley.size().x + 26.0;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
            let p = ui.painter();
            if i == state.left_tab {
                p.rect_filled(rect, 0.0, PANEL);
                p.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(rect.min.x + 4.0, rect.max.y - 2.0),
                        Vec2::new(rect.width() - 8.0, 2.0),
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
                if i == state.left_tab { TEXT } else { TEXT_WEAK },
            );
            if resp.clicked() {
                state.left_tab = i;
            }
        }
    });
    ui.add_space(6.0);

    if state.left_tab == 0 {
        layers_panel(ui, state);
    } else {
        browser_panel(ui, state);
    }
}

fn layers_panel(ui: &mut Ui, state: &mut AppState) {
    widgets::search_box(ui, "筛选图层", &mut state.layer_filter);
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.label(RichText::new("绘制顺序").size(10.0).color(TEXT_FAINT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let sel = state.selected_layer;
            let can = sel.is_some();
            if widgets::icon_tip(ui, icons::BOTTOM, "置底", can)
                && let Some(id) = sel
            {
                state.layer_to_bottom(id);
            }
            if widgets::icon_tip(ui, icons::TOP, "置顶", can)
                && let Some(id) = sel
            {
                state.layer_to_top(id);
            }
            if widgets::icon_tip(ui, icons::ARROW_DOWN, "下移一层", can)
                && let Some(id) = sel
            {
                state.move_layer(id, -1);
            }
            if widgets::icon_tip(ui, icons::ARROW_UP, "上移一层", can)
                && let Some(id) = sel
            {
                state.move_layer(id, 1);
            }
        });
    });
    ui.add_space(2.0);

    let filter = state.layer_filter.to_lowercase();
    let rows = state.project.layers.len();
    let group_name = state
        .project
        .groups
        .first()
        .map(|g| g.name.clone())
        .unwrap_or_else(|| "图层".to_owned());

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(ui.available_height() - 58.0)
        .show(ui, |ui| {
            group_row(ui, state, &group_name, rows);
            let ids: Vec<_> = state.layers_top_down();
            for id in ids {
                layer_row(ui, state, id, &filter);
            }
        });

    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.add_space(2.0);
        let open = &mut state.basemap_open;
        let names = ["无底图", "海洋", "影像"];
        let current = names[state.basemap.min(names.len() - 1)];
        widgets::section_header(ui, icons::GLOBE, "底图", open, None);
        if *open {
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                egui::ComboBox::from_id_salt("basemap")
                    .selected_text(current)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for (i, n) in names.iter().enumerate() {
                            ui.selectable_value(&mut state.basemap, i, *n);
                        }
                    });
            });
            // 瓦片和上面那张影像底图是两套来源，挂瓦片会把影像收起来（见 open_tiles）
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                if ui.small_button("瓦片目录…").clicked()
                    && let Some(dir) = rfd::FileDialog::new().pick_folder()
                {
                    state.open_tiles(dir);
                }
                match state.tiles.clone() {
                    Some(t) => {
                        let name = t
                            .dir
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| t.dir.display().to_string());
                        ui.label(RichText::new(name).size(9.5).color(TEXT_WEAK));
                        let mut z = t.z;
                        if ui
                            .add(
                                egui::DragValue::new(&mut z)
                                    .range(0..=22)
                                    .speed(0.2)
                                    .prefix("z="),
                            )
                            .changed()
                        {
                            state.set_tiles_zoom(z);
                        }
                        if ui.small_button("×").on_hover_text("去掉瓦片底图").clicked() {
                            state.tiles = None;
                        }
                    }
                    None => {
                        ui.label(RichText::new("未加载").size(9.5).color(TEXT_FAINT));
                    }
                }
            });
        }
    });
}

/// 图层右键菜单的动作。菜单里只记动作，真正执行放到菜单外 —— 菜单闭包里
/// 只能借用 `state` 的一部分，直接改状态会撞借用检查。
#[derive(Clone)]
enum CtxAct {
    Zoom,
    SoloOn,
    SoloOff,
    Table,
    Symbology,
    LabelNone,
    LabelField(String),
    Coverage,
    ExportCsv,
    Duplicate,
    Remove,
    Move(i32),
}

/// 在资源管理器里定位文件。
fn reveal_in_explorer(path: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

fn group_row(ui: &mut Ui, _state: &mut AppState, name: &str, count: usize) {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 0.0, HOVER);
    }
    p.text(
        egui::pos2(rect.min.x + 4.0, rect.center().y),
        Align2::LEFT_CENTER,
        icons::CARET_DOWN,
        icon_font(10.0),
        TEXT_WEAK,
    );
    p.text(
        egui::pos2(rect.min.x + 18.0, rect.center().y),
        Align2::LEFT_CENTER,
        icons::FOLDERS,
        icon_font(13.0),
        TEXT_WEAK,
    );
    p.text(
        egui::pos2(rect.min.x + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(11.5),
        TEXT,
    );
    p.text(
        egui::pos2(rect.max.x - 6.0, rect.center().y),
        Align2::RIGHT_CENTER,
        format!("{count}"),
        FontId::proportional(9.5),
        TEXT_FAINT,
    );
}

fn layer_row(ui: &mut Ui, state: &mut AppState, id: atlas_core::LayerId, filter: &str) {
    let Some(layer) = state.layer(id) else {
        return;
    };
    if !filter.is_empty() && !layer.name.to_lowercase().contains(filter) {
        return;
    }
    let name = layer.name.clone();
    let visible = layer.visible;
    let expanded = layer.expanded;
    let selected = state.selected_layer == Some(id);
    let kind = layer.kind;
    let items = layer.legend_items();
    let first_symbol = items.first().map(|i| i.symbol.fill);
    let count = layer.feature_count;

    let indent = 20.0;
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 23.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    {
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, 0.0, ACCENT_SOFT);
            p.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
                0.0,
                ACCENT,
            );
        } else if resp.hovered() {
            p.rect_filled(rect, 0.0, HOVER);
        }
        // 展开箭头
        p.text(
            egui::pos2(rect.min.x + indent, rect.center().y),
            Align2::CENTER_CENTER,
            if expanded {
                icons::CARET_DOWN
            } else {
                icons::CARET_RIGHT
            },
            icon_font(9.0),
            TEXT_FAINT,
        );
        // 显隐复选框
        let cb = Rect::from_center_size(
            egui::pos2(rect.min.x + indent + 18.0, rect.center().y),
            Vec2::splat(12.0),
        );
        p.rect(
            cb,
            2.0,
            if visible { ACCENT } else { Color32::WHITE },
            Stroke::new(1.0, if visible { ACCENT } else { BORDER }),
            egui::StrokeKind::Inside,
        );
        if visible {
            p.text(
                cb.center(),
                Align2::CENTER_CENTER,
                "✓",
                FontId::proportional(8.0),
                Color32::WHITE,
            );
        }
        // 几何类型图标
        p.text(
            egui::pos2(rect.min.x + indent + 32.0, rect.center().y),
            Align2::CENTER_CENTER,
            match kind {
                atlas_core::GeometryKind::Point => icons::CURSOR_CLICK,
                atlas_core::GeometryKind::Line => icons::WAVE_SINE,
                atlas_core::GeometryKind::Polygon => icons::SQUARE,
            },
            icon_font(11.0),
            TEXT_WEAK,
        );
        // 名称
        p.text(
            egui::pos2(rect.min.x + indent + 44.0, rect.center().y),
            Align2::LEFT_CENTER,
            &name,
            FontId::proportional(11.5),
            if visible { TEXT } else { TEXT_FAINT },
        );
        if let Some(c) = first_symbol {
            let sw = Rect::from_min_size(
                egui::pos2(rect.max.x - 22.0, rect.center().y - 5.0),
                Vec2::new(14.0, 10.0),
            );
            p.rect_filled(sw, 1.0, c32(c));
            p.rect_stroke(sw, 1.0, Stroke::new(0.8, BORDER), egui::StrokeKind::Inside);
        }
    }

    let clicked = resp.clicked();
    let double = resp.double_clicked();
    // 右键菜单：按 ArcGIS Pro 图层面板的习惯分组 —— 先视图，再数据，再组织。
    // 菜单里只放真能用的项，不做"看起来像 Pro"的空壳。
    let mut act: Option<CtxAct> = None;
    resp.context_menu(|ui| {
        ui.set_min_width(190.0);
        if ui.button("缩放至图层").clicked() {
            act = Some(CtxAct::Zoom);
            ui.close();
        }
        if ui.button("仅显示此图层").clicked() {
            act = Some(CtxAct::SoloOn);
            ui.close();
        }
        if ui.button("显示全部图层").clicked() {
            act = Some(CtxAct::SoloOff);
            ui.close();
        }
        ui.separator();

        if ui.button("属性表").clicked() {
            act = Some(CtxAct::Table);
            ui.close();
        }
        if ui.button("符号系统").clicked() {
            act = Some(CtxAct::Symbology);
            ui.close();
        }
        ui.menu_button("标注", |ui| {
            if ui.button("无").clicked() {
                act = Some(CtxAct::LabelNone);
                ui.close();
            }
            for f in &state
                .datasets
                .get(&id)
                .map(|d| d.fields.iter().map(|x| x.name.clone()).collect::<Vec<_>>())
                .unwrap_or_default()
            {
                if ui.button(f).clicked() {
                    act = Some(CtxAct::LabelField(f.clone()));
                    ui.close();
                }
            }
        });
        ui.separator();

        if ui
            .button("设为地图系列覆盖层")
            .on_hover_text("用这一层的每个要素出页")
            .clicked()
        {
            act = Some(CtxAct::Coverage);
            ui.close();
        }
        if ui.button("导出要素为 CSV…").clicked() {
            act = Some(CtxAct::ExportCsv);
            ui.close();
        }
        ui.separator();

        if ui.button("复制图层").clicked() {
            act = Some(CtxAct::Duplicate);
            ui.close();
        }
        if ui.button("移除图层").clicked() {
            act = Some(CtxAct::Remove);
            ui.close();
        }
        ui.separator();

        if ui.button("上移").clicked() {
            act = Some(CtxAct::Move(-1));
            ui.close();
        }
        if ui.button("下移").clicked() {
            act = Some(CtxAct::Move(1));
            ui.close();
        }
        if ui.button("置于顶层").clicked() {
            act = Some(CtxAct::Move(-999));
            ui.close();
        }
        if ui.button("置于底层").clicked() {
            act = Some(CtxAct::Move(999));
            ui.close();
        }
        ui.separator();

        let path = state
            .project
            .layers
            .iter()
            .find(|l| l.id == id)
            .and_then(|l| match &l.source {
                atlas_core::SourceRef::File(p) => Some(p.clone()),
                _ => None,
            });
        if let Some(p) = &path {
            if ui.button("在资源管理器中显示").clicked() {
                reveal_in_explorer(p);
                ui.close();
            }
            if ui.button("复制数据源路径").clicked() {
                ui.ctx().copy_text(p.clone());
                ui.close();
            }
        }
        ui.separator();
        ui.label(
            RichText::new(format!("{} · {} 个要素", kind.label(), count))
                .size(10.0)
                .color(TEXT_FAINT),
        );
    });

    match act {
        Some(CtxAct::Zoom) => state.zoom_to_layer(id),
        Some(CtxAct::SoloOn) => {
            for l in &mut state.project.layers {
                l.visible = l.id == id;
            }
        }
        Some(CtxAct::SoloOff) => {
            for l in &mut state.project.layers {
                l.visible = true;
            }
        }
        Some(CtxAct::Table) => {
            state.selected_layer = Some(id);
            state.show_table = true;
        }
        Some(CtxAct::Symbology) => state.selected_layer = Some(id),
        Some(CtxAct::LabelNone) => {
            if let Some(l) = state.project.layers.iter_mut().find(|l| l.id == id) {
                l.label_spans.clear();
            }
        }
        Some(CtxAct::LabelField(f)) => {
            if let Some(l) = state.project.layers.iter_mut().find(|l| l.id == id) {
                l.label_spans = vec![atlas_core::TextSpan::Expr(f)];
            }
        }
        Some(CtxAct::Coverage) => {
            state.selected_layer = Some(id);
            state.project.series.coverage = Some(id);
            state.project.series.enabled = true;
            for el in &mut state.project.elements {
                if let atlas_core::ElementKind::MapFrame(mf) = &mut el.kind
                    && mf.focus.is_none()
                {
                    mf.focus = Some(id);
                }
            }
            state.rebuild_pages();
            let n = state.page_total();
            state.push_log(format!("覆盖层已设为该图层：{n} 页"));
        }
        Some(CtxAct::ExportCsv) => {
            if let Some(ds) = state.datasets.get(&id).cloned()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!("{}.csv", ds.name))
                    .add_filter("CSV", &["csv"])
                    .save_file()
            {
                match export_table_csv(&ds, None, None, None, &path) {
                    Ok(n) => state.push_log(format!("已导出 {n} 行到 {}", path.display())),
                    Err(e) => state.push_log(e),
                }
            }
        }
        Some(CtxAct::Duplicate) => state.duplicate_layer(id),
        Some(CtxAct::Remove) => state.remove_layer(id),
        // +1 上移一层、-1 下移一层；非零之外的巨值当置顶/置底
        Some(CtxAct::Move(d)) if d.abs() > 100 => {
            if d < 0 {
                state.layer_to_top(id)
            } else {
                state.layer_to_bottom(id)
            }
        }
        Some(CtxAct::Move(d)) => {
            if d > 0 {
                state.move_layer(id, 1)
            } else {
                state.move_layer(id, -1)
            }
        }
        None => {}
    }

    if clicked {
        state.selected_layer = Some(id);
    }
    if double {
        state.zoom_to_layer(id);
    }

    // 展开的图例
    if expanded {
        for it in items.iter().take(8) {
            let (r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 16.0), Sense::hover());
            let p = ui.painter();
            let sw = Rect::from_min_size(
                egui::pos2(r.min.x + indent + 30.0, r.center().y - 4.5),
                Vec2::new(14.0, 9.0),
            );
            match it.kind {
                atlas_core::LegendKind::Point => {
                    p.circle_filled(sw.center(), 3.5, c32(it.symbol.fill));
                }
                atlas_core::LegendKind::Line => {
                    p.line_segment(
                        [
                            egui::pos2(sw.min.x, sw.center().y),
                            egui::pos2(sw.max.x, sw.center().y),
                        ],
                        Stroke::new(1.6, c32(it.symbol.stroke)),
                    );
                }
                atlas_core::LegendKind::Polygon => {
                    p.rect_filled(sw, 1.0, c32(it.symbol.fill));
                    p.rect_stroke(sw, 1.0, Stroke::new(0.6, BORDER), egui::StrokeKind::Inside);
                }
            }
            p.text(
                egui::pos2(r.min.x + indent + 50.0, r.center().y),
                Align2::LEFT_CENTER,
                &it.label,
                FontId::proportional(10.0),
                TEXT_WEAK,
            );
        }
        if items.len() > 8 {
            let (r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 14.0), Sense::hover());
            ui.painter().text(
                egui::pos2(r.min.x + indent + 50.0, r.center().y),
                Align2::LEFT_CENTER,
                format!("… 其余 {} 项", items.len() - 8),
                FontId::proportional(9.5),
                TEXT_FAINT,
            );
        }
    }
}

fn browser_panel(ui: &mut Ui, state: &mut AppState) {
    widgets::search_box(ui, "筛选文件", &mut state.tool_filter);
    ui.add_space(6.0);
    ui.label(RichText::new("示例数据").size(10.0).color(TEXT_FAINT));
    for name in [
        "assets/data/world_110m.json",
        "assets/icons/Phosphor.ttf",
        "samples/（M1 接入 SHP）",
    ] {
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 3.0, HOVER);
        }
        ui.painter().text(
            egui::pos2(rect.min.x + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            icons::FILE,
            icon_font(11.0),
            TEXT_FAINT,
        );
        ui.painter().text(
            egui::pos2(rect.min.x + 22.0, rect.center().y),
            Align2::LEFT_CENTER,
            widgets::ellipsize(name, 34),
            FontId::proportional(10.5),
            TEXT_WEAK,
        );
    }
}

// ------------------------------------------------------------------ 右栏

pub fn right(ui: &mut Ui, state: &mut AppState) {
    if state.doc().kind == DocKind::Layout {
        series_panel(ui, state);
        ui.separator();
        element_properties(ui, state);
        ui.separator();
    }

    // 选中图层时先把符号摆出来：颜色/线宽/虚线是"调到像样"最常动的东西，
    // 藏在二级菜单里没人找得到。
    layer_style_panel(ui, state);
    feature_attrs_panel(ui, state);
    ui.separator();

    ui.horizontal(|ui| {
        ui.label(RichText::new("工具").size(11.5).color(TEXT_WEAK));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let _ = ui.small_button("×");
        });
    });
    ui.add_space(4.0);
    widgets::search_box(ui, "查找工具", &mut state.tool_filter);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(4.0);
            widgets::section_header(
                ui,
                icons::BOOK,
                "地图册",
                &mut state.atlas_open,
                Some(ATLAS_TOOLS.len()),
            );
            if state.atlas_open {
                for tool in ATLAS_TOOLS {
                    let item = tool_item(tool, true);
                    if widgets::tool_row(ui, icons::BOOK, item.0, item.1, item.2) {
                        // 和 Ribbon 同一套命令：功能早就做完了，不该再记一条"M0 占位"。
                        state.pending_command = Some(tool.id);
                    }
                }
            }

            widgets::section_header(
                ui,
                icons::TOOLBOX,
                "插件",
                &mut state.plugin_open,
                Some(PLUGINS.len()),
            );
            if state.plugin_open {
                for p in PLUGINS {
                    let (rect, resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                    let pnt = ui.painter();
                    if resp.hovered() {
                        pnt.rect_filled(rect, 3.0, HOVER);
                    }
                    pnt.text(
                        egui::pos2(rect.min.x + 20.0, rect.center().y),
                        Align2::CENTER_CENTER,
                        icons::STACK,
                        icon_font(15.0),
                        TEXT_FAINT,
                    );
                    pnt.text(
                        egui::pos2(rect.min.x + 34.0, rect.min.y + 6.0),
                        Align2::LEFT_TOP,
                        format!("{} ({})", p.name, p.tool_count),
                        FontId::proportional(11.5),
                        TEXT,
                    );
                    pnt.text(
                        egui::pos2(rect.min.x + 34.0, rect.min.y + 22.0),
                        Align2::LEFT_TOP,
                        format!(
                            "v{} · {}",
                            p.version,
                            if p.enabled { "已启用" } else { "未启用" }
                        ),
                        FontId::proportional(10.0),
                        TEXT_FAINT,
                    );
                }
            }

            let geo_count = GEO_TOOLS.len();
            widgets::section_header(
                ui,
                icons::WRENCH,
                "分析工具",
                &mut state.geo_open,
                Some(geo_count),
            );
            if state.geo_open {
                let mut last_group: Option<ToolGroup> = None;
                for tool in GEO_TOOLS {
                    if last_group != Some(tool.group) {
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(format!("  {}", tool.group.label()))
                                .size(9.5)
                                .color(TEXT_FAINT),
                        );
                        last_group = Some(tool.group);
                    }
                    let (title, desc, _) = tool_item(tool, false);
                    widgets::tool_row(ui, icon_for(tool.group), title, desc, false);
                }
            }
            ui.add_space(10.0);
        });
}

fn tool_item(t: &ToolMeta, enabled: bool) -> (&'static str, &'static str, bool) {
    (t.name, t.desc, enabled && t.id == "atlas.wizard")
}

fn icon_for(g: ToolGroup) -> &'static str {
    match g {
        ToolGroup::Atlas => icons::BOOK,
        ToolGroup::Plugin => icons::STACK,
        ToolGroup::Cartography => icons::PALETTE,
        ToolGroup::Conversion => icons::ARROWS_LEFT_RIGHT,
        ToolGroup::DataManagement => icons::DATABASE,
    }
}

pub fn open_layout(state: &mut AppState) {
    let n = state
        .tabs
        .iter()
        .filter(|t| t.kind == DocKind::Layout)
        .count();
    state.tabs.push(crate::state::DocTab {
        kind: DocKind::Layout,
        title: format!("布局 {}", n + 1),
        dirty: true,
        extent: crate::state::world_extent(),
        show_graticule: false,
    });
    state.active_tab = state.tabs.len() - 1;

    if state.project.elements.is_empty() {
        state.project.elements = default_layout_elements();
        // 地图框锁定当前选中的图层：新建布局是为了出这一层，而不是全世界。
        if let Some(id) = state.selected_layer
            && let Some(el) = state.project.elements.first_mut()
            && let atlas_core::ElementKind::MapFrame(mf) = &mut el.kind
        {
            mf.focus = Some(id);
        }
    }
    state.layout.selected = state.project.elements.first().map(|e| e.id);
    // 有选中图层时直接进入"一要素一页"模式，地图框改为围要素展开。
    state.ensure_series();
    // 系列启用后，新建的布局一律让地图框跟着页面要素走；否则会退回整层范围，
    // 8 页长得一模一样。
    if state.project.series.enabled
        && let Some(el) = state.project.elements.first_mut()
        && let atlas_core::ElementKind::MapFrame(mf) = &mut el.kind
    {
        mf.fit = atlas_core::MapFit::FeatureExtent { margin_pct: 0.04 };
    }
    state.push_log("已新建布局：A4 纵向，含地图框 / 标题 / 图例 / 比例尺 / 指北针");
}

/// 新建布局时的默认版面。数字都是 mm，基于 A4 纵向与 12 mm 页边距。
fn default_layout_elements() -> Vec<atlas_core::Element> {
    use atlas_core::{
        Element, ElementKind, LegendElement, MapFit, MapFrame, RectMm, Rgba, TextAlign,
        TextElement, TextSpan,
    };

    const INK: Rgba = Rgba::rgb(0x1F, 0x23, 0x28);
    let left = 12.0;
    let width = 186.0;

    fn text_element(
        id: atlas_core::ElementId,
        name: &str,
        rect: RectMm,
        size: f32,
        align: TextAlign,
        body: &[(&str, bool)],
    ) -> Element {
        Element {
            id,
            name: name.to_string(),
            rect,
            visible: true,
            locked: false,
            z: id as i32,
            kind: ElementKind::Text(TextElement {
                spans: body
                    .iter()
                    .map(|(t, is_expr)| {
                        if *is_expr {
                            TextSpan::Expr((*t).to_string())
                        } else {
                            TextSpan::Literal((*t).to_string())
                        }
                    })
                    .collect(),
                font_size_pt: size,
                bold: true,
                color: INK,
                align,
            }),
            overview_layers: None,
        }
    }

    vec![
        Element {
            id: 1,
            name: "地图框".to_string(),
            rect: RectMm::new(left, 32.0, width, 172.0),
            visible: true,
            locked: false,
            z: 0,
            kind: ElementKind::MapFrame(MapFrame {
                fit: MapFit::WholeCoverage { margin_pct: 0.02 },
                border: true,
                grid: false,
                context_layers: true,
                focus: None,
            }),
            overview_layers: None,
        },
        text_element(
            2,
            "标题",
            RectMm::new(left, 12.0, width, 14.0),
            18.0,
            TextAlign::Center,
            &[("@atlas_name", true)],
        ),
        Element {
            id: 3,
            name: "图例".to_string(),
            rect: RectMm::new(left + 3.0, 208.0, 64.0, 56.0),
            visible: true,
            locked: false,
            z: 2,
            kind: ElementKind::Legend(LegendElement {
                title: Some("图例".to_string()),
                font_size_pt: 8.0,
                columns: 1,
                symbol_scale: 1.0,
            }),
            overview_layers: None,
        },
        Element {
            id: 4,
            name: "比例尺".to_string(),
            rect: RectMm::new(left + 3.0, 268.0, 64.0, 8.0),
            visible: true,
            locked: false,
            z: 3,
            kind: ElementKind::ScaleBar,
            overview_layers: None,
        },
        Element {
            id: 5,
            name: "指北针".to_string(),
            rect: RectMm::new(180.0, 34.0, 14.0, 14.0),
            visible: true,
            locked: false,
            z: 4,
            kind: ElementKind::NorthArrow,
            overview_layers: None,
        },
        // 右下角与地图框右边缘齐平，和图例同一行高起，下方给页脚留出余地
        Element {
            id: 7,
            name: "定位指示器".to_string(),
            rect: RectMm::new(134.0, 208.0, 64.0, 56.0),
            visible: true,
            locked: false,
            z: 5,
            kind: ElementKind::Overview,
            overview_layers: None,
        },
        text_element(
            6,
            "页脚",
            RectMm::new(left, 277.0, width, 8.0),
            8.0,
            TextAlign::Center,
            &[
                ("第 ", false),
                ("@page_number", true),
                (" / ", false),
                ("@page_count", true),
                (" 页", false),
            ],
        ),
    ]
}

/// 选中图层的符号编辑。
///
/// 单符号改整体；分类/分级逐项改色 —— "改的是哪一类"这个问题，
/// 用一张带色块的清单回答，比换成对话框更直接。
/// 选中要素的属性。
///
/// 用途是核对"我点中的这块地是什么"——高后果区图上点一个面，能直接看到
/// 名称、人口、类型这些字段，不用回头去开属性表。
fn feature_attrs_panel(ui: &mut Ui, state: &AppState) {
    let Some((layer, attrs)) = state.selected_feature_attrs() else {
        return;
    };
    let total = state.selection_count();
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("要素属性").size(10.5).color(TEXT_WEAK));
        ui.label(RichText::new(layer).size(9.0).color(TEXT_FAINT));
    });
    // 换行单独说：右栏只有两百来像素，三样东西挤一行会顶出边框
    if total > 1 {
        ui.label(
            RichText::new(format!("共 {total} 个选中，显示第 1 个"))
                .size(9.0)
                .color(TEXT_FAINT),
        );
    }
    // 包一层淡框：字段少的时候（只有一个字段的点图层很常见），
    // 不画框就跟上面样式面板的分不清，看着像没渲染出表格。
    egui::Frame::group(ui.style())
        .inner_margin(6.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("feature_attrs", layer))
                .max_height(172.0)
                .show(ui, |ui| {
                    egui::Grid::new("feature_attrs_grid")
                        .num_columns(2)
                        .spacing([8.0, 2.0])
                        .show(ui, |ui| {
                            for (k, v) in &attrs {
                                ui.label(RichText::new(k).size(9.0).color(TEXT_FAINT));
                                // 空值画个占位：留白会让人以为是渲染漏了
                                let shown = if v.trim().is_empty() {
                                    "（空）"
                                } else {
                                    v.as_str()
                                };
                                ui.label(RichText::new(shown).size(9.5).color(TEXT));
                                ui.end_row();
                            }
                        });
                });
        });
}

/// 底部的属性表：列出当前选中图层的全部要素。
///
/// 它回答的是"这一层到底有什么"——地图上只能看到画出来的那部分，
/// 出图前想核对要素数和字段值，还是得有一张表。
pub fn attribute_table(ui: &mut Ui, state: &mut AppState) {
    let Some(id) = state.selected_layer else {
        ui.label(
            RichText::new("先在左栏选一个图层")
                .size(9.5)
                .color(TEXT_FAINT),
        );
        return;
    };
    let Some(ds) = state.datasets.get(&id).cloned() else {
        ui.label(
            RichText::new("这个图层还没有加载数据")
                .size(9.5)
                .color(TEXT_FAINT),
        );
        return;
    };

    ui.horizontal(|ui| {
        ui.label(RichText::new("属性表").size(10.5).color(TEXT_WEAK));
        ui.label(
            RichText::new(format!("{} · {} 个要素", ds.name, ds.features.len()))
                .size(9.0)
                .color(TEXT_FAINT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("关闭").clicked() {
                state.show_table = false;
            }
        });
    });

    // 筛选：复用页面查询那套表达式，学一次两处都能用
    //
    // 换图层时把上一层的筛选清掉：条件里写的是别的图层的字段名，留着只会让表格
    // 整片空白，用户还得自己发现并手动删。这里是惰性失效 —— `selected_layer`
    // 有近十处赋值点，逐个加重置必然漏，只认"当前是哪个图层写的"最可靠。
    if state.table_filter_layer != Some(id) {
        if !state.table_filter.trim().is_empty() {
            state.push_log("换图层，已清空上一层的筛选条件");
        }
        state.table_filter.clear();
        state.table_filter_layer = Some(id);
    }
    let mut filter_err: Option<String> = None;
    let mut filter_expr: Option<atlas_core::expr::Expr> = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new("筛选").size(9.5).color(TEXT_FAINT));
        ui.add(
            egui::TextEdit::singleline(&mut state.table_filter)
                .hint_text("如 人口 > 100")
                .desired_width(200.0)
                .font(egui::TextStyle::Small),
        );
        if !state.table_filter.trim().is_empty() {
            match atlas_core::expr::parse(&state.table_filter) {
                Ok(e) => {
                    // 字段不存在必须报出来。`eval` 对无意义的条件返回 false，
                    // 表格会整片空白，用户只会以为"数据没加载"。
                    // 切换图层后最容易踩：筛选条件还留着上一层的字段名。
                    let missing = e.missing_fields(&ds);
                    if missing.is_empty() {
                        filter_expr = Some(e);
                    } else {
                        filter_err = Some(format!("本图层没有字段：{}", missing.join("、")));
                    }
                }
                Err(e) => filter_err = Some(e),
            }
        }
        if let Some(f) = &filter_expr {
            let hit = (0..ds.features.len()).filter(|&i| f.eval(&ds, i)).count();
            let total = ds.features.len();
            ui.label(
                RichText::new(format!("命中 {hit} / {total}"))
                    .size(9.0)
                    .color(if hit == 0 { TEXT_FAINT } else { TEXT_WEAK }),
            );
            if hit == 0 {
                ui.label(
                    RichText::new("没有要素满足条件")
                        .size(9.0)
                        .color(to_color32(atlas_core::Rgba::rgb(0xC0, 0x39, 0x2B))),
                );
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let sel_n = state.selection.get(&id).map_or(0, |s| s.len());
            let mut only_sel = state.csv_only_selection;
            // 没选中就别给勾选框，省得用户以为勾了会导出空表
            if sel_n > 0 {
                ui.checkbox(
                    &mut only_sel,
                    RichText::new(format!("只导选中 {sel_n}")).size(9.0),
                )
                .on_hover_text("只导出地图/表里选中的那些行");
                state.csv_only_selection = only_sel;
            } else if state.csv_only_selection {
                state.csv_only_selection = false;
            }
            if ui
                .small_button("导出 CSV")
                .on_hover_text("导出当前看到的内容（含筛选与排序）")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!("{}.csv", ds.name))
                    .add_filter("CSV", &["csv"])
                    .save_file()
            {
                // 这一行在 `let sort = ...` 之前，没法复用那个绑定
                let cur_sort = match state.table_sort {
                    Some((lid, col, desc)) if lid == id => Some((col, desc)),
                    _ => None,
                };
                let keep: Option<Vec<usize>> = if state.csv_only_selection {
                    state
                        .selection
                        .get(&id)
                        .map(|s| s.iter().copied().collect::<Vec<_>>())
                } else {
                    None
                };
                match export_table_csv(&ds, cur_sort, filter_expr.as_ref(), keep.as_deref(), &path)
                {
                    Ok(n) => state.push_log(format!("已导出 {n} 行到 {}", path.display())),
                    Err(e) => state.push_log(e),
                }
            }
        });
    });
    if let Some(e) = &filter_err {
        ui.label(
            RichText::new(e.clone())
                .size(9.0)
                .color(to_color32(atlas_core::Rgba::rgb(0xC0, 0x39, 0x2B))),
        );
    }

    let row_h = 17.0;
    // 列宽按内容算。
    //
    // 早先是"总宽 / 列数"平均分，长值（`XY-PT-GHG-01-起点…` 这类编码）就
    // 直接压到相邻列上 —— 两列的字符叠在一起，看着就是乱码。
    // 现在：量一下表头和前若干行的实际文字宽度，夹在 [56, 220]；
    // 仍然放不下的，画的时候按格 clip，绝不出格。
    let col_w = column_widths(ui, &ds);
    let total_w = col_w.iter().sum::<f32>().max(ui.available_width());
    let col_x: Vec<f32> = {
        let mut acc = 0.0;
        let mut v = Vec::with_capacity(col_w.len());
        for w in &col_w {
            v.push(acc);
            acc += *w;
        }
        v
    };
    let cell_rect = |left: f32, y: f32, col: usize| {
        egui::Rect::from_min_size(
            egui::pos2(left + col_x[col], y),
            egui::vec2(col_w[col], row_h),
        )
    };
    let head_ink = to_color32(atlas_core::Rgba::rgb(0x5A, 0x64, 0x70));
    let body_ink = to_color32(atlas_core::Rgba::rgb(0x2E, 0x33, 0x39));
    let faint_ink = to_color32(atlas_core::Rgba::rgb(0x8A, 0x93, 0x9C));

    // 表头固定在外层：行区要滚，表头跟着滚就没法看列名了。
    // 每列单独可点：点一下按该列排，再点切升降序。
    let sort = match state.table_sort {
        Some((lid, col, desc)) if lid == id => Some((col, desc)),
        _ => None,
    };
    let (head, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), row_h),
        egui::Sense::hover(),
    );
    {
        let p = ui.painter();
        p.rect_filled(head, 0, to_color32(atlas_core::Rgba::rgb(0xEC, 0xEA, 0xE5)));
    }
    // 外层 Some = 本帧点过表头；内层 None = 取消排序（点「序号」列）
    let mut sort_after: Option<Option<(atlas_core::LayerId, usize, bool)>> = None;
    for (col, name) in std::iter::once("序号")
        .chain(ds.fields.iter().map(|f| f.name.as_str()))
        .enumerate()
    {
        let cell = cell_rect(head.left(), head.top(), col);
        let resp = ui.interact(
            cell,
            ui.scope_id().with(("th", id, col)),
            egui::Sense::click(),
        );
        let arrow = match sort {
            Some((c, desc)) if c == col => {
                if desc {
                    " ▼"
                } else {
                    " ▲"
                }
            }
            _ => "",
        };
        ui.painter().with_clip_rect(cell).text(
            egui::pos2(cell.left() + 4.0, cell.center().y),
            egui::Align2::LEFT_CENTER,
            format!("{name}{arrow}"),
            egui::FontId::proportional(9.5),
            head_ink,
        );
        if resp.clicked() {
            sort_after = Some(next_sort(sort, col).map(|(c, desc)| (id, c, desc)));
        }
    }
    if let Some(ns) = sort_after {
        state.table_sort = ns;
    }

    let selected = state.selection_of(id);
    let mut click: Option<(usize, bool)> = None;
    // 显示顺序与数据顺序分开：序号列要显示元素在数据里的原始位置，
    // 选中集也按原始下标存。只有"第几行显示谁"由 order 决定。
    let order = table_order(&ds, sort, filter_expr.as_ref());
    let shown = order.len();
    egui::ScrollArea::both()
        .id_salt(("attr_rows", id))
        .auto_shrink([false, false])
        .show_rows(ui, row_h, shown, |ui, range| {
            // `show_rows` 只给可见的那几十行，不必再判断可见性 ——
            // 之前套了一层 `is_rect_visible`，在嵌套滚动里它算不准，
            // 结果是整行被跳过、表格一片空白。
            for row in range {
                let i = order[row];
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(total_w, row_h), egui::Sense::click());
                let p = ui.painter();
                if selected.contains(&i) {
                    p.rect_filled(rect, 0, to_color32(atlas_core::Rgba::rgb(0xCB, 0xDD, 0xEE)));
                } else if i % 2 == 1 {
                    p.rect_filled(rect, 0, to_color32(atlas_core::Rgba::rgb(0xF7, 0xF6, 0xF3)));
                }
                p.with_clip_rect(cell_rect(rect.left(), rect.top(), 0))
                    .text(
                        egui::pos2(rect.left() + 4.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        (i + 1).to_string(),
                        egui::FontId::proportional(9.5),
                        faint_ink,
                    );
                let f = &ds.features[i];
                for k in 0..ds.fields.len() {
                    let v = f.attrs.get(k).map(|a| a.as_str()).unwrap_or_default();
                    let cell = cell_rect(rect.left(), rect.top(), k + 1);
                    p.with_clip_rect(cell.shrink2(egui::vec2(2.0, 0.0))).text(
                        egui::pos2(cell.left() + 4.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        v,
                        egui::FontId::proportional(9.5),
                        body_ink,
                    );
                }
                if resp.clicked() {
                    let add = ui.input(|inp| inp.modifiers.shift);
                    click = Some((i, add));
                }
            }
        });
    // 借用结束后再改 state：闭包里的 ui 还借着 state
    if let Some((i, add)) = click {
        state.select_feature(id, i, add);
    }
}

/// 量出每列该有多宽：表头和前若干行的实际文字宽度，夹在 [56, 220]。
///
/// 只采样前 60 行：大表逐行量太慢，而且这一列最长的值几乎总在靠前的位置。
fn column_widths(ui: &egui::Ui, ds: &atlas_core::vector::VectorLayer) -> Vec<f32> {
    const MIN: f32 = 56.0;
    const MAX: f32 = 220.0;
    const PAD: f32 = 14.0;
    const SAMPLE: usize = 60;
    let font = egui::FontId::proportional(9.5);
    // `Painter::layout_no_wrap` 拿到的 Fonts 是可变的，不用自己去借 `ui.fonts`
    let widths = |text: &str| -> f32 {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::BLACK)
            .size()
            .x
            + PAD
    };
    let mut out = Vec::with_capacity(ds.fields.len() + 1);
    out.push(widths("序号").clamp(MIN, MAX));
    for (k, field) in ds.fields.iter().enumerate() {
        let mut w = widths(&field.name);
        for f in ds.features.iter().take(SAMPLE) {
            if let Some(v) = f.attrs.get(k) {
                w = w.max(widths(&v.as_str()));
            }
        }
        out.push(w.clamp(MIN, MAX));
    }
    out
}

/// 点表头之后的新排序。
///
/// 序号列（col == 0）不参与排序：table_order 会直接忽略它，存下去只会让
/// 表头亮着箭头而表格毫无变化，再点一下还切换一次升降序 —— 看着像坏了。
/// 点它就等于取消排序。
fn next_sort(cur: Option<(usize, bool)>, col: usize) -> Option<(usize, bool)> {
    if col == 0 {
        return None;
    }
    match cur {
        Some((c, desc)) if c == col => Some((col, !desc)),
        _ => Some((col, false)),
    }
}

/// 属性表的显示顺序。
///
/// 序号列（`col == 0`）不参与排序 —— 按它排等于还原原始顺序，那本来就该是
/// "取消排序"的行为，不必为它专门写一条比较规则。
fn table_order(
    ds: &atlas_core::vector::VectorLayer,
    sort: Option<(usize, bool)>,
    filter: Option<&atlas_core::expr::Expr>,
) -> Vec<usize> {
    let n = ds.features.len();
    // 先过滤再排序：反过来只是多算了被滤掉那几行的比较
    let mut order: Vec<usize> = (0..n)
        .filter(|&i| filter.is_none_or(|f| f.eval(ds, i)))
        .collect();
    let Some((col, desc)) = sort else {
        return order;
    };
    if col == 0 || col > ds.fields.len() {
        return order;
    }
    let field = col - 1;
    order.sort_by(|&a, &b| {
        let va = ds.features[a].attrs.get(field);
        let vb = ds.features[b].attrs.get(field);
        let ord = match (va.and_then(|v| v.as_f64()), vb.and_then(|v| v.as_f64())) {
            // 两边都能当数字就按数值排：''10'' 不该排在 ''9'' 前面
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
            // 否则按显示文本排
            _ => va
                .map(|v| v.as_str())
                .unwrap_or_default()
                .cmp(&vb.map(|v| v.as_str()).unwrap_or_default()),
        };
        if desc { ord.reverse() } else { ord }
    });
    order
}

/// 把属性表**当前看到的样子**写成 CSV。
///
/// 顺序与筛选都跟着表走：屏幕上筛掉了哪些、按哪列排的，导出来就是那个子集和
/// 那个顺序。另起一套「导出全部」只会让人对不上号 —— 表里明明只剩 4 行。
///
/// 第一列是原始序号（和表里一样），导出去还能对回地图上的要素。
pub fn export_table_csv(
    ds: &atlas_core::vector::VectorLayer,
    sort: Option<(usize, bool)>,
    filter: Option<&atlas_core::expr::Expr>,
    // 只要这些行（按原始下标）；None = 全部可见行
    keep: Option<&[usize]>,
    path: &std::path::Path,
) -> Result<usize, String> {
    let mut order = table_order(ds, sort, filter);
    if let Some(k) = keep {
        order.retain(|i| k.contains(i));
    }
    // BOM：Excel 打开 UTF-8 无 BOM 的 CSV 会把中文当 GBK 读成乱码
    let mut out = String::from("\u{feff}序号");
    for f in &ds.fields {
        out.push(',');
        out.push_str(&csv_cell(&f.name));
    }
    out.push_str("\r\n");
    for &i in &order {
        out.push_str(&(i + 1).to_string());
        for v in &ds.features[i].attrs {
            out.push(',');
            out.push_str(&csv_cell(&v.as_str()));
        }
        out.push_str("\r\n");
    }
    std::fs::write(path, out).map_err(|e| format!("写入 {} 失败：{e}", path.display()))?;
    Ok(order.len())
}

/// 含逗号、引号、换行的值要用双引号包起来，内部引号翻倍。
fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn layer_style_panel(ui: &mut Ui, state: &mut AppState) {
    let Some(id) = state.selected_layer else {
        return;
    };
    let Some(pos) = state.project.layers.iter().position(|l| l.id == id) else {
        return;
    };

    // 名称就地可改：ArcGIS 里改名是在属性面板/内容列表里直接敲，这里给一样的入口
    ui.horizontal(|ui| {
        ui.label(RichText::new("名称").size(9.5).color(TEXT_FAINT));
        ui.add(
            egui::TextEdit::singleline(&mut state.project.layers[pos].name)
                .desired_width(150.0)
                .font(egui::TextStyle::Small),
        );
    });
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("样式 · {}", state.project.layers[pos].name))
                .size(10.5)
                .color(TEXT_WEAK),
        );
    });

    let is_line = state.project.layers[pos].kind == atlas_core::GeometryKind::Line;
    let is_point = state.project.layers[pos].kind == atlas_core::GeometryKind::Point;

    // 分类/分级：列出每个条目改色。借用只在这个块里活着，
    // 下面读 datasets（标注字段）时才不会打架。
    let mut is_single = false;
    {
        let layer = &mut state.project.layers[pos];
        match &mut layer.symbology {
            atlas_core::Symbology::Single(_) => is_single = true,
            atlas_core::Symbology::Categorized { classes, .. } => {
                ui.label(RichText::new("按类别着色").size(9.5).color(TEXT_FAINT));
                egui::ScrollArea::vertical()
                    // 必须给 id：同一栏里还有工具面板的滚动区，
                    // 不给就会撞成 "Second use of ScrollAreaId"。
                    .id_salt(("style_classes", id))
                    .max_height(176.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for c in classes.iter_mut() {
                            ui.horizontal(|ui| {
                                let mut col = to_color32(c.symbol.fill);
                                if ui.color_edit_button_srgba(&mut col).changed() {
                                    c.symbol.fill = to_rgba(col);
                                    c.symbol.stroke = to_rgba(col).with_alpha(200);
                                }
                                ui.label(RichText::new(&c.label).size(9.5));
                            });
                        }
                    });
            }
            atlas_core::Symbology::Graduated { breaks, colors, .. } => {
                ui.label(RichText::new("按数值分级").size(9.5).color(TEXT_FAINT));
                egui::ScrollArea::vertical()
                    .id_salt(("style_grad", id))
                    .max_height(140.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, col) in colors.iter_mut().enumerate() {
                            let lo = breaks.get(i).copied().unwrap_or(0.0);
                            let hi = breaks.get(i + 1).copied();
                            ui.horizontal(|ui| {
                                let mut c = to_color32(*col);
                                if ui.color_edit_button_srgba(&mut c).changed() {
                                    *col = to_rgba(c);
                                }
                                ui.label(
                                    RichText::new(match hi {
                                        Some(h) => format!("{lo:.0} – {h:.0}"),
                                        None => format!("{lo:.0} 以上"),
                                    })
                                    .size(9.5),
                                );
                            });
                        }
                    });
            }
        }
    }

    if !is_single {
        palette_picker(ui, state, pos);
        // 分类着色的点图层同样要能挂标注 —— 这恰恰是最常见的组合。
        label_field_picker(ui, state, id, pos, state.project.layers[pos].kind);
        return;
    }

    let layer = &mut state.project.layers[pos];
    let atlas_core::Symbology::Single(sym) = &mut layer.symbology else {
        return;
    };

    // 和分类/分级分支共用同一对转换，别再各写一遍
    let mut fill = to_color32(sym.fill);
    let mut stroke = to_color32(sym.stroke);

    ui.horizontal(|ui| {
        ui.label(RichText::new("填充").size(9.5).color(TEXT_FAINT));
        if ui.color_edit_button_srgba(&mut fill).changed() {
            sym.fill = to_rgba(fill);
        }
        ui.label(RichText::new("描边").size(9.5).color(TEXT_FAINT));
        if ui.color_edit_button_srgba(&mut stroke).changed() {
            sym.stroke = to_rgba(stroke);
        }
    });

    ui.horizontal(|ui| {
        if is_point {
            ui.label(RichText::new("半径").size(9.5).color(TEXT_FAINT));
            ui.add(
                egui::DragValue::new(&mut sym.radius)
                    .speed(0.2)
                    .range(0.5..=24.0),
            );
        } else {
            ui.label(RichText::new("线宽").size(9.5).color(TEXT_FAINT));
            ui.add(
                egui::DragValue::new(&mut sym.width)
                    .speed(0.1)
                    .range(0.2..=12.0),
            );
        }
        if is_point {
            ui.horizontal(|ui| {
                ui.label(RichText::new("图标").size(9.5).color(TEXT_FAINT));
                match &sym.icon {
                    Some(p) => {
                        let name = std::path::Path::new(p)
                            .file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_else(|| p.clone());
                        ui.label(RichText::new(name).size(9.0).color(TEXT_FAINT));
                        if ui.small_button("清除").clicked() {
                            sym.icon = None;
                        }
                    }
                    None => {
                        if ui.small_button("选择图片…").clicked()
                            && let Some(p) = rfd::FileDialog::new()
                                .add_filter("图片", &["png", "jpg", "jpeg", "bmp"])
                                .pick_file()
                        {
                            sym.icon = Some(p.display().to_string());
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("形状").size(9.5).color(TEXT_FAINT));
                egui::ComboBox::from_id_salt(("point_shape", id))
                    .selected_text(sym.shape.label())
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        for sh in [
                            atlas_core::PointShape::Circle,
                            atlas_core::PointShape::Square,
                            atlas_core::PointShape::Triangle,
                            atlas_core::PointShape::Diamond,
                            atlas_core::PointShape::Warning,
                            atlas_core::PointShape::Cross,
                            atlas_core::PointShape::House,
                            atlas_core::PointShape::Camera,
                            atlas_core::PointShape::Flag,
                        ] {
                            ui.selectable_value(&mut sym.shape, sh, sh.label());
                        }
                    });
            });
        }
        if is_line || !is_point {
            let mut dashed = sym.dash.is_some();
            if ui
                .checkbox(&mut dashed, RichText::new("虚线").size(9.5))
                .changed()
            {
                sym.dash = if dashed { Some([10.0, 5.0]) } else { None };
            }
            if let Some(d) = &mut sym.dash {
                ui.add(
                    egui::DragValue::new(&mut d[0])
                        .speed(0.5)
                        .range(1.0..=60.0)
                        .prefix("实"),
                );
                ui.add(
                    egui::DragValue::new(&mut d[1])
                        .speed(0.5)
                        .range(1.0..=60.0)
                        .prefix("空"),
                );
            }
        }
    });

    label_field_picker(ui, state, id, pos, state.project.layers[pos].kind);
    hatch_picker(ui, state, pos);
}

/// 面填充图案选择：实心 / 斜线 / 交叉线。
///
/// 高后果区、缓冲区这类"范围"在制图规范里普遍用线条图案：实心色块会把底图
/// 整块盖死，而没有填充又看不出范围。
///
/// 分类着色的图层也能用 —— 图案写到每个类的符号上，颜色仍各用各的。
fn hatch_picker(ui: &mut Ui, state: &mut AppState, pos: usize) {
    let layer = &mut state.project.layers[pos];
    if layer.kind != atlas_core::GeometryKind::Polygon {
        return;
    }
    let layer_id = layer.id;
    // 以第一个符号的图案作为"当前值"：分类图层里各类图案本就该一致
    let cur = match &layer.symbology {
        atlas_core::Symbology::Single(s) => s.hatch,
        atlas_core::Symbology::Categorized { classes, .. } => {
            classes.first().and_then(|c| c.symbol.hatch)
        }
        // 分级着色只存颜色，没有符号可挂图案
        atlas_core::Symbology::Graduated { .. } => return,
    };

    let label = match cur {
        None => "实心",
        Some(h) if h.cross => "交叉线",
        Some(_) => "斜线",
    };
    let mut set: Option<Option<atlas_core::Hatch>> = None;
    let mut spacing = cur.map(|h| h.spacing_mm);
    ui.horizontal(|ui| {
        ui.label(RichText::new("填充").size(9.5).color(TEXT_FAINT));
        // id 带上图层：切换图层时下拉不能跟着上一个图层展开
        egui::ComboBox::from_id_salt(("hatch_kind", layer_id))
            .selected_text(label)
            .width(72.0)
            .show_ui(ui, |ui| {
                for (text, val) in [
                    ("实心", None),
                    ("斜线", Some(atlas_core::Hatch::default())),
                    (
                        "交叉线",
                        Some(atlas_core::Hatch {
                            cross: true,
                            ..Default::default()
                        }),
                    ),
                ] {
                    if ui.selectable_label(label == text, text).clicked() {
                        set = Some(val);
                    }
                }
            });
        if let Some(sp) = &mut spacing {
            ui.label(RichText::new("间距").size(9.5).color(TEXT_FAINT));
            if ui
                .add(
                    egui::DragValue::new(sp)
                        .speed(0.1)
                        .range(0.4..=10.0)
                        .suffix(" mm"),
                )
                .changed()
                && let Some(h) = cur
            {
                set = Some(Some(atlas_core::Hatch {
                    spacing_mm: *sp,
                    ..h
                }));
            }
        }
    });

    if let Some(val) = set {
        let layer = &mut state.project.layers[pos];
        match &mut layer.symbology {
            atlas_core::Symbology::Single(s) => s.hatch = val,
            atlas_core::Symbology::Categorized { classes, .. } => {
                for c in classes {
                    c.symbol.hatch = val;
                }
            }
            atlas_core::Symbology::Graduated { .. } => {}
        }
    }
}

/// 配色预设：整体换掉当前的分类/分级配色。
///
/// 逐档手调在档数一多就不现实，手调出来的相邻档也常常明度太近、打印分不清。
fn palette_picker(ui: &mut Ui, state: &mut AppState, pos: usize) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("色板").size(9.5).color(TEXT_FAINT));
        for p in atlas_core::palette::PALETTES {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 11.0), egui::Sense::click());
            let painter = ui.painter();
            let n = p.colors.len().max(1) as f32;
            for (i, c) in p.colors.iter().enumerate() {
                let x0 = rect.left() + rect.width() * i as f32 / n;
                let x1 = rect.left() + rect.width() * (i + 1) as f32 / n;
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(x0, rect.top()),
                        egui::pos2(x1, rect.bottom()),
                    ),
                    0,
                    to_color32(*c),
                );
            }
            // 描一圈淡边：石灰、水系这类浅色色条在白底上会看不见边界，
            // 六个色条看起来像只有四个。
            painter.rect_stroke(
                rect,
                0,
                egui::Stroke::new(0.5, to_color32(atlas_core::Rgba::rgb(0xA8, 0xA8, 0xA4))),
                egui::StrokeKind::Inside,
            );
            if resp.clicked() {
                atlas_core::palette::apply(&mut state.project.layers[pos].symbology, p);
            }
            resp.on_hover_text(p.name);
        }
    });
}

/// 标注字段选择（点、面；线要沿线旋转，还没做）。
///
/// 单符号和分类着色都会用到 —— 之前它只在单符号分支里，于是"按类别着色的点图层"
/// 反而选不了标注，而这类点图层恰恰最常需要标签。
fn label_field_picker(
    ui: &mut Ui,
    state: &mut AppState,
    id: atlas_core::LayerId,
    pos: usize,
    _kind: atlas_core::GeometryKind,
) {
    // 三种几何都能挂：点挂右侧、面写质心、线放中点上方（画布还没有文字旋转）
    let fields: Vec<String> = state
        .datasets
        .get(&id)
        .map(|d| d.fields.iter().map(|f| f.name.clone()).collect())
        .unwrap_or_default();
    let current = match state.project.layers[pos].label_spans.first() {
        Some(atlas_core::TextSpan::Expr(n)) => n.clone(),
        _ => String::new(),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new("标注").size(9.5).color(TEXT_FAINT));
        // id 带上图层：否则切换图层时，下拉的展开状态会跟着上一个图层跑。
        egui::ComboBox::from_id_salt(("label_field", id))
            .selected_text(if current.is_empty() {
                "无".to_string()
            } else {
                current.clone()
            })
            .width(110.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(current.is_empty(), "无").clicked() {
                    state.project.layers[pos].label_spans.clear();
                }
                for f in &fields {
                    if ui.selectable_label(*f == current, f).clicked() {
                        state.project.layers[pos].label_spans =
                            vec![atlas_core::TextSpan::Expr(f.clone())];
                    }
                }
            });
    });
}

fn to_color32(c: atlas_core::Rgba) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

fn to_rgba(c: egui::Color32) -> atlas_core::Rgba {
    atlas_core::Rgba::new(c.r(), c.g(), c.b(), c.a())
}

fn query_text(q: &atlas_core::PageQuery) -> String {
    match q {
        atlas_core::PageQuery::All => "全部要素".to_string(),
        atlas_core::PageQuery::Selection(s) => format!("仅选中（{}）", s.len()),
        atlas_core::PageQuery::ValueList(v) if v.is_empty() => "全部要素".to_string(),
        atlas_core::PageQuery::ValueList(v) => format!("按值（{}）", v.len()),
        atlas_core::PageQuery::Expression(s) if s.trim().is_empty() => "表达式（空）".to_string(),
        atlas_core::PageQuery::Expression(_) => "表达式".to_string(),
    }
}

fn series_panel(ui: &mut Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("地图系列").size(10.5).color(TEXT_WEAK));
        ui.label(
            RichText::new(format!("{} 页", state.page_total()))
                .size(10.0)
                .color(TEXT_FAINT),
        );
    });

    let coverage = state.project.series.coverage.and_then(|id| {
        state
            .datasets
            .get(&id)
            .map(|d| (id, d.name.clone(), d.fields.clone()))
    });

    let Some((id, name, fields)) = coverage else {
        ui.label(RichText::new("未设置覆盖层").size(10.0).color(TEXT_FAINT));
        return;
    };

    ui.label(
        RichText::new(format!("覆盖层：{name}"))
            .size(10.0)
            .color(TEXT_FAINT),
    );

    let mut rebuild = false;
    // 「仅选中」跟着选择集走：否则它只是个快照，改选之后页数不动，看着像坏了。
    if matches!(
        state.project.series.query,
        atlas_core::PageQuery::Selection(_)
    ) {
        let cur = state.selection_of(id);
        if let atlas_core::PageQuery::Selection(prev) = &state.project.series.query
            && *prev != cur
        {
            state.project.series.query = atlas_core::PageQuery::Selection(cur);
            rebuild = true;
        }
    }

    ui.horizontal(|ui| {
        ui.label(RichText::new("名称").size(10.0).color(TEXT_FAINT));
        egui::ComboBox::from_id_salt("series_name_field")
            .selected_text(state.project.series.name_field.clone())
            .width(120.0)
            .show_ui(ui, |ui| {
                for f in &fields {
                    if ui
                        .selectable_value(
                            &mut state.project.series.name_field,
                            f.name.clone(),
                            &f.name,
                        )
                        .changed()
                    {
                        rebuild = true;
                    }
                }
            });
    });

    // 页序：`MapSeries.sort` 早就支持多键排序，界面一直没接，用户只能按要素原始
    // 顺序出页。这里先给一个键 —— 图册的页序基本就是"按桩号/里程排一遍"。
    ui.horizontal(|ui| {
        ui.label(RichText::new("排序").size(10.0).color(TEXT_FAINT));
        let cur = state.project.series.sort.first().cloned();
        let label = match &cur {
            None => "不排序".to_string(),
            Some(k) => format!("{} {}", k.field, if k.ascending { "↑" } else { "↓" }),
        };
        egui::ComboBox::from_id_salt("series_sort")
            .selected_text(RichText::new(label).size(10.0))
            .width(110.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(cur.is_none(), "不排序").clicked() {
                    state.project.series.sort.clear();
                    rebuild = true;
                }
                for f in &fields {
                    let on = cur.as_ref().is_some_and(|k| k.field == f.name);
                    if ui.selectable_label(on, &f.name).clicked() && !on {
                        // 换字段时沿用当前的升降序，省得每次都要再点一下
                        let asc = cur.as_ref().map(|k| k.ascending).unwrap_or(true);
                        state.project.series.sort = vec![atlas_core::SortKey {
                            field: f.name.clone(),
                            ascending: asc,
                        }];
                        rebuild = true;
                    }
                }
            });
        if let Some(k) = cur {
            let mut asc = k.ascending;
            if ui
                .selectable_label(asc, RichText::new("↑").size(10.0))
                .on_hover_text("升序")
                .clicked()
                && !asc
            {
                asc = true;
                state.project.series.sort = vec![atlas_core::SortKey {
                    field: k.field.clone(),
                    ascending: asc,
                }];
                rebuild = true;
            }
            if ui
                .selectable_label(!asc, RichText::new("↓").size(10.0))
                .on_hover_text("降序")
                .clicked()
                && asc
            {
                state.project.series.sort = vec![atlas_core::SortKey {
                    field: k.field.clone(),
                    ascending: false,
                }];
                rebuild = true;
            }
        }
    });

    // 页面查询：决定哪些要素出页。
    ui.horizontal(|ui| {
        ui.label(RichText::new("查询").size(10.0).color(TEXT_FAINT));
        let cur = query_text(&state.project.series.query);
        egui::ComboBox::from_id_salt("series_query")
            .selected_text(RichText::new(cur).size(10.0))
            .width(120.0)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(
                        matches!(state.project.series.query, atlas_core::PageQuery::All),
                        "全部要素",
                    )
                    .clicked()
                {
                    state.project.series.query = atlas_core::PageQuery::All;
                    rebuild = true;
                }
                if ui
                    .selectable_label(
                        matches!(
                            state.project.series.query,
                            atlas_core::PageQuery::ValueList(_)
                        ),
                        "按值列表",
                    )
                    .clicked()
                {
                    state.project.series.query = atlas_core::PageQuery::ValueList(Vec::new());
                    rebuild = true;
                }
            });
    });

    // 按值列表：把名称字段的全部取值摆成勾选框，勾中的才出页。
    if let atlas_core::PageQuery::ValueList(vals) = state.project.series.query.clone() {
        let values = fields
            .iter()
            .find(|f| f.name == state.project.series.name_field)
            .map(|_| {
                state
                    .project
                    .series
                    .coverage
                    .and_then(|id| state.datasets.get(&id))
                    .map(|d| d.unique_values(&state.project.series.name_field, 60))
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        if values.is_empty() {
            ui.label(
                RichText::new("名称字段没有可选值")
                    .size(9.5)
                    .color(TEXT_FAINT),
            );
        } else {
            let mut picked = vals;
            ui.horizontal_wrapped(|ui| {
                for v in &values {
                    let mut on = picked.contains(v);
                    if ui.checkbox(&mut on, RichText::new(v).size(9.5)).changed() {
                        if on {
                            picked.push(v.clone());
                        } else {
                            picked.retain(|x| x != v);
                        }
                        rebuild = true;
                    }
                }
            });
            if rebuild {
                state.project.series.query = atlas_core::PageQuery::ValueList(picked);
            }
        }
    }

    // 表达式：写错了把错误原样显示，别让用户对着"0 页"猜。
    if let atlas_core::PageQuery::Expression(src) = state.project.series.query.clone() {
        let mut text = src;
        let resp = ui.add(
            egui::TextEdit::singleline(&mut text)
                .hint_text("面积 > 1000 and 类型 = \"耕地\"")
                .desired_width(150.0)
                .font(egui::TextStyle::Small),
        );
        if resp.changed() {
            state.project.series.query = atlas_core::PageQuery::Expression(text);
            rebuild = true;
        }
    }
    if let Some(w) = &state.page_index.warning {
        ui.label(
            RichText::new(w)
                .size(9.5)
                .color(egui::Color32::from_rgb(0xC0, 0x39, 0x2B)),
        );
    }

    ui.horizontal(|ui| {
        if ui.button(RichText::new("刷新页面").size(10.0)).clicked() {
            rebuild = true;
        }
        if ui.button(RichText::new("上一页").size(10.0)).clicked() {
            state.page_cursor = state.page_cursor.saturating_sub(1).max(1);
        }
        if ui.button(RichText::new("下一页").size(10.0)).clicked() {
            let total = state.page_total().max(1);
            state.page_cursor = (state.page_cursor + 1).min(total);
        }
    });

    if let Some(entry) = state.current_page() {
        ui.label(
            RichText::new(format!("第 {} 页：{}", entry.page_no, entry.label))
                .size(10.0)
                .color(TEXT),
        );
    }

    if rebuild {
        state.rebuild_pages();
        let note = state.pages_note();
        state.push_log(format!("页面已重建：{} 页{note}", state.page_total()));
    }
}

// ------------------------------------------------------------------ 元素属性

fn element_properties(ui: &mut Ui, state: &mut AppState) {
    use atlas_core::ElementKind;

    // 工程信息：标题会被 `@atlas_name` 取用，是每一页的图名。此前根本没有编辑
    // 入口 —— 界面上做出来的图册只能叫 "World Atlas"。
    ui.label(RichText::new("工程信息").size(10.5).color(TEXT_WEAK));
    egui::Grid::new("meta_grid")
        .num_columns(2)
        .spacing([6.0, 3.0])
        .show(ui, |ui| {
            for (label, key) in [("标题", 0), ("作者", 1), ("单位", 2), ("日期", 3)] {
                ui.label(RichText::new(label).size(9.5).color(TEXT_FAINT));
                let field = match key {
                    0 => &mut state.project.meta.title,
                    1 => &mut state.project.meta.author,
                    2 => &mut state.project.meta.organization,
                    _ => &mut state.project.meta.date,
                };
                ui.add(
                    egui::TextEdit::singleline(field)
                        .desired_width(140.0)
                        .font(egui::TextStyle::Small),
                );
                ui.end_row();
            }
        });
    ui.add_space(4.0);

    ui.label(RichText::new("页面").size(10.5).color(TEXT_WEAK));
    ui.horizontal(|ui| {
        ui.label(RichText::new("边框").size(9.5).color(TEXT_FAINT));
        let label = match state.project.page.border {
            atlas_core::PageBorder::None => "无",
            atlas_core::PageBorder::Rule => "双线",
            atlas_core::PageBorder::Zigzag => "锯齿",
        };
        egui::ComboBox::from_id_salt("page_border")
            .selected_text(label)
            .width(110.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut state.project.page.border,
                    atlas_core::PageBorder::None,
                    "无",
                );
                ui.selectable_value(
                    &mut state.project.page.border,
                    atlas_core::PageBorder::Rule,
                    "双线",
                );
                ui.selectable_value(
                    &mut state.project.page.border,
                    atlas_core::PageBorder::Zigzag,
                    "锯齿",
                );
            });
    });
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{:.0} × {:.0} mm",
                state.project.page.size_mm().0,
                state.project.page.size_mm().1
            ))
            .size(10.0)
            .color(TEXT_FAINT),
        );
        ui.label(
            RichText::new(format!("{} dpi", state.project.page.dpi))
                .size(10.0)
                .color(TEXT_FAINT),
        );
    });
    ui.add_space(4.0);

    let Some(id) = state.layout.selected else {
        ui.label(RichText::new("未选中元素").size(10.5).color(TEXT_FAINT));
        ui.label(
            RichText::new("在版式里点选元素后可改位置与尺寸")
                .size(9.5)
                .color(TEXT_FAINT),
        );
        return;
    };
    let Some(pos) = state.project.elements.iter().position(|e| e.id == id) else {
        return;
    };

    let kind = crate::layout::kind_label(&state.project.elements[pos].kind);
    let name = state.project.elements[pos].name.clone();
    ui.horizontal(|ui| {
        ui.label(RichText::new(kind).size(11.0).color(TEXT));
        ui.label(RichText::new(name).size(9.5).color(TEXT_FAINT));
    });

    // 先取图层名单：下面 `el` 借了 elements，回头再读 layers 会冲突
    let layers: Vec<(atlas_core::LayerId, String)> = state
        .project
        .layers
        .iter()
        .map(|l| (l.id, l.name.clone()))
        .collect();

    let el = &mut state.project.elements[pos];
    egui::Grid::new("elem_props")
        .num_columns(2)
        .spacing([6.0, 3.0])
        .show(ui, |ui| {
            ui.label(RichText::new("X").size(10.0).color(TEXT_FAINT));
            ui.add(
                egui::DragValue::new(&mut el.rect.x)
                    .speed(0.5)
                    .suffix(" mm"),
            );
            ui.end_row();
            ui.label(RichText::new("Y").size(10.0).color(TEXT_FAINT));
            ui.add(
                egui::DragValue::new(&mut el.rect.y)
                    .speed(0.5)
                    .suffix(" mm"),
            );
            ui.end_row();
            ui.label(RichText::new("宽").size(10.0).color(TEXT_FAINT));
            ui.add(
                egui::DragValue::new(&mut el.rect.w)
                    .speed(0.5)
                    .range(5.0..=400.0)
                    .suffix(" mm"),
            );
            ui.end_row();
            ui.label(RichText::new("高").size(10.0).color(TEXT_FAINT));
            ui.add(
                egui::DragValue::new(&mut el.rect.h)
                    .speed(0.5)
                    .range(5.0..=400.0)
                    .suffix(" mm"),
            );
            ui.end_row();
        });

    ui.horizontal(|ui| {
        ui.checkbox(&mut el.visible, RichText::new("可见").size(10.0));
        ui.checkbox(&mut el.locked, RichText::new("锁定").size(10.0));
    });

    if let ElementKind::MapFrame(mf) = &mut el.kind {
        ui.horizontal(|ui| {
            ui.checkbox(&mut mf.grid, RichText::new("经纬网").size(10.0))
                .on_hover_text("内图廓经纬网 + 度分注记（Mercator 下经纬线都是直线）");
            ui.checkbox(&mut mf.context_layers, RichText::new("环境图层").size(10.0))
                .on_hover_text("锁定某一层时，其余可见图层淡显作背景（管线、敏感点才看得见）");
        });
    }

    if matches!(el.kind, ElementKind::Overview) {
        ui.label(RichText::new("显示图层").size(9.5).color(TEXT_FAINT));
        // 全选时保持 `None`（= 跟着工程走）；一旦取消某个就落地成具体名单
        let mut sel = el.overview_layers.clone();
        for layer in &layers {
            let mut on = sel.as_ref().is_none_or(|s| s.contains(&layer.0));
            if ui
                .checkbox(&mut on, RichText::new(&layer.1).size(9.5))
                .changed()
            {
                let mut cur = sel
                    .clone()
                    .unwrap_or_else(|| layers.iter().map(|(id, _)| *id).collect());
                if on {
                    if !cur.contains(&layer.0) {
                        cur.push(layer.0);
                    }
                } else {
                    cur.retain(|x| *x != layer.0);
                }
                sel = Some(cur);
            }
        }
        if sel.is_some() && ui.small_button("全部显示").clicked() {
            sel = None;
        }
        el.overview_layers = sel;
    }

    if let ElementKind::Legend(l) = &mut el.kind {
        // 标题：留空即不画标题行（渲染那边把空串当 None）
        ui.horizontal(|ui| {
            ui.label(RichText::new("标题").size(9.5).color(TEXT_FAINT));
            let title = l.title.get_or_insert_with(String::new);
            ui.add(
                egui::TextEdit::singleline(title)
                    .hint_text("留空则不显示")
                    .desired_width(140.0),
            );
        });
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut l.font_size_pt)
                    .speed(0.2)
                    .range(5.0..=16.0)
                    .prefix("字号 ")
                    .suffix(" pt"),
            );
            // id 带上元素：切换选中的元素时，下拉的展开状态不该跟着跑过去
            // （标注字段那处踩过同样的坑）。
            egui::ComboBox::from_id_salt(("legend_cols", el.id))
                .selected_text(format!("{} 列", l.columns))
                .width(56.0)
                .show_ui(ui, |ui| {
                    for n in 1..=4u8 {
                        ui.selectable_value(&mut l.columns, n, format!("{n} 列"));
                    }
                });
            ui.add(
                egui::DragValue::new(&mut l.symbol_scale)
                    .speed(0.05)
                    .range(0.5..=3.0)
                    .prefix("符号 ×")
                    .fixed_decimals(2),
            );
        });
    }
    if let ElementKind::Text(t) = &mut el.kind {
        ui.add(
            egui::DragValue::new(&mut t.font_size_pt)
                .speed(0.5)
                .range(6.0..=48.0)
                .prefix("字号 ")
                .suffix(" pt"),
        );
    }
}

// ------------------------------------------------------------------ 文档 tab

pub fn doc_tabs(ui: &mut Ui, state: &mut AppState) {
    let h = 28.0;
    let mut close = None;
    let mut activate = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        for i in 0..state.tabs.len() {
            let active = i == state.active_tab;
            let mut title = state.tabs[i].title.clone();
            if state.tabs[i].dirty {
                title.push('*');
            }
            let icon = state.tabs[i].kind.icon();
            let galley = ui.painter().layout_no_wrap(
                title.clone(),
                FontId::proportional(11.5),
                if active { TEXT } else { TEXT_WEAK },
            );
            let w = galley.size().x + 52.0;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
            let p = ui.painter();
            if active {
                p.rect_filled(rect, 0.0, PANEL);
                p.rect_filled(
                    Rect::from_min_size(rect.min, Vec2::new(rect.width(), 2.0)),
                    0.0,
                    ACCENT,
                );
            } else if resp.hovered() {
                p.rect_filled(rect, 0.0, HOVER);
            }
            p.line_segment(
                [
                    egui::pos2(rect.max.x - 0.5, rect.min.y + 6.0),
                    egui::pos2(rect.max.x - 0.5, rect.max.y - 6.0),
                ],
                Stroke::new(1.0, BORDER),
            );
            p.text(
                egui::pos2(rect.min.x + 12.0, rect.center().y),
                Align2::LEFT_CENTER,
                icon,
                icon_font(12.0),
                if active { ACCENT } else { TEXT_WEAK },
            );
            p.galley(
                egui::pos2(rect.min.x + 28.0, rect.center().y - galley.size().y * 0.5),
                galley,
                if active { TEXT } else { TEXT_WEAK },
            );
            let xr = Rect::from_center_size(
                egui::pos2(rect.max.x - 14.0, rect.center().y),
                Vec2::splat(14.0),
            );
            let xresp = ui.interact(xr, ui.scope_id().with(("docclose", i)), Sense::click());
            p.text(
                xr.center(),
                Align2::CENTER_CENTER,
                icons::X,
                icon_font(9.0),
                if xresp.hovered() { TEXT } else { TEXT_FAINT },
            );
            if xresp.clicked() {
                close = Some(i);
            } else if resp.clicked() {
                activate = Some(i);
            }
        }
        // 新建
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, h), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 0.0, HOVER);
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icons::PLUS,
            icon_font(11.0),
            TEXT_WEAK,
        );
        if resp.clicked() {
            activate = Some(usize::MAX);
        }
    });

    if let Some(i) = close
        && state.tabs.len() > 1
    {
        state.tabs.remove(i);
        state.active_tab = state.active_tab.min(state.tabs.len() - 1);
    }
    match activate {
        Some(usize::MAX) => {
            state.tabs.push(crate::state::DocTab::map("视图 2"));
            state.active_tab = state.tabs.len() - 1;
        }
        Some(i) => state.active_tab = i,
        None => {}
    }
}

// ------------------------------------------------------------------ 状态栏

pub fn status(ui: &mut Ui, state: &AppState) {
    let s = &state.status;
    // 选择集是唯一事实来源，这里现算 —— 之前在 AppStatus 里存了一份计数，
    // "清除选择"只清了计数、没清选择集，橙色框和"仅选中（3）"都还留着。
    let picked = state.selection_count();
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let small = |t: String| RichText::new(t).size(10.0).color(TEXT_WEAK);
        ui.label(small(format!("1:{:.0}", s.scale_denominator.max(1.0))));
        sep(ui);
        ui.label(small(format!("缩放 {:.1}", s.zoom_level)));
        sep(ui);
        ui.label(small(format!("方位 {:.0}°", s.azimuth)));
        sep(ui);
        ui.label(small(format!("俯仰 {:.0}°", s.pitch)));
        sep(ui);
        ui.label(small(format!(
            "{:.4}°{}  {:.4}°{}",
            s.lon.abs(),
            if s.lon >= 0.0 { "E" } else { "W" },
            s.lat.abs(),
            if s.lat >= 0.0 { "N" } else { "S" }
        )));
        sep(ui);
        ui.label(small(s.crs.clone()));
        sep(ui);
        ui.label(small(format!("所选要素 {}", picked)));
        sep(ui);
        ui.label(small(s.message.clone()));

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{:.0} ms", s.frame_ms))
                    .size(10.0)
                    .color(TEXT_FAINT),
            );
            sep(ui);
            ui.label(RichText::new(format!("{:.0} fps", s.fps)).size(10.0).color(
                if s.frame_ms > 16.7 {
                    atlas_ui::WARN
                } else {
                    TEXT_FAINT
                },
            ));
            sep(ui);
            ui.label(small(format!("{} GPU 任务", s.gpu_jobs)));
        });
    });
}

fn sep(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 12.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER);
}

fn c32(c: atlas_core::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

#[cfg(test)]
mod table_tests {
    use super::{csv_cell, next_sort, table_order};
    use atlas_core::BBox;
    use atlas_core::vector::{AttrValue, Feature, FieldDef, FieldType, Geom, VectorLayer};

    fn layer(rows: &[&[AttrValue]]) -> VectorLayer {
        let ncol = rows.first().map(|r| r.len()).unwrap_or(0);
        VectorLayer {
            name: "t".into(),
            kind: atlas_core::GeometryKind::Point,
            fields: (0..ncol)
                .map(|i| FieldDef {
                    name: format!("f{i}"),
                    ty: FieldType::Float,
                })
                .collect(),
            features: rows
                .iter()
                .map(|r| Feature {
                    attrs: r.to_vec(),
                    geom: Geom::Point([0.0, 0.0]),
                    bbox: BBox::new(0.0, 0.0, 0.0, 0.0),
                })
                .collect(),
            bbox: BBox::new(0.0, 0.0, 0.0, 0.0),
            crs_name: String::new(),
            crs_wkt: None,
            source: std::path::PathBuf::new(),
        }
    }

    /// 序号列不参与排序：点它必须取消排序。
    ///
    /// 早先存的是 Some((id, 0, …))，table_order 直接忽略列 0，于是表头亮着
    /// 箭头、表格一动不动，再点一下还白切一次升降序。
    #[test]
    fn clicking_serial_column_clears_sort() {
        assert_eq!(next_sort(Some((3, true)), 0), None);
        assert_eq!(next_sort(None, 0), None);
    }

    #[test]
    fn clicking_same_header_toggles_direction() {
        assert_eq!(next_sort(None, 2), Some((2, false)));
        assert_eq!(next_sort(Some((2, false)), 2), Some((2, true)));
        assert_eq!(next_sort(Some((2, true)), 2), Some((2, false)));
        // 换一列：从升序重新开始
        assert_eq!(next_sort(Some((2, true)), 5), Some((5, false)));
    }

    #[test]
    fn numeric_ascending() {
        let ds = layer(&[
            &[AttrValue::Num(3.0)],
            &[AttrValue::Num(1.0)],
            &[AttrValue::Num(2.0)],
        ]);
        assert_eq!(table_order(&ds, Some((1, false)), None), vec![1, 2, 0]);
    }

    #[test]
    fn numeric_descending() {
        let ds = layer(&[
            &[AttrValue::Num(3.0)],
            &[AttrValue::Num(1.0)],
            &[AttrValue::Num(2.0)],
        ]);
        assert_eq!(table_order(&ds, Some((1, true)), None), vec![0, 2, 1]);
    }

    #[test]
    fn numeric_not_lexicographic() {
        // 10 要排在 9 后面，不能按字符串比
        let ds = layer(&[&[AttrValue::Num(10.0)], &[AttrValue::Num(9.0)]]);
        assert_eq!(table_order(&ds, Some((1, false)), None), vec![1, 0]);
    }

    #[test]
    fn text_sorts_by_display() {
        let ds = layer(&[
            &[AttrValue::Str("乙".into())],
            &[AttrValue::Str("甲".into())],
        ]);
        let out = table_order(&ds, Some((1, false)), None);
        assert_eq!(out.len(), 2);
        assert_ne!(out[0], out[1]);
    }

    #[test]
    fn filter_drops_rows_before_sorting() {
        let ds = layer(&[
            &[AttrValue::Num(3.0)],
            &[AttrValue::Num(1.0)],
            &[AttrValue::Num(2.0)],
        ]);
        let f = atlas_core::expr::parse("f0 > 1").unwrap();
        // 只剩 3 和 2，升序是 2 在前
        assert_eq!(table_order(&ds, Some((1, false)), Some(&f)), vec![2, 0]);
    }

    #[test]
    fn csv_cell_quotes_only_when_needed() {
        // 不含分隔符就别加引号：Excel 里带引号的数字会变成文本
        assert_eq!(csv_cell("惠民新村"), "惠民新村");
        assert_eq!(csv_cell("360"), "360");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("他说\"好\""), "\"他说\"\"好\"\"\"");
        assert_eq!(csv_cell("第一行\n第二行"), "\"第一行\n第二行\"");
    }

    #[test]
    fn index_column_or_bad_column_keeps_order() {
        let ds = layer(&[&[AttrValue::Num(2.0)], &[AttrValue::Num(1.0)]]);
        // 序号列
        assert_eq!(table_order(&ds, Some((0, false)), None), vec![0, 1]);
        // 不存在的列
        assert_eq!(table_order(&ds, Some((9, false)), None), vec![0, 1]);
        // 没排序
        assert_eq!(table_order(&ds, None, None), vec![0, 1]);
    }
}
