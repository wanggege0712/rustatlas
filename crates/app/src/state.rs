//! 应用状态：文档 tab、选择、面板开关、状态栏。

use std::collections::VecDeque;

use atlas_core::{BBox, LayerId, Project};
use atlas_render::project;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DocKind {
    Map,
    Layout,
}

impl DocKind {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Map => atlas_ui::icons::MAP_TRIFOLD,
            Self::Layout => atlas_ui::icons::SQUARE,
        }
    }
}

pub struct DocTab {
    pub kind: DocKind,
    pub title: String,
    pub dirty: bool,
    /// 视图范围（Web Mercator 归一化坐标）。
    pub extent: BBox,
    pub show_graticule: bool,
}

impl DocTab {
    pub fn map(title: &str) -> Self {
        Self {
            kind: DocKind::Map,
            title: title.to_owned(),
            dirty: false,
            extent: world_extent(),
            show_graticule: true,
        }
    }
}

/// 世界全图（经度 -180..180，纬度 84..-58），留出顶部空间。
pub fn world_extent() -> BBox {
    let [x0, y0] = project(-180.0, 84.0);
    let [x1, y1] = project(180.0, -58.0);
    BBox::new(x0, y0, x1, y1)
}

#[derive(Clone, Debug)]
pub struct StatusInfo {
    pub scale_denominator: f64,
    pub zoom_level: f64,
    pub azimuth: f64,
    pub pitch: f64,
    pub lon: f64,
    pub lat: f64,
    pub crs: String,
    pub selected_features: usize,
    pub frame_ms: f32,
    pub fps: f32,
    pub gpu_jobs: usize,
    pub message: String,
}

impl Default for StatusInfo {
    fn default() -> Self {
        Self {
            scale_denominator: 0.0,
            zoom_level: 0.0,
            azimuth: 0.0,
            pitch: 0.0,
            lon: 0.0,
            lat: 0.0,
            crs: "WGS 84 / Web Mercator".to_owned(),
            selected_features: 0,
            frame_ms: 0.0,
            fps: 0.0,
            gpu_jobs: 0,
            message: "就绪".to_owned(),
        }
    }
}

pub struct AppState {
    pub project: Project,
    pub tabs: Vec<DocTab>,
    pub active_tab: usize,
    pub active_ribbon: usize,
    /// 左栏 0 = 图层，1 = 浏览器
    pub left_tab: usize,
    pub selected_layer: Option<LayerId>,
    pub layer_filter: String,
    pub tool_filter: String,
    pub atlas_open: bool,
    pub plugin_open: bool,
    pub geo_open: bool,
    pub basemap: usize,
    pub basemap_open: bool,
    pub status: StatusInfo,
    pub log: VecDeque<String>,
    pub frame_times: VecDeque<f32>,
    pub last_interaction: f64,
}

impl AppState {
    pub fn new() -> Self {
        let project = crate::demo::demo_project();
        let selected = project
            .layers
            .iter()
            .find(|l| l.name == "Countries")
            .map(|l| l.id);
        Self {
            tabs: vec![DocTab::map("World")],
            active_tab: 0,
            active_ribbon: 1,
            left_tab: 0,
            selected_layer: selected,
            layer_filter: String::new(),
            tool_filter: String::new(),
            atlas_open: true,
            plugin_open: false,
            geo_open: true,
            basemap: 1,
            basemap_open: false,
            status: StatusInfo::default(),
            log: VecDeque::new(),
            frame_times: VecDeque::with_capacity(64),
            last_interaction: 0.0,
            project,
        }
    }

    pub fn doc(&self) -> &DocTab {
        &self.tabs[self.active_tab.min(self.tabs.len() - 1)]
    }

    pub fn doc_mut(&mut self) -> &mut DocTab {
        let i = self.active_tab.min(self.tabs.len() - 1);
        &mut self.tabs[i]
    }

    pub fn layer(&self, id: LayerId) -> Option<&atlas_core::Layer> {
        self.project.layers.iter().find(|l| l.id == id)
    }

    pub fn push_log(&mut self, msg: impl Into<String>) {
        self.log.push_front(msg.into());
        while self.log.len() > 200 {
            self.log.pop_back();
        }
    }

    /// 图层在面板里的显示顺序：绘制顺序的逆序（上层在上）。
    pub fn layers_top_down(&self) -> Vec<LayerId> {
        self.project.layers.iter().rev().map(|l| l.id).collect()
    }

    pub fn move_layer(&mut self, id: LayerId, dir: i32) {
        let Some(idx) = self.project.layers.iter().position(|l| l.id == id) else {
            return;
        };
        let n = self.project.layers.len();
        let target = match dir {
            -1 => idx + 1,
            1 => idx.saturating_sub(1),
            _ => return,
        };
        if target < n && target != idx {
            self.project.layers.swap(idx, target);
        }
    }

    pub fn layer_to_top(&mut self, id: LayerId) {
        if let Some(idx) = self.project.layers.iter().position(|l| l.id == id) {
            let l = self.project.layers.remove(idx);
            self.project.layers.push(l);
        }
    }

    pub fn layer_to_bottom(&mut self, id: LayerId) {
        if let Some(idx) = self.project.layers.iter().position(|l| l.id == id) {
            let l = self.project.layers.remove(idx);
            self.project.layers.insert(0, l);
        }
    }
}
