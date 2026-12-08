//! eframe 外壳：把 Ribbon、三栏、文档区、状态栏装起来。

use atlas_ui::{BORDER, PANEL, RIBBON_BG};
use egui::{Margin, Stroke};

use crate::state::{AppState, DocKind};

pub struct RustAtlas {
    pub state: AppState,
    last_central: egui::Vec2,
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
        state.push_log("RustAtlas 0.1.0 启动（M0 外壳）");
        let _ = &fonts;
        Self {
            state,
            last_central: egui::Vec2::new(1200.0, 700.0),
        }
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

    fn dispatch(&mut self, cmd: &'static str) {
        match cmd {
            "atlas.wizard" | "layout.new" | "project.new_map" => {
                crate::panes::open_layout(&mut self.state);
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
            "select.clear" => {
                self.state.status.selected_features = 0;
            }
            "doc.close" => {
                if self.state.tabs.len() > 1 {
                    let i = self.state.active_tab;
                    self.state.tabs.remove(i);
                    self.state.active_tab = self.state.active_tab.min(self.state.tabs.len() - 1);
                }
            }
            "help.about" => self
                .state
                .push_log("RustAtlas 0.1.0 · Rust + egui 0.38 · 里程碑 M0"),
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

    fn show_doc(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("doc_tabs")
            .exact_size(28.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(RIBBON_BG))
            .show(ui, |ui| {
                crate::panes::doc_tabs(ui, &mut self.state);
            });
        match self.state.doc().kind {
            DocKind::Map => crate::canvas::show(ui, &mut self.state),
            DocKind::Layout => crate::panes::layout_placeholder(ui, &mut self.state),
        }
    }
}

impl eframe::App for RustAtlas {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);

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

        egui::Panel::left("layers")
            .default_size(250.0)
            .resizable(true)
            .frame(
                egui::Frame::NONE
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(8, 6)),
            )
            .show(ui, |ui| {
                crate::panes::left(ui, &mut self.state);
            });

        egui::Panel::right("tools")
            .default_size(304.0)
            .resizable(true)
            .frame(
                egui::Frame::NONE
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(8, 6)),
            )
            .show(ui, |ui| {
                crate::panes::right(ui, &mut self.state);
            });

        egui::CentralPanel::no_frame().show(ui, |ui| {
            self.last_central = ui.available_size();
            self.show_doc(ui);
        });
    }
}

impl Default for RustAtlas {
    fn default() -> Self {
        unreachable!("RustAtlas 需要 CreationContext 才能装配字体")
    }
}
