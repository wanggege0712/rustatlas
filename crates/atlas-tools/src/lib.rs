//! 地理处理工具的注册表与参数声明。
//!
//! M0 只提供元数据用于渲染工具箱；`run` 在 M8 接入。参数面板将由
//! `ParamSpec` 自动生成，不为每个工具手写一遍 UI。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolGroup {
    /// 地图册 — 核心功能，永远排在最上面。
    Atlas,
    Plugin,
    Cartography,
    Conversion,
    DataManagement,
}

impl ToolGroup {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Atlas => "地图册",
            Self::Plugin => "插件",
            Self::Cartography => "制图",
            Self::Conversion => "转换",
            Self::DataManagement => "数据管理",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ToolMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub group: ToolGroup,
    pub desc: &'static str,
    /// 未实现的工具在工具箱里置灰并标注版本，不给空对话框。
    pub milestone: &'static str,
}

pub const ATLAS_TOOLS: &[ToolMeta] = &[
    ToolMeta {
        id: "atlas.wizard",
        name: "布局向导",
        group: ToolGroup::Atlas,
        desc: "用模板快速生成一本地图册",
        milestone: "M2",
    },
    ToolMeta {
        id: "atlas.series",
        name: "地图系列设置…",
        group: ToolGroup::Atlas,
        desc: "覆盖层、名称字段、排序与命名模板",
        milestone: "M4",
    },
    ToolMeta {
        id: "atlas.query",
        name: "页面查询…",
        group: ToolGroup::Atlas,
        desc: "按属性、选择集或值列表限定哪些要素成页",
        milestone: "M4",
    },
    ToolMeta {
        id: "atlas.refresh",
        name: "刷新地图册",
        group: ToolGroup::Atlas,
        desc: "重载数据并重建页面，给出差异报告",
        milestone: "M5",
    },
    ToolMeta {
        id: "atlas.export",
        name: "导出地图册",
        group: ToolGroup::Atlas,
        desc: "多页 PDF（300 dpi）或 PNG 序列",
        milestone: "M7",
    },
];

pub const GEO_TOOLS: &[ToolMeta] = &[
    ToolMeta {
        id: "vector.simplify",
        name: "简化",
        group: ToolGroup::Cartography,
        desc: "移除偏移小于容差的折点（Douglas-Peucker）",
        milestone: "M8",
    },
    ToolMeta {
        id: "vector.polys_to_lines",
        name: "多边形转线",
        group: ToolGroup::Conversion,
        desc: "将多边形边界（含孔洞）转换为多段线",
        milestone: "M8",
    },
    ToolMeta {
        id: "vector.export_features",
        name: "导出要素",
        group: ToolGroup::Conversion,
        desc: "将图层的所选要素复制到新图层",
        milestone: "M8",
    },
    ToolMeta {
        id: "vector.split_at_vertices",
        name: "在折点处分割线",
        group: ToolGroup::DataManagement,
        desc: "为图层中每对相邻折点分割出一条多段线",
        milestone: "M9",
    },
];

/// 插件面板里的一条记录。
#[derive(Clone, Debug)]
pub struct PluginInfo {
    pub name: &'static str,
    pub tool_count: usize,
    pub version: &'static str,
    pub enabled: bool,
}

pub const PLUGINS: &[PluginInfo] = &[PluginInfo {
    name: "GeoLibre 矢量工具包",
    tool_count: 3,
    version: "0.1.0",
    enabled: false,
}];
