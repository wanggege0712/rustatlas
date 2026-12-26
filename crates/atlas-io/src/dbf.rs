//! 最小 DBF 读取器 —— 存在的原因只有一个：**编码**。
//!
//! `shapefile` 0.9 内部用 dbase 读表，字符串按代码页标记解码；中文 shp 多数是
//! GBK（ArcGIS 早期默认），标记位又常是 0（未定义）或干脆没写 `.cpg`，
//! 解码就按 cp1252/UTF-8 走，属性表出来是一片乱码。
//!
//! 这里自己读表：先定编码（`.cpg` → 无 `.cpg` 时整表试严格 UTF-8，失败按 GBK），
//! 再按固定宽度切字段。几何仍交给 `shapefile`，两边按记录序号对齐。

use std::io::Read;
use std::path::Path;

use atlas_core::vector::{AttrValue, FieldType};

/// 字段的声明类型，取自 DBF 的字段描述符（不是从值里猜）。
///
/// 猜值会在"首行为空"时把一个数值字段判成文本，于是 `10` 排在 `9` 前面。
/// 直接用 core 的 `FieldType`，免得两套枚举各改一遍。
fn field_type_of(ty: u8) -> FieldType {
    match ty {
        b'N' | b'I' | b'+' => FieldType::Int,
        b'F' | b'B' | b'O' => FieldType::Float,
        b'D' | b'T' | b'@' => FieldType::Date,
        b'L' => FieldType::Bool,
        _ => FieldType::Text,
    }
}

pub struct Table {
    pub field_names: Vec<String>,
    pub field_kinds: Vec<FieldType>,
    /// 与几何按序号一一对应。带删除标记的记录**照旧保留**：几何侧同样不按
    /// 标记过滤，这里若跳过，属性就会整体错位。
    pub records: Vec<Record>,
}

pub struct Record {
    pub values: Vec<AttrValue>,
    /// 删除标记（记录首字节 0x2A）。读进来只作提示：数据里带这个标记
    /// 往往说明有人删过要素却没整理 shp，出图时该提醒一句。
    pub deleted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Gbk,
}

impl Encoding {
    fn decode(self, bytes: &[u8]) -> String {
        match self {
            Self::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
            Self::Gbk => {
                // GB18030 是 GBK 的超集，解中文不会出意外
                let (s, _, _) = encoding_rs::GB18030.decode(bytes);
                s.into_owned()
            }
        }
    }
}

struct FieldDesc {
    name: [u8; 11],
    ty: u8,
    len: usize,
}

/// 读 `.dbf`。编码优先级：同目录 `.cpg` → 整表试 UTF-8 → GBK。
pub fn read(path: &Path) -> Result<Table, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|mut f| f.read_to_end(&mut bytes))
        .map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
    if bytes.len() < 32 {
        return Err("dbf 文件过短".to_string());
    }

    let n_records = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let header_len = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
    let record_len = u16::from_le_bytes([bytes[10], bytes[11]]) as usize;

    // 字段描述符：32 字节一格，遇 0x0D 结束
    let mut descs = Vec::new();
    let mut p = 32;
    while p + 32 <= header_len.min(bytes.len()) && bytes[p] != 0x0D {
        let mut name = [0u8; 11];
        name.copy_from_slice(&bytes[p..p + 11]);
        descs.push(FieldDesc {
            name,
            ty: bytes[p + 11],
            len: bytes[p + 16] as usize,
        });
        p += 32;
    }
    if descs.is_empty() {
        return Err("dbf 里没有字段".to_string());
    }

    // 记录区：定长切片
    let mut rows: Vec<(bool, Vec<&[u8]>)> = Vec::new();
    let mut off = header_len;
    for _ in 0..n_records {
        if record_len == 0 || off + record_len > bytes.len() {
            break;
        }
        let rec = &bytes[off..off + record_len];
        let mut fields = Vec::with_capacity(descs.len());
        let mut c = 1; // 第 0 字节是删除标记
        for d in &descs {
            let start = c.min(rec.len());
            let end = (c + d.len).min(rec.len());
            fields.push(&rec[start..end]);
            c += d.len;
        }
        rows.push((rec[0] == b'*', fields));
        off += record_len;
    }

    let encoding = detect_encoding(path, &descs, &rows);

    let field_names = descs
        .iter()
        .map(|d| {
            let end = d.name.iter().position(|b| *b == 0).unwrap_or(d.name.len());
            encoding.decode(&d.name[..end])
        })
        .collect();

    let records = rows
        .into_iter()
        .map(|(deleted, fields)| Record {
            deleted,
            values: descs
                .iter()
                .zip(&fields)
                .map(|(d, b)| parse_value(d.ty, b, encoding))
                .collect(),
        })
        .collect();

    let field_kinds = descs.iter().map(|d| field_type_of(d.ty)).collect();

    Ok(Table {
        field_names,
        field_kinds,
        records,
    })
}

/// 定编码：`.cpg` 优先；没有就整表试严格 UTF-8，失败退 GBK。
fn detect_encoding(path: &Path, descs: &[FieldDesc], rows: &[(bool, Vec<&[u8]>)]) -> Encoding {
    if let Ok(cpg) = std::fs::read_to_string(path.with_extension("cpg")) {
        let t = cpg.trim().to_ascii_uppercase();
        if t.contains("UTF") || t.contains("65001") {
            return Encoding::Utf8;
        }
        if t.contains("GB") || t.contains("936") {
            return Encoding::Gbk;
        }
    }
    let text_idx: Vec<usize> = descs
        .iter()
        .enumerate()
        .filter(|(_, d)| matches!(d.ty, b'C' | b'M'))
        .map(|(i, _)| i)
        .collect();
    for (_, fields) in rows.iter().take(50) {
        for &i in &text_idx {
            let Some(b) = fields.get(i) else { continue };
            let b = trim_raw(b);
            if !b.is_empty() && std::str::from_utf8(b).is_err() {
                return Encoding::Gbk;
            }
        }
    }
    Encoding::Utf8
}

fn trim_raw(mut b: &[u8]) -> &[u8] {
    while b.last().is_some_and(|c| *c == b' ' || *c == 0) {
        b = &b[..b.len() - 1];
    }
    let mut s = 0;
    while s < b.len() && (b[s] == b' ' || b[s] == 0) {
        s += 1;
    }
    &b[s..]
}

fn parse_value(ty: u8, raw: &[u8], enc: Encoding) -> AttrValue {
    // 二进制类型必须拿原始字节：小端整数的高位字节本来就是 0x00，
    // 走过 trim_raw 会被当成"尾部空白"削掉，4 字节只剩 1 字节 —— 整列变空值。
    match ty {
        // 32 位有符号整数（dBASE IV 的 I，FoxPro 的自增 +）
        b'I' | b'+' => {
            return match raw.first_chunk::<4>() {
                Some(a) => AttrValue::Int(i64::from(i32::from_le_bytes(*a))),
                None => AttrValue::Null,
            };
        }
        // 8 字节小端双精度。shapefile 规范里没有这两个，但 FoxPro 的 dbf 有，
        // 而 field_type_of 已经把它们当数值声明了 —— 解析也得跟上，否则
        // "类型写浮点、值是乱码文本"，排序直接按字符串走。
        b'O' | b'B' => {
            return match raw.first_chunk::<8>() {
                Some(a) => {
                    let v = f64::from_le_bytes(*a);
                    if v.is_finite() {
                        AttrValue::Num(v)
                    } else {
                        AttrValue::Null
                    }
                }
                None => AttrValue::Null,
            };
        }
        _ => {}
    }

    let b = trim_raw(raw);
    if b.is_empty() {
        return AttrValue::Null;
    }
    match ty {
        b'N' | b'F' => {
            let s = String::from_utf8_lossy(b);
            let s = s.trim();
            if !s.contains('.')
                && !s.contains('e')
                && !s.contains('E')
                && let Ok(i) = s.parse::<i64>()
            {
                return AttrValue::Int(i);
            }
            s.parse::<f64>().map_or(AttrValue::Null, AttrValue::Num)
        }
        b'L' => match b[0] {
            b'T' | b't' | b'Y' | b'y' => AttrValue::Str("是".to_string()),
            b'F' | b'f' | b'N' | b'n' => AttrValue::Str("否".to_string()),
            _ => AttrValue::Null,
        },
        b'D' => {
            let s = String::from_utf8_lossy(b);
            // 按字节切 &s[0..4] 之前必须确认是纯 ASCII 且正好 8 位：
            // 乱码时 lossy 出来的是 3 字节替换字符，下标会落在字符中间，
            // 切片直接 panic，整个图层读不进来。
            if s.len() == 8 && s.is_ascii() {
                AttrValue::Str(format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]))
            } else {
                AttrValue::Str(s.into_owned())
            }
        }
        // 其余按文本解（C / M / 未知）
        _ => AttrValue::Str(enc.decode(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gbk_bytes_decode_to_chinese() {
        // "高后果区" 的 GBK 字节
        let gbk = [0xB8, 0xDF, 0xBA, 0xF3, 0xB9, 0xFB, 0xC7, 0xF8];
        assert_eq!(Encoding::Gbk.decode(&gbk), "高后果区");
        assert_ne!(Encoding::Utf8.decode(&gbk), "高后果区");
    }

    #[test]
    fn detect_prefers_cpg_then_falls_back_to_gbk() {
        let dir = std::env::temp_dir().join("rustatlas_dbf_test");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("a.dbf");
        std::fs::write(&p, [0u8; 8]).unwrap();
        let descs = [FieldDesc {
            name: *b"NAME\0\0\0\0\0\0\0",
            ty: b'C',
            len: 8,
        }];
        let gbk = [0xB8, 0xDF, 0xBA, 0xF3, 0xB9, 0xFB, 0xC7, 0xF8u8];
        let rows: Vec<(bool, Vec<&[u8]>)> = vec![(false, vec![&gbk[..]])];
        let utf8 = "高后果区".as_bytes().to_vec();
        let rows_utf8: Vec<(bool, Vec<&[u8]>)> = vec![(false, vec![&utf8[..]])];

        let _ = std::fs::remove_file(dir.join("a.cpg"));
        assert_eq!(detect_encoding(&p, &descs, &rows), Encoding::Gbk);
        assert_eq!(detect_encoding(&p, &descs, &rows_utf8), Encoding::Utf8);

        std::fs::write(dir.join("a.cpg"), "UTF-8").unwrap();
        assert_eq!(detect_encoding(&p, &descs, &rows), Encoding::Utf8);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn field_type_comes_from_the_descriptor_not_the_first_value() {
        // 首行是空格（NULL）的数值字段，仍应判成 Int ——
        // 早先按"第一行的值"猜，这里会得到 Text，排序就把 10 排在 9 前面。
        assert_eq!(field_type_of(b'N'), FieldType::Int);
        assert_eq!(field_type_of(b'I'), FieldType::Int);
        assert_eq!(field_type_of(b'F'), FieldType::Float);
        assert_eq!(field_type_of(b'D'), FieldType::Date);
        assert_eq!(field_type_of(b'L'), FieldType::Bool);
        assert_eq!(field_type_of(b'C'), FieldType::Text);
    }

    /// 二进制整数字段（类型 I）不能走"去尾部空白"：小端 i32 的高位字节
    /// 本来就是 0x00，被 trim 掉只剩 1 字节，`b.len() >= 4` 判定失败，
    /// 整列整数全变空值 —— 界面上看是"这个字段没数据"。
    #[test]
    fn binary_int_is_not_trimmed_as_text() {
        let enc = Encoding::Utf8;
        assert_eq!(
            parse_value(b'I', &[0x2A, 0, 0, 0], enc),
            AttrValue::Int(42),
            "42 的高位 0x00 被当成尾部空白吃掉了"
        );
        assert_eq!(
            parse_value(b'I', &[0x00, 0x01, 0, 0], enc),
            AttrValue::Int(256),
            "前导 0x00 也不能被吃"
        );
        assert_eq!(parse_value(b'I', &[0xFF; 4], enc), AttrValue::Int(-1));
    }

    /// 日期字段按字节切 `&s[0..4]`：内容不是 ASCII 时（乱码或截断）
    /// 字节下标可能落在多字节字符中间，切片直接 panic，整个图层读不进来。
    #[test]
    fn bad_date_bytes_never_panic() {
        let enc = Encoding::Utf8;
        // 两个非法字节各自 lossy 成 3 字节的 U+FFFD，加上 "01" 正好 8 字节，
        // 而字节下标 4 落在第二个替换字符（字节 3..6）中间 —— 切片必 panic
        let raw = [0x81u8, 0x81, b'0', b'1'];
        let v = parse_value(b'D', &raw, enc);
        assert!(matches!(v, AttrValue::Str(_)), "坏日期应原样当文本返回");
    }

    #[test]
    fn numeric_and_date_fields() {
        let enc = Encoding::Utf8;
        assert_eq!(parse_value(b'N', b"  42  ", enc), AttrValue::Int(42));
        assert_eq!(parse_value(b'F', b"3.5", enc), AttrValue::Num(3.5));
        assert_eq!(
            parse_value(b'D', b"20241231", enc),
            AttrValue::Str("2024-12-31".to_string())
        );
        assert_eq!(parse_value(b'N', b"   ", enc), AttrValue::Null);
    }
}
