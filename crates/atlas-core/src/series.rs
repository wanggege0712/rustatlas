//! 地图系列：把一条覆盖层的要素展开成页。
//!
//! 这里是"一本地图册"的定义所在：8 个面 → 8 页，每页一个要素。
//! 页面查询在索引阶段完成一次，翻页只是移动游标，不重新过滤数据。

use crate::vector::VectorLayer;
use crate::{MapSeries, PageEntry, PageIndex, PageQuery};

/// 由覆盖层与系列设置生成页面索引。
pub fn build_index(ds: &VectorLayer, series: &MapSeries) -> PageIndex {
    let name_idx = ds.field_index(&series.name_field);
    let label_of = |i: usize| -> String {
        name_idx
            .and_then(|k| ds.features.get(i).and_then(|f| f.attrs.get(k)))
            .map(|v| v.as_str())
            .unwrap_or_default()
    };

    // 表达式先解析一次；写错了就退回"全部"并把错误带出去，
    // 让界面明确告诉用户，而不是静默给出一份错的页。
    let mut warning = None;
    let expr = match &series.query {
        // 选了"表达式"却一个字没填：照旧按全部出图，但要说明白，
        // 否则下拉写着"表达式（空）"、页数却是 8，看不出是哪一种。
        PageQuery::Expression(src) if src.trim().is_empty() => {
            warning = Some("表达式为空，按全部要素出图".to_string());
            None
        }
        PageQuery::Expression(src) => match crate::expr::parse(src) {
            Ok(e) => Some(e),
            Err(msg) => {
                warning = Some(msg);
                None
            }
        },
        _ => None,
    };

    let mut rows: Vec<(usize, String)> = Vec::new();
    for (i, _f) in ds.features.iter().enumerate() {
        let label = label_of(i);
        if series.skip_empty && label.trim().is_empty() {
            continue;
        }
        match &series.query {
            PageQuery::All => {}
            PageQuery::Selection(sel) => {
                if !sel.contains(&i) {
                    continue;
                }
            }
            PageQuery::ValueList(values) => {
                // 空列表按"全部"处理：勾选框一个都没选时给出 0 页，
                // 用户会以为是软件坏了。
                if !values.is_empty() && !values.iter().any(|v| v == &label) {
                    continue;
                }
            }
            PageQuery::Expression(_) => {
                if let Some(e) = &expr
                    && !e.eval(ds, i)
                {
                    continue;
                }
            }
        }
        rows.push((i, label));
    }

    // 多键排序：先按第一个键，相同再按第二个。
    if !series.sort.is_empty() {
        let keys: Vec<(usize, bool)> = series
            .sort
            .iter()
            .filter_map(|k| ds.field_index(&k.field).map(|i| (i, k.ascending)))
            .collect();
        rows.sort_by(|a, b| {
            for (idx, asc) in &keys {
                let va = a.0;
                let vb = b.0;
                let va = &ds.features[va].attrs[*idx];
                let vb = &ds.features[vb].attrs[*idx];
                let ord = match (va.as_f64(), vb.as_f64()) {
                    (Some(x), Some(y)) if x.is_finite() && y.is_finite() => {
                        x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
                    }
                    _ => va.as_str().cmp(&vb.as_str()),
                };
                let ord = if *asc { ord } else { ord.reverse() };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            std::cmp::Ordering::Equal
        });
    }

    let pages: Vec<PageEntry> = rows
        .into_iter()
        .enumerate()
        .map(|(n, (feature, label))| PageEntry {
            feature,
            key: label.clone(),
            label,
            page_no: n as u32 + 1,
        })
        .collect();

    // 「跳过空名称」也可能把要素全滤掉。也是 0 页，但原因完全不同 ——
    // 不说清楚，用户只看到「0 页」，只会以为软件坏了。
    if pages.is_empty() && warning.is_none() && series.skip_empty && !ds.features.is_empty() {
        warning = Some("名称字段全为空，已按「跳过空名称」滤掉全部要素".to_string());
    }

    // 一页都没有多半是查询条件太严：说清楚，别让人以为软件坏了。
    if pages.is_empty() && warning.is_none() && !matches!(series.query, PageQuery::All) {
        warning = Some("没有要素满足查询条件".to_string());
    }

    PageIndex {
        pages,
        warning,
        source_rev: 0,
        hash: 0,
    }
}

/// 页面文件名的清洗：去掉路径分隔符与 Windows 保留名。
pub fn sanitize_page_name(name: &str, page_no: u32) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        format!("page_{page_no:03}")
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::{AttrValue, Feature, FieldDef, FieldType, Geom, VectorLayer};
    use crate::{BBox, GeometryKind, MapSeries, PageQuery, SortKey};
    use std::path::PathBuf;

    fn sample() -> VectorLayer {
        let features = (0..3)
            .map(|i| {
                let geom = Geom::Polygon(vec![vec![
                    [100.0 + i as f64, 20.0],
                    [101.0 + i as f64, 20.0],
                    [101.0 + i as f64, 21.0],
                ]]);
                Feature {
                    bbox: geom.bbox(),
                    attrs: vec![
                        AttrValue::Str(format!("单元{}", i + 1)),
                        AttrValue::Num(3.0 - i as f64),
                    ],
                    geom,
                }
            })
            .collect();
        VectorLayer {
            name: "cover".into(),
            kind: GeometryKind::Polygon,
            fields: vec![
                FieldDef {
                    name: "名称".into(),
                    ty: FieldType::Text,
                },
                FieldDef {
                    name: "顺序".into(),
                    ty: FieldType::Float,
                },
            ],
            features,
            bbox: BBox::new(100.0, 20.0, 104.0, 21.0),
            crs_name: "test".into(),
            crs_wkt: None,
            source: PathBuf::new(),
        }
    }

    #[test]
    fn builds_one_page_per_feature() {
        let ds = sample();
        let series = MapSeries {
            enabled: true,
            name_field: "名称".into(),
            ..MapSeries::default()
        };
        let idx = build_index(&ds, &series);
        assert_eq!(idx.pages.len(), 3);
        assert_eq!(idx.pages[0].label, "单元1");
        assert_eq!(idx.pages[2].page_no, 3);
    }

    #[test]
    fn sorts_by_numeric_field_desc() {
        let ds = sample();
        let series = MapSeries {
            enabled: true,
            name_field: "名称".into(),
            sort: vec![SortKey {
                field: "顺序".into(),
                ascending: true,
            }],
            ..MapSeries::default()
        };
        let idx = build_index(&ds, &series);
        // 顺序 3,2,1 → 升序排列后第一页应是 顺序=1 的"单元3"
        assert_eq!(idx.pages[0].label, "单元3");
    }

    /// 「跳过空名称」把要素全滤掉时也要给原因：同样是 0 页，
    /// 但和「查询条件太严」不是一回事，界面只显示「0 页」等于没说。
    #[test]
    fn skip_empty_that_drops_everything_says_why() {
        let mut ds = sample();
        for f in &mut ds.features {
            f.attrs[0] = AttrValue::Str(String::new());
        }
        let series = MapSeries {
            enabled: true,
            name_field: "名称".into(),
            skip_empty: true,
            ..MapSeries::default()
        };
        let idx = build_index(&ds, &series);
        assert!(idx.pages.is_empty());
        let w = idx.warning.expect("应给出提示");
        assert!(w.contains("跳过空名称"), "提示文案：{w}");
    }

    #[test]
    fn value_list_limits_pages() {
        let ds = sample();
        let series = MapSeries {
            enabled: true,
            name_field: "名称".into(),
            query: PageQuery::ValueList(vec!["单元2".into()]),
            ..MapSeries::default()
        };
        let idx = build_index(&ds, &series);
        assert_eq!(idx.pages.len(), 1);
        assert_eq!(idx.pages[0].label, "单元2");
    }
}
