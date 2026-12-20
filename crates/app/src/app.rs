//! eframe 外壳：把 Ribbon、三栏、文档区、状态栏装起来。

use std::path::{Path, PathBuf};

use atlas_ui::{BORDER, PANEL, RIBBON_BG};
use egui::{Margin, Stroke};

use crate::state::{AppState, DocKind};

pub struct RustAtlas {
    pub state: AppState,
    last_central: egui::Vec2,
    frames: u64,
}

impl RustAtlas {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let fonts = atlas_ui::theme::install(&cc.egui_ctx);
        let mut state = AppState::new();
        if fonts.cjk_loaded {
            state.push_log(format!(
                "中文字体：{}",
                fonts.cjk_path.as_deref().unwrap_or("-")
            ));
        } else {
            state.push_log("未找到中文字体，界面文字可能显示为空白方块");
        }
        state.push_log(format!(
            "RustAtlas {} 启动 · 空白工程（打开或拖入 shp/geojson 开始）",
            env!("CARGO_PKG_VERSION")
        ));

        // 命令行带文件时直接加载：`rustatlas samples/面.shp`
        // 可传多个 shp：`rustatlas 线.shp 面.shp 点.shp`
        for arg in std::env::args().skip(1) {
            if arg.starts_with('-') || arg.starts_with("--") {
                continue;
            }
            let p = PathBuf::from(&arg);
            if !p.is_file() {
                continue;
            }
            let is_raster = p
                .extension()
                .map(|e| {
                    let e = e.to_string_lossy().to_ascii_lowercase();
                    e == "tif" || e == "tiff"
                })
                .unwrap_or(false);
            let r: Result<(), String> = if is_raster {
                state.load_basemap(&p)
            } else {
                state.load_vector(&p).map(|_| ()).map_err(|e| e.to_string())
            };
            if let Err(e) = r {
                state.push_log(format!("加载失败：{e}"));
            }
        }

        // 打开工程（无头验证用）：RUSTATLAS_OPEN=xxx.rustatlas
        // 放在最前面：后面的 LAYOUT/SELECT/PALETTE 等都在它之上改。
        if let Ok(path) = std::env::var("RUSTATLAS_OPEN") {
            match state.open_project(std::path::Path::new(&path)) {
                Ok(()) => {}
                Err(e) => state.push_log(format!("打开工程失败：{e}")),
            }
        }

        // 截图/回归时直接进版式视图，省掉一次点击。
        if std::env::var("RUSTATLAS_LAYOUT").is_ok() {
            crate::panes::open_layout(&mut state);
        }

        // 启动即派发一条命令（无头验证面板按钮用）：RUSTATLAS_CMD=atlas.query
        if let Ok(cmd) = std::env::var("RUSTATLAS_CMD") {
            state.pending_command = Some(match cmd.as_str() {
                "atlas.query" => "atlas.query",
                "atlas.series" => "atlas.series",
                "atlas.refresh" => "atlas.refresh",
                "atlas.wizard" => "atlas.wizard",
                _ => "atlas.wizard",
            });
        }

        // 覆盖层指定（无头验证/截图用）：RUSTATLAS_COVERAGE=面
        //
        // 不指定时覆盖层取"当前选中图层"，而无头启动选中的是最后导入的那一层，
        // 于是想给面出页却变成了点。按名字点名最省事。
        if let Some(id) = std::env::var("RUSTATLAS_COVERAGE").ok().and_then(|name| {
            state
                .project
                .layers
                .iter()
                .find(|l| l.name == name)
                .map(|l| l.id)
        }) {
            state.selected_layer = Some(id);
            state.project.series.coverage = Some(id);
            state.project.series.enabled = true;
            // 地图框也得跟着换锁定图层。新建布局时它锁的是"当时选中的图层"
            // （无头启动是最后导入的点），只换覆盖层的话，页面索引按面出，
            // 地图框却还在画点。
            if let Some(el) = state.project.elements.first_mut()
                && let atlas_core::ElementKind::MapFrame(mf) = &mut el.kind
            {
                mf.focus = Some(id);
            }
            state.rebuild_pages();
        }

        // 预置选择集（无头验证/截图用）：RUSTATLAS_SELECT=0,2,4
        if let Ok(v) = std::env::var("RUSTATLAS_SELECT") {
            // 不主动建布局：单独用时停在当前文档，正好看地图视图里的橙色选中框；
            // 与 RUSTATLAS_LAYOUT 一起用时（它先跑）才走「仅选中出页」。
            let target = state.project.series.coverage.or(state.selected_layer);
            if let Some(lid) = target {
                for part in v.split(',') {
                    if let Ok(i) = part.trim().parse::<usize>() {
                        state.select_feature(lid, i, true);
                    }
                }
                state.project.series.query =
                    atlas_core::PageQuery::Selection(state.selection_of(lid));
                if state.project.series.enabled {
                    state.rebuild_pages();
                }
            }
        }

        // 点符号形状（无头验证用）：RUSTATLAS_POINT_SHAPE=square|triangle|diamond
        if let Some(shape) = std::env::var("RUSTATLAS_POINT_SHAPE").ok().and_then(|v| {
            match v.to_ascii_lowercase().as_str() {
                "square" => Some(atlas_core::PointShape::Square),
                "triangle" => Some(atlas_core::PointShape::Triangle),
                "diamond" => Some(atlas_core::PointShape::Diamond),
                "warning" => Some(atlas_core::PointShape::Warning),
                "cross" => Some(atlas_core::PointShape::Cross),
                "house" => Some(atlas_core::PointShape::House),
                "camera" => Some(atlas_core::PointShape::Camera),
                "flag" => Some(atlas_core::PointShape::Flag),
                _ => None,
            }
        }) {
            for layer in &mut state.project.layers {
                match &mut layer.symbology {
                    atlas_core::Symbology::Single(s) => s.shape = shape,
                    atlas_core::Symbology::Categorized { classes, .. } => {
                        for c in classes.iter_mut() {
                            c.symbol.shape = shape;
                        }
                    }
                    atlas_core::Symbology::Graduated { .. } => {}
                }
            }
        }

        // 配色预设（无头验证用）：RUSTATLAS_PALETTE=植被|大地|水系|石灰|青灰|分类
        if let Some(p) = std::env::var("RUSTATLAS_PALETTE")
            .ok()
            .and_then(|name| atlas_core::palette::find(&name))
        {
            for layer in &mut state.project.layers {
                atlas_core::palette::apply(&mut layer.symbology, p);
            }
        }

        // 属性表排序（无头截图用）：RUSTATLAS_TABLE_SORT=1:asc|desc
        if let Ok(spec) = std::env::var("RUSTATLAS_TABLE_SORT") {
            let mut it = spec.split(':');
            if let Some(col) = it.next().and_then(|c| c.trim().parse::<usize>().ok())
                && let Some(lid) = state.selected_layer
            {
                let desc = it.next().map(|d| d.trim() == "desc").unwrap_or(false);
                state.table_sort = Some((lid, col, desc));
            }
        }

        // 给所有含该字段的图层挂标注（无头验证用）：RUSTATLAS_LABEL=顺序
        if let Ok(field) = std::env::var("RUSTATLAS_LABEL")
            && !field.trim().is_empty()
        {
            let field = field.trim().to_string();
            for layer in &mut state.project.layers {
                if state
                    .datasets
                    .get(&layer.id)
                    .is_some_and(|d| d.field_index(&field).is_some())
                {
                    layer.label_spans = vec![atlas_core::TextSpan::Expr(field.clone())];
                }
            }
        }

        // 定位指示器只看某些图层（无头验证用）：RUSTATLAS_OVERVIEW_ONLY=线
        if let Ok(name) = std::env::var("RUSTATLAS_OVERVIEW_ONLY") {
            let want: Vec<&str> = name.split(',').map(|s| s.trim()).collect();
            let ids: Vec<atlas_core::LayerId> = state
                .project
                .layers
                .iter()
                .filter(|l| want.contains(&l.name.as_str()))
                .map(|l| l.id)
                .collect();
            for el in &mut state.project.elements {
                if matches!(el.kind, atlas_core::ElementKind::Overview) {
                    el.overview_layers = Some(ids.clone());
                }
            }
        }

        // 面填充图案（无头验证用）：RUSTATLAS_HATCH=斜线|cross:间距mm
        if let Ok(v) = std::env::var("RUSTATLAS_HATCH") {
            let mut h = atlas_core::Hatch::default();
            let mut parts = v.split(':');
            if let Some(kind) = parts.next() {
                h.cross = kind.trim() == "cross" || kind.trim() == "交叉";
            }
            if let Some(sp) = parts.next().and_then(|x| x.trim().parse::<f32>().ok()) {
                h.spacing_mm = sp.clamp(0.4, 10.0);
            }
            for layer in &mut state.project.layers {
                if layer.kind != atlas_core::GeometryKind::Polygon {
                    continue;
                }
                // 新导入的面图层默认按字段自动分类，只处理 Single 会一行都改不到
                match &mut layer.symbology {
                    atlas_core::Symbology::Single(s) => s.hatch = Some(h),
                    atlas_core::Symbology::Categorized { classes, .. } => {
                        for c in classes {
                            c.symbol.hatch = Some(h);
                        }
                    }
                    atlas_core::Symbology::Graduated { .. } => {}
                }
            }
        }

        // 页序（无头验证用）：RUSTATLAS_SERIES_SORT=顺序:desc
        if let Ok(v) = std::env::var("RUSTATLAS_SERIES_SORT") {
            let mut parts = v.split(':');
            if let Some(field) = parts.next() {
                let asc = parts.next().map(|d| d.trim() != "desc").unwrap_or(true);
                state.project.series.sort = vec![atlas_core::SortKey {
                    field: field.trim().to_string(),
                    ascending: asc,
                }];
                state.rebuild_pages();
            }
        }

        // 图册标题（无头验证用）：RUSTATLAS_TITLE=示例图册
        if let Ok(t) = std::env::var("RUSTATLAS_TITLE")
            && !t.trim().is_empty()
        {
            state.project.meta.title = t;
        }

        // 经纬网（无头验证用）：RUSTATLAS_GRID=1
        if std::env::var("RUSTATLAS_GRID").is_ok() {
            for el in &mut state.project.elements {
                if let atlas_core::ElementKind::MapFrame(mf) = &mut el.kind {
                    mf.grid = true;
                }
            }
        }

        // 本地瓦片底图（无头用）：RUSTATLAS_TILES=<目录>，RUSTATLAS_TILE_Z 覆盖层级
        if let Ok(dir) = std::env::var("RUSTATLAS_TILES") {
            state.open_tiles(std::path::PathBuf::from(dir));
            if let Ok(z) = std::env::var("RUSTATLAS_TILE_Z")
                && let Ok(z) = z.trim().parse::<u8>()
            {
                state.set_tiles_zoom(z);
            }
        }

        // 属性表筛选（无头截图用）：RUSTATLAS_TABLE_FILTER="顺序 > 5"
        if let Ok(f) = std::env::var("RUSTATLAS_TABLE_FILTER") {
            state.table_filter = f;
        }

        // 打开属性表（无头截图用）：RUSTATLAS_TABLE=1
        if std::env::var("RUSTATLAS_TABLE").is_ok() {
            state.show_table = true;
        }

        // 页面边框（无头验证用）：RUSTATLAS_BORDER=zigzag|rule
        if let Ok(v) = std::env::var("RUSTATLAS_BORDER") {
            state.project.page.border = match v.to_ascii_lowercase().as_str() {
                "zigzag" => atlas_core::PageBorder::Zigzag,
                "rule" => atlas_core::PageBorder::Rule,
                _ => atlas_core::PageBorder::None,
            };
        }

        // 图例符号倍数（无头验证用）：RUSTATLAS_LEGEND_SCALE=1.8
        if let Ok(v) = std::env::var("RUSTATLAS_LEGEND_SCALE")
            && let Ok(scale) = v.trim().parse::<f32>()
        {
            for el in &mut state.project.elements {
                if let atlas_core::ElementKind::Legend(l) = &mut el.kind {
                    l.symbol_scale = scale.clamp(0.5, 3.0);
                }
            }
        }

        // 图例列数（无头验证用）：RUSTATLAS_LEGEND_COLS=2
        if let Ok(v) = std::env::var("RUSTATLAS_LEGEND_COLS")
            && let Ok(n) = v.parse::<u8>()
        {
            if state.project.elements.is_empty() {
                crate::panes::open_layout(&mut state);
            }
            for el in state.project.elements.iter_mut() {
                if let atlas_core::ElementKind::Legend(l) = &mut el.kind {
                    l.columns = n.clamp(1, 4);
                }
            }
        }

        // 让地图框显示全部图层（默认会锁定到当前选中图层）：
        // RUSTATLAS_FOCUS_ALL=1
        if std::env::var("RUSTATLAS_FOCUS_ALL").is_ok() {
            if state.project.elements.is_empty() {
                crate::panes::open_layout(&mut state);
            }
            // 有底图时把地图框钉在影像范围上：底图本来就只盖住作业区，
            // 让"全部图层"去撑视角会把影像压成中间一条。
            let bm_extent = state.basemap_image.as_ref().map(|b| b.extent);
            // 地图框按影像的长宽比调整：框接近方形、影像却接近 2:1，
            // 等比铺开就只能占中间一条，上下留白。
            if let Some(b) = state.basemap_image.as_ref() {
                let m = atlas_render::lonlat_bbox_to_merc(&b.extent);
                let aspect = m.width() / m.height().max(1e-9);
                let mut map_bottom = 32.0 + 172.0;
                if let Some(el) = state.project.elements.first_mut() {
                    let w = el.rect.w;
                    el.rect.h = (w / aspect).clamp(70.0, 210.0);
                    map_bottom = 32.0 + el.rect.h;
                }
                // 地图框变矮后，下面的图例/比例尺要跟着上移，否则中间空一大片。
                let legend_y = map_bottom + 6.0;
                for el in state.project.elements.iter_mut().skip(1) {
                    match &el.kind {
                        atlas_core::ElementKind::Legend(_) => el.rect.y = legend_y,
                        atlas_core::ElementKind::ScaleBar => el.rect.y = legend_y + 60.0,
                        _ => {}
                    }
                }
            }
            if let Some(el) = state.project.elements.first_mut()
                && let atlas_core::ElementKind::MapFrame(mf) = &mut el.kind
            {
                mf.focus = None;
                mf.fit = match bm_extent {
                    // `FixedExtent` 收的是 Mercator 归一化坐标，不是经纬度 ——
                    // 直接把经纬度塞进去，视野会跑到 102..107 这种量级上，画面全空。
                    Some(b) => atlas_core::MapFit::FixedExtent {
                        bbox: atlas_render::lonlat_bbox_to_merc(&b),
                    },
                    None => atlas_core::MapFit::WholeCoverage { margin_pct: 0.06 },
                };
            }
            state.project.series.enabled = false;
            state.page_index = atlas_core::PageIndex::default();
        }

        // 页面查询（无头验证/截图用）：RUSTATLAS_QUERY="顺序 > 5"
        if let Ok(q) = std::env::var("RUSTATLAS_QUERY") {
            if state.project.elements.is_empty() {
                crate::panes::open_layout(&mut state);
            }
            state.project.series.query = atlas_core::PageQuery::Expression(q);
            state.rebuild_pages();
        }

        // 翻页截图/导出：RUSTATLAS_PAGE=3
        if let Ok(v) = std::env::var("RUSTATLAS_PAGE")
            && let Ok(n) = v.parse::<u32>()
        {
            state.page_cursor = n.max(1);
        }

        // 点符号图标（无头验证用）：RUSTATLAS_ICON=path.png
        if let Ok(path) = std::env::var("RUSTATLAS_ICON") {
            for layer in &mut state.project.layers {
                if layer.kind != atlas_core::GeometryKind::Point {
                    continue;
                }
                match &mut layer.symbology {
                    atlas_core::Symbology::Single(s) => s.icon = Some(path.clone()),
                    atlas_core::Symbology::Categorized { classes, .. } => {
                        for c in classes.iter_mut() {
                            c.symbol.icon = Some(path.clone());
                        }
                    }
                    atlas_core::Symbology::Graduated { .. } => {}
                }
            }
            // 无头导出不走 ui()，等不到每帧那次 ensure_icons
            state.ensure_icon_images();
        }

        // 保存工程（无头验证用）：RUSTATLAS_SAVE_FILE=xxx.rustatlas
        // 必须放在最后：前面所有 env 都在改样式和版面，早存就漏。
        if let Ok(path) = std::env::var("RUSTATLAS_SAVE_FILE") {
            match state.save_project(std::path::Path::new(&path)) {
                Ok(()) => state.push_log(format!("工程已保存：{path}")),
                Err(e) => state.push_log(format!("保存失败：{e}")),
            }
        }

        // 无头导出整本：`RUSTATLAS_EXPORT_PDF=out.pdf rustatlas 面.shp`
        if let Ok(out) = std::env::var("RUSTATLAS_EXPORT_PDF") {
            if state.project.elements.is_empty() {
                crate::panes::open_layout(&mut state);
            }
            let dpi = f32::from(state.project.page.dpi);
            let coverage = state.coverage_dataset();
            match atlas_render::export::export_pdf(
                &state.project,
                &state.datasets,
                dpi,
                Path::new(&out),
                &state.page_index,
                coverage,
                state.basemap_image.as_ref(),
                state.tiles.as_deref(),
                Some(&state.icon_images),
                |_, _| {},
            ) {
                Ok(r) => eprintln!("导出 PDF {} · {} 页 · {} ms", r.path, r.pages, r.millis),
                Err(e) => eprintln!("导出失败：{e}"),
            }
            std::process::exit(0);
        }

        // 属性表导出 CSV（无头验证用）：RUSTATLAS_TABLE_CSV=<path>
        if let Ok(out) = std::env::var("RUSTATLAS_TABLE_CSV") {
            match state.selected_layer {
                Some(id) => {
                    if let Some(ds) = state.datasets.get(&id).cloned() {
                        let sort = match state.table_sort {
                            Some((lid, col, desc)) if lid == id => Some((col, desc)),
                            _ => None,
                        };
                        // 和属性表同样的口径：条件只对写它的那个图层生效。
                        // 换图层后残留的字段名会让 eval 判成"无意义"、导出一个空表。
                        let filter = if state.table_filter_layer == Some(id) {
                            atlas_core::expr::parse(&state.table_filter)
                                .ok()
                                .filter(|_| !state.table_filter.trim().is_empty())
                        } else {
                            None
                        };
                        // RUSTATLAS_TABLE_CSV_SELECTED=1 只导选中集
                        let keep: Option<Vec<usize>> =
                            if std::env::var("RUSTATLAS_TABLE_CSV_SELECTED").is_ok() {
                                state
                                    .selection
                                    .get(&id)
                                    .map(|s| s.iter().copied().collect())
                            } else {
                                None
                            };
                        match crate::panes::export_table_csv(
                            &ds,
                            sort,
                            filter.as_ref(),
                            keep.as_deref(),
                            Path::new(&out),
                        ) {
                            Ok(n) => eprintln!("导出 CSV {out} · {n} 行"),
                            Err(e) => eprintln!("导出 CSV 失败：{e}"),
                        }
                    }
                }
                None => eprintln!("没有选中图层，无法导出 CSV"),
            }
            std::process::exit(0);
        }

        // 无头导出：`RUSTATLAS_EXPORT=out.png rustatlas 面.shp`
        if let Ok(out) = std::env::var("RUSTATLAS_EXPORT") {
            if state.project.elements.is_empty() {
                crate::panes::open_layout(&mut state);
            }
            let dpi = f32::from(state.project.page.dpi);
            let page = atlas_render::export::ExportPage {
                page_no: state.page_cursor,
                page_count: state.page_total().max(1),
                page_entry: state.current_page(),
                coverage: state.coverage_dataset(),
                basemap: state.basemap_image.as_ref(),
                tiles: state.tiles.as_deref(),
                icons: Some(&state.icon_images),
            };
            match atlas_render::export::export_png(
                &state.project,
                &state.datasets,
                dpi,
                Path::new(&out),
                page,
            ) {
                Ok(r) => eprintln!(
                    "导出 {} · {}×{} px · {} ms",
                    r.path, r.width, r.height, r.millis
                ),
                Err(e) => eprintln!("导出失败：{e}"),
            }
            std::process::exit(0);
        }

        Self {
            state,
            last_central: egui::Vec2::new(1200.0, 700.0),
            frames: 0,
        }
    }

    /// `RUSTATLAS_SNAPSHOT=<png>` 时，第 45 帧用 egui 自己的截图回调存图并退出。
    ///
    /// 这比抓屏可靠：不依赖窗口是否在前台、也不受 DWM 合成影响，
    /// 拿到的是 egui 真实提交的这一帧。
    fn maybe_snapshot(&self, ctx: &egui::Context) {
        let Ok(path) = std::env::var("RUSTATLAS_SNAPSHOT") else {
            return;
        };
        // 窗口在后台时 egui 会停止重绘，帧数永远到不了 45 —— 必须自己催。
        ctx.request_repaint();
        if self.frames != 45 {
            return;
        }
        let path = std::path::PathBuf::from(path);
        ctx.request_screenshot(move |img| {
            let [w, h] = img.resolution();
            let mut rgba = Vec::with_capacity(w * h * 4);
            for p in img.pixels() {
                rgba.extend_from_slice(&p.to_srgba_unmultiplied());
            }
            if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba)
                && let Err(e) = buf.save(&path)
            {
                eprintln!("截图保存失败：{e}");
            }
            std::process::exit(0);
        });
    }

    fn tick(&mut self, ctx: &egui::Context) {
        let dt = ctx.input(|i| i.stable_dt);
        let ms = (dt * 1000.0).clamp(0.05, 250.0);
        self.state.frame_times.push_back(ms);
        while self.state.frame_times.len() > 60 {
            self.state.frame_times.pop_front();
        }
        let avg: f32 =
            self.state.frame_times.iter().sum::<f32>() / self.state.frame_times.len().max(1) as f32;
        self.state.status.frame_ms = avg;
        self.state.status.fps = if avg > 0.01 { 1000.0 / avg } else { 0.0 };
        self.state.status.gpu_jobs = 0;
    }

    fn save_project_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("RustAtlas 工程", &["rustatlas"])
            .set_file_name("project.rustatlas")
            .save_file()
        else {
            return;
        };
        match self.state.save_project(&path) {
            Ok(()) => {
                self.state
                    .push_log(format!("工程已保存：{}", path.display()));
                self.state.status.message = "工程已保存".to_owned();
                self.state.project.meta.title = self.state.project.meta.title.clone();
            }
            Err(e) => self.state.push_log(e),
        }
    }

    fn open_project_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("RustAtlas 工程", &["rustatlas"])
            .pick_file()
        else {
            return;
        };
        match self.state.open_project(&path) {
            Ok(()) => {
                self.state.status.message = format!("已打开 {}", path.display());
            }
            Err(e) => self.state.push_log(e),
        }
    }

    fn export_png_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG 图片", &["png"])
            .set_file_name("atlas.png")
            .save_file()
        else {
            return;
        };
        self.export_to(&path);
    }

    fn export_to(&mut self, path: &Path) {
        let dpi = f32::from(self.state.project.page.dpi);
        let page = atlas_render::export::ExportPage {
            page_no: self.state.page_cursor,
            page_count: self.state.page_total().max(1),
            page_entry: self.state.current_page(),
            coverage: self.state.coverage_dataset(),
            basemap: self.state.basemap_image.as_ref(),
            tiles: self.state.tiles.as_deref(),
            icons: Some(&self.state.icon_images),
        };
        match atlas_render::export::export_png(
            &self.state.project,
            &self.state.datasets,
            dpi,
            path,
            page,
        ) {
            Ok(r) => {
                self.state.push_log(format!(
                    "已导出 {} · {}×{} px · {} ms",
                    r.path, r.width, r.height, r.millis
                ));
                self.state.status.message = "导出完成".to_string();
            }
            Err(e) => {
                self.state.push_log(format!("导出失败：{e}"));
                self.state.status.message = "导出失败".to_string();
            }
        }
    }

    /// 导出整本 PDF。放到后台线程：8 页 300 dpi 要十几秒，同步做会让窗口"未响应"。
    fn export_pdf_async(&mut self, path: std::path::PathBuf) {
        // 导出进行中再点一次会起第二个线程写同一个文件，两边都写坏。
        if self.state.export_job.is_some() {
            self.state.push_log("已有导出在进行，稍等");
            return;
        }
        let project = self.state.project.clone();
        let datasets = self.state.datasets.clone();
        let pages = self.state.page_index.clone();
        let coverage = self.state.coverage_dataset().cloned();
        let basemap = self.state.basemap_image.clone();
        let tiles = self.state.tiles.clone();
        // 图标数据跟着线程走：导出在线程里跑，不能借 self
        let icons = self.state.icon_images.clone();
        let dpi = f32::from(self.state.project.page.dpi);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let done = tx.clone();
            let r = atlas_render::export::export_pdf(
                &project,
                &datasets,
                dpi,
                &path,
                &pages,
                coverage.as_ref(),
                basemap.as_ref(),
                tiles.as_deref(),
                Some(&icons),
                |i, n| {
                    let _ = tx.send(crate::state::ExportMsg::Progress(i, n));
                },
            )
            .map(|r| format!("已导出 {} · {} 页 · {} ms", r.path, r.pages, r.millis));
            let _ = done.send(crate::state::ExportMsg::Done(r));
        });
        self.state.export_job = Some(crate::state::ExportJob {
            rx,
            label: "PDF".to_string(),
            done: 0,
            total: self.state.page_total().max(1) as usize,
        });
        self.state.push_log("开始导出 PDF…");
    }

    fn export_pdf_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name("atlas.pdf")
            .save_file()
        else {
            return;
        };
        self.export_pdf_async(path);
    }

    /// 拉一次后台导出的结果。
    fn poll_export_job(&mut self, ctx: &egui::Context) {
        use crate::state::ExportMsg;

        let mut finished: Option<Result<String, String>> = None;
        let mut status: Option<String> = None;
        if let Some(job) = &mut self.state.export_job {
            loop {
                match job.rx.try_recv() {
                    Ok(ExportMsg::Progress(i, n)) => {
                        job.done = i;
                        job.total = n;
                    }
                    Ok(ExportMsg::Done(r)) => {
                        finished = Some(r);
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    // 线程没了却没发结果：别让界面永远停在"正在导出"。
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = Some(Err("导出线程意外退出".to_string()));
                        break;
                    }
                }
            }
            status = Some(if job.total > 0 {
                format!("正在导出 {}… {}/{}", job.label, job.done, job.total)
            } else {
                format!("正在导出 {}…", job.label)
            });
        }

        if let Some(r) = finished {
            self.state.export_job = None;
            match r {
                Ok(msg) => {
                    self.state.push_log(msg);
                    self.state.status.message = "导出完成".to_string();
                }
                Err(e) => {
                    self.state.push_log(format!("导出失败：{e}"));
                    self.state.status.message = "导出失败".to_string();
                }
            }
        } else if let Some(s) = status {
            self.state.status.message = s;
        }
        if self.state.export_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn import_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("矢量数据", &["shp", "geojson", "json"])
            .set_title("导入矢量数据")
            .pick_file();
        if let Some(p) = picked {
            self.import(&p);
        }
    }

    fn import(&mut self, path: &Path) {
        match self.state.load_vector(path) {
            Ok(_) => {
                self.state.status.message = format!(
                    "已加载 {}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
            }
            Err(e) => {
                self.state.push_log(format!("加载失败：{e}"));
                self.state.status.message = "加载失败".to_string();
            }
        }
    }

    fn dispatch(&mut self, cmd: &'static str) {
        match cmd {
            "data.add" | "data.add_vector" => self.import_dialog(),
            "project.save" | "project.save_as" | "project.pack" => self.save_project_dialog(),
            "project.open" | "project.recent" => self.open_project_dialog(),
            "export.map" | "export.image" => self.export_png_dialog(),
            "export.pdf" => self.export_pdf_dialog(),
            // 页面查询与系列设置都在版式视图的右栏里，按钮只是把视图带过去。
            "atlas.wizard" | "layout.new" | "project.new_map" | "atlas.series" | "atlas.query" => {
                crate::panes::open_layout(&mut self.state);
            }
            // 「导出」在地图册功能组里，指的是整本 PDF，不是当前页 PNG。
            "atlas.export" | "export.atlas" => self.export_pdf_dialog(),
            "atlas.refresh" => {
                self.state.rebuild_pages();
                let n = self.state.page_total();
                self.state.push_log(format!("地图册已刷新：{n} 页"));
                self.state.status.message = format!("{n} 页");
            }
            "view.zoom_all" => {
                self.state.doc_mut().extent = crate::state::world_extent();
            }
            "view.zoom_in" => self.zoom(1.5),
            "view.zoom_out" => self.zoom(1.0 / 1.5),
            "view.graticule" => {
                let g = self.state.doc().show_graticule;
                self.state.doc_mut().show_graticule = !g;
                let msg = if g {
                    "经纬网：关"
                } else {
                    "经纬网：开"
                };
                self.state.push_log(msg);
            }
            "view.table" => {
                self.state.show_table = !self.state.show_table;
                // 打开时顺手展开当前图层，否则用户得先去左栏点一下
                if self.state.show_table && self.state.selected_layer.is_none() {
                    self.state.selected_layer = self.state.project.layers.last().map(|l| l.id);
                }
            }
            "select.clear" => self.state.clear_selection(),
            "doc.close" => {
                if self.state.tabs.len() > 1 {
                    let i = self.state.active_tab;
                    self.state.tabs.remove(i);
                    self.state.active_tab = self.state.active_tab.min(self.state.tabs.len() - 1);
                }
            }
            "help.about" => self
                .state
                .push_log("RustAtlas 0.2.0 · Rust + egui 0.38 · 里程碑 M1"),
            other => {
                let name = other.to_string();
                self.state.push_log(format!("{name}：尚未实现"));
                self.state.status.message = format!("{name} 尚未实现");
            }
        }
    }

    fn zoom(&mut self, factor: f64) {
        let doc = self.state.doc().extent;
        let area = self.last_central.max(egui::Vec2::splat(1.0));
        let screen = atlas_render::ScreenRect::new(0.0, 0.0, area.x, area.y);
        let view = atlas_render::View {
            extent: doc,
            screen,
        };
        self.state.doc_mut().extent = view.zoomed_at(area.x * 0.5, area.y * 0.5, factor).extent;
    }

    /// 拖进来的文件直接当矢量数据加载；悬停时给提示，否则用户不知道窗口收不收。
    fn handle_drops(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());

        if hovering {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop_overlay"),
            ));
            let rect = ctx.content_rect();
            painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(40));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "松开以导入矢量数据（.shp）",
                egui::FontId::proportional(18.0),
                egui::Color32::WHITE,
            );
        }

        for p in dropped {
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            // .dbf/.shx/.prj 是伴生文件，跟着 .shp 一起拖进来时静默忽略。
            if matches!(
                ext.as_str(),
                "dbf" | "shx" | "prj" | "sbn" | "sbx" | "cpg" | "xml"
            ) {
                continue;
            }
            self.import(&p);
        }
    }

    fn show_doc(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("doc_tabs")
            .exact_size(28.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(RIBBON_BG))
            .show(ui, |ui| {
                crate::panes::doc_tabs(ui, &mut self.state);
            });

        // 底部属性表也自己切，理由同左右栏：`Panel` 的高度取的是内容 min_rect，
        // 表格一高就把表头挤出可视区（底边固定 → 顶部被裁）。这里高度来自
        // `state.table_h`，拖动改它。
        let mut doc_rect = ui.available_rect_before_wrap();
        if self.state.show_table {
            let h = table_height(doc_rect.height(), self.state.table_h);
            let table_rect = egui::Rect::from_min_max(
                egui::pos2(doc_rect.min.x, doc_rect.max.y - h),
                doc_rect.max,
            );
            {
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("attr_table")
                        .max_rect(table_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.shrink_clip_rect(table_rect);
                egui::Frame::NONE
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0, BORDER))
                    .show(&mut child, |ui| {
                        ui.set_width(table_rect.width());
                        crate::panes::attribute_table(ui, &mut self.state);
                    });
            }
            let edge = table_rect.min.y;
            if let Some(d) = drag_handle_h(ui, "sep_table", edge, doc_rect.x_range()) {
                self.state.table_h = nudge_width(self.state.table_h, -d, 90.0, 900.0);
            }
            doc_rect.max.y = table_rect.min.y;
        }

        {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("doc_body")
                    .max_rect(doc_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.shrink_clip_rect(doc_rect);
            match self.state.doc().kind {
                DocKind::Map => crate::canvas::show(&mut child, &mut self.state),
                DocKind::Layout => crate::layout::show(&mut child, &mut self.state),
            }
        }
    }
}

/// 拖动分隔条之后的栏宽：夹在 [min, max] 内，拖到底也不会把栏拖没。
fn nudge_width(cur: f32, delta: f32, min: f32, max: f32) -> f32 {
    (cur + delta).clamp(min, max)
}

/// 三栏宽度分配：左、右两栏各按自己的愿望值，但**必须**给中央区留下余量。
///
/// 早先是两个独立上限（`min(左, 0.45×宽)` 与 `min(右, 0.55×宽)`），
/// 加起来正好 100% —— 两栏都拖到顶时中央区宽 0，`Rect::from_min_max` 拿到
/// min.x > max.x 的倒置矩形，地图整块消失，还会连带后面的裁剪计算出怪值。
fn split_widths(body: f32, want_left: f32, want_right: f32) -> (f32, f32) {
    // 中央区最少留 120：再窄连一条比例尺都放不下
    const MIN_CENTER: f32 = 120.0;
    let avail = (body - MIN_CENTER).max(0.0);
    let want_sum = want_left + want_right;
    if want_sum <= avail || want_sum <= 0.0 {
        (want_left, want_right)
    } else {
        // 两个愿望按比例缩放，保证加起来不超过 avail
        let k = avail / want_sum;
        (want_left * k, want_right * k)
    }
}

/// 属性表高度：不超过可用高度，正常窗口下尊重用户拖动。
///
/// `min(0.7×可用高).max(90)` 在矮窗口里会算出比可用空间还高的表 —— 后面那句
/// `doc_rect.max.y = table_rect.min.y` 于是把地图区压成负高度。
fn table_height(avail_h: f32, want: f32) -> f32 {
    const MIN_H: f32 = 90.0;
    let cap = (avail_h * 0.7).max(0.0);
    want.min(cap).max(MIN_H.min(avail_h)).min(avail_h)
}

/// 横分隔条（属性表上方），返回本帧的竖向拖动量。
fn drag_handle_h(ui: &mut egui::Ui, id: &str, edge_y: f32, x: egui::Rangef) -> Option<f32> {
    let rect = egui::Rect::from_x_y_ranges(x, edge_y - 3.0..=edge_y + 3.0);
    let resp = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click_and_drag());
    let stroke = if resp.hovered() || resp.dragged() {
        egui::Stroke::new(2.0, atlas_ui::ACCENT)
    } else {
        egui::Stroke::new(1.0, BORDER)
    };
    ui.painter().hline(x, edge_y, stroke);
    if resp.dragged() {
        Some(resp.drag_delta().y)
    } else {
        None
    }
}

/// 画一条可拖的竖分隔条，返回本帧的水平拖动量（没拖就是 None）。
///
/// `sign` 决定"往右拖是变宽还是变窄"：左侧面板的右边线往右拖是变宽（-1），
/// 右侧面板的左边线往右拖是变窄（+1）。
fn drag_handle(ui: &mut egui::Ui, id: &str, edge_x: f32, y: egui::Rangef) -> Option<f32> {
    // 6px 宽的热区骑在边线上：太窄抓不住，太宽会挡住面板边缘的按钮
    let rect = egui::Rect::from_x_y_ranges(edge_x - 3.0..=edge_x + 3.0, y);
    let resp = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click_and_drag());
    let p = ui.painter();
    let stroke = if resp.hovered() || resp.dragged() {
        egui::Stroke::new(2.0, atlas_ui::ACCENT)
    } else {
        egui::Stroke::new(1.0, BORDER)
    };
    p.vline(edge_x, y, stroke);
    if resp.dragged() {
        Some(resp.drag_delta().x)
    } else {
        None
    }
}

impl eframe::App for RustAtlas {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frames += 1;
        self.tick(&ctx);
        self.state.ensure_icons(&ctx);
        self.maybe_snapshot(&ctx);
        self.handle_drops(&ctx);

        egui::Panel::top("ribbon_tabs")
            .exact_size(atlas_ui::ribbon::TAB_BAR_HEIGHT)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(RIBBON_BG))
            .show(ui, |ui| {
                if let Some(i) =
                    atlas_ui::ribbon::tabs(ui, &crate::panes::RIBBON_TABS, self.state.active_ribbon)
                {
                    self.state.active_ribbon = i;
                }
            });

        let groups = crate::panes::ribbon_groups(self.state.active_ribbon);
        let mut cmd = None;
        egui::Panel::top("ribbon_body")
            .exact_size(atlas_ui::ribbon::BODY_HEIGHT)
            .frame(
                egui::Frame::NONE
                    .fill(atlas_ui::PANEL)
                    .inner_margin(Margin::symmetric(0, 4))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ui, |ui| {
                cmd = atlas_ui::ribbon::body(ui, &groups);
            });
        if let Some(c) = cmd {
            self.dispatch(c);
        }

        egui::Panel::bottom("status")
            .exact_size(24.0)
            .frame(
                egui::Frame::NONE
                    .fill(RIBBON_BG)
                    .inner_margin(Margin::symmetric(8, 0))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ui, |ui| {
                crate::panes::status(ui, &self.state);
            });

        // 三块栏位自己切，不用 `egui::Panel`。
        //
        // `Panel` 返回的矩形取的是**内容的 min_rect**：右栏里只要有一行比栏宽
        // （要素属性里的长编码就是），内容 rect 就撑到 800 多，egui 再按"右侧固定"
        // 把它压回 304 宽 —— 结果整条栏被顶到窗口外面，屏幕上只剩一条缝，
        // 看着就像"内容整体左移、文字被切掉左半"。
        // 自己切 rect 就没有这种反馈回路：宽度是多少就画多少，超出的按 clip 掉。
        let body = ui.available_rect_before_wrap();
        let (lw, rw) = split_widths(body.width(), self.state.left_w, self.state.right_w);
        let left_rect = egui::Rect::from_min_max(body.min, egui::pos2(body.min.x + lw, body.max.y));
        let right_rect =
            egui::Rect::from_min_max(egui::pos2(body.max.x - rw, body.min.y), body.max);
        let center_rect = egui::Rect::from_min_max(
            egui::pos2(left_rect.max.x, body.min.y),
            egui::pos2(right_rect.min.x, body.max.y),
        );

        let side_frame = |fill: egui::Color32| {
            egui::Frame::NONE
                .fill(fill)
                .inner_margin(Margin::symmetric(8, 6))
                .stroke(Stroke::new(1.0, BORDER))
        };

        {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("col_left")
                    .max_rect(left_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.shrink_clip_rect(left_rect);
            side_frame(PANEL).show(&mut child, |ui| {
                ui.set_width(left_rect.width() - 18.0);
                crate::panes::left(ui, &mut self.state);
            });
        }
        {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("col_right")
                    .max_rect(right_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.shrink_clip_rect(right_rect);
            side_frame(PANEL).show(&mut child, |ui| {
                ui.set_width(right_rect.width() - 18.0);
                crate::panes::right(ui, &mut self.state);
            });
        }

        if let Some(cmd) = self.state.pending_command.take() {
            self.dispatch(cmd);
        }

        if self.state.export_request {
            self.state.export_request = false;
            self.export_png_dialog();
        }
        self.poll_export_job(&ctx);

        {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("col_center")
                    .max_rect(center_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.shrink_clip_rect(center_rect);
            self.last_central = center_rect.size();
            self.show_doc(&mut child);
        }

        // 把手压在最上层：鼠标能稳定抓到，且不挡面板里的内容
        for (id, edge, sign) in [
            ("sep_left", left_rect.max.x, 1.0f32),
            ("sep_right", right_rect.min.x, -1.0f32),
        ] {
            if let Some(d) = drag_handle(ui, id, edge, body.y_range()) {
                if sign > 0.0 {
                    self.state.left_w = nudge_width(self.state.left_w, d, 180.0, 520.0);
                } else {
                    self.state.right_w = nudge_width(self.state.right_w, -d, 240.0, 720.0);
                }
            }
        }

        // 根 Ui 的游标挪到底，免得后面的代码以为还有空间可用
        ui.advance_cursor_after_rect(body);
    }
}
