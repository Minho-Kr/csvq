use anyhow::{bail, Result};
use clap::{Args, Parser, Subcommand};
use csvq::chart::{chart_data, chart_rows, render_chart, ChartKind};
use csvq::output::{render, render_table, Format};
use csvq::{load_path, sql, stats, LoadInfo, LoadOptions, Table, Value};
use std::io::IsTerminal;

#[derive(Parser)]
#[command(name = "csvq", version, about = "Look at, summarize and query CSV files from the terminal")]
struct Cli {
    #[command(flatten)]
    load: LoadArgs,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Args)]
struct LoadArgs {
    /// Field delimiter: , ; | tab (default: auto-detect)
    #[arg(short, long, global = true)]
    delimiter: Option<String>,
    /// Text encoding such as utf-8, cp949, euc-kr, utf-16le (default: auto-detect)
    #[arg(short, long, global = true)]
    encoding: Option<String>,
    /// The first row is a header (default: auto-detect)
    #[arg(long, global = true, conflicts_with = "no_header")]
    header: bool,
    /// The first row is data; columns are named col1, col2, ...
    #[arg(long, global = true)]
    no_header: bool,
}

#[derive(Subcommand)]
enum Cmd {
    /// Interactive table viewer (scroll, frozen header, sort with `s`)
    View { file: String },
    /// Per-column type, count, nulls, distinct, min/max/mean/median/std, top values
    Stats {
        file: String,
        /// Number of top values to list per column
        #[arg(long, default_value_t = 3)]
        top: usize,
        /// Output format: table, csv, json, md
        #[arg(long, default_value = "table")]
        to: Format,
    },
    /// Run a SQL query, e.g. "SELECT city, COUNT(*) FROM t GROUP BY city ORDER BY 2 DESC"
    Query {
        sql: String,
        file: String,
        /// Output format: table, csv, json, md
        #[arg(long, default_value = "table")]
        to: Format,
    },
    /// Histogram (numeric column) or bar chart of top values (text column)
    Chart {
        /// Column name or 1-based number
        column: String,
        file: String,
        /// Number of histogram bins
        #[arg(long, default_value_t = 10)]
        bins: usize,
        /// Number of values in a bar chart
        #[arg(long, default_value_t = 15)]
        top: usize,
        /// Bar width in characters
        #[arg(long, default_value_t = 40)]
        width: usize,
        /// Force a histogram or a bar chart
        #[arg(long, value_parser = ["auto", "hist", "bar"], default_value = "auto")]
        kind: String,
        /// Print the chart data as table, csv, json or md instead of bars
        #[arg(long)]
        to: Option<Format>,
    },
    /// Print the first rows (also converts: --to csv|json|md)
    Head {
        file: String,
        #[arg(short, long, default_value_t = 10)]
        n: usize,
        #[arg(long, default_value = "table")]
        to: Format,
    },
    /// Show what was detected: encoding, delimiter, header, size
    Info { file: String },
}

fn load_opts(a: &LoadArgs) -> Result<LoadOptions> {
    let delimiter = match a.delimiter.as_deref() {
        None => None,
        Some("tab") | Some("\\t") | Some("\t") => Some(b'\t'),
        Some(s) if s.len() == 1 => Some(s.as_bytes()[0]),
        Some(s) => bail!("delimiter must be one character or 'tab', got '{s}'"),
    };
    let header = if a.header { Some(true) } else if a.no_header { Some(false) } else { None };
    Ok(LoadOptions { delimiter, encoding: a.encoding.clone(), header })
}

fn info_line(path: &str, t: &Table, i: &LoadInfo) -> String {
    format!(
        "{path}: {} rows × {} columns · delimiter {} · {} · header {}",
        t.rows.len(),
        t.headers.len(),
        i.delimiter_name(),
        i.encoding,
        if i.has_header { "yes" } else { "no (columns named col1..)" }
    )
}

fn raw_rows(t: &Table, n: usize) -> Vec<Vec<Value>> {
    t.rows.iter().take(n).map(|r| r.iter().map(|c| Value::from_cell(c)).collect()).collect()
}

fn main() {
    if let Err(e) = run(Cli::parse()) {
        eprintln!("error: {e:#}");
        std::process::exit(2);
    }
}

fn run(cli: Cli) -> Result<()> {
    let opts = load_opts(&cli.load)?;
    match cli.cmd {
        Cmd::View { file } => {
            let (t, i) = load_path(&file, &opts)?;
            if std::io::stdout().is_terminal() {
                csvq::view::run(t, &format!("{file} · {} · {}", i.delimiter_name(), i.encoding))?;
            } else {
                println!("{}", info_line(&file, &t, &i));
                print!("{}", render_table(&t.headers, &raw_rows(&t, 50), 30));
            }
        }
        Cmd::Stats { file, top, to } => {
            let (t, i) = load_path(&file, &opts)?;
            let (h, rows) = stats::stats_rows(&t, top);
            if to == Format::Table {
                println!("{}\n", info_line(&file, &t, &i));
            }
            print!("{}", render(&h, &rows, to));
        }
        Cmd::Query { sql, file, to } => {
            let (t, _) = load_path(&file, &opts)?;
            let rs = sql::run(&sql, &t)?;
            print!("{}", render(&rs.headers, &rs.rows, to));
            if to == Format::Table {
                eprintln!("({} row{})", rs.rows.len(), if rs.rows.len() == 1 { "" } else { "s" });
            }
        }
        Cmd::Chart { column, file, bins, top, width, kind, to } => {
            let (t, _) = load_path(&file, &opts)?;
            let k = match kind.as_str() {
                "hist" => ChartKind::Hist,
                "bar" => ChartKind::Bar,
                _ => ChartKind::Auto,
            };
            let c = chart_data(&t, &column, k, bins, top)?;
            match to {
                Some(fmt) => {
                    let (h, rows) = chart_rows(&c);
                    print!("{}", render(&h, &rows, fmt));
                }
                None => print!("{}", render_chart(&c, width)),
            }
        }
        Cmd::Head { file, n, to } => {
            let (t, _) = load_path(&file, &opts)?;
            print!("{}", render(&t.headers, &raw_rows(&t, n), to));
        }
        Cmd::Info { file } => {
            let (t, i) = load_path(&file, &opts)?;
            println!("{}", info_line(&file, &t, &i));
            println!("columns: {}", t.headers.join(", "));
        }
    }
    Ok(())
}
