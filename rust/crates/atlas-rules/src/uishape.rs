//! How a reply is laid out: prose stays prose, and a run of 3+ lines that are times ("23:30 Stretch") or short labels
//! ("Now: Code Atlas") becomes a tidy card of rows. Code is never touched.
//!
//! From `desktop/renderer/uishape.js` and `UiShape.kt` (`row`, `split`, `toneOf`; the cases are in
//! `desktop/test/uishape.test.mjs` and `UiShapeTest.kt`, repeated in `tests/uishape.rs`).

use crate::js::{self, js_re};

js_re!(BULLET, r"^\s*(?:[-•*]|\d{1,2}[.)])\s+");
js_re!(TIME, r"^(\d{1,2}[:.]\d{2}(?:\s?[aApP][mM])?)\s*(?:[-–—·:]\s*)?(.+)$");
js_re!(LABEL, r"^\**([A-Za-z][A-Za-z0-9 '’/&()-]{0,26}?)\**\s*:\**\s+(.+)$");
js_re!(ALERT, r"\b(needs?|waiting|blocked|overdue|missed|late|urgent|action|warning|failed)\b");
js_re!(DONE, r"\b(done|finished|completed|sent|saved|booked)\b");
js_re!(NOW, r"\b(now|current|currently|doing|working|in progress|today)\b");
js_re!(EDGE_STARS, r"^\*+|\*+$", "g");
js_re!(HTTP, r"http", "i");

/// One row of a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The label or time ("Now", "23:30").
    pub key: String,
    /// What it says.
    pub value: String,
    /// `alert`, `done`, `now`, `time` or `plain`.
    pub tone: &'static str,
}

/// A label's tone, from its words.
pub fn tone_of(key: &str) -> &'static str {
    let k = js::lower(key);
    if js::test(&ALERT, &k) {
        "alert"
    } else if js::test(&DONE, &k) {
        "done"
    } else if js::test(&NOW, &k) {
        "now"
    } else {
        "plain"
    }
}

fn stars(s: &str) -> String {
    js::trim(&js::replace_all(&EDGE_STARS, js::trim(s), "")).to_owned()
}

/// A line as a row, or `None`.
pub fn row(line: &str) -> Option<Row> {
    let stripped = js::replace(&BULLET, line, false, "");
    let l = js::trim(&stripped);
    if l.is_empty() || js::len(l) > 140 {
        return None;
    }
    if let Some(t) = js::exec(&TIME, l) {
        let v = stars(t[2].unwrap_or(""));
        if !v.is_empty() {
            return Some(Row {
                key: js::trim(&t[1].unwrap_or("").replacen('.', ":", 1)).to_owned(),
                value: v,
                tone: "time",
            });
        }
    }
    let m = js::exec(&LABEL, l)?;
    let key = js::trim(m[1].unwrap_or("")).to_owned();
    let value = stars(m[2].unwrap_or(""));
    if value.is_empty() || key.split(' ').count() > 4 || js::test(&HTTP, &key) || value.starts_with("//") {
        return None;
    }
    let tone = tone_of(&key);
    Some(Row { key, value, tone })
}

/// A piece of a laid-out reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// Prose, as written.
    Text(String),
    /// A card of rows.
    Rows(Vec<Row>),
}

js_re!(EDGE_NEWLINES, r"^\n+|\n+$", "g");

fn flush_prose(prose: &mut Vec<String>, out: &mut Vec<Segment>) {
    let s = js::replace_all(&EDGE_NEWLINES, &prose.join("\n"), "");
    if !js::trim(&s).is_empty() {
        out.push(Segment::Text(s));
    }
    prose.clear();
}

/// The reply as prose and card segments, in order. A run of at least `min_run` row lines becomes a card.
pub fn split(text: &str, min_run: usize) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut prose: Vec<String> = Vec::new();
    let mut run: Vec<(String, Row)> = Vec::new();
    let mut fence = false;
    let end_run = |run: &mut Vec<(String, Row)>, prose: &mut Vec<String>, out: &mut Vec<Segment>| {
        if run.len() >= min_run {
            flush_prose(prose, out);
            out.push(Segment::Rows(run.iter().map(|r| r.1.clone()).collect()));
        } else {
            prose.extend(run.iter().map(|r| r.0.clone()));
        }
        run.clear();
    };
    for line in text.split('\n') {
        if js::trim_start(line).starts_with("```") {
            end_run(&mut run, &mut prose, &mut out);
            fence = !fence;
            prose.push(line.to_owned());
            continue;
        }
        if let Some(r) = if fence { None } else { row(line) } {
            run.push((line.to_owned(), r));
            continue;
        }
        end_run(&mut run, &mut prose, &mut out);
        prose.push(line.to_owned());
    }
    end_run(&mut run, &mut prose, &mut out);
    flush_prose(&mut prose, &mut out);
    out
}
