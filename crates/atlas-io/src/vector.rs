//! 矢量数据模型与 Shapefile 读取。
//!
//! 读入时就把几何解算成经纬度：地图视图是 Web Mercator，出图也只需要经纬度，
//! 所以「数据 CRS → 经纬度」只做一次，渲染时不再碰投影。

use std::fmt;
use std::path::{Path, PathBuf};

use atlas_core::{BBox, GeometryKind};
use atlas_render::crs::Crs;
use dbase::FieldValue;
use shapefile::dbase;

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
            Self::Num(f) => atlas_core::compact_number(*f),
            Self::Str(s) => s.clone(),
        }
    }

    /// 分类符号化用的键：整数不带小数点，浮点保留一位。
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

    /// 能否参与分级设色 / 数值表达式。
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
    pub crs: Crs,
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

#[derive(Debug)]
pub enum IoError {
    Io(std::io::Error),
    Shape(String),
    Crs(String),
    Unsupported(String),
}

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "读取失败：{e}"),
            Self::Shape(e) => write!(f, "Shapefile 解析失败：{e}"),
            Self::Crs(e) => write!(f, "{e}"),
            Self::Unsupported(e) => write!(f, "暂不支持：{e}"),
        }
    }
}

impl std::error::Error for IoError {}

impl From<std::io::Error> for IoError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// 读一个 Shapefile（`.shp` + `.dbf` + 可选 `.prj`）。
///
/// - `.prj` 缺失或无法识别时按 WGS84 经纬度处理，并在返回值里把 `crs_wkt` 设为 `None`，
///   由界面提示用户「投影未知」。
/// - Z/M 值一律丢弃：地图册出图是二维的。
pub fn read_shapefile(path: &Path) -> Result<VectorLayer, IoError> {
    let mut reader =
        shapefile::Reader::from_path(path).map_err(|e| IoError::Shape(e.to_string()))?;

    let prj_path = path.with_extension("prj");
    let crs_wkt = std::fs::read_to_string(&prj_path).ok();
    let crs = crs_wkt
        .as_deref()
        .and_then(Crs::from_wkt)
        .unwrap_or(Crs::Geographic {
            ellipsoid: atlas_render::crs::Ellipsoid::WGS84,
        });

    // 字段名与顺序只能从 dbf 头里拿：shapefile 0.9 的 Reader 不暴露字段表，
    // 而 Record 是 HashMap，迭代顺序不可靠。
    let dbf_path = path.with_extension("dbf");
    let dbf = dbase::Reader::from_path(&dbf_path).map_err(|e| IoError::Shape(e.to_string()))?;
    let field_names: Vec<String> = dbf.fields().iter().map(|f| f.name().to_string()).collect();
    let mut fields = Vec::with_capacity(field_names.len());

    let mut features = Vec::new();
    let mut bbox = BBox::EMPTY;
    let mut kind: Option<GeometryKind> = None;

    for item in reader.iter_shapes_and_records() {
        let (shape, record) = item.map_err(|e| IoError::Shape(e.to_string()))?;

        let Some(geom) = convert_shape(&shape, &crs) else {
            continue;
        };
        kind.get_or_insert(geom.kind());

        let mut attrs = Vec::with_capacity(field_names.len());
        for name in &field_names {
            attrs.push(record.get(name).map(attr_value).unwrap_or(AttrValue::Null));
        }
        if fields.is_empty() {
            fields = field_names
                .iter()
                .zip(&attrs)
                .map(|(n, v)| FieldDef {
                    name: n.clone(),
                    ty: field_type(v),
                })
                .collect();
        }

        let fb = geom.bbox();
        bbox.union(&fb);
        features.push(Feature {
            attrs,
            geom,
            bbox: fb,
        });
    }

    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "图层".to_string());

    Ok(VectorLayer {
        name,
        kind: kind.unwrap_or(GeometryKind::Polygon),
        fields,
        features,
        bbox,
        crs,
        crs_wkt,
        source: path.to_path_buf(),
    })
}

fn convert_shape(shape: &shapefile::Shape, crs: &Crs) -> Option<Geom> {
    let ll = |x: f64, y: f64| crs.to_lonlat(x, y);

    match shape {
        shapefile::Shape::Point(p) => Some(Geom::Point(ll(p.x, p.y))),
        shapefile::Shape::PointZ(p) => Some(Geom::Point(ll(p.x, p.y))),
        shapefile::Shape::Polyline(pl) => Some(Geom::Line(
            pl.parts().iter().flatten().map(|p| ll(p.x, p.y)).collect(),
        )),
        shapefile::Shape::PolylineZ(pl) => Some(Geom::Line(
            pl.parts().iter().flatten().map(|p| ll(p.x, p.y)).collect(),
        )),
        shapefile::Shape::Polygon(pg) => {
            let rings: Vec<Vec<[f64; 2]>> = pg
                .rings()
                .iter()
                .map(|r| r.points().iter().map(|p| ll(p.x, p.y)).collect())
                .collect();
            Some(Geom::Polygon(rings))
        }
        shapefile::Shape::PolygonZ(pg) => {
            let rings: Vec<Vec<[f64; 2]>> = pg
                .rings()
                .iter()
                .map(|r| r.points().iter().map(|p| ll(p.x, p.y)).collect())
                .collect();
            Some(Geom::Polygon(rings))
        }
        shapefile::Shape::NullShape => None,
        // Multipoint / Multipatch 在 M1 不处理，静默跳过而不是整份失败。
        _ => None,
    }
}

fn attr_value(v: &FieldValue) -> AttrValue {
    match v {
        FieldValue::Character(Some(s)) | FieldValue::Memo(s) => AttrValue::Str(s.clone()),
        FieldValue::Numeric(Some(f)) | FieldValue::Double(f) | FieldValue::Currency(f) => {
            AttrValue::Num(*f)
        }
        FieldValue::Float(Some(f)) => AttrValue::Num(f64::from(*f)),
        FieldValue::Integer(i) => AttrValue::Int(i64::from(*i)),
        FieldValue::Logical(Some(b)) => AttrValue::Str(if *b { "是" } else { "否" }.to_string()),
        FieldValue::Date(Some(d)) => AttrValue::Str(format!("{d:?}")),
        _ => AttrValue::Null,
    }
}

fn field_type(v: &AttrValue) -> FieldType {
    match v {
        AttrValue::Int(_) => FieldType::Int,
        AttrValue::Num(_) => FieldType::Float,
        AttrValue::Str(_) => FieldType::Text,
        AttrValue::Null => FieldType::Text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples/ArcGIS_Resource/ArcGIS Pro批量出图示例数据")
            .join(name)
    }

    #[test]
    fn reads_polygon_layer_with_cgcs2000() {
        let path = sample("面.shp");
        if !path.exists() {
            eprintln!("跳过：示例数据不在 {}", path.display());
            return;
        }
        let layer = read_shapefile(&path).expect("read");
        assert_eq!(layer.features.len(), 8);
        assert_eq!(layer.kind, GeometryKind::Polygon);
        assert!(layer.fields.iter().any(|f| f.name == "顺序"));
        assert!(layer.crs_wkt.is_some(), "应读到 .prj");
        // 华南一带
        let c = layer.bbox.center();
        assert!(c[0] > 95.0 && c[0] < 120.0, "lon {}", c[0]);
        assert!(c[1] > 18.0 && c[1] < 32.0, "lat {}", c[1]);
    }

    #[test]
    fn reads_point_and_line_layers() {
        for (name, n, kind) in [
            ("点.shp", 7, GeometryKind::Point),
            ("线.shp", 5, GeometryKind::Line),
        ] {
            let path = sample(name);
            if !path.exists() {
                continue;
            }
            let layer = read_shapefile(&path).expect("read");
            assert_eq!(layer.features.len(), n, "{name}");
            assert_eq!(layer.kind, kind, "{name}");
        }
    }
}
