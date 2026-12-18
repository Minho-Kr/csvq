use csvq::chart::{chart_data, render_chart, ChartKind};
use csvq::load::{decode, detect_delimiter, detect_header};
use csvq::output::{render, Format};
use csvq::sql::run;
use csvq::stats::{column_stats, Kind};
use csvq::view::{draw, ViewState};
use csvq::{load_bytes, LoadOptions, Table, Value};
use ratatui::backend::TestBackend;
use ratatui::Terminal;

const SALES: &str = "city,product,qty,price\nSeoul,apple,3,1.5\nBusan,pear,5,2\nSeoul,pear,1,2\nDaegu,apple,10,1.5\nSeoul,grape,,4\nBusan,apple,7,1.5\n";

fn table(csv: &str) -> Table {
    load_bytes(csv.as_bytes(), &LoadOptions::default()).unwrap().0
}

fn cells(t: &Table, sql: &str) -> Vec<Vec<String>> {
    run(sql, t).unwrap().rows.iter().map(|r| r.iter().map(|v| v.to_string()).collect()).collect()
}

#[test]
fn delimiter_detection() {
    assert_eq!(detect_delimiter("a,b,c\n1,2,3\n"), b',');
    assert_eq!(detect_delimiter("name;amount\nx;1,5\ny;2,75\n"), b';');
    assert_eq!(detect_delimiter("a\tb\tc\n1\t2,5\t3\n"), b'\t');
    assert_eq!(detect_delimiter("id|note\n1|\"a, b\"\n2|c\n"), b'|');
    assert_eq!(detect_delimiter("x,y\n\"1;2\",3\n"), b',');
}

#[test]
fn encoding_detection_cp949_utf8_utf16() {
    // A Korean Excel-style export: CP949, semicolons, CRLF.
    let text = "이름;도시;점수\r\n김민수;서울;90\r\n이영희;부산;85\r\n";
    let (bytes, _, _) = encoding_rs::EUC_KR.encode(text);
    assert!(std::str::from_utf8(&bytes).is_err(), "fixture must not be UTF-8");
    let (t, info) = load_bytes(&bytes, &LoadOptions::default()).unwrap();
    assert_eq!(info.encoding, "CP949");
    assert_eq!(info.delimiter, b';');
    assert!(info.has_header);
    assert_eq!(t.headers, ["이름", "도시", "점수"]);
    assert_eq!(t.rows[1], ["이영희", "부산", "85"]);

    let mut bom = b"\xEF\xBB\xBF".to_vec();
    bom.extend_from_slice("a,b\n1,2\n".as_bytes());
    let (t, info) = load_bytes(&bom, &LoadOptions::default()).unwrap();
    assert_eq!((info.encoding.as_str(), t.headers[0].as_str()), ("UTF-8 (BOM)", "a"));

    let mut u16 = vec![0xFF, 0xFE];
    for unit in "열\t값\n가\t1\n".encode_utf16() {
        u16.extend_from_slice(&unit.to_le_bytes());
    }
    let (t, info) = load_bytes(&u16, &LoadOptions::default()).unwrap();
    assert_eq!(info.encoding, "UTF-16LE");
    assert_eq!(info.delimiter, b'\t');
    assert_eq!(t.headers, ["열", "값"]);

    let (s, enc) = decode(&bytes, Some("cp949")).unwrap();
    assert!(s.starts_with("이름") && enc == "EUC-KR");
}

#[test]
fn header_detection() {
    let rows = |v: &[&[&str]]| v.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect::<Vec<Vec<String>>>();
    assert!(detect_header(&rows(&[&["name", "age"], &["ann", "31"], &["bob", "42"]])));
    assert!(!detect_header(&rows(&[&["1", "2"], &["3", "4"]])));
    assert!(!detect_header(&rows(&[&["x", "y"], &["x", "z"], &["w", "y"]])));
    let (t, info) = load_bytes(b"10,20\n30,40\n", &LoadOptions::default()).unwrap();
    assert!(!info.has_header);
    assert_eq!(t.headers, ["col1", "col2"]);
    assert_eq!(t.rows.len(), 2);
    let forced = LoadOptions { header: Some(true), ..Default::default() };
    assert_eq!(load_bytes(b"10,20\n30,40\n", &forced).unwrap().0.headers, ["10", "20"]);
}

#[test]
fn column_stats_and_types() {
    let t = table(SALES);
    let qty = column_stats(&t, 2, 3);
    assert_eq!(qty.kind, Kind::Int);
    assert_eq!((qty.count, qty.nulls, qty.distinct), (5, 1, 5));
    assert_eq!(qty.min, Value::Num(1.0));
    assert_eq!(qty.max, Value::Num(10.0));
    assert!((qty.mean.unwrap() - 5.2).abs() < 1e-9);
    assert_eq!(qty.median, Some(5.0));
    let price = column_stats(&t, 3, 3);
    assert_eq!(price.kind, Kind::Float);
    let city = column_stats(&t, 0, 2);
    assert_eq!(city.kind, Kind::Text);
    assert_eq!(city.top, vec![("Seoul".to_string(), 3), ("Busan".to_string(), 2)]);
    let dates = table("d\n2026-01-05\n2026/02/10\n\n");
    assert_eq!(column_stats(&dates, 0, 1).kind, Kind::Date);
}

#[test]
fn sql_group_order_limit() {
    let t = table(SALES);
    let r = cells(&t, "SELECT city, COUNT(*), SUM(qty) FROM t GROUP BY city ORDER BY 2 DESC, city LIMIT 2");
    assert_eq!(r, [["Seoul", "3", "4"], ["Busan", "2", "12"]]);
    let rs = run("SELECT product, AVG(price) AS avg_price FROM t GROUP BY product ORDER BY avg_price DESC", &t).unwrap();
    assert_eq!(rs.headers, ["product", "avg_price"]);
    assert_eq!(rs.rows[0][0], Value::Str("grape".into()));
    let r = cells(&t, "SELECT COUNT(*), COUNT(qty), MIN(price), MAX(city), COUNT(DISTINCT city) FROM t");
    assert_eq!(r, [["6", "5", "1.5", "Seoul", "3"]]);
}

#[test]
fn sql_where_like_and_or() {
    let t = table(SALES);
    let r = cells(&t, "SELECT city, qty FROM t WHERE qty >= 3 AND (city = 'Seoul' OR product LIKE 'PE%') ORDER BY qty");
    assert_eq!(r, [["Seoul", "3"], ["Busan", "5"]]);
    let r = cells(&t, "SELECT product FROM t WHERE qty IS NULL");
    assert_eq!(r, [["grape"]]);
    let r = cells(&t, "SELECT DISTINCT product FROM t WHERE city != 'Daegu' AND product NOT LIKE '%e' ORDER BY product");
    assert_eq!(r, [["pear"]]);
    let r = cells(&t, "SELECT qty * price AS total FROM t WHERE city IN ('Daegu', 'Busan') ORDER BY total DESC LIMIT 1 OFFSET 1");
    assert_eq!(r, [["10.5"]]);
    let r = cells(&t, "SELECT city, SUM(qty) s FROM t GROUP BY city HAVING SUM(qty) > 5 ORDER BY s");
    assert_eq!(r, [["Daegu", "10"], ["Busan", "12"]]);
}

#[test]
fn sql_errors() {
    let t = table(SALES);
    let e = run("SELECT nope FROM t", &t).unwrap_err().to_string();
    assert!(e.contains("unknown column 'nope'"), "{e}");
    assert!(run("SELECT city FROM t WHERE SUM(qty) > 1", &t).is_err());
    assert!(run("SELECT city FROM t ORDER BY 9", &t).is_err());
    assert!(run("SELECT city FROM t WHERE city = 'x", &t).is_err());
    assert!(run("SELECT city FROM t LIMIT", &t).is_err());
}

#[test]
fn quoted_unicode_identifiers() {
    let t = table("지역,\"매출 합계\"\n서울,10\n부산,5\n서울,1\n");
    let r = cells(&t, "SELECT 지역, SUM(\"매출 합계\") AS 합 FROM t GROUP BY 지역 ORDER BY 합 DESC");
    assert_eq!(r, [["서울", "11"], ["부산", "5"]]);
}

#[test]
fn output_formats() {
    let t = table(SALES);
    let rs = run("SELECT city, qty FROM t WHERE product = 'grape' OR qty = 10", &t).unwrap();
    let json: serde_json::Value = serde_json::from_str(&render(&rs.headers, &rs.rows, Format::Json)).unwrap();
    assert_eq!(json[0]["qty"], serde_json::json!(10));
    assert_eq!(json[1]["qty"], serde_json::Value::Null);
    let md = render(&rs.headers, &rs.rows, Format::Md);
    assert!(md.starts_with("| city | qty |\n| --- | ---: |\n| Daegu | 10 |"));
    let csv = render(&rs.headers, &rs.rows, Format::Csv);
    assert_eq!(csv, "city,qty\nDaegu,10\nSeoul,\n");
    let table_out = render(&rs.headers, &rs.rows, Format::Table);
    assert!(table_out.lines().nth(2).unwrap().starts_with("Daegu"));
}

#[test]
fn charts() {
    let t = table(SALES);
    let h = chart_data(&t, "qty", ChartKind::Auto, 4, 10).unwrap();
    assert_eq!(h.counts.iter().sum::<usize>(), 5);
    assert_eq!(h.counts.len(), 4);
    assert!(h.labels[0].starts_with("[1,") && h.labels[3].ends_with("10]"));
    let b = chart_data(&t, "city", ChartKind::Auto, 10, 2).unwrap();
    assert_eq!(b.labels, ["Seoul", "Busan", "(1 other)"]);
    assert_eq!(b.counts, [3, 2, 1]);
    let out = render_chart(&b, 20);
    assert!(out.contains("│████████████████████ 3 (50.0%)"), "{out}");
    assert!(out.lines().nth(1).unwrap().starts_with("Seoul "));
    assert!(chart_data(&t, "missing", ChartKind::Auto, 10, 10).is_err());
}

#[test]
fn viewer_renders_and_sorts() {
    let t = table(SALES);
    let mut st = ViewState::new(t, "sales.csv");
    let mut term = Terminal::new(TestBackend::new(70, 8)).unwrap();
    let screen = |term: &mut Terminal<TestBackend>, st: &mut ViewState| -> Vec<String> {
        term.draw(|f| draw(f, st)).unwrap();
        let buf = term.backend().buffer().clone();
        (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>())
            .collect()
    };
    let s = screen(&mut term, &mut st);
    assert!(s[1].contains("city") && s[1].contains("price"), "{s:?}");
    assert!(s[2].contains("Seoul"));
    assert!(s[7].contains("row 1/6"));
    // Sort qty descending: move to column 3, press s twice.
    st.right();
    st.right();
    st.toggle_sort();
    st.toggle_sort();
    assert_eq!(st.current(), Some("10"));
    let s = screen(&mut term, &mut st);
    assert!(s[1].contains("qty ▼"), "{s:?}");
    assert!(s[2].contains("Daegu"));
    // Header stays frozen while scrolling past the visible rows.
    st.down(5);
    let s = screen(&mut term, &mut st);
    assert!(s[1].contains("city") && s[7].contains("row 6/6"));
    st.toggle_sort();
    assert_eq!(st.sort, None);
    assert_eq!(st.order, (0..6).collect::<Vec<_>>());
}
