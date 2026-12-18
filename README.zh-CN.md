[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# csvq — 在终端里查看、汇总和查询 CSV 文件

csvq 是一个小巧的可执行文件，负责你拿到任何 CSV 文件后的头五分钟：用可滚动的表格打开它，查看每一列的统计信息，用 SQL 提问，再画一张简单的图表。它会自动判断分隔符、文本编码（包括韩文版 Excel 导出的 CP949/EUC-KR 文件）以及是否有表头行，所以几乎不需要任何参数。

## 杀手级功能

- **无需数据库，直接对 CSV 使用 SQL。** `csvq query "SELECT city, COUNT(*) FROM t WHERE qty > 3 GROUP BY city ORDER BY 2 DESC LIMIT 10" sales.csv` —— 支持带 `COUNT/SUM/AVG/MIN/MAX`（以及 `COUNT(DISTINCT …)`）的 `SELECT`，带 `AND/OR/NOT`、`= != < > <= >=`、`LIKE`、`IN`、`IS NULL` 和四则运算的 `WHERE`，`GROUP BY`、`HAVING`，按名称、别名或位置排序的 `ORDER BY`，`LIMIT/OFFSET` 和 `DISTINCT`。韩文或含空格的列名（`"매출 합계"`）也可以使用。
- **直接打开你手上的文件。** 自动识别 `,` `;` 制表符 `|` 分隔符、UTF-8（有无 BOM 均可）、UTF-16（Excel 的“Unicode 文本”）、CP949/EUC-KR 以及表头行。也可以用 `-d`、`-e`、`--header/--no-header` 手动指定。
- **终端里的图表与导出。** `csvq chart <列>` 对数值列绘制直方图，对其他列绘制最常见取值的条形图；加上 `--to json|md|csv` 即可把任何结果（查询、统计、图表数据、head）转换为 JSON、Markdown 表格或干净的 CSV。

## 功能

- `view`：交互式表格（ratatui），表头和行号固定，可上下左右滚动，可按任意列排序（每按一次 `s` 在升序 / 降序 / 原始顺序之间切换）。
- `stats`：逐列类型推断（int、float、bool、date、text）、计数、空值、不同值数量、最小值、最大值、平均值、中位数、标准差、高频值。
- `head`：显示前几行，也便于转换格式。
- `info`：显示检测结果（行数、列数、分隔符、编码、表头）。
- 使用 `-` 从标准输入读取。
- 识别为空值的写法：空白、`NA`、`N/A`、`null`、`NULL`、`None`、`#N/A`。带千位分隔符的数字（`1,234.5`）也会按数字读取。

## 安装

```sh
cargo build --release
# 可执行文件: target/release/csvq  (Windows 上为 csvq.exe)
```

## 用法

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

查看器按键：方向键或 `h j k l` 移动，`PgUp/PgDn`（或 `b`/空格）翻页，`g`/`G` 跳到首行/末行，`0`/`$` 跳到首列/末列，`s` 按当前列排序，`q` 退出。当输出不是终端时，`view` 会改为打印前 50 行。

`FROM` 后面的表名会被忽略（可以写任何名称，也可以省略 `FROM`）。文本比较区分大小写，`LIKE` 不区分大小写。

## 许可证

可任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT License](LICENSE-MIT) 使用。
