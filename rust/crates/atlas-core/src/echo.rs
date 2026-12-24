//! # A key a service quotes back (review P3-R20)
//!
//! A service that turns a request down sometimes quotes the key it was sent ("Incorrect API key provided: …"). That
//! sentence is shown in the chat, saved, synced and logged, so the key must be out of it first.
//! [`crate::scrub`] knows keys by their shape (`sk-…`, `AIza…`), but Mistral's, Cohere's and most custom services'
//! keys have no telling shape. Here the exact key that was sent is known, so that text is what becomes `[key]`:
//!
//! - [`mask`], for an error text: the whole key in any form it may come back in (as it is, URL-encoded, with JSON's or
//!   HTML's escapes, in groups of four, inside base64, after `Bearer `), and pieces of it: cut short, `abcd…wxyz`,
//!   "ending in wxyz". Capitals never matter. Only the first [`LIMIT`] bytes are kept.
//! - [`mask_exact`], for an answer that worked, where only a whole, long key is worth looking for.
//! - [`mask_error`], for the error object some services put inside a 200 answer.
//! - [`in_address`]: what is secret in a web address (a custom service's key may stand there, 014-R6).
//!
//! The same rules as the phone's `KeyEcho.kt` and the PC's `desktop/renderer/keyecho.js`;
//! `tools/key-echo-fixtures.json` holds all three to the same answers. It works on characters, not bytes, so an answer
//! in any language stays whole.

use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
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
/// An error is cut here: nobody reads further, and a hostile answer must not keep the app busy (review R24-R7).
pub const LIMIT: usize = 64 * 1024;
/// What stands beside a gap (`abcd…`) is looked at this far; longer pieces are found by themselves.
const BESIDE: usize = 64;

// ASCII classes and boundaries on purpose: keys are ASCII, and the workspace's regex has no Unicode Perl classes
static SCHEME: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(?i:bearer|token|apikey|api-key|key|bot)[ \t]+(.+)$").ok());
static GAP: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?:\[?(?:\.{2,}|\u{2026})\]?|\*+|\u{2022}+|[xX]{4,}|#{3,})+").ok());
static BASE64: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9+/_-]{11,}={0,2}").ok());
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

/// The ways a service writes the same key: as it is, in a web address, in JSON (three habits), on an HTML page.
fn forms_of(core: &str) -> Vec<String> {
    let json = core.replace('\\', "\\\\").replace('"', "\\\"");
    let careful = json.replace('&', "\\u0026").replace('<', "\\u003c").replace('>', "\\u003e");
    let html = core
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;");
    let mut out = vec![core.to_owned()];
    for f in [percent(core), core.replace('/', "\\/"), json.replace('/', "\\/"), json, careful, html] {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// `text` in groups of four characters.
fn fours(text: &str) -> Vec<String> {
    text.chars().collect::<Vec<_>>().chunks(4).map(|c| c.iter().collect()).collect()
}

/// The key in groups of four, as app passwords are shown (`abcd efgh ijkl mnop`), whichever way it was sent.
fn grouped(text: &str, list: &[String]) -> String {
    let mut t = text.to_owned();
    for core in list {
        let bare: String = core.chars().filter(|c| !matches!(c, ' ' | '\t')).collect();
        if bare.chars().count() < PIECES_FROM {
            continue;
        }
        let parts: Vec<String> = fours(&bare).iter().map(|p| regex::escape(p)).collect();
        if let Ok(re) = Regex::new(&format!("(?i){}", parts.join(r"[ \x{a0}\t\r\n-]{0,2}"))) {
            t = re.replace_all(&t, MASK).into_owned();
        }
    }
    t
}

/// The bytes a base64 text stands for (either alphabet, no padding); as far as it goes.
fn unbase64(text: &str) -> Vec<u8> {
    let (mut out, mut bits, mut have) = (Vec::with_capacity(text.len() * 3 / 4), 0u32, 0u32);
    for b in text.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => break,
        };
        bits = (bits << 6) | u32::from(v);
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push(u8::try_from((bits >> have) & 0xFF).unwrap_or_default());
        }
    }
    out
}

/// Base64 that holds the key, alone or among other things: a `Basic …` header, a mail sign-in's `AUTH PLAIN …`.
fn encoded(text: &str, list: &[String]) -> String {
    let Some(re) = BASE64.as_ref() else { return text.to_owned() };
    // one character a byte, so a key keeps its shape whatever stands around it
    let wide = |b: &[u8]| b.iter().map(|&b| char::from(b)).collect::<String>();
    let keys: Vec<String> = list.iter().filter(|c| c.len() >= WORDY - 2).map(|c| wide(c.as_bytes())).collect();
    if keys.is_empty() {
        return text.to_owned();
    }
    re.replace_all(text, |m: &regex::Captures<'_>| {
        let run = m[0].trim_end_matches('=');
        // something may stand glued before it
        let held = (0..4).any(|at| {
            let plain = wide(&unbase64(&run[at..]));
            let low = plain.to_ascii_lowercase();
            keys.iter()
                .any(|k| low.contains(&k.to_ascii_lowercase()) || (k.len() >= PIECES_FROM && runs(&plain, k) != plain))
        });
        if held { MASK.to_owned() } else { m[0].to_owned() }
    })
    .into_owned()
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

/// The longest end of `before` (small letters) that is the key's own start, and stands as a word of its own there.
fn head_len(before: &str, key: &str) -> usize {
    (2..=key.len().min(before.len()).min(BESIDE))
        .rev()
        .find(|&n| {
            let at = before.len() - n;
            key.is_char_boundary(n)
                && before.ends_with(&key[..n])
                && !before[..at].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric())
        })
        .unwrap_or(0)
}

/// The longest start of `after` (small letters) that is the key's own end, and stands as a word of its own there.
fn tail_len(after: &str, key: &str) -> usize {
    (2..=key.len().min(after.len()).min(BESIDE))
        .rev()
        .find(|&n| {
            let from = key.len() - n;
            key.is_char_boundary(from)
                && after.starts_with(&key[from..])
                && !after[n..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        })
        .unwrap_or(0)
}

/// `abcd…wxyz`, `abcd****wxyz`, `...wxyz`: what stands on either side of the gap, when it's the key's own start or end.
fn gaps(text: &str, key: &str) -> String {
    let Some(re) = GAP.as_ref() else { return text.to_owned() };
    let (low, key) = (text.to_ascii_lowercase(), key.to_ascii_lowercase());
    let (mut out, mut last, mut from) = (String::with_capacity(text.len()), 0, 0);
    while let Some(m) = re.find_at(text, from) {
        from = m.end();
        let head = head_len(&low[last..m.start()], &key);
        let tail = tail_len(&low[m.end()..], &key);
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
    let key = key.to_ascii_lowercase();
    let (mut out, mut last, mut from) = (String::with_capacity(text.len()), 0, 0);
    while let Some(c) = re.captures_at(text, from) {
        let (Some(word), Some(piece)) = (c.get(1), c.get(3)) else { break };
        let said = piece.as_str().to_ascii_lowercase();
        if !key.starts_with(&said) && !key.ends_with(&said) {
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
    let small = |s: &str| s.chars().map(|c| c.to_ascii_lowercase()).collect::<Vec<char>>();
    let (k, t) = (small(key), small(text));
    if k.len() < PIECE || t.len() < PIECE {
        return text.to_owned();
    }
    // each PIECE of the key → where it stands in it
    let mut places: HashMap<&[char], Vec<usize>> = HashMap::new();
    for (i, g) in k.windows(PIECE).enumerate() {
        places.entry(g).or_default().push(i);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars();
    let mut i = 0;
    while i < t.len() {
        let Some(at) = t.get(i..i + PIECE).and_then(|g| places.get(g)) else {
            out.extend(rest.next());
            i += 1;
            continue;
        };
        let same = |p: usize| t[i..].iter().zip(&k[p..]).take_while(|(a, b)| a == b).count();
        let most = at.iter().map(|&p| same(p)).max().unwrap_or(PIECE).max(PIECE);
        out.push_str(MASK);
        rest.nth(most - 1);
        i += most;
    }
    out
}

/// The last place at or before byte `at` where `text` may be cut.
fn floor(text: &str, at: usize) -> usize {
    (0..=at.min(text.len())).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0)
}

/// The first [`LIMIT`] bytes. The cut may fall inside a key, and what is left of it at the edge can be too short to be
/// recognised: so whatever stands at the edge and is the start of a key goes too, before anything else is looked at.
fn shortened(text: &str, list: &[String]) -> String {
    if text.len() <= LIMIT {
        return text.to_owned();
    }
    let mut t = &text[..floor(text, LIMIT)];
    // at a word's end when there is one near
    if let Some(space) = t.rfind(char::is_whitespace)
        && space + 4096 > LIMIT
    {
        t = &t[..space];
    }
    let forms: Vec<String> = list
        .iter()
        .flat_map(|c| forms_of(c).into_iter().chain([fours(c).join(" ")]))
        .map(|f| f.to_ascii_lowercase())
        .collect();
    loop {
        let was = t.len();
        for f in &forms {
            let end = &t[floor(t, t.len().saturating_sub(4096))..];
            let cut = (1..f.len().min(end.len() + 1)).rev().find(|&n| {
                f.is_char_boundary(n)
                    && end.is_char_boundary(end.len() - n)
                    && end[end.len() - n..].eq_ignore_ascii_case(&f[..n])
            });
            t = &t[..t.len() - cut.unwrap_or(0)];
        }
        if t.len() == was || t.len() + 8192 < LIMIT {
            return format!("{}…", t.trim_end());
        }
    }
}

/// An error text with every trace of `secrets` out of it. Mask first, shorten after: a cut key is harder to recognise.
pub fn mask(text: &str, secrets: &[&str]) -> String {
    let list = cores(secrets);
    if text.is_empty() || list.is_empty() {
        return text.to_owned();
    }
    let mut t = encoded(&grouped(&whole(&shortened(text, &list), &list, LEAST), &list), &list);
    for core in list.iter().filter(|c| c.chars().count() >= PIECES_FROM) {
        for f in forms_of(core) {
            t = runs(&named(&gaps(&t, &f), &f), &f);
        }
    }
    t
}

/// A name's parts that make it a secret's (`SECRET_PARTS` in `KeyEcho.kt`); whole parts only: "keywords" and "monkey" are
/// ordinary words.
const SECRET_PARTS: [&str; 39] = [
    "key",
    "token",
    "secret",
    "password",
    "passwd",
    "passphrase",
    "pass",
    "pwd",
    "pw",
    "pat",
    "auth",
    "authorization",
    "authentication",
    "jwt",
    "bearer",
    "credential",
    "credentials",
    "cookie",
    "sig",
    "signature",
    "apikey",
    "appkey",
    "authkey",
    "accesskey",
    "secretkey",
    "privatekey",
    "sessionkey",
    "accesstoken",
    "authtoken",
    "apitoken",
    "idtoken",
    "refreshtoken",
    "sessiontoken",
    "clientsecret",
    "apisecret",
    "appsecret",
    "apipassword",
    "pgpassword",
    "dbpassword",
];

/// "X-Api-Key", "access_token", "clientSecret": whether one of its parts names a secret.
fn secret_name(name: &str) -> bool {
    let mut spaced = String::with_capacity(name.len() + 4);
    let mut before = ' ';
    for c in name.chars() {
        if c.is_ascii_uppercase() && (before.is_ascii_lowercase() || before.is_ascii_digit()) {
            spaced.push(' ');
        }
        spaced.push(c.to_ascii_lowercase());
        before = c;
    }
    spaced
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|p| SECRET_PARTS.contains(&p.trim_end_matches(|c: char| c.is_ascii_digit()))) // OPENAI_KEY1 too
}

/// A piece of a web address as it was before it was encoded; as it stands when it isn't properly encoded.
fn unpercent(s: &str) -> String {
    let hex = |b: Option<&u8>| b.and_then(|b| char::from(*b).to_digit(16)).and_then(|d| u8::try_from(d).ok());
    let (bytes, mut out, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while let Some(&b) = bytes.get(i) {
        i += 1;
        match b {
            b'+' => out.push(b' '),
            b'%' => {
                let (Some(high), Some(low)) = (hex(bytes.get(i)), hex(bytes.get(i + 1))) else { return s.to_owned() };
                out.push(high * 16 + low);
                i += 2;
            }
            _ => out.push(b),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What is secret in a web address: its password, and a query value under a secret's name (words with a space aren't one).
/// The same rule as `KeyEcho.secretsIn`.
pub fn in_address(url: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some((scheme, rest)) = url.split_once("://")
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
        && let Some((who, _)) = rest.split(['/', '?', '#']).next().and_then(|host| host.rsplit_once('@'))
    {
        match who.split_once(':') {
            Some((_, password)) => out.push(unpercent(password)),
            None if who.chars().count() >= LONG => out.push(unpercent(who)),
            None => {}
        }
    }
    if let Some((_, query)) = url.split_once('?') {
        for part in query.split('#').next().unwrap_or_default().split('&') {
            let Some((name, value)) = part.split_once('=') else { continue };
            let value = unpercent(value);
            if secret_name(&unpercent(name)) && !value.contains(char::is_whitespace) {
                out.push(value);
            }
        }
    }
    out.retain(|s| !s.trim().is_empty());
    out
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

    /// The same cases as the phone and the PC, where only the address holds something.
    #[test]
    fn what_in_an_address_is_secret() {
        let f: Value = serde_json::from_str(include_str!("../../../../tools/key-echo-fixtures.json")).unwrap();
        let mut ran = 0;
        for c in f["request"].as_array().unwrap() {
            // (asked: the AI wrote the address, which no address here is)
            if c["headers"].as_object().unwrap().is_empty() && c["asked"].is_null() {
                assert_eq!(serde_json::json!(in_address(c["url"].as_str().unwrap())), c["out"], "{}", c["url"]);
                ran += 1;
            }
        }
        assert!(ran >= 5, "only {ran} cases ran");
        assert_eq!(in_address("ftp://made-up-token-as-the-user@x.test/?q=100%"), ["made-up-token-as-the-user"]);
        assert!(in_address("https://me@x.test/a@b?token=&=x").is_empty());
    }

    #[test]
    fn an_error_is_cut_but_never_through_a_key() {
        let key = "made-up-key-q7Zt4mXvB2nRk9LsWd3F";
        for text in [key[..31].repeat(20_000), "<p>word... key x</p>".repeat(50_000), "QUJD".repeat(300_000)] {
            assert!(mask(&text, &[key]).len() <= LIMIT + 3);
        }
        for before in ["-".repeat(70_000), "word ".repeat(14_000)] {
            for k in 0..=key.len() + 1 {
                let said = mask(&format!("{}{key}{}", &before[..LIMIT - k], " and more".repeat(9000)), &[key]);
                let end = said[floor(&said, said.len() - 80)..].replace(MASK, "");
                let left = end.contains("ma")
                    || end.contains("up-")
                    || end.contains("q7")
                    || end.contains(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit());
                assert!(!left, "{k} before the edge: {end}");
            }
        }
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
