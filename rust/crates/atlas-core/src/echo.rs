//! # A key a service quotes back (review P3-R20)
//!
//! A service that turns a request down sometimes quotes the key it was sent ("Incorrect API key provided: …"). That
//! sentence is shown in the chat, saved, synced and logged, so the key must be out of it first.
//! [`crate::scrub`] knows keys by their shape (`sk-…`, `AIza…`), but Mistral's, Cohere's and most custom services'
//! keys have no telling shape. Here the exact key that was sent is known, so that text is what becomes `[key]`:
//!
//! - [`mask`], for an error text: the whole key in any form it may come back in (as it is, URL-encoded, with JSON's
//!   `\/`, in another case, after `Bearer `), and pieces of it: cut short, `abcd…wxyz`, "ending in wxyz".
//! - [`mask_exact`], for an answer that worked, where only a whole, long key is worth looking for.
//! - [`mask_error`], for the error object some services put inside a 200 answer.
//!
//! The same rules as the phone's `KeyEcho.kt` and the PC's `desktop/renderer/keyecho.js`;
//! `tools/key-echo-fixtures.json` holds all three to the same answers. It works on characters, not bytes, so an answer
//! in any language stays whole.

use regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::LazyLock;

/// What stands in for a key.
pub const MASK: &str = "[key]";
/// Shorter than this isn't treated as a secret at all; shorter than `WORDY` only counts as a word of its own.
const LEAST: usize = 4;
const WORDY: usize = 8;
/// A key at least this long is also looked for in pieces; a piece this long (`PIECE`) is enough by itself.
const PIECES_FROM: usize = 12;
const PIECE: usize = 8;
/// In an answer that worked only whole keys this long are replaced: "local" may be a word.
const LONG: usize = 16;

// ASCII classes and boundaries on purpose: keys are ASCII, and the workspace's regex has no Unicode Perl classes
static SCHEME: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(?i:bearer|token|apikey|api-key|key|bot)[ \t]+(.+)$").ok());
static GAP: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?:\[?(?:\.{2,}|\u{2026})\]?|\*+|\u{2022}+|[xX]{4,}|#{3,})+").ok());
static NAMED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?-u:\b)(ending|ends|end|last|starting|starts|begins|beginning|prefix|suffix|key|token|secret|password|provided|credentials?)(?-u:\b)",
        r"([^A-Za-z0-9]{0,4}(?:(?:in|with|is|are|was|of|by|characters?|digits?|four|4)(?-u:\b)[^A-Za-z0-9]{1,4}){0,3})([A-Za-z0-9_-]{4,})"
    ))
    .ok()
});

/// Longest first, so a key that holds another one is replaced whole.
fn sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()).then_with(|| a.cmp(b)));
    list.dedup();
    list
}

/// The secrets themselves: trimmed, without `Bearer ` before them.
fn cores(secrets: &[&str]) -> Vec<String> {
    let bare = |s: &str| {
        let raw = s.trim();
        let core = SCHEME.as_ref().and_then(|re| re.captures(raw)).and_then(|c| c.get(1)).map_or(raw, |m| m.as_str());
        core.trim().to_owned()
    };
    sorted(secrets.iter().map(|s| bare(s)).filter(|c| c.chars().count() >= LEAST).collect())
}

/// Every byte that isn't a letter, digit or `- _ . ~` as `%XX` (the strictest URL encoding).
fn percent(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || b"_.~-".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn forms_of(core: &str) -> Vec<String> {
    let mut out = vec![core.to_owned()];
    for f in [percent(core), core.replace('/', "\\/")] {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

fn whole(text: &str, list: &[String], least: usize) -> String {
    let forms = sorted(list.iter().filter(|c| c.chars().count() >= least).flat_map(|c| forms_of(c)).collect());
    let mut t = text.to_owned();
    for f in &forms {
        let Ok(re) = Regex::new(&format!("(?i){}", regex::escape(f))) else { continue };
        let alone = f.chars().count() < WORDY;
        let mut out = String::with_capacity(t.len());
        let mut last = 0;
        for m in re.find_iter(&t) {
            let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            if alone && (word(t[..m.start()].chars().next_back()) || word(t[m.end()..].chars().next())) {
                continue;
            }
            out.push_str(&t[last..m.start()]);
            out.push_str(MASK);
            last = m.end();
        }
        out.push_str(&t[last..]);
        t = out;
    }
    t
}

/// The longest end of `before` (at most the whole key) that is the key's own start, and stands as a word of its own there.
fn head_len(before: &str, key: &str) -> usize {
    before
        .char_indices()
        .rev()
        .map(|(i, _)| &before[i..])
        .take_while(|s| s.len() <= key.len())
        .filter(|s| key.starts_with(*s))
        .filter(|s| !before[..before.len() - s.len()].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric()))
        .map(str::len)
        .max()
        .unwrap_or(0)
}

/// The longest start of `after` that is the key's own end, and stands as a word of its own there.
fn tail_len(after: &str, key: &str) -> usize {
    after
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .take_while(|&n| n <= key.len())
        .filter(|&n| key.ends_with(&after[..n]))
        .filter(|&n| !after[n..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric()))
        .max()
        .unwrap_or(0)
}

/// `abcd…wxyz`, `abcd****wxyz`, `...wxyz`: what stands on either side of the gap, when it's the key's own start or end.
fn gaps(text: &str, key: &str) -> String {
    let Some(re) = GAP.as_ref() else { return text.to_owned() };
    let (mut out, mut last, mut from) = (String::with_capacity(text.len()), 0, 0);
    while let Some(m) = re.find_at(text, from) {
        from = m.end();
        let at_least_two = |n: usize| if n >= 2 { n } else { 0 };
        let head = at_least_two(head_len(&text[last..m.start()], key));
        let tail = at_least_two(tail_len(&text[m.end()..], key));
        if (head == 0 || tail == 0) && head.max(tail) < 4 {
            continue;
        }
        out.push_str(&text[last..m.start() - head]);
        out.push_str(MASK);
        last = m.end() + tail;
        from = last;
    }
    out.push_str(&text[last..]);
    out
}

/// "ending in wxyz", "the key abcd": a short piece named as one, when it is the key's own start or end.
fn named(text: &str, key: &str) -> String {
    let Some(re) = NAMED.as_ref() else { return text.to_owned() };
    let (mut out, mut last, mut from) = (String::with_capacity(text.len()), 0, 0);
    while let Some(c) = re.captures_at(text, from) {
        let (Some(word), Some(piece)) = (c.get(1), c.get(3)) else { break };
        if !key.starts_with(piece.as_str()) && !key.ends_with(piece.as_str()) {
            from = word.end();
            continue;
        }
        out.push_str(&text[last..piece.start()]);
        out.push_str(MASK);
        last = piece.end();
        from = last;
    }
    out.push_str(&text[last..]);
    out
}

/// Any run of `PIECE` or more characters that is part of the key: a key that was cut in part.
fn runs(text: &str, key: &str) -> String {
    let k: Vec<char> = key.chars().collect();
    let t: Vec<char> = text.chars().collect();
    if k.len() < PIECE || t.len() < PIECE {
        return text.to_owned();
    }
    let grams: HashSet<&[char]> = k.windows(PIECE).collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < t.len() {
        if i + PIECE > t.len() || !grams.contains(&t[i..i + PIECE]) {
            out.push(t[i]);
            i += 1;
            continue;
        }
        let mut e = i + PIECE;
        while e < t.len() && k.windows(e + 1 - i).any(|w| w == &t[i..=e]) {
            e += 1;
        }
        out.push_str(MASK);
        i = e;
    }
    out
}

/// An error text with every trace of `secrets` out of it. Mask first, shorten after: a cut key is harder to recognise.
pub fn mask(text: &str, secrets: &[&str]) -> String {
    let list = cores(secrets);
    if text.is_empty() || list.is_empty() {
        return text.to_owned();
    }
    let mut t = whole(text, &list, LEAST);
    for core in list.iter().filter(|c| c.chars().count() >= PIECES_FROM) {
        for f in forms_of(core) {
            t = runs(&named(&gaps(&t, &f), &f), &f);
        }
    }
    t
}

/// An answer that worked, with whole keys out of it (a service that shows back the request it got).
pub fn mask_exact(text: &str, secrets: &[&str]) -> String {
    whole(text, &cores(secrets), LONG)
}

/// Cleans the `error` object a service put inside an answer (at the top, or on its first choice); the rest, which is
/// the model's own words, isn't touched.
pub fn mask_error(body: &mut Value, secrets: &[&str]) {
    if let Some(e) = body.get_mut("error") {
        mask_strings(e, secrets);
    }
    if let Some(e) = body.get_mut("choices").and_then(|c| c.get_mut(0)).and_then(|c| c.get_mut("error")) {
        mask_strings(e, secrets);
    }
}

fn mask_strings(v: &mut Value, secrets: &[&str]) {
    match v {
        Value::String(s) => *s = mask(s, secrets),
        Value::Array(a) => a.iter_mut().for_each(|x| mask_strings(x, secrets)),
        Value::Object(o) => o.values_mut().for_each(|x| mask_strings(x, secrets)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cases the phone and the PC answer too. "Basic" sign-ins are theirs alone: no AI service here uses one.
    #[test]
    fn the_shared_cases() {
        let f: Value = serde_json::from_str(include_str!("../../../../tools/key-echo-fixtures.json")).unwrap();
        let secrets = |c: &Value| -> Vec<String> {
            c["secrets"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_owned()).collect()
        };
        let mut ran = 0;
        for (section, run) in [("mask", mask as fn(&str, &[&str]) -> String), ("exact", mask_exact)] {
            for c in f[section].as_array().unwrap() {
                let s = secrets(c);
                if s.iter().any(|s| s.starts_with("Basic ")) {
                    continue;
                }
                let refs: Vec<&str> = s.iter().map(String::as_str).collect();
                assert_eq!(run(c["text"].as_str().unwrap(), &refs), c["out"].as_str().unwrap(), "{}", c["name"]);
                ran += 1;
            }
        }
        assert!(ran > 30, "only {ran} cases ran");
    }

    #[test]
    fn only_the_error_inside_an_answer_is_cleaned() {
        let key = "made-up-key-q7Zt4mXvB2nRk9LsWd3F";
        let mut v = serde_json::json!({ "error": { "message": format!("bad {key}"), "code": 401 }, "choices": [{ "message": { "content": "made-up-" } }] });
        mask_error(&mut v, &[key]);
        assert_eq!(v["error"]["message"], "bad [key]");
        assert_eq!(v["error"]["code"], 401);
        assert_eq!(v["choices"][0]["message"]["content"], "made-up-");
    }
}
