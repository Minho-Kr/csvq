//! Terminal charts: histograms for numeric columns, bar charts of the most
//! frequent values for everything else.

use crate::load::Table;
use crate::output::{num, text};
use crate::stats::infer_kind;
use crate::value::{fmt_num, is_null, parse_num, Value};
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Auto,
    Hist,
    Bar,
}

#[derive(Debug, Clone)]
pub struct Chart {
    pub title: String,
    pub labels: Vec<String>,
    pub counts: Vec<usize>,
}

/// Compute chart data for one column.
pub fn chart_data(table: &Table, col: &str, kind: ChartKind, bins: usize, top: usize) -> Result<Chart> {
    let j = table
        .col_index(col)
        .ok_or_else(|| anyhow!("unknown column '{col}' (columns: {})", table.headers.join(", ")))?;
    let vals: Vec<&str> = table.rows.iter().map(|r| r[j].as_str()).collect();
    let nulls = vals.iter().filter(|v| is_null(v)).count();
    let numeric = infer_kind(vals.iter().copied()).numeric();
    let name = &table.headers[j];
    if kind == ChartKind::Hist || (kind == ChartKind::Auto && numeric) {
        let xs: Vec<f64> = vals.iter().filter_map(|v| parse_num(v)).collect();
        if xs.is_empty() {
            return Err(anyhow!("column '{name}' has no numeric values"));
        }
        let (lo, hi) = xs.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        let bins = bins.max(1);
        let all_int = xs.iter().all(|x| x.fract() == 0.0);
        // Integer columns with a small range get one bin per value.
        let (bins, step) = if all_int && hi - lo < bins as f64 {
            ((hi - lo) as usize + 1, 1.0)
        } else if hi == lo {
            (1, 1.0)
        } else {
            (bins, (hi - lo) / bins as f64)
        };
        let mut counts = vec![0usize; bins];
        for x in &xs {
            let b = (((x - lo) / step) as usize).min(bins - 1);
            counts[b] += 1;
        }
        let labels = (0..bins)
            .map(|b| {
                let a = lo + step * b as f64;
                if all_int && step == 1.0 {
                    fmt_num(a)
                } else {
                    let close = if b == bins - 1 { ']' } else { ')' };
                    let from = if b == 0 { lo } else { round_sig(a) };
                    let to = if b == bins - 1 { hi } else { round_sig(a + step) };
                    format!("[{}, {}{close}", fmt_num(from), fmt_num(to))
                }
            })
            .collect();
        let title = format!("histogram of {name} (n={}, nulls={nulls}, min={}, max={})", xs.len(), fmt_num(lo), fmt_num(hi));
        return Ok(Chart { title, labels, counts });
    }
    let mut freq: HashMap<&str, usize> = HashMap::new();
    for v in vals.iter().filter(|v| !is_null(v)) {
        *freq.entry(v.trim()).or_insert(0) += 1;
    }
    let distinct = freq.len();
    let mut items: Vec<(&str, usize)> = freq.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let shown = items.len().min(top.max(1));
    let rest: usize = items[shown..].iter().map(|x| x.1).sum();
    let mut labels: Vec<String> = items[..shown].iter().map(|x| x.0.to_string()).collect();
    let mut counts: Vec<usize> = items[..shown].iter().map(|x| x.1).collect();
    if rest > 0 {
        labels.push(format!("({} other)", distinct - shown));
        counts.push(rest);
    }
    let title = format!("top values of {name} (n={}, nulls={nulls}, distinct={distinct})", vals.len() - nulls);
    Ok(Chart { title, labels, counts })
}

fn round_sig(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let mag = 10f64.powi(4 - x.abs().log10().ceil() as i32);
    (x * mag).round() / mag
}

/// Draw horizontal bars with eighth-block precision.
pub fn render_chart(c: &Chart, width: usize) -> String {
    let max = c.counts.iter().copied().max().unwrap_or(0).max(1);
    let total: usize = c.counts.iter().sum();
    let lw = c.labels.iter().map(|l| l.width()).max().unwrap_or(0).min(30);
    let width = width.max(10);
    let mut out = format!("{}\n", c.title);
    for (l, &n) in c.labels.iter().zip(&c.counts) {
        let eighths = (n * width * 8 + max / 2) / max;
        let mut bar = "█".repeat(eighths / 8);
        let part = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"][eighths % 8];
        bar.push_str(part);
        if bar.is_empty() && n > 0 {
            bar.push('▏');
        }
        let label = crate::output::truncate(l, 30);
        let fill = " ".repeat(lw.saturating_sub(label.width()));
        let pct = if total > 0 { n as f64 * 100.0 / total as f64 } else { 0.0 };
        out.push_str(&format!("{label}{fill} │{bar} {n} ({pct:.1}%)\n"));
    }
    out
}

/// Chart data as a result set (for `--to csv|json|md`).
pub fn chart_rows(c: &Chart) -> (Vec<String>, Vec<Vec<Value>>) {
    let rows = c.labels.iter().zip(&c.counts).map(|(l, n)| vec![text(l.clone()), num(*n as f64)]).collect();
    (vec!["bucket".into(), "count".into()], rows)
}
