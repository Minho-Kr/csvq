//! Cell values, number parsing and comparison shared by stats, SQL and charts.

use std::cmp::Ordering;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Num(f64),
    Str(String),
}

const NULLS: [&str; 10] = ["", "NA", "N/A", "n/a", "na", "null", "NULL", "Null", "None", "#N/A"];

pub fn is_null(s: &str) -> bool {
    NULLS.contains(&s.trim())
}

/// Parse a number: plain decimal/scientific, optional sign, optional
/// thousands separators (`1,234.5`). Rejects `inf`, `nan`, `0x..`.
pub fn parse_num(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || !t.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    if !t.bytes().all(|b| b.is_ascii_digit() || b"+-.eE,".contains(&b)) {
        return None;
    }
    if t.contains(',') {
        let (int, frac) = t.split_once('.').unwrap_or((t, ""));
        let digits = int.trim_start_matches(['-', '+']);
        let groups: Vec<&str> = digits.split(',').collect();
        let ok = !groups[0].is_empty()
            && groups[0].len() <= 3
            && groups[1..].iter().all(|g| g.len() == 3)
            && !frac.contains(',');
        if !ok {
            return None;
        }
        return t.replace(',', "").parse().ok();
    }
    t.parse().ok()
}

impl Value {
    pub fn from_cell(s: &str) -> Value {
        if is_null(s) {
            Value::Null
        } else if let Some(n) = parse_num(s) {
            Value::Num(n)
        } else {
            Value::Str(s.to_string())
        }
    }

    pub fn as_num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Str(s) => parse_num(s),
            Value::Null => None,
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Num(n) => *n != 0.0,
            Value::Str(s) => !s.is_empty(),
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
}

/// Format a number without trailing zeros (at most 6 decimals).
pub fn fmt_num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else if n.abs() >= 1e15 || (n != 0.0 && n.abs() < 1e-6) {
        format!("{n:e}")
    } else {
        let s = format!("{n:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => Ok(()),
            Value::Num(n) => f.write_str(&fmt_num(*n)),
            Value::Str(s) => f.write_str(s),
        }
    }
}

/// SQL-style comparison. `None` when either side is NULL.
pub fn compare(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Null, _) | (_, Value::Null) => None,
        (Value::Num(x), Value::Num(y)) => x.partial_cmp(y),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        (Value::Num(x), Value::Str(s)) => match parse_num(s) {
            Some(y) => x.partial_cmp(&y),
            None => Some(fmt_num(*x).cmp(s)),
        },
        (Value::Str(_), Value::Num(_)) => compare(b, a).map(Ordering::reverse),
    }
}

/// Ordering for sorting: NULLs first, then numbers, then text.
pub fn sort_cmp(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Null, Value::Null) => Ordering::Equal,
        (Value::Null, _) => Ordering::Less,
        (_, Value::Null) => Ordering::Greater,
        _ => compare(a, b).unwrap_or(Ordering::Equal),
    }
}

/// SQL LIKE with `%` and `_`, case-insensitive.
pub fn like(text: &str, pattern: &str) -> bool {
    let t: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
    let p: Vec<char> = pattern.chars().flat_map(|c| c.to_lowercase()).collect();
    let (mut ti, mut pi) = (0usize, 0usize);
    let (mut star, mut mark) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '_' || p[pi] == t[ti]) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '%' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '%' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_like() {
        assert_eq!(parse_num("1,234.5"), Some(1234.5));
        assert_eq!(parse_num("-3e2"), Some(-300.0));
        assert_eq!(parse_num("12,34"), None);
        assert_eq!(parse_num("inf"), None);
        assert_eq!(parse_num("2024-01-05"), None);
        assert_eq!(fmt_num(3.0), "3");
        assert_eq!(fmt_num(2.5), "2.5");
        assert_eq!(fmt_num(1.0 / 3.0), "0.333333");
        assert!(like("Seoul Station", "seoul%"));
        assert!(like("abc", "a_c"));
        assert!(like("서울특별시", "%특별%"));
        assert!(!like("abc", "a_"));
        assert_eq!(compare(&Value::Num(10.0), &Value::Str("9".into())), Some(Ordering::Greater));
        assert_eq!(compare(&Value::Null, &Value::Num(1.0)), None);
    }
}
