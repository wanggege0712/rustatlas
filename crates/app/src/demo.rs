//! 示例工程：用内置 Natural Earth 110m 数据复刻参考界面的图层结构。
//!
//! M1 接上真实数据源后，这里会被「打开工程」取代；数据契约保持不变。

use atlas_core::{
    GeometryKind, Layer, LayerGroup, Project, ProjectMeta, Rgba, SourceRef, Symbol, Symbology,
};

const POP_COLORS: [Rgba; 5] = [
    Rgba::rgb(0xF6, 0xEF, 0xD9),
    Rgba::rgb(0xEF, 0xD6, 0xA6),
    Rgba::rgb(0xE0, 0xAE, 0x79),
    Rgba::rgb(0xC4, 0x83, 0x5F),
    Rgba::rgb(0x9C, 0x5D, 0x51),
];

const CITY_COLORS: [Rgba; 3] = [
    Rgba::rgb(0xF2, 0xC4, 0x9C),
    Rgba::rgb(0xE2, 0x94, 0x5E),
    Rgba::rgb(0xC4, 0x5F, 0x33),
];

/// 空白起始工程：没有任何图层，也没有编进来的世界数据。
///
/// 早先默认起的是 `demo_project()`（Countries/Lakes/Rivers/Cities 四层世界数据），
/// 用户一开软件就得先删掉别人塞进来的东西 —— 自己的工程从来不该从示例开始。
pub fn empty_project() -> Project {
    Project {
        version: 1,
        meta: ProjectMeta {
            title: "新建图册".to_owned(),
            author: String::new(),
            organization: String::new(),
            date: "2026".to_owned(),
        },
        ..Project::default()
    }
}

pub fn demo_project() -> Project {
    let countries = Layer {
        id: 1,
        name: "Countries".to_owned(),
        kind: GeometryKind::Polygon,
        visible: true,
        expanded: true,
        symbology: Symbology::Graduated {
            field: "pop_est".to_owned(),
            breaks: vec![140.0, 23.6e6, 69.6e6, 163.0e6, 328.2e6, 1.4e9],
            colors: POP_COLORS.to_vec(),
        },
        source: SourceRef::Builtin("countries".to_owned()),
        feature_count: 0, // 启动时由数据集回填
        min_scale: None,
        max_scale: None,
        label_spans: Vec::new(),
    };

    let lakes = Layer {
        id: 2,
        name: "Lakes".to_owned(),
        kind: GeometryKind::Polygon,
        visible: true,
        expanded: false,
        symbology: Symbology::Single(Symbol::polygon(Rgba::rgb(0xA9, 0xC8, 0xDE))),
        source: SourceRef::Builtin("lakes".to_owned()),
        feature_count: 0, // 启动时由数据集回填
        min_scale: None,
        max_scale: None,
        label_spans: Vec::new(),
    };

    let rivers = Layer {
        id: 3,
        name: "Rivers".to_owned(),
        kind: GeometryKind::Line,
        visible: true,
        expanded: false,
        symbology: Symbology::Single(Symbol::line(Rgba::rgb(0x7F, 0xA8, 0xC9), 1.0)),
        source: SourceRef::Builtin("rivers".to_owned()),
        feature_count: 0, // 启动时由数据集回填
        min_scale: None,
        max_scale: None,
        label_spans: Vec::new(),
    };

    let cities = Layer {
        id: 4,
        name: "Cities".to_owned(),
        kind: GeometryKind::Point,
        visible: true,
        expanded: false,
        symbology: Symbology::Graduated {
            field: "pop_max".to_owned(),
            breaks: vec![0.0, 5.0e6, 15.0e6, 4.0e7],
            colors: CITY_COLORS.to_vec(),
        },
        source: SourceRef::Builtin("places".to_owned()),
        feature_count: 0, // 启动时由数据集回填
        min_scale: None,
        max_scale: None,
        // 旧版 label_points 硬编码找 "name" 字段；改成读 label_spans 后，
        // 这里必须显式声明，否则世界城市的注记会静默消失。
        label_spans: vec![atlas_core::TextSpan::Expr("name".to_owned())],
    };

    Project {
        version: 1,
        meta: ProjectMeta {
            title: "World Atlas".to_owned(),
            author: "RustAtlas".to_owned(),
            organization: String::new(),
            date: "2026".to_owned(),
        },
        layers: vec![countries, lakes, rivers, cities],
        groups: vec![LayerGroup {
            id: 100,
            name: "World".to_owned(),
            visible: true,
            expanded: true,
            children: vec![1, 2, 3, 4],
        }],
        ..Project::default()
    }
}
