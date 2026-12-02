//! The phone's BotFileRulesTest.kt cases through the Rust rules (names, CSV, Excel, the page, Markdown tables).

#![allow(missing_docs, clippy::cast_possible_truncation, clippy::unwrap_used, clippy::unreadable_literal)]

use atlas_rules::bot_files::{self as f, Part};
use serde_json::{Value, json};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// The entries of a stored zip (what `xlsx` writes).
fn unzip(b: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    let u16_at = |i: usize| usize::from(u16::from_le_bytes([b[i], b[i + 1]]));
    let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    while u32_at(i) == 0x0403_4b50 {
        let (size, name_len, extra) = (u32_at(i + 18), u16_at(i + 26), u16_at(i + 28));
        let name = String::from_utf8(b[i + 30..i + 30 + name_len].to_vec()).unwrap();
        let start = i + 30 + name_len + extra;
        let data = &b[start..start + size];
        assert_eq!(f::crc32(data) as usize, u32_at(i + 14), "crc of {name}");
        out.push((name, String::from_utf8(data.to_vec()).unwrap()));
        i = start + size;
    }
    out
}

#[test]
fn file_names_stay_in_the_folder() {
    assert_eq!(f::file_name(Some("../../evil.txt"), "txt"), "evil.txt");
    assert_eq!(f::file_name(Some("..\\..\\evil.txt"), "txt"), "evil.txt");
    assert_eq!(f::file_name(Some("/data/data/com.anjy.atlas/notes.md"), "txt"), "notes.md");
    assert_eq!(f::file_name(Some("a:b.csv"), "txt"), "a b.csv");
    assert_eq!(f::file_name(Some(""), "txt"), "file.txt");
    assert_eq!(f::file_name(Some("..."), "txt"), "file.txt");
    assert_eq!(f::file_name(Some("Report"), "pdf"), "Report.pdf");
    assert_eq!(f::file_name(Some("Report.PDF"), "txt"), "Report.pdf");
    assert!(!f::file_name(Some("x/../../y.html"), "txt").contains('/'));
    // Windows devices: the data would go nowhere
    assert_eq!(f::file_name(Some("nul.txt"), "txt"), "nul file.txt");
    assert_eq!(f::file_name(Some("COM1.csv"), "txt"), "COM1 file.csv");
    assert_eq!(f::file_name(Some("con.tar.gz"), "txt"), "con file.tar.gz");
    assert_eq!(f::file_name(Some("console.txt"), "txt"), "console.txt");
}

#[test]
fn fresh_names_never_overwrite() {
    let taken = s(&["Report.pdf", "Report (2).pdf"]);
    assert_eq!(f::fresh_name("Report.pdf", &taken), "Report (3).pdf");
    assert_eq!(f::fresh_name("Other.pdf", &taken), "Other.pdf");
}

#[test]
fn csv_quotes_where_needed_and_reads_back() {
    let rows = vec![s(&["Name", "Note"]), s(&["Pixel, 9a", "says \"hi\""]), s(&["two\nlines", " padded "])];
    let csv = f::to_csv(&rows);
    assert_eq!(csv, "Name,Note\r\n\"Pixel, 9a\",\"says \"\"hi\"\"\"\r\n\"two\nlines\",\" padded \"\r\n");
    assert_eq!(f::parse_csv(&csv), rows);
}

#[test]
fn excel_file_is_valid_with_numbers_text_and_formulas() {
    let book = f::xlsx(&[(
        "Prices".into(),
        vec![
            s(&["Phone", "Price", "Qty", "Total"]),
            s(&["Pixel <9a> & co", "499", "2", "=B2*C2"]),
            s(&["007", "1e3", "", "=SUM(D2:D2)"]),
        ],
    )]);
    let parts = unzip(&book);
    let names: Vec<&str> = parts.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "[Content_Types].xml",
            "_rels/.rels",
            "xl/workbook.xml",
            "xl/_rels/workbook.xml.rels",
            "xl/styles.xml",
            "xl/worksheets/sheet1.xml"
        ]
    );
    let sheet = &parts[5].1;
    assert!(
        sheet.contains(
            "<c r=\"A2\" t=\"inlineStr\"><is><t xml:space=\"preserve\">Pixel &lt;9a&gt; &amp; co</t></is></c>"
        )
    );
    assert!(sheet.contains("<c r=\"B2\"><v>499</v></c>"));
    assert!(sheet.contains("<c r=\"D2\"><f>B2*C2</f></c>"));
    assert!(
        sheet.contains("<c r=\"A3\" t=\"inlineStr\"><is><t xml:space=\"preserve\">007</t></is></c>"),
        "a leading zero stays text"
    );
    assert!(sheet.contains("<c r=\"B3\"><v>1e3</v></c>"));
    assert!(!sheet.contains("r=\"C3\""), "empty cells are left out");
    assert!(sheet.contains("<c r=\"A1\" s=\"1\" t=\"inlineStr\">"), "header is bold");
    assert!(parts[2].1.contains("<sheet name=\"Prices\" sheetId=\"1\" r:id=\"rId1\"/>"));
}

#[test]
fn column_letters() {
    let got: Vec<String> = [0, 25, 26, 51, 52, 701, 702].iter().map(|n| f::col(*n)).collect();
    assert_eq!(got, ["A", "Z", "AA", "AZ", "BA", "ZZ", "AAA"]);
}

#[test]
fn sheets_from_the_bots_arguments() {
    let one = f::sheets_from("Phones", &json!({ "columns": ["A", "B"], "rows": [["x", 2.0], ["y", 2.5]] }));
    assert_eq!(one, vec![("Phones".to_owned(), vec![s(&["A", "B"]), s(&["x", "2"]), s(&["y", "2.5"])])]);
    let two = f::sheets_from(
        "Book",
        &json!({ "sheets": [{ "name": "S1", "columns": ["C"], "rows": [["1"]] }, { "name": "S1", "csv": "h1,h2\n1,2\n" }] }),
    );
    assert_eq!(two.len(), 2);
    assert_eq!(two[1].1, vec![s(&["h1", "h2"]), s(&["1", "2"])]);
    let parts = unzip(&f::xlsx(&two));
    let wb = &parts[2].1;
    assert!(wb.contains("name=\"S1\"") && wb.contains("name=\"S1 2\""), "same sheet names get told apart");
}

#[test]
fn page_data_cant_break_out_of_its_script() {
    let tpl = "<title>Atlas Page</title><script type=\"application/json\">/*ATLAS_PAGE_DATA*/null</script>";
    let spec = f::clean_spec(
        "A <b>title</b>",
        "</script><script>alert(1)</script>",
        Some(&json!([{ "columns": ["a"], "rows": [["</script>"]] }])),
        None,
    );
    let html = f::page_html(tpl, &spec);
    assert_eq!(html.matches("</script>").count(), 1);
    assert!(html.contains("<title>A &lt;b&gt;title&lt;/b&gt;</title>"));
    let data = html.split("application/json\">").nth(1).unwrap().split("</script>").next().unwrap();
    assert!(!data.contains('<') && data.contains("\\u003c"), "every < in the data is escaped");
    let back: Value = serde_json::from_str(&data.replace("\\u003c", "<")).unwrap();
    assert_eq!(back["sections"][0]["rows"][0][0], "</script>");
}

#[test]
fn page_spec_is_capped_and_charts_cleaned() {
    let rows: Vec<Value> = (0..6000).map(|i| json!([format!("r{i}")])).collect();
    let spec = f::clean_spec(
        "T",
        "",
        Some(&json!([{ "columns": ["a"], "rows": rows }])),
        Some(&json!([{ "type": "donut", "labels": ["x"], "series": [{ "values": ["abc", 3] }] }])),
    );
    assert_eq!(spec["sections"][0]["rows"].as_array().unwrap().len(), 5000);
    assert_eq!(spec["sections"][1]["kind"], "bar");
    assert_eq!(spec["sections"][1]["series"][0]["values"][0].as_f64(), Some(0.0));
}

#[test]
fn tables_are_taken_out_of_the_markdown_for_the_grid() {
    let parts = f::split(
        "## Title\n\nIntro.\n\n| Phone | Price |\n|---|---:|\n| Pixel | $499 |\n| Galaxy | $449 |\n\nAfter.\n\n```\n| not | a table |\n|---|---|\n```\n",
    );
    assert_eq!(parts.len(), 3);
    assert!(matches!(&parts[0], Part::Text(t) if t.contains("Intro.")));
    assert_eq!(parts[1], Part::Table(vec![s(&["Phone", "Price"]), s(&["Pixel", "$499"]), s(&["Galaxy", "$449"])]));
    assert!(
        matches!(&parts[2], Part::Text(t) if t.contains("| not | a table |")),
        "a table inside a code block stays code"
    );
}

#[test]
fn report_footer_names_the_files() {
    assert_eq!(f::footer(&[]), "");
    assert_eq!(f::footer(&s(&["a.pdf", "b.xlsx"])), "\n\n**Files:** a.pdf, b.xlsx (open them in Bots › Library).");
    assert_eq!(f::size(512), "512 B");
    assert_eq!(f::size(1536), "1 KB");
    assert_eq!(f::size(1_572_864), "1.5 MB");
    assert_eq!(f::java_double(1.23456789e7), "1.23456789E7");
    assert_eq!(f::java_double(2.5), "2.5");
}
