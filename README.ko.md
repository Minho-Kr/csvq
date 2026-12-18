[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# csvq — 터미널에서 CSV 파일을 보고, 요약하고, 질의하기

csvq는 어떤 CSV 파일이든 처음 5분을 책임지는 작은 실행 파일이에요. 스크롤되는 표로 열어 보고, 열마다 통계를 확인하고, SQL로 질문하고, 간단한 차트를 그릴 수 있어요. 구분자, 문자 인코딩(한국어 Excel에서 내보낸 CP949/EUC-KR 파일 포함), 헤더 행이 있는지를 알아서 판단하기 때문에 옵션을 줄 일이 거의 없어요.

## 핵심 기능

- **데이터베이스 없이 CSV에 SQL.** `csvq query "SELECT city, COUNT(*) FROM t WHERE qty > 3 GROUP BY city ORDER BY 2 DESC LIMIT 10" sales.csv` — `COUNT/SUM/AVG/MIN/MAX`(그리고 `COUNT(DISTINCT …)`)가 있는 `SELECT`, `AND/OR/NOT`과 `= != < > <= >=`, `LIKE`, `IN`, `IS NULL`, 사칙연산을 쓰는 `WHERE`, `GROUP BY`, `HAVING`, 이름·별칭·위치로 정렬하는 `ORDER BY`, `LIMIT/OFFSET`, `DISTINCT`를 지원해요. 한국어나 공백이 들어간 열 이름(`"매출 합계"`)도 쓸 수 있어요.
- **가지고 있는 파일 그대로 열어요.** `,` `;` 탭 `|` 구분자, UTF-8(BOM 유무 상관없이), UTF-16(Excel "유니코드 텍스트"), CP949/EUC-KR, 헤더 행을 자동으로 감지해요. 필요하면 `-d`, `-e`, `--header/--no-header`로 직접 지정할 수 있어요.
- **터미널에서 차트와 내보내기.** `csvq chart <열>`은 숫자 열이면 히스토그램을, 그 밖의 열이면 가장 많이 나오는 값의 막대 차트를 그려요. `--to json|md|csv`를 붙이면 질의, 통계, 차트 데이터, head 결과를 JSON, Markdown 표, 깔끔한 CSV로 바꿔 줘요.

## 기능

- `view`: 헤더와 행 번호가 고정된 대화형 표(ratatui). 상하좌우로 스크롤하고, 아무 열로나 정렬할 수 있어요(`s`를 누를 때마다 오름차순 / 내림차순 / 원래 순서).
- `stats`: 열마다 타입 추론(int, float, bool, date, text), 개수, 빈 값, 고유값 수, 최솟값, 최댓값, 평균, 중앙값, 표준편차, 자주 나오는 값.
- `head`: 앞부분 행을 보여 줘요. 형식 변환에도 편해요.
- `info`: 감지한 내용(행 수, 열 수, 구분자, 인코딩, 헤더)을 보여 줘요.
- `-`를 주면 표준 입력에서 읽어요.
- 빈 값으로 보는 표시: 빈칸, `NA`, `N/A`, `null`, `NULL`, `None`, `#N/A`. 천 단위 구분 기호가 있는 숫자(`1,234.5`)도 숫자로 읽어요.

## 설치

```sh
cargo build --release
# 실행 파일: target/release/csvq  (Windows에서는 csvq.exe)
```

## 사용법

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

뷰어 키: 화살표나 `h j k l`로 이동, `PgUp/PgDn`(또는 `b`/스페이스)으로 페이지 이동, `g`/`G`로 첫 행/마지막 행, `0`/`$`로 첫 열/마지막 열, `s`로 현재 열 기준 정렬, `q`로 종료해요. 출력이 터미널이 아니면 `view`는 대신 앞의 50행을 출력해요.

`FROM` 뒤의 테이블 이름은 무시해요(아무 이름이나 써도 되고, `FROM`을 생략해도 돼요). 문자열 비교는 대소문자를 구분하고, `LIKE`는 구분하지 않아요.

## 라이선스

[Apache License 2.0](LICENSE-APACHE)과 [MIT 라이선스](LICENSE-MIT) 중 원하는 쪽을 골라 쓸 수 있어요.
