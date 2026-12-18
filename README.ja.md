[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# csvq — ターミナルで CSV ファイルを見て、要約して、クエリする

csvq は、どんな CSV ファイルでも最初の 5 分をまかなう小さなバイナリです。スクロールできる表で開き、列ごとの統計を確認し、SQL で質問し、手早くチャートを描けます。区切り文字、文字コード（韓国語版 Excel が書き出す CP949/EUC-KR を含む）、ヘッダー行の有無を自動判定するので、オプションを指定する必要はほとんどありません。

## キラー機能

- **データベースなしで CSV に SQL。** `csvq query "SELECT city, COUNT(*) FROM t WHERE qty > 3 GROUP BY city ORDER BY 2 DESC LIMIT 10" sales.csv` — `COUNT/SUM/AVG/MIN/MAX`（および `COUNT(DISTINCT …)`）付きの `SELECT`、`AND/OR/NOT`・`= != < > <= >=`・`LIKE`・`IN`・`IS NULL`・四則演算を使える `WHERE`、`GROUP BY`、`HAVING`、名前・別名・位置で並べ替える `ORDER BY`、`LIMIT/OFFSET`、`DISTINCT` に対応。韓国語や空白を含む列名（`"매출 합계"`）も使えます。
- **手元のファイルをそのまま開けます。** `,` `;` タブ `|` の区切り文字、UTF-8（BOM の有無を問わず）、UTF-16（Excel の「Unicode テキスト」）、CP949/EUC-KR、ヘッダー行を自動検出します。`-d`、`-e`、`--header/--no-header` で個別に指定することもできます。
- **ターミナルでチャートとエクスポート。** `csvq chart <列>` は数値列ならヒストグラム、それ以外なら出現頻度の高い値の棒グラフを描きます。`--to json|md|csv` を付ければ、クエリ・統計・チャートデータ・head の結果を JSON、Markdown の表、きれいな CSV に変換できます。

## 機能

- `view`：ヘッダーと行番号を固定した対話型の表（ratatui）。上下左右にスクロールし、任意の列で並べ替えできます（`s` を押すたびに昇順 / 降順 / 元の順序）。
- `stats`：列ごとの型推論（int、float、bool、date、text）、件数、空値、ユニーク数、最小値、最大値、平均、中央値、標準偏差、頻出値。
- `head`：先頭の行を表示します。形式の変換にも便利です。
- `info`：検出結果（行数、列数、区切り文字、文字コード、ヘッダー）を表示します。
- `-` を指定すると標準入力から読み込みます。
- 空値として扱う表記：空欄、`NA`、`N/A`、`null`、`NULL`、`None`、`#N/A`。桁区切り付きの数値（`1,234.5`）も数値として読みます。

## インストール

```sh
cargo build --release
# バイナリ: target/release/csvq  (Windows では csvq.exe)
```

## 使い方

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

ビューアーのキー：矢印キーまたは `h j k l` で移動、`PgUp/PgDn`（または `b`/スペース）でページ移動、`g`/`G` で先頭行/最終行、`0`/`$` で先頭列/最終列、`s` で現在の列で並べ替え、`q` で終了。出力先がターミナルでない場合、`view` は代わりに先頭 50 行を出力します。

`FROM` の後のテーブル名は無視されます（どんな名前でもよく、`FROM` を省略しても構いません）。文字列の比較は大文字と小文字を区別し、`LIKE` は区別しません。

## ライセンス

[Apache License 2.0](LICENSE-APACHE) または [MIT License](LICENSE-MIT) のいずれかを選んで利用できます。
