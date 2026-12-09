//! 点符号的几何。
//!
//! 屏幕预览和导出走同一个函数 —— 形状规则只写一份，否则两边画出来的
//! 三角和菱形迟早长得不一样。

use atlas_core::PointShape;

use crate::canvas::Canvas;
use atlas_core::Rgba;

/// 形状的外轮廓顶点（以 `ctr` 为中心，外接半径 `r`）。
///
/// 面积按圆对齐：方块边长取 1.72r、三角外接半径取 1.25r，
/// 这样四种形状看起来"一样重"，不会方块特别大、三角特别小。
pub fn ring(shape: PointShape, ctr: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    let (cx, cy) = (ctr[0], ctr[1]);
    match shape {
        PointShape::Circle => vec![],
        PointShape::Square => {
            let h = r * 0.86;
            vec![
                [cx - h, cy - h],
                [cx + h, cy - h],
                [cx + h, cy + h],
                [cx - h, cy + h],
            ]
        }
        PointShape::Triangle => {
            let rr = r * 1.25;
            // 顶点朝上：先给 -90°，视觉上比朝下的三角稳
            (0..3)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 3.0;
                    [cx + rr * a.cos(), cy + rr * a.sin()]
                })
                .collect()
        }
        PointShape::Diamond => {
            let rr = r * 1.2;
            vec![[cx, cy - rr], [cx + rr, cy], [cx, cy + rr], [cx - rr, cy]]
        }
    }
}

/// 画一个点符号。圆走 `fill_circle`（抗锯齿更好），其余走多边形。
pub fn draw_point(
    c: &mut dyn Canvas,
    shape: PointShape,
    ctr: [f32; 2],
    r: f32,
    fill: Rgba,
    stroke: Rgba,
    stroke_w: f32,
) {
    let has_stroke = stroke_w > 0.0 && stroke.a > 0;
    if shape == PointShape::Circle {
        c.fill_circle(ctr, r, fill);
        if has_stroke {
            c.stroke_circle(ctr, r, stroke, stroke_w);
        }
        return;
    }
    let rings = vec![ring(shape, ctr, r)];
    c.fill_poly(&rings, fill);
    if has_stroke {
        c.stroke_poly(&rings, stroke, stroke_w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atlas_core::PointShape;

    #[test]
    fn rings_have_expected_vertex_counts() {
        assert_eq!(ring(PointShape::Square, [0.0, 0.0], 5.0).len(), 4);
        assert_eq!(ring(PointShape::Triangle, [0.0, 0.0], 5.0).len(), 3);
        assert_eq!(ring(PointShape::Diamond, [0.0, 0.0], 5.0).len(), 4);
        // 圆不给顶点：走 fill_circle
        assert!(ring(PointShape::Circle, [0.0, 0.0], 5.0).is_empty());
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
        ] {
            for p in ring(shape, [0.0, 0.0], 4.0) {
                let d = (p[0] * p[0] + p[1] * p[1]).sqrt();
                assert!(d <= 4.0 * 1.3 + 0.01, "{shape:?} 顶点超出 1.3r：{d}");
            }
        }
    }

    #[test]
    fn triangle_points_up() {
        // 第一个顶点在中心上方（屏幕坐标 y 向下，所以是更小的 y）
        let pts = ring(PointShape::Triangle, [0.0, 0.0], 5.0);
        assert!(pts[0][1] < 0.0, "三角应朝上，实际首点 {:?}", pts[0]);
    }
}
