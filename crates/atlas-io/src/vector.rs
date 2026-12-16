//! Shapefile 读取。
//!
//! 模型在 `atlas_core::vector`（渲染层要用），这里只负责把磁盘上的坐标解算成经纬度。

use std::fmt;
use std::path::Path;

use atlas_core::vector::{AttrValue, Feature, FieldDef, FieldType, Geom, VectorLayer};
use atlas_core::{BBox, GeometryKind};
use atlas_render::crs::Crs;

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
    // 只读几何：带 dbf 的 `Reader::from_path` 会在迭代时解析 dbf，遇到
    // CP936(GBK) 直接抛 `UnsupportedCodePage` —— 连图层都加载不了。
    // 属性表由 `crate::dbf` 自己读（编码我们说了算）。
    let shp_file = std::fs::File::open(path).map_err(|e| IoError::Shape(e.to_string()))?;
    let mut reader = shapefile::ShapeReader::new(std::io::BufReader::new(shp_file))
        .map_err(|e| IoError::Shape(e.to_string()))?;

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
    // 而 Record 是 HashMap，迭代顺序不可靠。表自己读 —— 编码要我们来定，
    // dbase 按代码页标记解码，中文 shp（GBK）会整列乱码。
    let dbf_path = path.with_extension("dbf");
    let table = crate::dbf::read(&dbf_path).map_err(IoError::Shape)?;
    let field_names: Vec<String> = table.field_names.clone();

    let mut fields: Vec<FieldDef> = Vec::new();
    let mut features = Vec::new();
    let mut bbox = BBox::EMPTY;
    let mut kind: Option<GeometryKind> = None;

    // 几何与记录按序号对齐：几何按 .shp 顺序出，属性来自我们自己读的表
    for (idx, item) in reader.iter_shapes().enumerate() {
        let shape = item.map_err(|e| IoError::Shape(e.to_string()))?;

        let Some(geom) = convert_shape(&shape, &crs) else {
            continue;
        };
        kind.get_or_insert(geom.kind());

        // 删除标记的记录不出要素（与几何序号保持同步）
        let mut attrs = Vec::with_capacity(field_names.len());
        match table.records.get(idx) {
            Some(r) if !r.deleted => attrs.extend(r.values.iter().cloned()),
            _ => attrs.resize(field_names.len(), AttrValue::Null),
        }
        if attrs.len() < field_names.len() {
            attrs.resize(field_names.len(), AttrValue::Null);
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
        // M（measure）变体：只有额外一列量测值，几何与普通版本一致。
        // 漏掉它们时，ArcGIS 常见的 type 23（PolylineM）会整层"没有可用要素"。
        shapefile::Shape::PointM(p) => Some(Geom::Point(ll(p.x, p.y))),
        shapefile::Shape::Polyline(pl) => Some(Geom::Line(
            pl.parts().iter().flatten().map(|p| ll(p.x, p.y)).collect(),
        )),
        shapefile::Shape::PolylineZ(pl) => Some(Geom::Line(
            pl.parts().iter().flatten().map(|p| ll(p.x, p.y)).collect(),
        )),
        shapefile::Shape::PolylineM(pl) => Some(Geom::Line(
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
        shapefile::Shape::PolygonM(pg) => {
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
