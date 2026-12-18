[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# csvq — Look at, summarize and query CSV files from the terminal

csvq is one small binary for the first five minutes with any CSV file: open it in a scrollable table, get per-column statistics, ask questions in SQL, and draw a quick chart. It figures out the delimiter, the text encoding (including CP949/EUC-KR files exported by Korean Excel) and whether there is a header row, so you rarely need any flags.

## Killer features

- **SQL on a CSV, no database.** `csvq query "SELECT city, COUNT(*) FROM t WHERE qty > 3 GROUP BY city ORDER BY 2 DESC LIMIT 10" sales.csv` — `SELECT` with `COUNT/SUM/AVG/MIN/MAX` (and `COUNT(DISTINCT …)`), `WHERE` with `AND/OR/NOT`, `= != < > <= >=`, `LIKE`, `IN`, `IS NULL`, arithmetic, `GROUP BY`, `HAVING`, `ORDER BY` (by name, alias or position), `LIMIT/OFFSET`, `DISTINCT`. Korean or spaced column names work (`"매출 합계"`).
- **Opens the file you actually have.** Auto-detects `,` `;` tab `|` delimiters, UTF-8 (with or without BOM), UTF-16 (Excel "Unicode text"), CP949/EUC-KR, and the header row. Override any of it with `-d`, `-e`, `--header/--no-header`.
- **Charts and exports in the terminal.** `csvq chart <column>` draws a histogram for numbers or a bar chart of the most common values; `--to json|md|csv` turns any result (query, stats, chart data, head) into JSON, a Markdown table or clean CSV.

## Features

- `view`: interactive table (ratatui) with frozen header and row numbers, scrolling in both directions, sort by any column (`s` cycles ascending / descending / original order).
- `stats`: per-column type inference (int, float, bool, date, text), count, nulls, distinct, min, max, mean, median, standard deviation, top values.
- `head`: first rows, also handy for converting formats.
- `info`: what was detected (rows, columns, delimiter, encoding, header).
- Reads from standard input with `-`.
- Null markers recognised: empty, `NA`, `N/A`, `null`, `NULL`, `None`, `#N/A`. Numbers with thousands separators (`1,234.5`) are understood.

## Install

```sh
cargo build --release
# binary: target/release/csvq  (csvq.exe on Windows)
```

## Usage

```sh
csvq view examples/sales.csv
csvq stats examples/sales.csv
csvq stats examples/korean_cp949.csv --to md
csvq query "SELECT product, AVG(unit_price) AS avg FROM t GROUP BY product ORDER BY avg DESC" examples/sales.csv
csvq query "SELECT * FROM t WHERE city LIKE 'se%' AND revenue IS NOT NULL" examples/sales.csv --to json
csvq chart revenue examples/sales.csv --bins 5
csvq chart city examples/sales.csv --to csv
csvq head data.tsv -n 20 --to md
cat export.csv | csvq -e cp949 --no-header stats -
```

```text
$ csvq query "SELECT city, COUNT(*), SUM(revenue) AS total FROM t WHERE qty > 3 GROUP BY city ORDER BY 2 DESC LIMIT 3" examples/sales.csv
city     COUNT(*)  total
───────  ────────  ─────
Busan          21  70170
Seoul          20  46660
Daejeon        17  26995
(3 rows)

$ csvq chart revenue examples/sales.csv --bins 5 --width 30
histogram of revenue (n=115, nulls=5, min=25, max=10935)
[25, 2207)    │██████████████████████████████ 87 (75.7%)
[2207, 4389)  │███▌ 10 (8.7%)
[4389, 6571)  │██▊ 8 (7.0%)
[6571, 8753)  │██▏ 6 (5.2%)
[8753, 10935] │█▍ 4 (3.5%)

$ csvq stats examples/korean_cp949.csv
korean_cp949.csv: 6 rows × 4 columns · delimiter ';' · CP949 · header yes

column  type  count  nulls  distinct  min   max     mean  median        std  top values
──────  ────  ─────  ─────  ────────  ────  ────  ──────  ──────  ─────────  ────────────────────────────
지역    text      6      0         3  대구  서울                             서울 (3), 부산 (2), 대구 (1)
수량    int       6      0         6  3     20    9.3333       8     6.0882  12 (1), 20 (1), 3 (1)
...
```

Viewer keys: arrows or `h j k l` move, `PgUp/PgDn` (or `b`/space) page, `g`/`G` first/last row, `0`/`$` first/last column, `s` sort by the current column, `q` quit. When the output is not a terminal, `view` prints the first 50 rows instead.

The table name after `FROM` is ignored (any name works, `FROM` can be left out). Text comparison is case-sensitive; `LIKE` is case-insensitive.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any contribution you submit for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
