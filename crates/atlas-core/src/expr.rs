//! 页面查询的表达式：`[字段] > 1000 and 类型 = "耕地"`。
//!
//! 只做"选页"要用的那一层：比较、and/or/not、括号。不追求通用表达式语言，
//! 所以没引 evalexpr —— 我们要的只是"这条要素该不该单独成页"。
//!
//! 字段名可以用裸标识符（`顺序`、`pop_est`），也可以用方括号包住带空格的名字
//! （`[Shape Area]`）。字符串值用单引号或双引号。

use crate::vector::{AttrValue, VectorLayer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Num(f64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Cmp {
        field: String,
        op: CmpOp,
        value: Literal,
    },
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Ident(String),
    Num(f64),
    Str(String),
    Op(CmpOp),
    And,
    Or,
    Not,
    LParen,
    RParen,
}

fn tokenize(src: &str) -> Result<Vec<Token>, String> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '(' {
            out.push(Token::LParen);
            i += 1;
            continue;
        }
        if c == ')' {
            out.push(Token::RParen);
            i += 1;
            continue;
        }
        if c == '[' {
            // [字段名]：允许空格
            let start = i + 1;
            let mut j = start;
            while j < cs.len() && cs[j] != ']' {
                j += 1;
            }
            if j >= cs.len() {
                return Err("方括号没有闭合".to_string());
            }
            out.push(Token::Ident(cs[start..j].iter().collect::<String>()));
            i = j + 1;
            continue;
        }
        if c == '\'' || c == '"' {
            let quote = c;
            let start = i + 1;
            let mut j = start;
            while j < cs.len() && cs[j] != quote {
                j += 1;
            }
            if j >= cs.len() {
                return Err("引号没有闭合".to_string());
            }
            out.push(Token::Str(cs[start..j].iter().collect::<String>()));
            i = j + 1;
            continue;
        }
        if c == '!' || c == '>' || c == '<' || c == '=' {
            // != <> >= <= = ==
            let next = cs.get(i + 1).copied();
            let (op, len) = match (c, next) {
                ('!', Some('=')) => (CmpOp::Ne, 2),
                ('<', Some('>')) => (CmpOp::Ne, 2),
                ('>', Some('=')) => (CmpOp::Ge, 2),
                ('<', Some('=')) => (CmpOp::Le, 2),
                ('=', Some('=')) => (CmpOp::Eq, 2),
                ('=', _) => (CmpOp::Eq, 1),
                ('>', _) => (CmpOp::Gt, 1),
                ('<', _) => (CmpOp::Lt, 1),
                ('!', _) => return Err("! 后面要跟 =".to_string()),
                _ => unreachable!(),
            };
            out.push(Token::Op(op));
            i += len;
            continue;
        }
        if c.is_ascii_digit() || (c == '-' && cs.get(i + 1).is_some_and(|n| n.is_ascii_digit())) {
            let start = i;
            let mut j = i + 1;
            while j < cs.len() && (cs[j].is_ascii_digit() || cs[j] == '.') {
                j += 1;
            }
            let s: String = cs[start..j].iter().collect();
            let v: f64 = s.parse().map_err(|_| format!("看不懂的数字：{s}"))?;
            out.push(Token::Num(v));
            i = j;
            continue;
        }
        // 标识符：字母（含中文）、数字、下划线
        if c.is_alphanumeric() || c == '_' {
            let start = i;
            let mut j = i;
            while j < cs.len() && (cs[j].is_alphanumeric() || cs[j] == '_') {
                j += 1;
            }
            let word: String = cs[start..j].iter().collect();
            let lower = word.to_ascii_lowercase();
            out.push(match lower.as_str() {
                "and" => Token::And,
                "or" => Token::Or,
                "not" => Token::Not,
                _ => Token::Ident(word),
            });
            i = j;
            continue;
        }
        return Err(format!("不认识的字符：{c}"));
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn or(&mut self) -> Result<Expr, String> {
        let mut left = self.and()?;
        while matches!(self.peek(), Some(Token::Or)) {
            self.next();
            let right = self.and()?;
            left = Expr::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn and(&mut self) -> Result<Expr, String> {
        let mut left = self.unary()?;
        while matches!(self.peek(), Some(Token::And)) {
            self.next();
            let right = self.unary()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        match self.peek() {
            Some(Token::Not) => {
                self.next();
                Ok(Expr::Not(Box::new(self.unary()?)))
            }
            Some(Token::LParen) => {
                self.next();
                let e = self.or()?;
                match self.next() {
                    Some(Token::RParen) => Ok(e),
                    _ => Err("括号没有闭合".to_string()),
                }
            }
            _ => self.cmp(),
        }
    }

    fn cmp(&mut self) -> Result<Expr, String> {
        let field = match self.next() {
            Some(Token::Ident(s)) => s,
            Some(t) => return Err(format!("这里应该是字段名，实际是 {t:?}")),
            None => return Err("表达式不完整".to_string()),
        };
        let op = match self.next() {
            Some(Token::Op(o)) => o,
            _ => return Err(format!("{field} 后面缺少比较符（= != > >= < <=）")),
        };
        let value = match self.next() {
            Some(Token::Num(v)) => Literal::Num(v),
            Some(Token::Str(s)) => Literal::Text(s),
            Some(Token::Ident(s)) => Literal::Text(s),
            _ => return Err(format!("{field} 的比较符后面缺少值")),
        };
        Ok(Expr::Cmp { field, op, value })
    }
}

/// 解析表达式。错误信息直接给人看（会显示在系列面板里）。
pub fn parse(src: &str) -> Result<Expr, String> {
    let src = src.trim();
    if src.is_empty() {
        return Err("表达式为空".to_string());
    }
    let tokens = tokenize(src)?;
    if tokens.is_empty() {
        return Err("表达式为空".to_string());
    }
    let mut p = Parser { tokens, pos: 0 };
    let e = p.or()?;
    if p.pos < p.tokens.len() {
        return Err(format!("多余的记号：{:?}", p.tokens[p.pos]));
    }
    Ok(e)
}

fn compare(a: &AttrValue, op: CmpOp, b: &Literal) -> bool {
    // 数字比较优先；两边有一边是文本时按字符串比（`=` / `!=` 之外一律 false，
    // 免得 "abc" > "abd" 这种没人预期的结果悄悄把页筛掉）。
    match (a.as_f64(), b) {
        (Some(x), Literal::Num(y)) => match op {
            CmpOp::Eq => (x - y).abs() < 1e-9,
            CmpOp::Ne => (x - y).abs() >= 1e-9,
            CmpOp::Gt => x > *y,
            CmpOp::Ge => x >= *y,
            CmpOp::Lt => x < *y,
            CmpOp::Le => x <= *y,
        },
        _ => {
            let left = a.as_str();
            let right = match b {
                Literal::Text(s) => s.clone(),
                Literal::Num(v) => v.to_string(),
            };
            match op {
                CmpOp::Eq => left == right,
                CmpOp::Ne => left != right,
                _ => false,
            }
        }
    }
}

impl Expr {
    /// 这条要素是否满足表达式。字段不存在按 false 处理 —— 与其报错，
    /// 不如让用户看到"0 页"再看表达式。
    pub fn eval(&self, ds: &VectorLayer, feature_index: usize) -> bool {
        // 三值逻辑：None = 这个条件对这份数据无意义（字段不存在）。
        // 不能当 false —— Not(假字段) 会因此变成全部命中，
        // 界面上看着像筛成功了，实际是把整张表都放行。
        self.eval3(ds, feature_index).unwrap_or(false)
    }

    /// 表达式引用到的所有字段名。
    pub fn fields(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.collect_fields(&mut out);
        out
    }

    fn collect_fields<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Self::Cmp { field, .. } => out.push(field),
            Self::And(a, b) | Self::Or(a, b) => {
                a.collect_fields(out);
                b.collect_fields(out);
            }
            Self::Not(a) => a.collect_fields(out),
        }
    }

    /// 表达式里在 ds 中不存在的字段。空 vec = 字段齐全。
    pub fn missing_fields(&self, ds: &VectorLayer) -> Vec<String> {
        self.fields()
            .into_iter()
            .filter(|f| ds.field_index(f).is_none())
            .map(|f| f.to_owned())
            .collect()
    }

    fn eval3(&self, ds: &VectorLayer, i: usize) -> Option<bool> {
        let f = ds.features.get(i)?;
        match self {
            Self::Cmp { field, op, value } => {
                let idx = ds.field_index(field)?;
                f.attrs.get(idx).map(|v| compare(v, *op, value))
            }
            Self::And(a, b) => match (a.eval3(ds, i), b.eval3(ds, i)) {
                // 任一侧确定是 false，整个与就是 false（哪怕另一侧无意义）
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(x), Some(y)) => Some(x && y),
                _ => None,
            },
            Self::Or(a, b) => match (a.eval3(ds, i), b.eval3(ds, i)) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(x), Some(y)) => Some(x || y),
                _ => None,
            },
            // 无意义取反仍然无意义 —— 这里正是原先出错的地方
            Self::Not(a) => a.eval3(ds, i).map(|v| !v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::{Feature, FieldDef, FieldType, Geom, VectorLayer};
    use crate::{BBox, GeometryKind};
    use std::path::PathBuf;

    fn layer() -> VectorLayer {
        let features = vec![
            Feature {
                bbox: BBox::new(0.0, 0.0, 1.0, 1.0),
                attrs: vec![AttrValue::Str("耕地".into()), AttrValue::Num(120.0)],
                geom: Geom::Point([0.5, 0.5]),
            },
            Feature {
                bbox: BBox::new(1.0, 0.0, 2.0, 1.0),
                attrs: vec![AttrValue::Str("林地".into()), AttrValue::Num(80.0)],
                geom: Geom::Point([1.5, 0.5]),
            },
            Feature {
                bbox: BBox::new(2.0, 0.0, 3.0, 1.0),
                attrs: vec![AttrValue::Str("耕地".into()), AttrValue::Num(300.0)],
                geom: Geom::Point([2.5, 0.5]),
            },
        ];
        VectorLayer {
            name: "t".into(),
            kind: GeometryKind::Point,
            fields: vec![
                FieldDef {
                    name: "类型".into(),
                    ty: FieldType::Text,
                },
                FieldDef {
                    name: "面积".into(),
                    ty: FieldType::Float,
                },
            ],
            features,
            bbox: BBox::new(0.0, 0.0, 3.0, 1.0),
            crs_name: "t".into(),
            crs_wkt: None,
            source: PathBuf::new(),
        }
    }

    fn hits(src: &str) -> Vec<usize> {
        let ds = layer();
        let e = parse(src).expect("parse");
        (0..ds.features.len()).filter(|i| e.eval(&ds, *i)).collect()
    }

    #[test]
    fn numeric_compare() {
        assert_eq!(hits("面积 > 100"), vec![0, 2]);
        assert_eq!(hits("面积 >= 120"), vec![0, 2]);
        assert_eq!(hits("面积 < 100"), vec![1]);
    }

    #[test]
    fn text_compare() {
        assert_eq!(hits("类型 = \"耕地\""), vec![0, 2]);
        assert_eq!(hits("类型 != \"耕地\""), vec![1]);
        assert_eq!(hits("类型 = 林地"), vec![1]);
    }

    #[test]
    fn boolean_and_parens() {
        assert_eq!(hits("类型 = \"耕地\" and 面积 > 200"), vec![2]);
        assert_eq!(
            hits("(类型 = \"耕地\" and 面积 > 200) or 面积 < 100"),
            vec![1, 2]
        );
        assert_eq!(hits("not 类型 = \"耕地\""), vec![1]);
    }

    #[test]
    fn unknown_field_does_not_leak_through_not() {
        // 字段不存在时整个条件"无意义"。若把它当 false，not 一取反就变成
        // 全部命中 —— 界面上显示"命中 3 / 3"，看着像筛成功了。
        let ds = layer();
        let e = parse("not 不存在的列 > 5").unwrap();
        assert!(
            hits("not 不存在的列 > 5").is_empty(),
            "不存在的字段被 not 之后放行了全部要素"
        );
        assert_eq!(e.missing_fields(&ds), vec!["不存在的列".to_string()]);
    }

    #[test]
    fn and_with_known_false_is_still_false() {
        // 一侧确定 false、另一侧字段不存在：结果仍是 false，不该变成"无意义"
        let ds = layer();
        let e = parse("面积 > 1000 and 不存在的列 > 5").unwrap();
        assert!(hits("面积 > 1000 and 不存在的列 > 5").is_empty());
        assert_eq!(e.missing_fields(&ds).len(), 1);
    }

    #[test]
    fn missing_fields_is_empty_for_valid_expr() {
        let ds = layer();
        assert!(parse("面积 > 100").unwrap().missing_fields(&ds).is_empty());
        assert!(
            parse("类型 = \"耕地\" or 面积 < 50")
                .unwrap()
                .missing_fields(&ds)
                .is_empty()
        );
    }

    #[test]
    fn bracket_field_name_and_errors() {
        assert!(parse("[面积] > 10").is_ok());
        assert!(parse("面积 >").is_err());
        assert!(parse("面积 ＞ 10").is_err());
        assert!(parse("(面积 > 10").is_err());
    }
}
