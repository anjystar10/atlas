//! # Rows: when a reply is a list of times or labels, show it as a tidy card
//!
//! A reply such as "Now: Code Atlas / 23:23 Gym / 23:30 Stretch" reads better as a small glass card with the label
//! on the left and the thing on the right than as three lines of prose. This is the PC's way of the rule both apps
//! share (`desktop/renderer/uishape.js`, the phone's `UiShape.kt`, and `atlas-rules`' `uishape.rs`): a run of three
//! or more such lines becomes a card; anything shorter, and anything inside a code fence, stays as written.
//!
//! Why a copy here: the shell (`atlas-win`) doesn't depend on `atlas-rules` in this wave (phase-7 decision of
//! 2026-12-13), so this file carries the rule by hand, without regular expressions, and its tests are the cases the
//! Electron app and the phone check (`desktop/test/uishape.test.mjs`). Once `atlas-win` depends on `atlas-rules`,
//! this file goes and the chat calls `atlas_rules::uishape::split` (asked of p7 in docs/rewrite/ui-a.md).

/// One row of a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The label or the time ("Now", "23:30").
    pub key: String,
    /// What it says.
    pub value: String,
    /// `alert`, `done`, `now`, `time` or `plain`: picks the label's colour.
    pub tone: &'static str,
}

/// A piece of a reply: prose (still Markdown) or a card of rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// Prose, as written.
    Text(String),
    /// A card of rows.
    Rows(Vec<Row>),
}

/// JavaScript's `\b`-style word character (ASCII letters, digits, underscore).
fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `\bword\b` in already-lowercased text.
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back().is_none_or(|c| !word_char(c));
        let after = text[i + word.len()..].chars().next().is_none_or(|c| !word_char(c));
        before && after
    })
}

/// A label's tone, from its words (uishape.js `toneOf`).
#[must_use]
pub fn tone_of(key: &str) -> &'static str {
    let k = key.to_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| has_word(&k, w));
    if any(&[
        "need", "needs", "waiting", "blocked", "overdue", "missed", "late", "urgent", "action", "warning", "failed",
    ]) {
        "alert"
    } else if any(&["done", "finished", "completed", "sent", "saved", "booked"]) {
        "done"
    } else if any(&["now", "current", "currently", "doing", "working", "in progress", "today"]) {
        "now"
    } else {
        "plain"
    }
}

/// The value without the stars of the line's own bold at its ends ("**leg day**" → "leg day").
fn stars(s: &str) -> String {
    s.trim().trim_start_matches('*').trim_end_matches('*').trim().to_owned()
}

/// `^\s*(?:[-•*]|\d{1,2}[.)])\s+`: a list bullet or a short number at the start, which a row ignores.
fn strip_bullet(line: &str) -> &str {
    let s = line.trim_start();
    let after = if let Some(rest) = s.strip_prefix(['-', '•', '*']) {
        Some(rest)
    } else {
        let digits = s.bytes().take_while(u8::is_ascii_digit).count();
        if (1..=2).contains(&digits) { s[digits..].strip_prefix(['.', ')']) } else { None }
    };
    match after {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => line,
    }
}

fn is_sep(c: char) -> bool {
    matches!(c, '-' | '–' | '—' | '·' | ':')
}

/// `\s?[aApP][mM]` at the start of `s`: its length in bytes.
fn ampm(s: &str) -> Option<usize> {
    let mut it = s.char_indices();
    let (mut skip, mut c) = it.next()?;
    if c.is_whitespace() {
        (skip, c) = it.next()?;
    }
    let m = it.next()?.1;
    (matches!(c, 'a' | 'A' | 'p' | 'P') && matches!(m, 'm' | 'M')).then_some(skip + c.len_utf8() + 1)
}

/// The TIME pattern of uishape.js, by hand: a clock time at the start of a line, then the thing.
/// Returns the time as written (with `.` turned into `:` later) and the rest.
fn time_row(l: &str) -> Option<(String, String)> {
    let b = l.as_bytes();
    let d = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    // the hour: [01]?\d, or 2[0-3] (only one of them can be followed by ":mm" or ".mm")
    let mut hours = Vec::new();
    if matches!(b.first(), Some(b'0' | b'1')) && d(1) {
        hours.push(2);
    }
    if d(0) {
        hours.push(1);
    }
    if b.first() == Some(&b'2') && matches!(b.get(1), Some(b'0'..=b'3')) {
        hours.push(2);
    }
    for h in hours {
        let (sep, m1, m2) = (b.get(h).copied(), b.get(h + 1).copied(), b.get(h + 2).copied());
        let minutes = matches!(m1, Some(b'0'..=b'5')) && m2.is_some_and(|c| c.is_ascii_digit());
        if !minutes || !matches!(sep, Some(b':' | b'.')) {
            continue;
        }
        let mut end = h + 3;
        // "8.05" is a time only with am/pm or a separator after it (a price, a rate or a version isn't)
        if sep == Some(b'.') {
            let rest = &l[end..];
            let sep_after = rest.trim_start().starts_with(is_sep);
            if ampm(rest).is_none() && !sep_after {
                continue;
            }
        }
        // with am/pm first, then without (the regex backtracks in that order)
        let with = ampm(&l[end..]).map(|n| end + n);
        for stop in with.into_iter().chain(std::iter::once(end)) {
            end = stop;
            let rest = &l[end..];
            // (?!\d|[.,:]\d): not a longer number ("12:30:45", "1.0845")
            let mut cs = rest.chars();
            let next = cs.next();
            if next.is_some_and(|c| c.is_ascii_digit())
                || (matches!(next, Some('.' | ',' | ':')) && cs.next().is_some_and(|c| c.is_ascii_digit()))
            {
                continue;
            }
            // \s*(?:[-–—·:]\s*)?(.+)$
            // (when nothing follows, the regex gives back what it can: a space makes an empty value, which isn't a
            // row; a lone separator becomes the value)
            let after_ws = rest.trim_start();
            let value = if let Some(after_sep) = after_ws.strip_prefix(is_sep) {
                let v = after_sep.trim_start();
                if !v.is_empty() {
                    v
                } else if !after_sep.is_empty() {
                    after_sep
                } else {
                    after_ws
                }
            } else if !after_ws.is_empty() {
                after_ws
            } else if !rest.is_empty() {
                rest
            } else {
                continue;
            };
            return Some((l[..end].to_owned(), value.to_owned()));
        }
    }
    None
}

/// The LABEL pattern of uishape.js, by hand: "Label: thing", the label a letter then up to 26 more of
/// `[A-Za-z0-9 '’/&()-]`, stars allowed around it.
fn label_row(l: &str) -> Option<(String, String)> {
    let s = l.trim_start_matches('*');
    if !s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, ' ' | '\'' | '’' | '/' | '&' | '(' | ')' | '-');
    let mut key_end = None;
    for (n, (i, c)) in s.char_indices().enumerate() {
        // try ending the label here: \**\s*:
        let tail = s[i..].trim_start_matches('*').trim_start();
        if n >= 1 && tail.starts_with(':') {
            key_end = Some((i, s.len() - tail.len()));
            break;
        }
        if n >= 27 || !allowed(c) {
            return None;
        }
    }
    let (key_end, colon) = key_end?;
    // :\**\s+(.+)$
    let after = s[colon + 1..].trim_start_matches('*');
    if !after.starts_with(char::is_whitespace) {
        return None;
    }
    let value = after.trim_start();
    let value = if value.is_empty() { after } else { value };
    Some((s[..key_end].to_owned(), value.to_owned()))
}

/// A line as a row, or `None` (uishape.js `row`).
#[must_use]
pub fn row(line: &str) -> Option<Row> {
    let l = strip_bullet(line).trim();
    if l.is_empty() || l.encode_utf16().count() > 140 {
        return None;
    }
    if let Some((time, rest)) = time_row(l) {
        let value = stars(&rest);
        if !value.is_empty() {
            return Some(Row { key: time.replacen('.', ":", 1).trim().to_owned(), value, tone: "time" });
        }
    }
    let (key, rest) = label_row(l)?;
    let key = key.trim().to_owned();
    let value = stars(&rest);
    let words = key.split(' ').count();
    if value.is_empty() || words > 4 || key.to_lowercase().contains("http") || value.starts_with("//") {
        return None;
    }
    let tone = tone_of(&key);
    Some(Row { key, value, tone })
}

/// The reply as prose and cards, in order: a run of `min_run` or more row lines becomes a card (uishape.js `split`).
#[must_use]
pub fn split(text: &str, min_run: usize) -> Vec<Segment> {
    fn flush(prose: &mut Vec<&str>, out: &mut Vec<Segment>) {
        let joined = prose.join("\n");
        let s = joined.trim_matches('\n');
        if !s.trim().is_empty() {
            out.push(Segment::Text(s.to_owned()));
        }
        prose.clear();
    }
    fn end_run<'a>(run: &mut Vec<(&'a str, Row)>, prose: &mut Vec<&'a str>, out: &mut Vec<Segment>, min_run: usize) {
        if run.len() >= min_run {
            flush(prose, out);
            out.push(Segment::Rows(run.drain(..).map(|r| r.1).collect()));
        } else {
            prose.extend(run.drain(..).map(|r| r.0));
        }
    }
    let mut out = Vec::new();
    let mut prose: Vec<&str> = Vec::new();
    let mut run: Vec<(&str, Row)> = Vec::new();
    let mut fence = false;
    for line in text.split('\n') {
        if line.trim_start().starts_with("```") {
            end_run(&mut run, &mut prose, &mut out, min_run);
            fence = !fence;
            prose.push(line);
            continue;
        }
        if let Some(r) = if fence { None } else { row(line) } {
            run.push((line, r));
            continue;
        }
        end_run(&mut run, &mut prose, &mut out, min_run);
        prose.push(line);
    }
    end_run(&mut run, &mut prose, &mut out, min_run);
    flush(&mut prose, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::unnecessary_wraps)] // reads as what `row` returns
    fn r(key: &str, value: &str, tone: &'static str) -> Option<Row> {
        Some(Row { key: key.into(), value: value.into(), tone })
    }

    // desktop/test/uishape.test.mjs, case for case
    #[test]
    fn labels_and_times_become_rows() {
        assert_eq!(row("Now: Code Atlas"), r("Now", "Code Atlas", "now"));
        assert_eq!(row("23:30 stretch"), r("23:30", "stretch", "time"));
        assert_eq!(row("- **Blocked:** Fix bike"), r("Blocked", "Fix bike", "alert"));
        assert_eq!(row("• 8.05 – Gym").map(|r| r.key), Some("8:05".into()));
        assert_eq!(row("Done today: 1").map(|r| r.tone), Some("done"));
    }

    #[test]
    fn sentences_and_links_are_not_rows() {
        for l in [
            "Here's your day:",
            "Added stretch for today at 23:30 and an alarm will ring then.",
            "https://example.com/page",
            "This sentence has far too many words before its colon: really",
            "",
        ] {
            assert_eq!(row(l), None, "{l}");
        }
    }

    #[test]
    fn a_run_of_three_becomes_rows_the_lead_line_kept() {
        let segs = split(
            "One thing needs you, the rest is on track.\nNeeds your answer: Read 20 pages\nNow: Code Atlas\n23:23 Gym\n23:30 stretch\nBlocked: Fix bike\nDone today: 1",
            3,
        );
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0], Segment::Text("One thing needs you, the rest is on track.".into()));
        let Segment::Rows(rows) = &segs[1] else { panic!("rows expected") };
        let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["Needs your answer", "Now", "23:23", "23:30", "Blocked", "Done today"]);
    }

    #[test]
    fn short_runs_and_code_stay_as_written() {
        let two = "Sure.\nNow: Code Atlas\nNext: Gym\nThat's it.";
        assert_eq!(split(two, 3), vec![Segment::Text(two.into())]);
        let code = "```\na: 1\nb: 2\nc: 3\n```";
        assert_eq!(split(code, 3), vec![Segment::Text(code.into())]);
        let tail = split("Lead\nA: 1\nB: 2\nC: 3\n\nWant me to move anything?", 3);
        assert_eq!(tail.len(), 3);
        assert_eq!(tail[2], Segment::Text("Want me to move anything?".into()));
    }

    #[test]
    fn prices_rates_and_versions_are_not_times() {
        for l in [
            "- 12.50 for a coffee",
            "- 1.0845 entry",
            "- 0.11.4: trading stop on both devices",
            "12:30:45 server restarted",
            "3.75 – sandwich",
            "25:00 nothing",
            "1.25 million people live there",
        ] {
            assert_eq!(row(l), None, "{l}");
        }
        let prices = "Prices today:\n- 2.50 for a coffee\n- 3.10 for tea\n- 1.20 for water";
        assert_eq!(split(prices, 3), vec![Segment::Text(prices.into())]);
        assert_eq!(row("7:45am Breakfast").map(|r| r.key), Some("7:45am".into()));
        assert_eq!(row("3.30pm call").map(|r| r.key), Some("3:30pm".into()));
        assert_eq!(row("23:30: Stretch"), r("23:30", "Stretch", "time"));
        assert_eq!(row("10:30-11:00 Meeting"), r("10:30", "11:00 Meeting", "time"));
    }

    #[test]
    fn the_odd_corners_of_the_patterns() {
        // a time alone: the regex gives "am" back to the value rather than fail
        assert_eq!(row("7:45am"), r("7:45", "am", "time"));
        assert_eq!(row("Now : spaced"), r("Now", "spaced", "now"));
        assert_eq!(row("Key:no-space"), None);
        assert_eq!(row("**Now:** **Code**"), r("Now", "Code", "now"));
        assert_eq!(row("9:15 – In progress"), r("9:15", "In progress", "time"));
        assert_eq!(tone_of("Work in progress"), "now");
        assert_eq!(tone_of("Needed"), "plain");
        assert_eq!(row("A label that is far too long to be a label: x"), None);
    }
}
