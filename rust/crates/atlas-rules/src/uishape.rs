//! How a reply is laid out: prose stays prose, and a run of 3+ lines that are times ("23:30 Stretch") or short labels
//! ("Now: Code Atlas") becomes a tidy card of rows. Code is never touched.
//!
//! From `desktop/renderer/uishape.js` and `UiShape.kt` (`row`, `split`, `toneOf`; the cases are in
//! `desktop/test/uishape.test.mjs` and `UiShapeTest.kt`, repeated in `tests/uishape.rs`).
//!
//! One difference is a choice of the screen, not of the rule: the phone draws bold inside a row, so with `bold` a pair
//! of stars inside a value is kept ("08:00 — **leg day**"); the PC shows values as plain text and strips them.

use crate::js::{self, js_re};

js_re!(BULLET, r"^\s*(?:[-•*]|\d{1,2}[.)])\s+");
// a clock time (0–23 h, 00–59 min) at the start of the line; "8.05" counts only with am/pm or a dash after it, so a
// price ("12.50 for a coffee"), a rate ("1.0845 entry"), a version ("0.11.4: …") or "12:30:45" isn't taken for one
js_re!(
    TIME,
    r"^((?:[01]?\d|2[0-3])(?::[0-5]\d|\.[0-5]\d(?=\s?[aApP][mM]|\s*[-–—·:]))(?:\s?[aApP][mM])?)(?!\d|[.,:]\d)\s*(?:[-–—·:]\s*)?(.+)$"
);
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

fn stars(s: &str, bold: bool) -> String {
    if !bold {
        return js::trim(&js::replace_all(&EDGE_STARS, js::trim(s), "")).to_owned();
    }
    // the stray stars of the line's own bold go ("**Now: Code Atlas**" → "Code Atlas"); a pair inside is kept
    let mut t = js::trim(s).to_owned();
    let lead = t.len() - t.trim_start_matches('*').len();
    if lead > 0 && !t[lead..].contains(&t[..lead]) {
        t = js::trim(&t[lead..]).to_owned();
    }
    let tail = t.len() - t.trim_end_matches('*').len();
    if tail > 0 && !t[..t.len() - tail].contains(&t[t.len() - tail..]) {
        t = js::trim(&t[..t.len() - tail]).to_owned();
    }
    t
}

/// A line as a row, or `None` (the PC's way: stars at a value's ends are dropped).
pub fn row(line: &str) -> Option<Row> {
    row_with(line, false)
}

/// A line as a row; with `bold`, a pair of stars inside the value is kept for the screen to draw (the phone's way).
pub fn row_with(line: &str, bold: bool) -> Option<Row> {
    let stripped = js::replace(&BULLET, line, false, "");
    let l = js::trim(&stripped);
    if l.is_empty() || js::len(l) > 140 {
        return None;
    }
    if let Some(t) = js::exec(&TIME, l) {
        let v = stars(t[2].unwrap_or(""), bold);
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
    let value = stars(m[2].unwrap_or(""), bold);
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
    split_with(text, min_run, false)
}

/// [`split`], with [`row_with`]'s `bold`.
pub fn split_with(text: &str, min_run: usize, bold: bool) -> Vec<Segment> {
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
        if let Some(r) = if fence { None } else { row_with(line, bold) } {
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
