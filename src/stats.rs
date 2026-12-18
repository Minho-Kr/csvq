//! Per-column type inference and summary statistics.

use crate::load::Table;
use crate::output::{fmt_opt, num, text};
use crate::value::{is_null, parse_num, sort_cmp, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Empty,
    Int,
    Float,
    Bool,
    Date,
    Text,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Empty => "empty",
            Kind::Int => "int",
            Kind::Float => "float",
            Kind::Bool => "bool",
            Kind::Date => "date",
            Kind::Text => "text",
        }
    }
    pub fn numeric(self) -> bool {
        matches!(self, Kind::Int | Kind::Float)
    }
}

fn is_bool(s: &str) -> bool {
    matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "false")
}

/// `YYYY-MM-DD`, `YYYY/MM/DD` or `YYYY.MM.DD`, optionally followed by a time.
pub fn is_date(s: &str) -> bool {
    let t = s.trim();
    let date = t.split([' ', 'T']).next().unwrap_or("");
    let parts: Vec<&str> = date.split(['-', '/', '.']).collect();
    if parts.len() != 3 || parts[0].len() != 4 || !parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    let m: u32 = parts[1].parse().unwrap_or(0);
    let d: u32 = parts[2].parse().unwrap_or(0);
    (1..=12).contains(&m) && (1..=31).contains(&d) && parts[1].len() <= 2 && parts[2].len() <= 2
}

pub fn infer_kind<'a>(values: impl Iterator<Item = &'a str>) -> Kind {
    let (mut n, mut ints, mut nums, mut bools, mut dates) = (0, 0, 0, 0, 0);
    for v in values.filter(|v| !is_null(v)) {
        n += 1;
        if let Some(x) = parse_num(v) {
            nums += 1;
            if x.fract() == 0.0 && !v.contains(['.', 'e', 'E']) {
                ints += 1;
            }
        } else if is_bool(v) {
            bools += 1;
        } else if is_date(v) {
            dates += 1;
        }
    }
    match n {
        0 => Kind::Empty,
        _ if ints == n => Kind::Int,
        _ if nums == n => Kind::Float,
        _ if bools == n => Kind::Bool,
        _ if dates == n => Kind::Date,
        _ => Kind::Text,
    }
}

#[derive(Debug, Clone)]
pub struct ColStats {
    pub name: String,
    pub kind: Kind,
    pub count: usize,
    pub nulls: usize,
    pub distinct: usize,
    pub min: Value,
    pub max: Value,
    pub mean: Option<f64>,
    pub median: Option<f64>,
    pub std: Option<f64>,
    pub top: Vec<(String, usize)>,
}

pub fn median(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted[n / 2]),
        _ => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0),
    }
}

pub fn column_stats(table: &Table, j: usize, top_n: usize) -> ColStats {
    let vals: Vec<&str> = table.rows.iter().map(|r| r[j].as_str()).collect();
    let kind = infer_kind(vals.iter().copied());
    let present: Vec<&str> = vals.iter().copied().filter(|v| !is_null(v)).collect();
    let mut freq: HashMap<&str, usize> = HashMap::new();
    for v in &present {
        *freq.entry(v.trim()).or_insert(0) += 1;
    }
    let mut top: Vec<(String, usize)> = freq.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top.truncate(top_n);
    let (mut min, mut max, mut mean, mut med, mut std) = (Value::Null, Value::Null, None, None, None);
    if kind.numeric() {
        let mut xs: Vec<f64> = present.iter().filter_map(|v| parse_num(v)).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if !xs.is_empty() {
            let n = xs.len() as f64;
            let m = xs.iter().sum::<f64>() / n;
            min = Value::Num(xs[0]);
            max = Value::Num(xs[xs.len() - 1]);
            mean = Some(m);
            med = median(&xs);
            if xs.len() > 1 {
                std = Some((xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (n - 1.0)).sqrt());
            }
        }
    } else if let (Some(a), Some(b)) = (present.iter().min(), present.iter().max()) {
        min = Value::Str(a.to_string());
        max = Value::Str(b.to_string());
    }
    ColStats {
        name: table.headers[j].clone(),
        kind,
        count: present.len(),
        nulls: vals.len() - present.len(),
        distinct: freq.len(),
        min,
        max,
        mean,
        median: med,
        std,
        top,
    }
}

pub const STATS_HEADERS: [&str; 11] = ["column", "type", "count", "nulls", "distinct", "min", "max", "mean", "median", "std", "top values"];

/// One output row per column.
pub fn stats_rows(table: &Table, top_n: usize) -> (Vec<String>, Vec<Vec<Value>>) {
    let rows = (0..table.headers.len())
        .map(|j| {
            let s = column_stats(table, j, top_n);
            let top = s.top.iter().map(|(v, c)| format!("{v} ({c})")).collect::<Vec<_>>().join(", ");
            vec![
                text(s.name),
                text(s.kind.name()),
                num(s.count as f64),
                num(s.nulls as f64),
                num(s.distinct as f64),
                s.min,
                s.max,
                fmt_opt(s.mean.map(round4)),
                fmt_opt(s.median),
                fmt_opt(s.std.map(round4)),
                text(top),
            ]
        })
        .collect();
    (STATS_HEADERS.iter().map(|s| s.to_string()).collect(), rows)
}

fn round4(x: f64) -> f64 {
    (x * 10000.0).round() / 10000.0
}

/// Sort helper used by the viewer: typed comparison of two cells.
pub fn cell_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    sort_cmp(&Value::from_cell(a), &Value::from_cell(b))
}

