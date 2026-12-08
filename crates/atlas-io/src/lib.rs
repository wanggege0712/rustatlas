//! 数据源读取。
//!
//! M0 只提供编译进二进制的示例数据集（Natural Earth 110m，坐标已降至 2 位小数）。
//! M1 接入 shapefile / GeoJSON / GeoPackage 时，`WorldData` 的消费方不需要改动。

use std::sync::OnceLock;

pub mod builtin_layers;
pub mod vector;

pub use vector::{
    AttrValue, Feature, FieldDef, FieldType, Geom, IoError, VectorLayer, read_shapefile,
};

#[derive(Debug)]
pub struct Country {
    pub name: String,
    pub pop: f64,
    /// 外环与洞环混排，绘制时统一用 even-odd 填充。
    pub rings: Vec<Vec<[f32; 2]>>,
}

#[derive(Debug)]
pub struct Place {
    pub name: String,
    pub pop: f64,
    pub lon: f32,
    pub lat: f32,
}

#[derive(Debug)]
pub struct River {
    pub name: String,
    pub line: Vec<[f32; 2]>,
}

#[derive(Debug)]
pub struct Lake {
    pub name: String,
    pub rings: Vec<Vec<[f32; 2]>>,
}

#[derive(Debug, Default)]
pub struct WorldData {
    pub countries: Vec<Country>,
    pub places: Vec<Place>,
    pub rivers: Vec<River>,
    pub lakes: Vec<Lake>,
}

#[derive(serde::Deserialize)]
struct RawWorld {
    countries: Vec<RawCountry>,
    places: Vec<RawPlace>,
    rivers: Vec<RawRiver>,
    lakes: Vec<RawLake>,
}

#[derive(serde::Deserialize)]
struct RawCountry {
    n: String,
    p: f64,
    r: Vec<Vec<[f32; 2]>>,
}

#[derive(serde::Deserialize)]
struct RawPlace {
    n: String,
    p: f64,
    x: f32,
    y: f32,
}

#[derive(serde::Deserialize)]
struct RawRiver {
    #[allow(dead_code)]
    n: String,
    l: Vec<[f32; 2]>,
}

#[derive(serde::Deserialize)]
struct RawLake {
    #[allow(dead_code)]
    n: String,
    r: Vec<Vec<[f32; 2]>>,
}

const BUILTIN_WORLD: &str = include_str!("../../../assets/data/world_110m.json");

static WORLD: OnceLock<WorldData> = OnceLock::new();

/// 内置示例数据集，首次调用时解析，之后返回同一份。
///
/// # Panics
/// 内置 JSON 损坏时 panic —— 这是编译期资产，坏掉说明构建有问题。
pub fn builtin_world() -> &'static WorldData {
    WORLD.get_or_init(|| {
        let raw: RawWorld =
            serde_json::from_str(BUILTIN_WORLD).expect("built-in world_110m.json is malformed");
        WorldData {
            countries: raw
                .countries
                .into_iter()
                .map(|c| Country {
                    name: c.n,
                    pop: c.p,
                    rings: c.r,
                })
                .collect(),
            places: raw
                .places
                .into_iter()
                .map(|p| Place {
                    name: p.n,
                    pop: p.p,
                    lon: p.x,
                    lat: p.y,
                })
                .collect(),
            rivers: raw
                .rivers
                .into_iter()
                .map(|r| River {
                    name: r.n,
                    line: r.l,
                })
                .collect(),
            lakes: raw
                .lakes
                .into_iter()
                .map(|l| Lake {
                    name: l.n,
                    rings: l.r,
                })
                .collect(),
        }
    })
}
