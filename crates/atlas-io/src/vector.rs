//! Shapefile 读取。
//!
//! 模型在 `atlas_core::vector`（渲染层要用），这里只负责把磁盘上的坐标解算成经纬度。

use std::fmt;
use std::path::Path;

use atlas_core::vector::{AttrValue, Feature, FieldDef, Geom, VectorLayer};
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

    // 带删除标记的记录照旧当有用数据（几何侧也不过滤），但要提一句：
    // 用户往往不知道自己的 shp 里有删过没整理的要素。
    let deleted = table.records.iter().filter(|r| r.deleted).count();
    if deleted > 0 {
        eprintln!(
            "[atlas-io] {} 有 {deleted} 条记录带删除标记，仍按未删处理（几何侧也不过滤）",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
    }

    let mut fields: Vec<FieldDef> = Vec::new();
    let mut features = Vec::new();
    let mut bbox = BBox::EMPTY;
    // 混几何（点/线/面同在一个 shp 里，规范不允许但现实存在）时按数量取多数：
    // 原先用 get_or_insert 固定成第一个要素的类型，后续几何就被当成那种画 ——
    // 面图层里夹一条线，线会被当成面填色，画出来是个色块。
    let mut kind_count = [0usize; 3];

    // 几何与记录按序号对齐：几何按 .shp 顺序出，属性来自我们自己读的表
    for (idx, item) in reader.iter_shapes().enumerate() {
        let shape = item.map_err(|e| IoError::Shape(e.to_string()))?;

        let Some(geom) = convert_shape(&shape, &crs) else {
            continue;
        };
        kind_count[kind_index(geom.kind())] += 1;

        // 属性按序号取。删除标记（0x2A）的记录照旧带出：shapefile 0.9 不按
        // 删除标记过滤几何，这里要是把它们置空，同一份数据在改前改后会"属性变没了"。
        let mut attrs: Vec<AttrValue> = table
            .records
            .get(idx)
            .map(|r| r.values.clone())
            .unwrap_or_default();
        if attrs.len() < field_names.len() {
            attrs.resize(field_names.len(), AttrValue::Null);
        }
        if fields.is_empty() {
            // 字段类型按 DBF 描述符定，不从第一行的值猜：
            // 首行是空值（很常见）时猜出来的永远是 Text，排序就把数字当字符串排。
            fields = field_names
                .iter()
                .enumerate()
                .map(|(k, n)| FieldDef {
                    name: n.clone(),
                    ty: table
                        .field_kinds
                        .get(k)
                        .copied()
                        .unwrap_or(atlas_core::vector::FieldType::Text),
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

    // 全都是 NullShape 或被跳过的几何时按面处理（和改动前一致）
    let kind = dominant_kind(&kind_count).unwrap_or(GeometryKind::Polygon);
    if kind_count.iter().filter(|&&c| c > 0).count() > 1 {
        let parts: Vec<String> = KIND_ORDER
            .iter()
            .zip(kind_count)
            .filter(|(_, c)| *c > 0)
            .map(|(k, c)| format!("{} {c}", k.label()))
            .collect();
        log_mixed_kind(path, &parts, kind);
    }

    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "图层".to_string());

    Ok(VectorLayer {
        name,
        kind,
        fields,
        features,
        bbox,
        crs_name,
        crs_wkt,
        source: path.to_path_buf(),
    })
}

/// 三个几何类型在计数器里的下标。
const KIND_ORDER: [GeometryKind; 3] = [
    GeometryKind::Point,
    GeometryKind::Line,
    GeometryKind::Polygon,
];

const fn kind_index(k: GeometryKind) -> usize {
    match k {
        GeometryKind::Point => 0,
        GeometryKind::Line => 1,
        GeometryKind::Polygon => 2,
    }
}

/// 数量最多的那种几何；一种都没有时返回 None。
///
/// 平票时按「点 < 线 < 面」的固定顺序取 —— 结果必须可重复，不能依赖
/// 迭代顺序，否则同一份数据两次打开画法可能不一样。
fn dominant_kind(counts: &[usize; 3]) -> Option<GeometryKind> {
    let mut best: Option<(usize, usize)> = None;
    for (i, &c) in counts.iter().enumerate() {
        if c == 0 {
            continue;
        }
        match best {
            Some((_, bc)) if bc >= c => {}
            _ => best = Some((i, c)),
        }
    }
    best.map(|(i, _)| KIND_ORDER[i])
}

/// 混几何时在 stderr 提一句：画出来的样子只按主导类型走，
/// 少数派要素会被当成那种类型渲染，用户得知道是怎么回事。
fn log_mixed_kind(path: &std::path::Path, parts: &[String], kind: GeometryKind) {
    eprintln!(
        "[atlas-io] {} 混几何（{}），按多数当作{}",
        path.file_name().unwrap_or_default().to_string_lossy(),
        parts.join(" / "),
        kind.label()
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples/ArcGIS_Resource/ArcGIS Pro批量出图示例数据")
            .join(name)
    }

    #[test]
    fn dominant_kind_counts_geometries() {
        assert_eq!(kind_index(GeometryKind::Point), 0);
        assert_eq!(kind_index(GeometryKind::Line), 1);
        assert_eq!(kind_index(GeometryKind::Polygon), 2);
        assert_eq!(dominant_kind(&[0, 3, 9]), Some(GeometryKind::Polygon));
        assert_eq!(dominant_kind(&[5, 1, 0]), Some(GeometryKind::Point));
    }

    /// 混几何时按数量取多数，而不是「第一个要素是什么就是什么」。
    /// 原先用 get_or_insert：面图层里先出现的线会把整层判成线。
    #[test]
    fn dominant_kind_ignores_geometry_order() {
        // 先来一条线，后面 4 个面：主导类型必须是面
        assert_eq!(
            dominant_kind(&[0, 1, 4]),
            Some(GeometryKind::Polygon),
            "少数派决定了整层类型"
        );
        // 平票时取固定顺序里的第一个，结果必须可重复
        assert_eq!(dominant_kind(&[2, 2, 2]), Some(GeometryKind::Point));
    }

    /// 全是 NullShape / 被跳过的几何时返回 None，调用处按面兜底，不能 panic。
    #[test]
    fn dominant_kind_of_empty_is_none() {
        assert_eq!(dominant_kind(&[0, 0, 0]), None);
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
