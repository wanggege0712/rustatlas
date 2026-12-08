//! Shapefile 读取。
//!
//! 模型在 `atlas_core::vector`（渲染层要用），这里只负责把磁盘上的坐标解算成经纬度。

use std::fmt;
use std::path::Path;

use atlas_core::vector::{AttrValue, Feature, FieldDef, FieldType, Geom, VectorLayer};
use atlas_core::{BBox, GeometryKind};
use atlas_render::crs::Crs;
use dbase::FieldValue;
use shapefile::dbase;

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
/// - `.prj` 缺失或无法识别时按 WGS84 经纬度处理，`crs_wkt` 保持 `None`，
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
    let crs_name = if crs_wkt.is_some() {
        crs.name()
    } else {
        "无投影文件（按经纬度）".to_string()
    };

    // 字段名与顺序只能从 dbf 头里拿：shapefile 0.9 的 Reader 不暴露字段表，
    // 而 Record 是 HashMap，迭代顺序不可靠。
    let dbf_path = path.with_extension("dbf");
    let dbf = dbase::Reader::from_path(&dbf_path).map_err(|e| IoError::Shape(e.to_string()))?;
    let field_names: Vec<String> = dbf.fields().iter().map(|f| f.name().to_string()).collect();

    let mut fields: Vec<FieldDef> = Vec::new();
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
        crs_name,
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
        // Multipoint / Multipatch 在 M2 不处理，静默跳过而不是整份失败。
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

    fn sample(name: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
