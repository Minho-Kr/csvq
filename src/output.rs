//! Rendering result sets as an aligned table, CSV, JSON or Markdown.

use crate::value::Value;
use anyhow::{bail, Result};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Table,
    Csv,
    Json,
    Md,
}

impl std::str::FromStr for Format {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        Ok(match s.to_ascii_lowercase().as_str() {
            "table" | "text" => Format::Table,
            "csv" => Format::Csv,
            "json" => Format::Json,
            "md" | "markdown" => Format::Md,
            _ => bail!("unknown format '{s}' (use table, csv, json or md)"),
        })
    }
}

/// Cut a string to `max` display columns, adding an ellipsis.
pub fn truncate(s: &str, max: usize) -> String {
    if s.width() <= max {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if w + cw + 1 > max {
            break;
        }
        out.push(c);
        w += cw;
    }
    out.push('…');
    out
}

fn pad(s: &str, width: usize, right: bool) -> String {
    let fill = " ".repeat(width.saturating_sub(s.width()));
    if right {
        format!("{fill}{s}")
    } else {
        format!("{s}{fill}")
    }
}

fn clean(s: &str) -> String {
    s.replace(['\n', '\r', '\t'], " ")
}

pub fn render(headers: &[String], rows: &[Vec<Value>], fmt: Format) -> String {
    match fmt {
        Format::Table => render_table(headers, rows, 40),
        Format::Csv => {
            let mut w = csv::Writer::from_writer(Vec::new());
            let _ = w.write_record(headers);
            for r in rows {
                let _ = w.write_record(r.iter().map(|v| v.to_string()));
            }
            String::from_utf8(w.into_inner().unwrap_or_default()).unwrap_or_default()
        }
        Format::Json => {
            let arr: Vec<serde_json::Value> = rows
                .iter()
                .map(|r| {
                    let mut m = serde_json::Map::new();
                    for (h, v) in headers.iter().zip(r) {
                        let j = match v {
                            Value::Null => serde_json::Value::Null,
                            Value::Num(n) if n.fract() == 0.0 && n.abs() < 9e15 => serde_json::Value::from(*n as i64),
                            Value::Num(n) => serde_json::Number::from_f64(*n).map(serde_json::Value::Number).unwrap_or(serde_json::Value::Null),
                            Value::Str(s) => serde_json::Value::String(s.clone()),
                        };
                        m.insert(h.clone(), j);
                    }
                    serde_json::Value::Object(m)
                })
                .collect();
            serde_json::to_string_pretty(&arr).unwrap_or_default() + "\n"
        }
        Format::Md => {
            let esc = |s: &str| clean(s).replace('|', "\\|");
            let num_col: Vec<bool> = (0..headers.len()).map(|j| is_numeric_col(rows, j)).collect();
            let mut s = format!("| {} |\n|", headers.iter().map(|h| esc(h)).collect::<Vec<_>>().join(" | "));
            for n in &num_col {
                s.push_str(if *n { " ---: |" } else { " --- |" });
            }
            s.push('\n');
            for r in rows {
                s.push_str(&format!("| {} |\n", r.iter().map(|v| esc(&v.to_string())).collect::<Vec<_>>().join(" | ")));
            }
            s
        }
    }
}

fn is_numeric_col(rows: &[Vec<Value>], j: usize) -> bool {
    let mut any = false;
    for r in rows {
        match r.get(j) {
            Some(Value::Num(_)) => any = true,
            Some(Value::Null) | None => {}
            Some(Value::Str(_)) => return false,
        }
    }
    any
}

/// Aligned plain-text table; numbers are right-aligned.
pub fn render_table(headers: &[String], rows: &[Vec<Value>], max_width: usize) -> String {
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| r.iter().map(|v| truncate(&clean(&v.to_string()), max_width)).collect())
        .collect();
    let heads: Vec<String> = headers.iter().map(|h| truncate(&clean(h), max_width)).collect();
    let widths: Vec<usize> = (0..heads.len())
        .map(|j| cells.iter().map(|r| r.get(j).map(|c| c.width()).unwrap_or(0)).max().unwrap_or(0).max(heads[j].width()))
        .collect();
    let num: Vec<bool> = (0..heads.len()).map(|j| is_numeric_col(rows, j)).collect();
    let line = |vals: &[String], right: &dyn Fn(usize) -> bool| -> String {
        vals.iter().enumerate().map(|(j, v)| pad(v, widths[j], right(j))).collect::<Vec<_>>().join("  ").trim_end().to_string()
    };
    let mut out = line(&heads, &|j| num[j]);
    out.push('\n');
    out.push_str(&widths.iter().map(|w| "─".repeat(*w)).collect::<Vec<_>>().join("  "));
    out.push('\n');
    for r in &cells {
        out.push_str(&line(r, &|j| num[j]));
        out.push('\n');
    }
    out
}

/// Convenience: a numeric cell.
pub fn num(n: f64) -> Value {
    Value::Num(n)
}

/// Convenience: a text cell (empty string becomes NULL).
pub fn text(s: impl Into<String>) -> Value {
    let s = s.into();
    if s.is_empty() {
        Value::Null
    } else {
        Value::Str(s)
    }
}

pub fn fmt_opt(n: Option<f64>) -> Value {
    n.map(Value::Num).unwrap_or(Value::Null)
}

