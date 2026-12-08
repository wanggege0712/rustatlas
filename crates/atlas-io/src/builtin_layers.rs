//! 把内置的 Natural Earth 示例数据转成统一的 `VectorLayer`。
//!
//! 这样画布只有一条渲染路径：不管数据来自 Shapefile 还是编译进二进制的示例，
//! 都是 `VectorLayer` + 经纬度几何。

use std::path::PathBuf;

use atlas_core::{BBox, GeometryKind};
use atlas_render::crs::{Crs, Ellipsoid};

use crate::builtin_world;
use crate::vector::{AttrValue, Feature, FieldDef, FieldType, Geom, VectorLayer};

fn geographic() -> Crs {
    Crs::Geographic {
        ellipsoid: Ellipsoid::WGS84,
    }
}

fn finish(
    name: &str,
    kind: GeometryKind,
    fields: Vec<FieldDef>,
    features: Vec<Feature>,
) -> VectorLayer {
    let mut bbox = BBox::EMPTY;
    for f in &features {
        bbox.union(&f.bbox);
    }
    VectorLayer {
        name: name.to_string(),
        kind,
        fields,
        features,
        bbox,
        crs: geographic(),
        crs_wkt: None,
        source: PathBuf::from(format!("builtin://{name}")),
    }
}

pub fn countries() -> VectorLayer {
    let w = builtin_world();
    let fields = vec![
        FieldDef {
            name: "name".into(),
            ty: FieldType::Text,
        },
        FieldDef {
            name: "pop_est".into(),
            ty: FieldType::Float,
        },
    ];
    let features = w
        .countries
        .iter()
        .map(|c| {
            let geom = Geom::Polygon(
                c.rings
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|p| [f64::from(p[0]), f64::from(p[1])])
                            .collect()
                    })
                    .collect(),
            );
            let bbox = geom.bbox();
            Feature {
                attrs: vec![AttrValue::Str(c.name.clone()), AttrValue::Num(c.pop)],
                geom,
                bbox,
            }
        })
        .collect();
    finish("Countries", GeometryKind::Polygon, fields, features)
}

pub fn places() -> VectorLayer {
    let w = builtin_world();
    let fields = vec![
        FieldDef {
            name: "name".into(),
            ty: FieldType::Text,
        },
        FieldDef {
            name: "pop_max".into(),
            ty: FieldType::Float,
        },
    ];
    let features = w
        .places
        .iter()
        .map(|p| {
            let geom = Geom::Point([f64::from(p.lon), f64::from(p.lat)]);
            Feature {
                bbox: geom.bbox(),
                attrs: vec![AttrValue::Str(p.name.clone()), AttrValue::Num(p.pop)],
                geom,
            }
        })
        .collect();
    finish("Cities", GeometryKind::Point, fields, features)
}

pub fn rivers() -> VectorLayer {
    let w = builtin_world();
    let fields = vec![FieldDef {
        name: "name".into(),
        ty: FieldType::Text,
    }];
    let features = w
        .rivers
        .iter()
        .map(|r| {
            let geom = Geom::Line(
                r.line
                    .iter()
                    .map(|p| [f64::from(p[0]), f64::from(p[1])])
                    .collect(),
            );
            Feature {
                bbox: geom.bbox(),
                attrs: vec![AttrValue::Str(r.name.clone())],
                geom,
            }
        })
        .collect();
    finish("Rivers", GeometryKind::Line, fields, features)
}

pub fn lakes() -> VectorLayer {
    let w = builtin_world();
    let fields = vec![FieldDef {
        name: "name".into(),
        ty: FieldType::Text,
    }];
    let features = w
        .lakes
        .iter()
        .map(|l| {
            let geom = Geom::Polygon(
                l.rings
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|p| [f64::from(p[0]), f64::from(p[1])])
                            .collect()
                    })
                    .collect(),
            );
            Feature {
                bbox: geom.bbox(),
                attrs: vec![AttrValue::Str(l.name.clone())],
                geom,
            }
        })
        .collect();
    finish("Lakes", GeometryKind::Polygon, fields, features)
}
