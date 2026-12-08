//! 矢量数据模型。
//!
//! 放在 core 而不是 io：`atlas-render` 要画它，`atlas-export` 要遍历它，
//! 而 `io` 已经依赖 `render`（投影）—— 模型留在 io 会形成循环。
//!
//! 几何一律是**经纬度**。数据 CRS 的解算在读取时完成，渲染层不再碰投影。

use std::path::PathBuf;

use crate::{BBox, GeometryKind};

#[derive(Clone, Debug, PartialEq)]
pub enum AttrValue {
    Null,
    Int(i64),
    Num(f64),
    Str(String),
}

impl AttrValue {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Int(i) => Some(*i as f64),
            Self::Num(f) => Some(*f),
            Self::Str(s) => s.trim().parse().ok(),
            Self::Null => None,
        }
    }

    pub fn as_str(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Int(i) => i.to_string(),
            Self::Num(f) => crate::compact_number(*f),
            Self::Str(s) => s.clone(),
        }
    }

    /// 分类符号化用的键：整数不带小数点，浮点保留原值。
    pub fn key(&self) -> String {
        match self {
            Self::Null => "(空)".to_string(),
            Self::Int(i) => i.to_string(),
            Self::Num(f) => f.to_string(),
            Self::Str(s) => s.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    Int,
    Float,
    Text,
    Date,
    Bool,
}

impl FieldType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Int => "整数",
            Self::Float => "浮点",
            Self::Text => "文本",
            Self::Date => "日期",
            Self::Bool => "布尔",
        }
    }

    pub fn is_numeric(self) -> bool {
        matches!(self, Self::Int | Self::Float)
    }
}

#[derive(Clone, Debug)]
pub struct FieldDef {
    pub name: String,
    pub ty: FieldType,
}

/// 经纬度几何。
#[derive(Clone, Debug)]
pub enum Geom {
    Point([f64; 2]),
    Line(Vec<[f64; 2]>),
    /// 外环与内环混排；渲染时按 even-odd 填充。
    Polygon(Vec<Vec<[f64; 2]>>),
}

impl Geom {
    pub fn kind(&self) -> GeometryKind {
        match self {
            Self::Point(_) => GeometryKind::Point,
            Self::Line(_) => GeometryKind::Line,
            Self::Polygon(_) => GeometryKind::Polygon,
        }
    }

    pub fn bbox(&self) -> BBox {
        let mut b = BBox::EMPTY;
        match self {
            Self::Point(p) => b.include(p[0], p[1]),
            Self::Line(pts) => {
                for p in pts {
                    b.include(p[0], p[1]);
                }
            }
            Self::Polygon(rings) => {
                for ring in rings {
                    for p in ring {
                        b.include(p[0], p[1]);
                    }
                }
            }
        }
        b
    }
}

#[derive(Clone, Debug)]
pub struct Feature {
    pub attrs: Vec<AttrValue>,
    pub geom: Geom,
    pub bbox: BBox,
}

#[derive(Clone, Debug)]
pub struct VectorLayer {
    pub name: String,
    pub kind: GeometryKind,
    pub fields: Vec<FieldDef>,
    pub features: Vec<Feature>,
    /// 经纬度范围的并集。
    pub bbox: BBox,
    /// 人类可读的坐标系名，用于状态栏与日志。
    pub crs_name: String,
    /// 原始 `.prj` 文本；`None` 表示没有投影文件、按经纬度处理。
    pub crs_wkt: Option<String>,
    pub source: PathBuf,
}

impl VectorLayer {
    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }

    pub fn attr<'a>(&self, feature: &'a Feature, field: &str) -> Option<&'a AttrValue> {
        self.field_index(field).and_then(|i| feature.attrs.get(i))
    }

    /// 数值字段的取值范围，用于分级设色的默认断点。
    pub fn value_range(&self, field: &str) -> Option<(f64, f64)> {
        let i = self.field_index(field)?;
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for f in &self.features {
            if let Some(v) = f.attrs.get(i).and_then(AttrValue::as_f64) {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        (lo <= hi).then_some((lo, hi))
    }

    /// 某字段的去重值（按出现顺序），用于分类符号化。
    pub fn unique_values(&self, field: &str, limit: usize) -> Vec<String> {
        let Some(i) = self.field_index(field) else {
            return Vec::new();
        };
        let mut seen: Vec<String> = Vec::new();
        for f in &self.features {
            let Some(v) = f.attrs.get(i) else { continue };
            let k = v.key();
            if !seen.contains(&k) {
                seen.push(k);
                if seen.len() >= limit {
                    break;
                }
            }
        }
        seen
    }
}
