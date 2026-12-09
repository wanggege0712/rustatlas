//! 点符号的几何。
//!
//! 屏幕预览和导出走同一个函数 —— 形状规则只写一份，否则两边画出来的
//! 三角和菱形迟早长得不一样。

use atlas_core::PointShape;

use crate::canvas::Canvas;
use atlas_core::Rgba;

/// 形状的外轮廓，可能由多个互不相连的环组成（机身、镜头、旗杆各不相同）。
///
/// 面积按圆对齐：方块边长取 1.72r、三角外接半径取 1.25r、十字臂长 1.05r，
/// 这样几种形状看起来"一样重"，不会方块特别大、三角特别小。
/// 圆不在这里给顶点 —— 它走 `fill_circle`，抗锯齿更好。
pub fn rings(shape: PointShape, ctr: [f32; 2], r: f32) -> Vec<Vec<[f32; 2]>> {
    let one = |pts: Vec<[f32; 2]>| vec![pts];
    let (cx, cy) = (ctr[0], ctr[1]);
    match shape {
        PointShape::Circle => Vec::new(),
        PointShape::Square => {
            let h = r * 0.86;
            one(vec![
                [cx - h, cy - h],
                [cx + h, cy - h],
                [cx + h, cy + h],
                [cx - h, cy + h],
            ])
        }
        PointShape::Triangle => {
            let rr = r * 1.25;
            // 顶点朝上：先给 -90°，视觉上比朝下的三角稳
            one((0..3)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 3.0;
                    [cx + rr * a.cos(), cy + rr * a.sin()]
                })
                .collect())
        }
        PointShape::Diamond => {
            let rr = r * 1.2;
            one(vec![
                [cx, cy - rr],
                [cx + rr, cy],
                [cx, cy + rr],
                [cx - rr, cy],
            ])
        }
        PointShape::Warning => {
            // 警示符的轮廓就是个三角，和 Triangle 同一套顶点
            let rr = r * 1.25;
            one((0..3)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 3.0;
                    [cx + rr * a.cos(), cy + rr * a.sin()]
                })
                .collect())
        }
        PointShape::Cross => {
            let arm = r * 1.05;
            let w = r * 0.38;
            one(vec![
                [cx - w, cy - arm],
                [cx + w, cy - arm],
                [cx + w, cy - w],
                [cx + arm, cy - w],
                [cx + arm, cy + w],
                [cx + w, cy + w],
                [cx + w, cy + arm],
                [cx - w, cy + arm],
                [cx - w, cy + w],
                [cx - arm, cy + w],
                [cx - arm, cy - w],
                [cx - w, cy - w],
            ])
        }
        PointShape::House => {
            // 一个多边形画完：两侧墙 + 屋脊
            one(vec![
                [cx - r * 0.72, cy + r * 0.55],
                [cx + r * 0.72, cy + r * 0.55],
                [cx + r * 0.72, cy - r * 0.05],
                [cx, cy - r * 0.80],
                [cx - r * 0.72, cy - r * 0.05],
            ])
        }
        PointShape::Camera => {
            // 三块：机身、镜头（朝左上张开）、底座
            vec![
                vec![
                    [cx - r * 0.30, cy - r * 0.34],
                    [cx + r * 0.72, cy - r * 0.34],
                    [cx + r * 0.72, cy + r * 0.34],
                    [cx - r * 0.30, cy + r * 0.34],
                ],
                vec![
                    [cx - r * 0.30, cy - r * 0.20],
                    [cx - r * 0.92, cy - r * 0.52],
                    [cx - r * 0.92, cy + r * 0.52],
                    [cx - r * 0.30, cy + r * 0.20],
                ],
                vec![
                    [cx + r * 0.02, cy + r * 0.34],
                    [cx + r * 0.30, cy + r * 0.34],
                    [cx + r * 0.30, cy + r * 0.72],
                    [cx + r * 0.02, cy + r * 0.72],
                ],
            ]
        }
        PointShape::Flag => {
            // 旗杆 + 旗面，中间留缝，even-odd 填充下互不影响
            vec![
                vec![
                    [cx - r * 0.62, cy - r * 0.80],
                    [cx - r * 0.46, cy - r * 0.80],
                    [cx - r * 0.46, cy + r * 0.80],
                    [cx - r * 0.62, cy + r * 0.80],
                ],
                vec![
                    [cx - r * 0.46, cy - r * 0.80],
                    [cx + r * 0.78, cy - r * 0.46],
                    [cx - r * 0.46, cy - r * 0.10],
                ],
            ]
        }
    }
}

/// 画一个点符号。圆走 `fill_circle`（抗锯齿更好），其余走多边形。
#[allow(clippy::too_many_arguments)]
pub fn draw_point(
    c: &mut dyn Canvas,
    shape: PointShape,
    icon: Option<&str>,
    ctr: [f32; 2],
    r: f32,
    fill: Rgba,
    stroke: Rgba,
    stroke_w: f32,
) {
    // 有图标就按图片画，形状退居其次：用户选了专用符号，不该再叠一个三角上去
    if let Some(key) = icon {
        c.icon_image(
            key,
            crate::canvas::RectPx::new(ctr[0] - r, ctr[1] - r, r * 2.0, r * 2.0),
        );
        return;
    }
    let has_stroke = stroke_w > 0.0 && stroke.a > 0;
    if shape == PointShape::Circle {
        c.fill_circle(ctr, r, fill);
        if has_stroke {
            c.stroke_circle(ctr, r, stroke, stroke_w);
        }
        return;
    }
    let rings = rings(shape, ctr, r);
    c.fill_poly(&rings, fill);
    if has_stroke {
        c.stroke_poly(&rings, stroke, stroke_w);
    }
    if shape == PointShape::Warning {
        // 感叹号用描边色画：警示牌是黄底黑边黑符，这里跟着用户的描边色走
        let ink = if stroke.a > 0 { stroke } else { fill };
        // 小尺寸下（图例里的符号只有 2 mm 半径）竖线和点会糊成一团，
        // 小于 3px 就只留一个点，轮廓还能认出来是警示符。
        if r >= 3.0 {
            let bar = (r * 0.17).max(1.0);
            c.stroke_line(
                &[[ctr[0], ctr[1] - r * 0.42], [ctr[0], ctr[1] + r * 0.06]],
                ink,
                bar,
            );
            c.fill_circle([ctr[0], ctr[1] + r * 0.36], (r * 0.11).max(0.8), ink);
        } else {
            c.fill_circle([ctr[0], ctr[1] + r * 0.10], (r * 0.26).max(0.9), ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atlas_core::PointShape;

    /// 单环形状的顶点数；多环形状返回每环点数。
    fn counts(shape: PointShape) -> Vec<usize> {
        rings(shape, [0.0, 0.0], 5.0)
            .iter()
            .map(|r| r.len())
            .collect()
    }

    #[test]
    fn rings_have_expected_vertex_counts() {
        assert_eq!(counts(PointShape::Square), vec![4]);
        assert_eq!(counts(PointShape::Triangle), vec![3]);
        assert_eq!(counts(PointShape::Diamond), vec![4]);
        // 警示符复用三角轮廓，十字是 12 个顶点
        assert_eq!(counts(PointShape::Warning), vec![3]);
        assert_eq!(counts(PointShape::Cross), vec![12]);
        // 三个图形符号都是多环：房子一个连通轮廓，摄像头三块，旗帜两块
        assert_eq!(counts(PointShape::House), vec![5]);
        assert_eq!(counts(PointShape::Camera), vec![4, 4, 4]);
        assert_eq!(counts(PointShape::Flag), vec![4, 3]);
        // 圆不给顶点：走 fill_circle
        assert!(counts(PointShape::Circle).is_empty());
    }

    #[test]
    fn rings_stay_within_reach() {
        // 每种形状都是"外接圆半径 r 的替代品"，顶点不该跑到 1.3r 之外 ——
        // 否则换个形状，点就突然变大一倍。
        //
        // 这里不检查包围盒居中：三角形按外接圆摆（地图符号的惯例），
        // 包围盒本来就偏上；只有方块和菱形是上下对称的。
        for shape in [
            PointShape::Square,
            PointShape::Triangle,
            PointShape::Diamond,
            PointShape::Warning,
            PointShape::Cross,
            PointShape::House,
            PointShape::Camera,
            PointShape::Flag,
        ] {
            for p in rings(shape, [0.0, 0.0], 4.0).into_iter().flatten() {
                let d = (p[0] * p[0] + p[1] * p[1]).sqrt();
                assert!(d <= 4.0 * 1.3 + 0.01, "{shape:?} 顶点超出 1.3r：{d}");
            }
        }
    }

    #[test]
    fn triangle_points_up() {
        // 第一个顶点在中心上方（屏幕坐标 y 向下，所以是更小的 y）
        let pts = rings(PointShape::Triangle, [0.0, 0.0], 5.0).remove(0);
        assert!(pts[0][1] < 0.0, "三角应朝上，实际首点 {:?}", pts[0]);
    }
}
