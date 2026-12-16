#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod demo;
mod egui_canvas;
mod layout;
mod panes;
mod state;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 640.0])
            .with_min_inner_size([900.0, 600.0])
            // 版本号写进标题：排查"改了怎么还是老样子"时，一眼能确认跑的是哪一版
            .with_title(format!(
                "RustAtlas {} — World Atlas",
                env!("CARGO_PKG_VERSION")
            )),
        ..Default::default()
    };
    eframe::run_native(
        "RustAtlas",
        options,
        Box::new(|cc| Ok(Box::new(app::RustAtlas::new(cc)))),
    )
}
