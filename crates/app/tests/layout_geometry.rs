//! 面板几何：无论栏宽怎么拖、窗口多窄，中央区都必须保住一个正宽度。
//!
//! 这里曾经是两个独立的上限（左 0.45、右 0.55），加起来正好 100% ——
//! 两栏都拖到顶时中央区宽度是 0，`Rect::from_min_max` 拿到 min.x > max.x
//! 的倒置矩形，地图整块消失。

/// 与 app.rs 中同一套算法：两栏各按比例取上限，但**必须**给中央区留出余量。
fn split_widths(body: f32, want_left: f32, want_right: f32) -> (f32, f32, f32) {
    // 中央区最少留 120 逻辑像素：再窄也放不下一条比例尺，等于没画
    const MIN_CENTER: f32 = 120.0;
    let avail = (body - MIN_CENTER).max(0.0);
    // 两个愿望按比例缩放，保证加起来不超过 avail
    let want_sum = want_left + want_right;
    let (l, r) = if want_sum <= avail || want_sum <= 0.0 {
        (want_left, want_right)
    } else {
        let k = avail / want_sum;
        (want_left * k, want_right * k)
    };
    (l, r, body - l - r)
}

#[test]
fn both_panels_at_max_still_leave_a_center() {
    let (l, r, c) = split_widths(800.0, 520.0, 720.0);
    assert!(l > 0.0 && r > 0.0);
    assert!(c >= 120.0, "中央区只有 {c} 宽（左 {l} / 右 {r}）");
}

#[test]
fn center_never_negative_on_tiny_windows() {
    for body in [200.0, 320.0, 400.0, 640.0, 1280.0, 2560.0] {
        let (l, r, c) = split_widths(body, 250.0, 304.0);
        assert!(c >= 0.0, "body={body} 时中央区宽 {c}");
        assert!(
            (l + r + c - body).abs() < 1e-3,
            "body={body} 三段之和不等于总宽"
        );
    }
}

#[test]
fn normal_widths_are_untouched() {
    let (l, r, c) = split_widths(1280.0, 250.0, 304.0);
    assert_eq!((l, r), (250.0, 304.0), "空间够的时候不该缩放");
    assert_eq!(c, 1280.0 - 250.0 - 304.0);
}

/// 属性表高度：矮窗口里 0.7×可用高 可能比下限 90 还小，
/// `min(0.7h).max(90)` 会算出一个比可用空间还高的表，把地图压成负高度。
fn table_height(avail_h: f32, want: f32) -> f32 {
    const MIN_H: f32 = 90.0;
    let cap = (avail_h * 0.7).max(0.0);
    // 下限也要让位于可用空间：窗口本身比 90 还矮时只能照实际给
    want.min(cap).max(MIN_H.min(avail_h)).min(avail_h)
}

#[test]
fn table_height_never_exceeds_available_space() {
    for h in [40.0, 90.0, 200.0, 480.0, 1200.0] {
        let t = table_height(h, 190.0);
        assert!(t <= h, "可用高 {h}，表却要 {t}");
        assert!(t >= 0.0);
    }
}

#[test]
fn table_height_respects_user_drag_in_normal_windows() {
    assert_eq!(table_height(800.0, 190.0), 190.0);
    assert_eq!(table_height(800.0, 900.0), 560.0); // 封顶在 0.7×800
}
