//! 面板能不能拖动改宽度 —— 用 egui 的无窗口模式真拖一遍。
//!
//! 这一条不能靠肉眼："拖不动"到底是没接 resizable，还是热区太窄摸不到，
//! 只有把指针事件喂进 `Context` 才能分辨。这里喂一次完整的按下-移动-抬起，
//! 断言面板宽度确实变了。

use egui::{Event, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

fn input_with(events: Vec<Event>, size: egui::Vec2) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    }
}

/// 在左侧放一个 resizable 面板，把水平拖动喂进去，返回最终宽度。
fn width_after_drag(start_x: f32, end_x: f32) -> f32 {
    let ctx = egui::Context::default();
    let size = vec2(1280.0, 800.0);
    let mut measured = 0.0f32;

    for frame in 0..6 {
        let mut events = Vec::new();
        let start = pos2(start_x, 400.0);
        let end = pos2(end_x, 400.0);
        match frame {
            1 => events.push(Event::PointerMoved(start)),
            2 => {
                events.push(Event::PointerMoved(start));
                events.push(Event::PointerButton {
                    pos: start,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                });
            }
            3 => events.push(Event::PointerMoved(pos2(
                start.x + (end.x - start.x) * 0.5,
                400.0,
            ))),
            4 => events.push(Event::PointerMoved(end)),
            5 => {
                events.push(Event::PointerMoved(end));
                events.push(Event::PointerButton {
                    pos: end,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                });
            }
            _ => {}
        }
        let mut out = ctx.run_ui(input_with(events, size), |ui| {
            let r = egui::Panel::left("layers")
                .default_size(250.0)
                .min_size(180.0)
                .max_size(600.0)
                .resizable(true)
                .show(ui, |ui| {
                    ui.label("图层");
                });
            measured = r.response.rect.width();
            ui.label("中央");
        });
        // 贴图增量必须处理掉，否则 epaint 的 Drop 会 panic
        out.textures_delta.clear();
    }
    measured
}

#[test]
fn dragging_the_separator_resizes_a_left_panel() {
    let w = width_after_drag(250.0, 420.0);
    // 拖动生效的判据是"宽度离开了默认值，且落在设定范围内"。
    // 方向取决于抓的是分隔线哪一侧，不能假设一定变宽。
    assert!(
        (w - 250.0).abs() > 1.0,
        "拖了分隔线，宽度还是 {w} —— resizable 没接上"
    );
    assert!((180.0..=600.0).contains(&w), "宽度 {w} 跑出 min/max 之外");
}
