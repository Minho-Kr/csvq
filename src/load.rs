//! Reading CSV: encoding detection (UTF-8, UTF-16 BOM, CP949/EUC-KR),
//! delimiter detection (`,` `;` tab `|`) and header detection.

use crate::value::{is_null, parse_num};
use anyhow::{anyhow, Context, Result};
use encoding_rs::{Encoding, EUC_KR, UTF_16BE, UTF_16LE, WINDOWS_1252};

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// Find a column by exact name, then case-insensitively, then by 1-based number.
    pub fn col_index(&self, name: &str) -> Option<usize> {
        self.headers
            .iter()
            .position(|h| h == name)
            .or_else(|| self.headers.iter().position(|h| h.eq_ignore_ascii_case(name)))
            .or_else(|| name.parse::<usize>().ok().filter(|n| *n >= 1 && *n <= self.headers.len()).map(|n| n - 1))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadInfo {
    pub encoding: String,
    pub delimiter: u8,
    pub has_header: bool,
}

impl LoadInfo {
    pub fn delimiter_name(&self) -> String {
        match self.delimiter {
            b'\t' => "tab".into(),
            d => format!("'{}'", d as char),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct LoadOptions {
    pub delimiter: Option<u8>,
    pub encoding: Option<String>,
    pub header: Option<bool>,
}

/// Decode bytes to text, returning the encoding name that was used.
pub fn decode(bytes: &[u8], forced: Option<&str>) -> Result<(String, String)> {
    if let Some(label) = forced {
        let label = match label.to_ascii_lowercase().as_str() {
            "cp949" | "ms949" | "uhc" => "euc-kr".to_string(),
            l => l.to_string(),
        };
        let enc = Encoding::for_label(label.as_bytes()).ok_or_else(|| anyhow!("unknown encoding '{label}'"))?;
        let (text, used, _) = enc.decode(bytes);
        return Ok((text.into_owned(), used.name().to_string()));
    }
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return Ok((String::from_utf8_lossy(rest).into_owned(), "UTF-8 (BOM)".into()));
    }
    if bytes.starts_with(b"\xFF\xFE") {
        let (t, _) = UTF_16LE.decode_with_bom_removal(bytes);
        return Ok((t.into_owned(), "UTF-16LE".into()));
    }
    if bytes.starts_with(b"\xFE\xFF") {
        let (t, _) = UTF_16BE.decode_with_bom_removal(bytes);
        return Ok((t.into_owned(), "UTF-16BE".into()));
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok((s.to_string(), "UTF-8".into()));
    }
    let (kr, had_errors) = EUC_KR.decode_without_bom_handling(bytes);
    let bad = kr.chars().filter(|c| *c == '\u{FFFD}').count();
    let hangul = kr.chars().filter(|c| ('\u{AC00}'..='\u{D7A3}').contains(c)).count();
    if !had_errors || (hangul > 0 && bad * 100 <= kr.chars().count()) {
        return Ok((kr.into_owned(), "CP949".into()));
    }
    let (t, _) = WINDOWS_1252.decode_without_bom_handling(bytes);
    Ok((t.into_owned(), "windows-1252".into()))
}

fn parse_records(text: &str, delim: u8, limit: usize) -> Vec<Vec<String>> {
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut out = Vec::new();
    for rec in rdr.records().take(limit) {
        match rec {
            Ok(r) => out.push(r.iter().map(|s| s.to_string()).collect()),
            Err(_) => break,
        }
    }
    out
}

/// Pick the delimiter that splits the sample into the most consistent
/// number of fields (more than one).
pub fn detect_delimiter(text: &str) -> u8 {
    let mut end = text.len().min(64 * 1024);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let sample = &text[..end];
    let mut best = (0.0f64, 0usize, b',');
    for &d in b",\t;|" {
        let recs = parse_records(sample, d, 50);
        if recs.is_empty() {
            continue;
        }
        let mut counts = std::collections::HashMap::new();
        for r in &recs {
            *counts.entry(r.len()).or_insert(0usize) += 1;
        }
        let (&mode, &freq) = counts.iter().max_by_key(|(k, v)| (**v, **k)).unwrap();
        if mode < 2 {
            continue;
        }
        let consistency = freq as f64 / recs.len() as f64;
        if consistency > best.0 + 1e-9 || ((consistency - best.0).abs() < 1e-9 && mode > best.1) {
            best = (consistency, mode, d);
        }
    }
    best.2
}

fn numeric(s: &str) -> bool {
    parse_num(s).is_some()
}

/// Guess whether the first row is a header row.
pub fn detect_header(rows: &[Vec<String>]) -> bool {
    if rows.len() < 2 {
        return true;
    }
    let first = &rows[0];
    let rest = &rows[1..rows.len().min(51)];
    for (j, cell) in first.iter().enumerate() {
        if is_null(cell) || numeric(cell) {
            continue;
        }
        let vals: Vec<&str> = rest.iter().filter_map(|r| r.get(j)).map(|s| s.as_str()).filter(|s| !is_null(s)).collect();
        if !vals.is_empty() && vals.iter().filter(|v| numeric(v)).count() * 10 >= vals.len() * 8 {
            return true; // text above a numeric column
        }
    }
    if first.iter().any(|c| numeric(c)) {
        return false;
    }
    let mut seen = std::collections::HashSet::new();
    if !first.iter().all(|c| seen.insert(c.trim())) {
        return false;
    }
    // All-text table: a header value rarely appears again in its column.
    let repeats = first
        .iter()
        .enumerate()
        .filter(|(j, c)| rest.iter().any(|r| r.get(*j).map(|v| v == *c).unwrap_or(false)))
        .count();
    repeats == 0
}

/// Load a CSV from raw bytes.
pub fn load_bytes(bytes: &[u8], opts: &LoadOptions) -> Result<(Table, LoadInfo)> {
    let (text, encoding) = decode(bytes, opts.encoding.as_deref())?;
    let delimiter = opts.delimiter.unwrap_or_else(|| detect_delimiter(&text));
    let mut records = parse_records(&text, delimiter, usize::MAX);
    // Verify the whole file parsed (parse_records stops on the first error).
    let mut rdr = csv::ReaderBuilder::new().delimiter(delimiter).has_headers(false).flexible(true).from_reader(text.as_bytes());
    if let Some(Err(e)) = rdr.records().nth(records.len()) {
        return Err(anyhow!("CSV parse error: {e}"));
    }
    records.retain(|r| !(r.len() == 1 && r[0].trim().is_empty()));
    let has_header = opts.header.unwrap_or_else(|| detect_header(&records));
    let width = records.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut headers: Vec<String> = if has_header && !records.is_empty() {
        records.remove(0).into_iter().map(|h| h.trim().to_string()).collect()
    } else {
        vec![]
    };
    for i in headers.len()..width {
        headers.push(format!("col{}", i + 1));
    }
    let mut seen = std::collections::HashMap::new();
    for (i, h) in headers.iter_mut().enumerate() {
        if h.is_empty() {
            *h = format!("col{}", i + 1);
        }
        let n = seen.entry(h.clone()).or_insert(0usize);
        *n += 1;
        if *n > 1 {
            *h = format!("{h}_{n}");
        }
    }
    for r in records.iter_mut() {
        r.resize(headers.len(), String::new());
    }
    Ok((Table { headers, rows: records }, LoadInfo { encoding, delimiter, has_header }))
}

/// Load a CSV file, or standard input when `path` is `-`.
pub fn load_path(path: &str, opts: &LoadOptions) -> Result<(Table, LoadInfo)> {
    let bytes = if path == "-" {
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut b)?;
        b
    } else {
        std::fs::read(path).with_context(|| format!("cannot read {path}"))?
    };
    load_bytes(&bytes, opts)
}
