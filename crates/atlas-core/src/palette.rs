//! 配色预设。
//!
//! 分级和分类着色都要一整套颜色，逐档手调在档数一多就不现实 —— 而且手调出来的
//! 相邻档常常明度太近，打印出来分不清。这里给几套现成的低饱和色带，整体换上。
//!
//! 两套取色语义，别混用：
//! - [`ramp`] 用于分级：在色带控制点之间插值，出任意档数都平滑
//! - [`pick`] 用于分类：循环取色，相邻类别靠色相区分而不是明度

use crate::{Rgba, Symbology};

/// 一套配色。
pub struct Palette {
    pub name: &'static str,
    /// 控制点：分级时按这些点插值，分类时循环取
    pub colors: &'static [Rgba],
}

const STONE: &[Rgba] = &[
    Rgba::rgb(0xF2, 0xEE, 0xE6),
    Rgba::rgb(0xD8, 0xD0, 0xC2),
    Rgba::rgb(0xA8, 0x9E, 0x8E),
    Rgba::rgb(0x6E, 0x66, 0x59),
];

const SLATE: &[Rgba] = &[
    Rgba::rgb(0xEC, 0xF1, 0xF4),
    Rgba::rgb(0xB6, 0xC7, 0xD1),
    Rgba::rgb(0x76, 0x8E, 0x9C),
    Rgba::rgb(0x3F, 0x51, 0x5C),
];

const VEGETAL: &[Rgba] = &[
    Rgba::rgb(0xF3, 0xF0, 0xDA),
    Rgba::rgb(0xCF, 0xDA, 0xAB),
    Rgba::rgb(0x93, 0xAC, 0x74),
    Rgba::rgb(0x4F, 0x6B, 0x40),
];

const EARTH: &[Rgba] = &[
    Rgba::rgb(0xF4, 0xE8, 0xD5),
    Rgba::rgb(0xDC, 0xBF, 0x97),
    Rgba::rgb(0xB2, 0x8B, 0x60),
    Rgba::rgb(0x77, 0x58, 0x3B),
];

const OCEAN: &[Rgba] = &[
    Rgba::rgb(0xE9, 0xF2, 0xF4),
    Rgba::rgb(0xAE, 0xD2, 0xDB),
    Rgba::rgb(0x6E, 0xA8, 0xB8),
    Rgba::rgb(0x36, 0x6B, 0x7D),
];

/// 分类色：色相拉开、明度接近，避免某一类看起来"更重"。
pub const CATEGORICAL: &[Rgba] = &[
    Rgba::rgb(0x8C, 0x9B, 0xAA),
    Rgba::rgb(0xC4, 0xA8, 0x8C),
    Rgba::rgb(0x9B, 0xAE, 0x8E),
    Rgba::rgb(0xC0, 0x8F, 0x86),
    Rgba::rgb(0xA9, 0x9B, 0xB5),
    Rgba::rgb(0xD9, 0xC9, 0x8A),
    Rgba::rgb(0x7F, 0xA6, 0xA0),
    Rgba::rgb(0xB5, 0x9A, 0x8E),
];

pub const PALETTES: &[Palette] = &[
    Palette {
        name: "石灰",
        colors: STONE,
    },
    Palette {
        name: "青灰",
        colors: SLATE,
    },
    Palette {
        name: "植被",
        colors: VEGETAL,
    },
    Palette {
        name: "大地",
        colors: EARTH,
    },
    Palette {
        name: "水系",
        colors: OCEAN,
    },
    Palette {
        name: "分类",
        colors: CATEGORICAL,
    },
];

fn lerp(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let mix = |x: u8, y: u8| {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

/// 分级取色：在控制点之间线性插值，取 `n` 个。
///
/// 直接按索引抽样的话，7 档落在 4 个控制点上会重复取色，相邻档变同色；
/// 插值能保证无论多少档都平滑过渡，首尾控制点也一定用得上。
pub fn ramp(colors: &[Rgba], n: usize) -> Vec<Rgba> {
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![colors[0]];
    }
    if colors.len() == 1 {
        return vec![colors[0]; n];
    }
    let last = (colors.len() - 1) as f32;
    (0..n)
        .map(|i| {
            let pos = i as f32 / (n - 1) as f32 * last;
            let lo = pos.floor() as usize;
            let hi = (lo + 1).min(colors.len() - 1);
            lerp(colors[lo], colors[hi], pos - lo as f32)
        })
        .collect()
}

/// 分类取色。
///
/// 类别数超过色板长度时不直接循环 —— 第 9 类和第 1 类同色，读图的人会当成同一类。
/// 从第二轮起按轮次整体压暗，保住"不同类不同色"这条底线，代价是深版和原色的
/// 色相相同，所以色板本身就按够用的类别数准备。
pub fn pick(colors: &[Rgba], i: usize) -> Rgba {
    let n = colors.len();
    let base = colors[i % n];
    let round = i / n;
    if round == 0 {
        return base;
    }
    let f = 1.0 / (1.0 + round as f32 * 0.45);
    let dim = |v: u8| (v as f32 * f).round().clamp(0.0, 255.0) as u8;
    Rgba::new(dim(base.r), dim(base.g), dim(base.b), base.a)
}

/// 把一套色板铺到图层的配色上。
///
/// 分级用 [`ramp`] 插值：档数常常多于控制点，按索引抽样会取到重复色；
/// 分类用 [`pick`] 循环：类别之间靠色相区分，插值会造出一个"中间类"。
pub fn apply(sym: &mut Symbology, p: &Palette) {
    match sym {
        Symbology::Categorized { classes, .. } => {
            let n = classes.len();
            // 色板够用就一一对应（靠色相区分）；不够就在控制点之间插值出 n 档
            // （靠明度区分）。绝不能循环取色 —— 第 5 类和第 1 类同色，图例就
            // 等于在说谎。
            let cols: Vec<Rgba> = if p.colors.len() >= n {
                (0..n).map(|i| pick(p.colors, i)).collect()
            } else {
                ramp(p.colors, n)
            };
            for (c, col) in classes.iter_mut().zip(cols) {
                // 只换填充。描边是"这一层要不要轮廓"的表达（默认是中性灰，
                // 用户也可能自己调过），换色板不该把它一起抹掉 —— 分级的
                // 分支本来就只动颜色，两个分支得守同一条规矩。
                c.symbol.fill = col;
            }
        }
        Symbology::Graduated { colors, .. } => {
            *colors = ramp(p.colors, colors.len().max(1));
        }
        Symbology::Single(_) => {}
    }
}

/// 按名字找色板。
pub fn find(name: &str) -> Option<&'static Palette> {
    PALETTES.iter().find(|p| p.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_keeps_both_ends() {
        let out = ramp(STONE, 7);
        assert_eq!(out.len(), 7);
        assert_eq!(out[0].r, STONE[0].r);
        assert_eq!(out[6].r, STONE[STONE.len() - 1].r);
    }

    #[test]
    fn ramp_is_monotonic_between_ends() {
        // 石灰是浅到深，逐档明度不该回头
        let out = ramp(STONE, 9);
        for w in out.windows(2) {
            assert!(w[1].r <= w[0].r, "明度出现回退：{:?} -> {:?}", w[0], w[1]);
        }
    }

    #[test]
    fn ramp_handles_degenerate_cases() {
        assert!(ramp(STONE, 0).is_empty());
        assert_eq!(ramp(STONE, 1).len(), 1);
        assert_eq!(ramp(&STONE[..1], 4).len(), 4);
    }

    #[test]
    fn pick_never_repeats_across_rounds() {
        let first = pick(CATEGORICAL, 0);
        // 第一轮照抄色板
        assert_eq!(first.r, CATEGORICAL[0].r);
        // 第二轮必须和第一轮区分开，否则第 9 类看起来就是第 1 类
        let second = pick(CATEGORICAL, CATEGORICAL.len());
        assert_ne!(first.r, second.r);
        assert!(second.r < first.r, "应该压暗而不是提亮");
    }

    #[test]
    fn apply_keeps_class_count() {
        use crate::{Category, Symbol};
        let mut sym = Symbology::Categorized {
            field: "kind".into(),
            classes: (0..5)
                .map(|i| Category {
                    value: format!("{i}"),
                    label: format!("第{i}类"),
                    symbol: Symbol::polygon(Rgba::rgb(0, 0, 0)),
                })
                .collect(),
        };
        apply(&mut sym, &PALETTES[0]);
        if let Symbology::Categorized { classes, .. } = &sym {
            assert_eq!(classes.len(), 5);
            // 五类拿到的颜色各不相同，否则分类就白分了
            assert_ne!(classes[0].symbol.fill.r, classes[1].symbol.fill.r);
            assert_ne!(classes[4].symbol.fill.r, classes[0].symbol.fill.r);
        } else {
            panic!("变体被改了");
        }
    }

    #[test]
    fn palettes_are_well_formed() {
        for p in PALETTES {
            assert!(p.colors.len() >= 2, "{} 控制点太少", p.name);
            assert!(find(p.name).is_some());
        }
        assert!(find("没有这个").is_none());
    }
}
