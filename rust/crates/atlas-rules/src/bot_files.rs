//! The plain rules behind a bot's files: safe file names, the interactive page's data, CSV, and Excel sheets.
//!
//! From the phone's `BotFileRules.kt` (cases: `BotFileRulesTest.kt`, repeated in `tests/bot_files.rs`); the PC does
//! the same in `desktop/botfiles.js` and `desktop/sheets.js`. Since the phone is the copy being replaced, these
//! follow Kotlin's string semantics (its `trim()` and `isWhitespace()`), written down in [`kt`].
//!
//! Two deliberate differences from `BotFileRules.kt`, neither visible to the user: the .xlsx container is a stored
//! (uncompressed) zip, as the PC's `sheets.js` writes it, instead of Java's deflated one; and the page data is
//! serialised by serde_json instead of org.json (same JSON value, different escaping of a few characters).

use crate::js::{self, js_re};
use serde_json::{Map, Value, json};
use std::fmt::Write as _;

/// Kotlin's string semantics where they differ from JavaScript's.
pub mod kt {
    /// Kotlin's `Char.isWhitespace()`: Java whitespace plus the Unicode space separators (no U+0085, no U+FEFF).
    pub fn is_space(c: char) -> bool {
        matches!(c, '\t'..='\r' | '\u{1C}'..='\u{1F}' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
    }
    /// `s.trim()`.
    pub fn trim(s: &str) -> &str {
        s.trim_matches(is_space)
    }
    /// `s.isBlank()`.
    pub fn is_blank(s: &str) -> bool {
        s.chars().all(is_space)
    }
}

/// The most of a file a bot reads at once.
pub const MAX_READ: usize = 20_000;
/// The largest file a bot writes.
pub const MAX_WRITE: usize = 1_048_576;
/// The largest page.
pub const MAX_PAGE: usize = 2 * 1_048_576;
/// Rows kept in a sheet.
pub const MAX_ROWS: usize = 20_000;
const TEXT_EXT: [&str; 11] = ["txt", "md", "csv", "json", "html", "htm", "xml", "log", "tsv", "yaml", "yml"];

js_re!(BAD_CHARS, r#"[<>:"/\\|?*\u0000-\u001f]"#, "g");
js_re!(ASCII_SPACES, r"[ \t\n\x0B\f\r]+", "g");

/// A bot's file name → a plain name with no folders, keeping a sensible extension ("../../x.txt" → "x.txt").
pub fn file_name(name: Option<&str>, fallback_ext: &str) -> String {
    let unified = name.unwrap_or("").replace('\\', "/");
    let raw = unified.rsplit('/').next().unwrap_or("");
    let dot = raw.rfind('.').filter(|&d| d > 0);
    let ext: String =
        dot.map_or("", |d| &raw[d + 1..]).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let ext = js::take(&ext, 9).to_owned();
    let stem_raw = dot.map_or(raw, |d| &raw[..d]);
    let stem = js::replace_all(&ASCII_SPACES, &js::replace_all(&BAD_CHARS, stem_raw, " "), " ");
    let stem = kt::trim(&stem).trim_matches(['.', ' ']);
    let stem = kt::trim(js::take(stem, 50));
    let stem = if stem.is_empty() { "file" } else { stem };
    format!("{}.{}", not_a_device(stem), if ext.is_empty() { fallback_ext } else { &ext })
}

js_re!(DEVICE, r"^(con|prn|aux|nul|com\d|lpt\d)$", "i");

/// Windows reads "nul", "con", "com1"… (with any extension) as devices, so writing "nul.txt" loses the data: such a
/// name gets " file" after its first part ("nul.txt" → "nul file.txt"), as the project rules already do for folders.
pub fn not_a_device(stem: &str) -> String {
    let (head, rest) = stem.split_once('.').map_or((stem, None), |(h, r)| (h, Some(r)));
    if js::test(&DEVICE, kt::trim(head)) {
        format!("{} file{}", kt::trim(head), rest.map_or(String::new(), |r| format!(".{r}")))
    } else {
        stem.to_owned()
    }
}

/// The extension, lower case.
pub fn ext(name: &str) -> String {
    name.rfind('.').map_or(String::new(), |i| name[i + 1..].to_lowercase())
}

/// Whether a bot may read the file as text.
pub fn is_text(name: &str) -> bool {
    TEXT_EXT.contains(&ext(name).as_str())
}

/// "Report.pdf", then "Report (2).pdf", …: the first name not among `existing`.
pub fn fresh_name(name: &str, existing: &[String]) -> String {
    let exists = |n: &str| existing.iter().any(|e| e == n);
    if !exists(name) {
        return name.to_owned();
    }
    let dot = name.rfind('.').filter(|&d| d > 0);
    let (stem, ext) = dot.map_or((name, ""), |d| (&name[..d], &name[d..]));
    let mut k = 2;
    while exists(&format!("{stem} ({k}){ext}")) {
        k += 1;
    }
    format!("{stem} ({k}){ext}")
}

/// "512 B", "12 KB", "1.5 MB".
pub fn size(n: i64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1_048_576 {
        format!("{} KB", n / 1024)
    } else {
        format!("{} MB", js::to_fixed(n as f64 / 1_048_576.0, 1))
    }
}

/// `v.toString().take(n)` as org.json gives it ("" for null).
fn text(v: Option<&Value>, n: usize) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => js::take(s, n).to_owned(),
        Some(Value::Number(x)) => js::take(&number_text(x), n).to_owned(),
        Some(other) => js::take(&other.to_string(), n).to_owned(),
    }
}

fn number_text(x: &serde_json::Number) -> String {
    if let Some(i) = x.as_i64() {
        return i.to_string();
    }
    java_double(x.as_f64().unwrap_or(0.0))
}

/// Java's `Double.toString`: shortest digits, "1.0" for whole numbers, scientific ("1.0E7") outside 10⁻³…10⁷.
pub fn java_double(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let a = x.abs();
    let sign = if x < 0.0 { "-" } else { "" };
    if (1e-3..1e7).contains(&a) {
        let s = format!("{a}");
        return format!("{sign}{s}{}", if s.contains('.') { "" } else { ".0" });
    }
    let sci = format!("{a:e}");
    let (m, e) = sci.split_once('e').unwrap_or((&sci, "0"));
    format!("{sign}{m}{}E{e}", if m.contains('.') { "" } else { ".0" })
}

fn arr(v: Option<&Value>) -> &[Value] {
    js::arr(v)
}

/// Only the parts the page template knows, with sane sizes (`cleanSpec`).
pub fn clean_spec(title: &str, intro: &str, tables: Option<&Value>, charts: Option<&Value>) -> Value {
    let mut sections = Vec::new();
    for t in arr(tables).iter().take(12).filter(|t| t.is_object()) {
        let cols: Vec<Value> = arr(t.get("columns")).iter().take(40).map(|c| json!(text(Some(c), 120))).collect();
        let rows: Vec<Value> = arr(t.get("rows"))
            .iter()
            .take(5000)
            .filter_map(Value::as_array)
            .map(|row| {
                Value::Array(
                    row.iter()
                        .take(40)
                        .map(|v| if v.is_number() { v.clone() } else { json!(text(Some(v), 1000)) })
                        .collect(),
                )
            })
            .collect();
        sections.push(json!({ "type": "table", "title": text(t.get("title"), 200), "columns": cols, "rows": rows }));
    }
    for c in arr(charts).iter().take(12).filter(|c| c.is_object()) {
        let labels: Vec<Value> = arr(c.get("labels")).iter().take(200).map(|l| json!(text(Some(l), 80))).collect();
        let series: Vec<Value> = arr(c.get("series"))
            .iter()
            .take(8)
            .filter(|s| s.is_object())
            .map(|s| {
                let vals: Vec<Value> = arr(s.get("values"))
                    .iter()
                    .take(200)
                    .map(|v| {
                        // optDouble: a number, or a numeric string; anything else 0
                        let d = match v {
                            Value::Number(n) => n.as_f64().unwrap_or(0.0),
                            Value::String(t) => t.trim().parse::<f64>().unwrap_or(0.0),
                            _ => 0.0,
                        };
                        js::num(if d.is_finite() { d } else { 0.0 })
                    })
                    .collect();
                json!({ "name": text(s.get("name"), 80), "values": vals })
            })
            .collect();
        let ty = c
            .get("type")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .or_else(|| c.get("kind").and_then(Value::as_str))
            .unwrap_or("");
        let kind = if matches!(ty, "bar" | "line" | "pie") { ty } else { "bar" };
        sections.push(json!({ "type": "chart", "title": text(c.get("title"), 200), "kind": kind, "labels": labels, "series": series }));
    }
    json!({ "title": js::take(title, 200), "intro": js::take(intro, 20_000), "sections": sections })
}

/// The template with the page's data put in. "<" is escaped, so nothing in the data can end the script early.
pub fn page_html(template: &str, spec: &Value) -> String {
    let data = spec.to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    let title = spec.get("title").and_then(Value::as_str).filter(|t| !t.is_empty()).unwrap_or("Atlas Page");
    let title = title.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    template
        .replace("/*ATLAS_PAGE_DATA*/null", &data)
        .replace("<title>Atlas Page</title>", &format!("<title>{title}</title>"))
}

/// CSV text → rows (quotes, doubled quotes, CRLF; blank rows dropped).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let s = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let (mut quoted, mut any) = (false, false);
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if quoted {
            if c == '"' {
                if cs.get(i + 1) == Some(&'"') {
                    cell.push('"');
                    i += 2;
                    continue;
                }
                quoted = false;
            } else {
                cell.push(c);
            }
            i += 1;
            continue;
        }
        match c {
            '"' if cell.is_empty() => {
                quoted = true;
                any = true;
            }
            ',' => {
                row.push(std::mem::take(&mut cell));
                any = true;
            }
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
                any = false;
            }
            _ => {
                cell.push(c);
                any = true;
            }
        }
        i += 1;
    }
    if any || !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.into_iter().filter(|r| r.iter().any(|c| !kt::is_blank(c))).collect()
}

/// Rows → CSV text (Excel-friendly: CRLF, quotes where needed).
pub fn to_csv(rows: &[Vec<String>]) -> String {
    let field = |v: &String| {
        let needs = v.contains(['"', ',', '\r', '\n'])
            || (!v.is_empty()
                && (v.chars().next().is_some_and(kt::is_space) || v.chars().next_back().is_some_and(kt::is_space)));
        if needs { format!("\"{}\"", v.replace('"', "\"\"")) } else { v.clone() }
    };
    let mut out =
        rows.iter().map(|r| r.iter().map(field).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\r\n");
    out.push_str("\r\n");
    out
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .chars()
        .filter(|c| matches!(c, '\t' | '\n' | '\r') || *c >= ' ')
        .collect()
}

/// A sheet column's letters: 0 → "A", 26 → "AA".
pub fn col(n: usize) -> String {
    let mut k = n + 1;
    let mut s = Vec::new();
    while k > 0 {
        let r = (k - 1) % 26;
        s.push(char::from(b'A' + r as u8));
        k = (k - 1) / 26;
    }
    s.iter().rev().collect()
}

js_re!(NUMBER, r"^-?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$");
js_re!(LEADING_ZERO, r"^-?0\d");

/// Whether a cell's text is written as a number (short, no leading zero like a phone number).
pub fn is_number(t: &str) -> bool {
    js::test(&NUMBER, t) && js::len(t) < 16 && !js::test(&LEADING_ZERO, t)
}

js_re!(SHEET_BAD, r"[\\/?*\[\]:]", "g");

fn sheet_name(s: &str, i: usize) -> String {
    let n = js::take(kt::trim(&js::replace_all(&SHEET_BAD, s, " ")), 31).to_owned();
    if n.is_empty() { format!("Sheet{}", i + 1) } else { n }
}

/// One worksheet's XML: a bold, frozen header row, sized columns, numbers as numbers, `=` cells as formulas.
pub fn sheet_xml(rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = Vec::new();
    let mut body = String::new();
    for (ri, r) in rows.iter().enumerate() {
        let _ = write!(body, "<row r=\"{}\">", ri + 1);
        for (ci, t) in r.iter().enumerate() {
            let rf = format!("{}{}", col(ci), ri + 1);
            while widths.len() <= ci {
                widths.push(8);
            }
            widths[ci] = 60.min(widths[ci].max(js::len(t) + 2));
            let style = if ri == 0 { " s=\"1\"" } else { "" };
            if t.is_empty() {
            } else if t.starts_with('=') && js::len(t) > 1 {
                let _ = write!(body, "<c r=\"{rf}\"{style}><f>{}</f></c>", xml(&t[1..]));
            } else if is_number(kt::trim(t)) {
                let _ = write!(body, "<c r=\"{rf}\"{style}><v>{}</v></c>", kt::trim(t));
            } else {
                let _ = write!(
                    body,
                    "<c r=\"{rf}\"{style} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    xml(t)
                );
            }
        }
        body.push_str("</row>");
    }
    let cols = if widths.is_empty() {
        String::new()
    } else {
        let list: String = widths.iter().enumerate().fold(String::new(), |mut s, (i, w)| {
            let _ = write!(s, "<col min=\"{0}\" max=\"{0}\" width=\"{w}\" customWidth=\"1\"/>", i + 1);
            s
        });
        format!("<cols>{list}</cols>")
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>{cols}<sheetData>{body}</sheetData></worksheet>"
    )
}

/// The files of an .xlsx (name, content) for sheets given as (name, rows), the first row the header.
pub fn xlsx_files(sheets: &[(String, Vec<Vec<String>>)]) -> Vec<(String, String)> {
    let mut names: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (i, (n, _)) in sheets.iter().enumerate() {
        let base = sheet_name(n, i);
        let mut s = base.clone();
        let mut k = 2;
        while seen.contains(&s.to_lowercase()) {
            s = format!("{} {k}", js::take(&base, 28));
            k += 1;
        }
        seen.push(s.to_lowercase());
        names.push(s);
    }
    let x = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    let mut files = vec![
        (
            "[Content_Types].xml".to_owned(),
            format!(
                "{x}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>{}</Types>",
                (0..names.len()).map(|i| format!("<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>", i + 1)).fold(String::new(), |mut a, x| {
                    a.push_str(&x);
                    a
                })
            ),
        ),
        (
            "_rels/.rels".to_owned(),
            format!("{x}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"),
        ),
        (
            "xl/workbook.xml".to_owned(),
            format!(
                "{x}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>{}</sheets><calcPr fullCalcOnLoad=\"1\"/></workbook>",
                names.iter().enumerate().map(|(i, n)| format!("<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>", xml(n), i + 1, i + 1)).fold(String::new(), |mut a, x| {
                    a.push_str(&x);
                    a
                })
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_owned(),
            format!(
                "{x}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>",
                (0..names.len()).map(|i| format!("<Relationship Id=\"rId{0}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{0}.xml\"/>", i + 1)).fold(String::new(), |mut a, x| {
                    a.push_str(&x);
                    a
                }),
                names.len() + 1
            ),
        ),
        (
            "xl/styles.xml".to_owned(),
            format!("{x}<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/></cellXfs></styleSheet>"),
        ),
    ];
    for (i, (_, rows)) in sheets.iter().enumerate() {
        files.push((format!("xl/worksheets/sheet{}.xml", i + 1), sheet_xml(rows)));
    }
    files
}

/// The .xlsx file for sheets given as (name, rows).
pub fn xlsx(sheets: &[(String, Vec<Vec<String>>)]) -> Vec<u8> {
    zip_stored(&xlsx_files(sheets).iter().map(|(n, d)| (n.as_str(), d.as_bytes())).collect::<Vec<_>>())
}

/// CRC-32 (IEEE), as zip uses.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    c ^ 0xFFFF_FFFF
}

/// A zip of stored (uncompressed) files, as the PC's `sheets.js` writes it.
pub fn zip_stored(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let (crc, size, offset) = (crc32(data), data.len() as u32, out.len() as u32);
        let name_len = name.len() as u16;
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend([20u8, 0, 0, 0, 0, 0, 0, 0, 0x21, 0]); // version, flags, stored, time, date (1980-01-01)
        out.extend(crc.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend(name_len.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(*data);
        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend([20u8, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0x21, 0]);
        central.extend(crc.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend(name_len.to_le_bytes());
        central.extend([0u8; 12]); // extra, comment, disk, internal attrs, external attrs (4)
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let (at, len, n) = (out.len() as u32, central.len() as u32, files.len() as u16);
    out.extend(central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend(len.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

fn cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(d) if n.is_f64() && d == d.floor() && d.is_finite() && d.abs() < 1e15 => format!("{}", d as i64),
            _ => number_text(n),
        },
        other => other.to_string(),
    }
}

/// The bot's sheets (one from `columns` + `rows`, or several in `sheets`, or `csv`) → (name, rows) with the header
/// first. Values become text.
pub fn sheets_from(title: &str, args: &Value) -> Vec<(String, Vec<Vec<String>>)> {
    let rows_of = |a: &[Value]| -> Vec<Vec<String>> {
        a.iter()
            .take(MAX_ROWS)
            .map(|v| match v {
                Value::Array(r) => r.iter().map(cell).collect(),
                Value::Object(o) => o.values().map(cell).collect(),
                other => vec![cell(other)],
            })
            .collect()
    };
    let list = arr(args.get("sheets"));
    let single;
    let src: Vec<&Value> = if list.is_empty() {
        let name = args.get("sheet").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(title);
        let mut o = Map::new();
        o.insert("name".into(), json!(name));
        for k in ["columns", "rows"] {
            if let Some(v @ Value::Array(_)) = args.get(k) {
                o.insert(k.into(), v.clone());
            }
        }
        single = Value::Object(o);
        vec![&single]
    } else {
        list.iter().take(20).filter(|s| s.is_object()).collect()
    };
    src.into_iter()
        .map(|s| {
            let cols: Vec<String> = arr(s.get("columns")).iter().map(cell).collect();
            let rows = match s.get("rows") {
                Some(Value::Array(a)) => rows_of(a),
                _ => match s.get("csv").and_then(Value::as_str).filter(|c| !c.is_empty()) {
                    Some(csv) => parse_csv(csv).into_iter().take(MAX_ROWS).collect(),
                    None => vec![],
                },
            };
            let name = s.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or(title).to_owned();
            let all = if cols.is_empty() { rows } else { std::iter::once(cols).chain(rows).collect() };
            (name, all)
        })
        .collect()
}

/// The line added to a report when the bot made files: where to find them.
pub fn footer(made: &[String]) -> String {
    if made.is_empty() {
        return String::new();
    }
    let more = if made.len() > 12 { format!(" and {} more", made.len() - 12) } else { String::new() };
    format!(
        "\n\n**Files:** {}{more} (open them in Bots › Library).",
        made.iter().take(12).cloned().collect::<Vec<_>>().join(", ")
    )
}

/// A piece of a document: Markdown text, or a table to draw as a grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Markdown.
    Text(String),
    /// Rows of cells (the first the header).
    Table(Vec<Vec<String>>),
}

js_re!(SEPARATOR_CHARS, r"[|:\-\s]", "g");

fn is_row(l: &str) -> bool {
    let t = kt::trim(l);
    t.starts_with('|') && t.matches('|').count() >= 2
}
fn is_separator(l: &str) -> bool {
    let t = kt::trim(l);
    t.starts_with('|') && js::replace_all(&SEPARATOR_CHARS, t, "").is_empty() && t.contains('-')
}
fn cells(l: &str) -> Vec<String> {
    let t = kt::trim(l);
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(|c| kt::trim(c).to_owned()).collect()
}

/// The Markdown in order, with its tables (`| a | b |` lines with a `---` separator) taken out to be drawn as grids.
pub fn split(md: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut text = String::new();
    let norm = md.replace("\r\n", "\n");
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut i = 0;
    let mut fenced = false;
    while i < lines.len() {
        let l = lines[i];
        if l.trim_start_matches(kt::is_space).starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && is_row(l) && i + 1 < lines.len() && is_separator(lines[i + 1]) {
            if !kt::is_blank(&text) {
                out.push(Part::Text(std::mem::take(&mut text)));
            }
            text.clear();
            let mut rows = vec![cells(l)];
            i += 2;
            while i < lines.len() && is_row(lines[i]) {
                rows.push(cells(lines[i]));
                i += 1;
            }
            out.push(Part::Table(rows));
            continue;
        }
        text.push_str(l);
        text.push('\n');
        i += 1;
    }
    if !kt::is_blank(&text) {
        out.push(Part::Text(text));
    }
    out
}
