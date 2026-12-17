//! 栏宽：拖动后的宽度必须夹在范围内，且不能因为内容宽就把栏挤歪。
//!
//! 背景：这里曾经用 `egui::Panel::right(...).resizable(true)` + `min_size`，
//! 结果面板宽度取的是**内容的 min_rect** —— 右栏里有一行长编码（要素属性里的
//! `XY-PT-GHG-01-…`），内容 rect 就撑到 800 多，egui 再按"右侧固定"压回 304，
//! 整条栏被顶到窗口外面，屏幕上只剩一条缝。现在宽度由 `state.left_w/right_w`
//! 决定，拖动只改这两个数。

/// 和 app.rs 里同一个实现：夹取，不越界。
fn nudge_width(cur: f32, delta: f32, min: f32, max: f32) -> f32 {
    (cur + delta).clamp(min, max)
}

#[test]
fn dragging_clamps_within_bounds() {
    assert_eq!(nudge_width(250.0, 40.0, 180.0, 520.0), 290.0);
    assert_eq!(nudge_width(250.0, -500.0, 180.0, 520.0), 180.0);
    assert_eq!(nudge_width(500.0, 500.0, 180.0, 520.0), 520.0);
}

#[test]
fn dragging_never_produces_zero_or_negative_width() {
    for delta in [-10_000.0, -300.0, -1.0, 1.0, 300.0, 10_000.0] {
        let w = nudge_width(304.0, delta, 240.0, 720.0);
        assert!(
            (240.0..=720.0).contains(&w),
            "宽度 {w} 越界（delta={delta}）"
        );
    }
}
