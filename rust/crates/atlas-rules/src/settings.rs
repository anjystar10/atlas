//! Atlas's own settings: the one list of them (`settings.json`), finding one from his words, and deciding a change.
//!
//! When King Anjy says "turn on dark mode", the AI asks for a change and this module decides it. The AI's word is never
//! enough: a web page or an email it has just read could have put the idea there, or the value. So a change is made at
//! once only when the setting is one he lets Atlas change, and **his own latest message** asks for it: the request, the
//! setting and the new value are all in his words. Everything else either waits for
//! his yes (the apps ask it their usual way) or is his to do by hand. A setting this list doesn't know can't be changed.
//!
//! The JavaScript the shared cases are made with (`desktop/test/settingsrules.js`) and the phone's fallback (`SettingsRules.kt`) give the same
//! answers: `tools/settings-fixtures.json`. Text is compared as plain a-z and 0-9, so the three can't differ on how a
//! letter is lowercased.

use serde_json::{Value, json};
use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::LazyLock;

/// The list as it is written, for the tests that compare the apps' copies.
pub const CATALOGUE: &str = include_str!("settings.json");

#[allow(clippy::expect_used)] // a constant file; the tests read it
static ALL: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(CATALOGUE).expect("settings.json is JSON"));

/// His own words longer than this (UTF-16 units) are more likely pasted than said.
const MAX_OWN: usize = 300;
/// Words that say nothing about which setting is meant, when searching.
const STOP: &[&str] = &[
    "the", "my", "a", "to", "is", "it", "on", "off", "turn", "set", "setting", "settings", "change", "switch", "me",
    "of", "in", "for", "please", "atlas", "your", "i", "want", "open", "show", "what", "which", "are", "and",
];
/// A message that starts with one of these asks something; it doesn't tell Atlas to change anything.
const ASKS: &[&str] =
    &["is", "are", "what", "whats", "which", "how", "hows", "why", "does", "did", "when", "who", "where", "wheres"];
/// Small words that change nothing about a request.
const FILL: &[&str] = &[
    "please", "can", "could", "would", "will", "you", "hey", "atlas", "ok", "okay", "now", "just", "i", "id", "im",
    "like", "want", "need", "to", "the", "a", "an", "my", "your", "it", "its", "be", "me", "for", "in", "into", "so",
    "lets", "let", "again", "thanks", "thank", "kindly", "mode", "setting", "settings", "go", "back", "this", "app",
    "one", "too", "abeg",
];
/// A request to change something has one of these.
const VERBS: &[&str] = &[
    "turn", "switch", "change", "set", "make", "put", "use", "enable", "disable", "start", "stop", "keep", "give",
    "get", "want", "need", "please",
];
/// Beside a request, one of these may take it back or put it off, so Atlas asks.
const HOLD: &[&str] = &[
    "dont",
    "never",
    "not",
    "no",
    "cancel",
    "wait",
    "nevermind",
    "mind",
    "actually",
    "unless",
    "if",
    "when",
    "whenever",
    "except",
    "but",
    "later",
    "tomorrow",
    "tonight",
    "until",
    "after",
    "before",
    "once",
    "every",
];
/// The words "put it back" and its like are made of.
const UNDO_WORDS: &[&str] = &[
    "undo", "revert", "restore", "put", "change", "go", "turn", "switch", "set", "bring", "back", "as", "was", "how",
    "like", "before", "that", "what", "last",
];
/// What he says to get the old value back. All the words of one line, in any order.
const UNDO: &[&str] = &[
    "undo",
    "revert",
    "put back",
    "change back",
    "set back",
    "bring back",
    "set as it was",
    "put as it was",
    "go back how it was",
    "change how it was",
];
/// After "call me": then it is about a time, a place or a thing, not a name.
const NOT_A_NAME: &[&str] = &[
    "tomorrow",
    "today",
    "tonight",
    "later",
    "now",
    "soon",
    "when",
    "if",
    "at",
    "in",
    "on",
    "up",
    "out",
    "back",
    "again",
    "after",
    "before",
    "by",
    "with",
    "for",
    "about",
    "the",
    "a",
    "an",
    "maybe",
    "whatever",
    "anything",
    "something",
    "not",
    "never",
    "no",
    "morning",
    "afternoon",
    "evening",
    "night",
    "noon",
    "midnight",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "week",
    "weekend",
    "hour",
    "hours",
    "minute",
    "minutes",
    "home",
    "work",
    "office",
    "mobile",
    "phone",
    "cell",
    "taxi",
    "cab",
    "uber",
    "doctor",
    "police",
    "please",
    "once",
    "every",
    "until",
];

// ---------------------------------------------------------------------------------------------------- words

/// The a-z and 0-9 words of a text; apostrophes vanish ("don't" is "dont"), everything else separates.
fn tokens(text: &str) -> Vec<String> {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            'a'..='z' | '0'..='9' => out.push(c),
            'A'..='Z' => out.push(c.to_ascii_lowercase()),
            '\'' | '’' | '‘' => {}
            _ => out.push(' '),
        }
    }
    out.split(' ').filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// All the words of `phrase` are in `said`: how many letters they have together, else 0.
fn holds(said: &HashSet<String>, phrase: &str) -> usize {
    let p = tokens(phrase);
    if !p.is_empty() && p.iter().all(|w| said.contains(w)) { p.iter().map(String::len).sum() } else { 0 }
}

fn cut_between(line: &str, open: char, close: char) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(i) = rest.find(open) {
        out.push_str(&rest[..i]);
        out.push(' ');
        let after = &rest[i + open.len_utf8()..];
        match after.find(close) {
            Some(j) => rest = &after[j + close.len_utf8()..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// His own words in a message, without code, quoted text and `>` lines, which may be pasted. Nothing when it has more
/// than one line, or one long enough to be pasted itself.
pub fn own_words(text: &str) -> String {
    let mut t = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("```") {
        t.push_str(&rest[..i]);
        t.push(' ');
        let after = &rest[i + 3..];
        rest = after.find("```").map_or("", |j| &after[j + 3..]);
    }
    t.push_str(rest);
    let blank = [' ', '\t', '\r'];
    let mut lines = t.split('\n').map(|l| l.trim_matches(blank)).filter(|l| !l.is_empty());
    let Some(line) = lines.next().filter(|l| !l.starts_with('>')) else { return String::new() };
    if lines.next().is_some() || line.encode_utf16().count() > MAX_OWN {
        return String::new();
    }
    let mut own = line.to_owned();
    for (open, close) in [('`', '`'), ('"', '"'), ('“', '”'), ('«', '»')] {
        own = cut_between(&own, open, close);
    }
    own.trim_matches(blank).to_owned()
}

/// His words cut into single requests: at punctuation, "and", "then" and "also".
fn clauses(own: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for part in own.split(['.', ',', ';', ':', '!', '?', '…', '—', '–']) {
        let mut raw = Vec::new();
        for w in part.split([' ', '\t']).filter(|w| !w.is_empty()).chain(std::iter::once("and")) {
            if ["and", "then", "also"].contains(&w.to_ascii_lowercase().as_str()) {
                let text = raw.join(" ");
                let t = tokens(&text);
                if !text.is_empty() {
                    out.push((text, t));
                }
                raw.clear();
            } else {
                raw.push(w);
            }
        }
    }
    out
}

/// Letters these rules can't read (another script, an emoji): then they can't say what was asked either.
fn unreadable(text: &str) -> bool {
    text.chars().any(|c| !c.is_ascii() && c != '’' && c != '‘')
}

/// Where `phrase` stands in `t`, word for word.
fn place_in(t: &[String], phrase: &str) -> Option<(usize, usize)> {
    let p = tokens(phrase);
    if p.is_empty() {
        return None;
    }
    t.windows(p.len()).position(|w| w == p.as_slice()).map(|i| (i, i + p.len()))
}

fn fill(t: &[String]) -> bool {
    t.iter().all(|w| FILL.contains(&w.as_str()))
}

// ---------------------------------------------------------------------------------------------------- the list

fn strs(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn all() -> &'static [Value] {
    ALL["settings"].as_array().map_or(&[], Vec::as_slice)
}

fn here(s: &Value, device: &str) -> bool {
    s["where"][device].is_string()
}

fn phrases(s: &Value) -> Vec<String> {
    let mut out = vec![text(s, "name").to_owned(), text(s, "id").replace('_', " ")];
    out.extend(strs(&s["words"]).chain(strs(&s["reverse"])).map(str::to_owned));
    out
}

fn score(s: &Value, said: &HashSet<String>) -> usize {
    phrases(s).iter().map(|p| holds(said, p)).max().unwrap_or(0)
}

fn ranked(words: &str, device: &str) -> Vec<(usize, &'static Value)> {
    let said: HashSet<String> = tokens(words).into_iter().collect();
    let mut hits: Vec<_> = all()
        .iter()
        .filter(|s| device.is_empty() || here(s, device))
        .map(|s| (score(s, &said), s))
        .filter(|(n, _)| *n > 0)
        .collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0)); // (stable: equal ones stay in the list's order)
    hits
}

/// The settings his words mean, best first: those he names, or else those with words that begin like his ("dar").
/// `device` ("phone", "pc") keeps only that device's; empty: both.
pub fn find(words: &str, device: &str) -> Vec<String> {
    let hits = ranked(words, device);
    if !hits.is_empty() {
        return hits.iter().map(|(_, s)| text(s, "id").to_owned()).collect();
    }
    let q: Vec<String> = tokens(words).into_iter().filter(|w| !STOP.contains(&w.as_str())).collect();
    if q.is_empty() {
        return Vec::new();
    }
    all()
        .iter()
        .filter(|s| device.is_empty() || here(s, device))
        .filter(|s| {
            let have: Vec<String> = phrases(s).iter().flat_map(|p| tokens(p)).collect();
            q.iter().all(|w| have.iter().any(|h| h.starts_with(w.as_str())))
        })
        .map(|s| text(s, "id").to_owned())
        .collect()
}

/// The id of the setting the AI named ([`resolve`]), for the apps.
pub fn named(name: &str) -> Option<&'static str> {
    resolve(name).and_then(|s| s["id"].as_str())
}

/// The setting the AI named: by its id, or by a name only one setting has.
fn resolve(name: &str) -> Option<&'static Value> {
    let t = tokens(name);
    let id = t.join("_");
    if id.is_empty() {
        return None;
    }
    if let Some(s) = all().iter().find(|s| text(s, "id") == id) {
        return Some(s);
    }
    let mut named = all().iter().filter(|s| phrases(s).iter().any(|p| tokens(p) == t));
    let first = named.next()?;
    if named.next().is_some() { None } else { Some(first) }
}

// ---------------------------------------------------------------------------------------------------- values

fn flag(value: &str) -> Option<&'static str> {
    match tokens(value).join(" ").as_str() {
        "on" | "true" | "yes" | "enable" | "enabled" | "1" => Some("on"),
        "off" | "false" | "no" | "disable" | "disabled" | "0" => Some("off"),
        _ => None,
    }
}

fn value_phrases(v: &Value) -> Vec<&str> {
    std::iter::once(text(v, "id")).chain(strs(&v["words"])).collect()
}

/// The one of `values` that is meant: by exact words, or the only one whose words are all there.
fn one_of(s: &Value, value: &str) -> Option<String> {
    let t = tokens(value);
    let vs = s["values"].as_array()?;
    if let Some(v) = vs.iter().find(|v| value_phrases(v).iter().any(|p| tokens(p) == t)) {
        return Some(text(v, "id").to_owned());
    }
    let set: HashSet<String> = t.into_iter().collect();
    let mut hits = vs.iter().filter(|v| value_phrases(v).iter().any(|p| holds(&set, p) > 0));
    let first = hits.next()?;
    if hits.next().is_some() { None } else { Some(text(first, "id").to_owned()) }
}

fn pick(choices: &[String], value: &str) -> Option<String> {
    let t = tokens(value);
    if t.is_empty() {
        return None;
    }
    if let Some(c) = choices.iter().find(|c| tokens(c) == t) {
        return Some(c.clone());
    }
    let set: HashSet<String> = t.iter().cloned().collect();
    let mut hits = choices.iter().filter(|c| {
        let ct: HashSet<String> = tokens(c).into_iter().collect();
        !ct.is_empty() && (ct.is_subset(&set) || set.is_subset(&ct))
    });
    let first = hits.next()?;
    if hits.next().is_some() { None } else { Some(first.clone()) }
}

fn language_code(v: &str) -> bool {
    let (a, b) = v.split_once('-').map_or((v, None), |(a, b)| (a, Some(b)));
    let letters = |x: &str| x.bytes().all(|c| c.is_ascii_alphabetic());
    (2..=3).contains(&a.len()) && letters(a) && b.is_none_or(|b| b.len() == 2 && letters(b))
}

/// Characters that don't show, or turn the text around: a question that holds one isn't what he sees.
fn hidden(v: &str) -> bool {
    v.chars().any(|c| matches!(c as u32, 0x7f..=0x9f | 0xad | 0x061c | 0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x206f | 0xfeff))
}

/// The value as the setting takes it, or `None` when it can't be one.
fn normal(s: &Value, value: &str, choices: &[String]) -> Option<String> {
    let blank = [' ', '\t', '\r', '\n'];
    match text(s, "kind") {
        "flag" => flag(value).map(str::to_owned),
        "choice" => one_of(s, value),
        "pick" => pick(choices, value),
        "language" => {
            let v = value.trim_matches(blank);
            one_of(s, v).or_else(|| language_code(v).then(|| v.to_owned()))
        }
        _ if hidden(value) => None,
        "text" => {
            let v: String = value.chars().map(|c| if c < ' ' { ' ' } else { c }).collect();
            let v = v.trim_matches(' ').to_owned();
            let max = usize::try_from(s["max"].as_u64().unwrap_or(40)).unwrap_or(40);
            (!v.is_empty() && v.encode_utf16().count() <= max).then_some(v)
        }
        "list" => {
            let mut items: Vec<&str> = Vec::new();
            for i in value.split(['\n', ',', ';']).map(|x| x.trim_matches(blank)).filter(|x| !x.is_empty()) {
                if !items.iter().any(|x| x.eq_ignore_ascii_case(i)) {
                    items.push(i);
                }
            }
            let short = items.iter().all(|i| i.encode_utf16().count() <= 40 && !i.chars().any(|c| c < ' '));
            let all = items.join("\n");
            (!items.is_empty() && items.len() <= 60 && short && all.encode_utf16().count() <= 600).then_some(all)
        }
        _ => None,
    }
}

/// What the value may be, in words.
fn allowed(s: &Value, choices: &[String]) -> String {
    match text(s, "kind") {
        "flag" => "on or off".to_owned(),
        "choice" => s["values"].as_array().into_iter().flatten().map(|v| text(v, "id")).collect::<Vec<_>>().join(", "),
        "pick" if choices.is_empty() => "nothing to choose from right now".to_owned(),
        "pick" => choices.join(", "),
        "language" => "a language code such as en, en-GB, fr or yo, or auto".to_owned(),
        "list" => "up to 60 words or names, with commas, each up to 40 characters and all of them up to 600".to_owned(),
        _ => format!("text of up to {} characters", s["max"].as_u64().unwrap_or(40)),
    }
}

// ---------------------------------------------------------------------------------------------------- deciding

/// Whether one of these whole requests is all that `t` says.
fn says(t: &[String], phrases: &Value) -> bool {
    strs(phrases).any(|p| place_in(t, p).is_some_and(|(i, j)| fill(&t[..i]) && fill(&t[j..])))
}

/// The direction in a request, without the words of the setting's own name ("Atlas On Screen" has an "on"). With a "not"
/// in it, or both ways at once, there is none: "don't turn off X" must never turn X off.
fn direction(s: &Value, t: &[String]) -> Option<&'static str> {
    let said: HashSet<String> = t.iter().cloned().collect();
    let mut name = Vec::new();
    let mut best = 0;
    for p in phrases(s) {
        let n = holds(&said, &p);
        if n > best {
            best = n;
            name = tokens(&p);
        }
    }
    let mut rest = t.to_vec();
    for w in name {
        if let Some(i) = rest.iter().position(|x| *x == w) {
            rest.remove(i);
        }
    }
    let has = |words: &[&str]| rest.iter().any(|w| words.contains(&w.as_str()));
    if has(&["dont", "never", "no", "not"]) {
        return None;
    }
    match (has(&["on", "enable", "start"]), has(&["off", "disable", "stop"])) {
        (true, false) => Some("on"),
        (false, true) => Some("off"),
        _ => None,
    }
}

/// Whether he used a name that means the opposite ("silent alarms" for Alarm Sound), beside the setting's own name.
fn reversed(s: &Value, t: &[String]) -> bool {
    let mut rest = t.to_vec();
    if let Some((i, j)) = place_in(t, text(s, "name")) {
        rest.drain(i..j);
    }
    let said: HashSet<String> = rest.into_iter().collect();
    strs(&s["reverse"]).any(|p| holds(&said, p) > 0)
}

/// The words of the value that are his own, or `None` when the value isn't in his words.
fn value_said(s: &Value, v: &str, text: &str, t: &[String], x: &Value) -> Option<Vec<String>> {
    let said: HashSet<String> = t.iter().cloned().collect();
    let whole = |v: &str| (!unreadable(v) || text.contains(v)) && holds(&said, v) > 0;
    match self::text(s, "kind") {
        "flag" => (direction(s, t) == Some(v))
            .then(|| ["on", "off", "enable", "disable", "start", "stop"].map(str::to_owned).to_vec()),
        "choice" | "language" => {
            let known = s["values"].as_array().into_iter().flatten().find(|y| self::text(y, "id") == v);
            let words = known.map_or_else(|| vec![v], value_phrases);
            words.into_iter().filter(|p| holds(&said, p) > 0).max_by_key(|p| holds(&said, p)).map(tokens)
        }
        "pick" => {
            // a word only this one of the names has, and that isn't about the setting itself
            let about: HashSet<String> = phrases(s).iter().flat_map(|p| tokens(p)).collect();
            let choices: Vec<Vec<String>> = strs(&x["choices"]).map(tokens).collect();
            let hits: Vec<String> = tokens(v)
                .into_iter()
                .filter(|w| said.contains(w) && !STOP.contains(&w.as_str()) && !about.contains(w))
                .filter(|w| choices.iter().filter(|c| c.contains(w)).count() == 1)
                .collect();
            (!hits.is_empty()).then(|| tokens(v))
        }
        "text" => {
            let name = tokens(v);
            let passing = name.len() > 3
                || name.iter().any(|w| NOT_A_NAME.contains(&w.as_str()) || w.bytes().any(|c| c.is_ascii_digit()));
            (whole(v) && !passing).then_some(name)
        }
        _ => None,
    }
}

/// Whether his own words are a request for this very change. One clause must ask for a change, name the setting and
/// hold the new value, with no word left over: "read this page about voice" names Voice, but asks for something else.
/// And nothing beside it may take it back, put it off or hang it on something.
fn asked_for(s: &Value, v: &str, own: &str, x: &Value) -> bool {
    let all = clauses(own);
    let is_it = |(text, t): &(String, Vec<String>)| -> bool {
        if t.first().is_none_or(|w| ASKS.contains(&w.as_str())) {
            return false;
        }
        let odd = if self::text(s, "kind") == "text" { text.replace(v, "") } else { text.clone() };
        if unreadable(&odd) {
            return false;
        }
        if let Some(known) = s["says"].as_object() {
            if says(t, &s["says"][v]) {
                return true;
            }
            if known.iter().any(|(k, p)| k != v && says(t, p)) {
                return false;
            }
        }
        if reversed(s, t) {
            return false;
        }
        let start = strs(&s["starts"]).find_map(|p| place_in(t, p).filter(|(i, _)| fill(&t[..*i])));
        let rest = start.map_or(&t[..], |(_, j)| &t[j..]);
        let said: HashSet<String> = t.iter().cloned().collect();
        if start.is_none() && (score(s, &said) == 0 || !t.iter().any(|w| VERBS.contains(&w.as_str()))) {
            return false;
        }
        let Some(value) = value_said(s, v, text, rest, x) else { return false };
        let name: HashSet<String> = phrases(s).iter().flat_map(|p| tokens(p)).collect();
        rest.iter().all(|w| {
            name.contains(w)
                || value.contains(w)
                || FILL.contains(&w.as_str())
                || (w == "on" && self::text(s, "kind") == "choice") // "turn on dark mode"
                || (VERBS.contains(&w.as_str()) && (w != "stop" || self::text(s, "kind") == "flag"))
        })
    };
    all.iter().any(is_it)
        && all.iter().filter(|c| !is_it(c)).all(|(_, t)| !t.iter().any(|w| HOLD.contains(&w.as_str())))
}

/// Whether his words ask to have this setting back as it was, and nothing else ("put it back", "change my name back").
fn undo_asked(s: &Value, own: &str) -> bool {
    let all = clauses(own);
    let name: HashSet<String> = phrases(s).iter().flat_map(|p| tokens(p)).collect();
    let is_it = |(text, t): &(String, Vec<String>)| -> bool {
        let said: HashSet<String> = t.iter().cloned().collect();
        !unreadable(text)
            && t.first().is_some_and(|w| !ASKS.contains(&w.as_str()))
            && UNDO.iter().any(|p| holds(&said, p) > 0)
            && t.iter().all(|w| name.contains(w) || [FILL, UNDO_WORDS].iter().any(|l| l.contains(&w.as_str())))
    };
    all.iter().any(is_it)
        && all.iter().filter(|c| !is_it(c)).all(|(_, t)| !t.iter().any(|w| HOLD.contains(&w.as_str())))
}

fn where_of<'a>(s: &'a Value, device: &str) -> &'a str {
    let other = if device == "pc" { "phone" } else { "pc" };
    s["where"][device].as_str().or_else(|| s["where"][other].as_str()).unwrap_or("")
}

fn shown(s: &Value, v: &str) -> String {
    if text(s, "kind") == "list" { v.replace('\n', ", ") } else { v.to_owned() }
}

fn answer(act: &str, s: Option<&Value>, value: &str, why: &str, place: &str, say: &str) -> Value {
    json!({ "do": act, "id": s.map_or("", |s| text(s, "id")), "value": value, "why": why, "where": place, "say": say })
}

/// Where he can do it himself, as a last sentence; nothing when there is no such page.
fn by_hand(s: &Value, device: &str) -> String {
    match where_of(s, device) {
        "" | "by asking Atlas" | "nowhere yet" => String::new(),
        place => format!(" By hand: {place}."),
    }
}

fn refuse(s: &Value, why: &str, device: &str) -> Value {
    let (name, place) = (text(s, "name"), where_of(s, device));
    let say = match why {
        "elsewhere" if device == "pc" => format!("{name} is on your phone, not this PC: {place} there."),
        "elsewhere" => format!("{name} is on your PC, not this phone: {place} there."),
        _ if place == "nowhere yet" => format!("I can't change {name}, and there's no page for it yet."),
        _ => format!("I can't change {name} myself. You can, by hand: {place}."),
    };
    answer("refuse", Some(s), "", why, place, &say)
}

/// Whether Atlas may ever change it here; if not, the refusal. Anything but a clear "free" or "ask" is a no.
fn barred(s: &Value, device: &str) -> Option<Value> {
    if !matches!(text(s, "who"), "free" | "ask") {
        return Some(refuse(s, "never", device));
    }
    (!here(s, device)).then(|| refuse(s, "elsewhere", device))
}

/// Whether this value waits for his yes even when he asked for it in so many words.
fn needs_yes(s: &Value, v: &str) -> bool {
    let base = v.split('-').next().unwrap_or("").to_ascii_lowercase();
    text(s, "who") == "ask"
        || strs(&s["ask_when"]).any(|w| w == v)
        || (s["ask_unless"].is_array() && !strs(&s["ask_unless"]).any(|w| w == base))
}

/// Its name, with the service it belongs to: "Model (Gemini)".
fn called(s: &Value, of: &str) -> String {
    let name = text(s, "name");
    if s["of"] == true { format!("{name} ({of})") } else { name.to_owned() }
}

/// What he is asked: "Turn Speak Replies on (it is off now)", "Change Model (Gemini) from a to b". His yes is for these
/// very words, old value and service included.
fn wish(s: &Value, v: &str, now: Option<&str>, of: &str) -> String {
    let name = called(s, of);
    let named = |v: &str| if v.is_empty() { "not set".to_owned() } else { shown(s, v) };
    if text(s, "kind") == "flag" {
        let is = now.map_or("Atlas can't tell what it is now".to_owned(), |n| format!("it is {} now", named(n)));
        return format!("Turn {name} {v} ({is})");
    }
    let from = now.map_or("a value Atlas can't read".to_owned(), named);
    let mut out = format!("Change {name} from {from} to {}", named(v));
    if text(s, "kind") == "list" {
        let had: Vec<&str> = now.unwrap_or("").split('\n').filter(|i| !i.is_empty()).collect();
        let want: Vec<&str> = v.split('\n').filter(|i| !i.is_empty()).collect();
        let only = |a: &[&str], b: &[&str]| a.iter().filter(|i| !b.contains(i)).copied().collect::<Vec<_>>().join(", ");
        let (adds, drops) = (only(&want, &had), only(&had, &want));
        let part = |what: &str, l: &str| if l.is_empty() { format!("{what} nothing") } else { format!("{what} {l}") };
        let _ = write!(out, " ({}; {})", part("adds", &adds), part("takes out", &drops));
    }
    out
}

/// "Speak Replies is now on." Where this device has no page that shows it, it says so: his only way to see it is to ask.
fn done(s: &Value, v: &str, device: &str, of: &str) -> String {
    let now = if v.is_empty() { "empty".to_owned() } else { shown(s, v) };
    let unseen = if where_of(s, device) == "by asking Atlas" {
        " No page here shows it, so ask me to see or change it."
    } else {
        ""
    };
    format!("{} is now {now}.{unseen}", called(s, of))
}

/// What a change belongs to and aims at, by id where there is one: two services of his can have the same name.
struct Aim<'a> {
    of: &'a str,
    of_id: &'a str,
    value_id: &'a str,
}

/// The answer once a change is worked out: done if nothing stands in its way or he said yes to this very question.
fn settle(x: &Value, s: &Value, v: &str, now: Option<&str>, aim: &Aim, why: &str) -> Value {
    let (device, place) = (text(x, "device"), where_of(s, text(x, "device")));
    let asks = wish(s, v, now, aim.of);
    let yes = &x["yes"];
    let same = text(yes, "say") == asks && text(yes, "of_id") == aim.of_id && text(yes, "value_id") == aim.value_id;
    let (act, why, say) = if yes.is_object() && !same {
        let way = by_hand(s, device);
        let say =
            format!("That isn't what they said yes to any more: it would now be “{asks}”. Nothing was changed.{way}");
        ("refuse", "moved", say)
    } else if !yes.is_object() && !why.is_empty() {
        ("ask", why, asks)
    } else {
        ("change", "", done(s, v, device, aim.of))
    };
    let mut a = answer(act, Some(s), v, why, place, &say);
    a["of"] = json!(aim.of);
    a["of_id"] = json!(aim.of_id);
    a["value_id"] = json!(aim.value_id);
    a
}

/// The service a setting belongs to now, or the refusal when it belongs to one and there is none.
fn service<'a>(s: &Value, of: &'a Value, device: &str) -> Result<&'a str, Value> {
    let of = of.as_str().unwrap_or("");
    if s["of"] == true && of.is_empty() {
        let (name, way) = (text(s, "name"), by_hand(s, device));
        let say = format!("{name} belongs to a service, and none is in use now, so nothing was changed.{way}");
        return Err(answer("refuse", Some(s), "", "service", where_of(s, device), &say));
    }
    Ok(of)
}

/// Decides one change the AI asked for.
///
/// `x`: `{device, setting, value, current, choices, of, said, hand, sure, yes}`, and by id, where there is one,
/// `{choice_ids, current_id, of_id}`. `said` is his latest message, `hand` whether his own hand wrote it (or he said it),
/// `sure` whether it was typed or heard with a good score, `of` the service it belongs to now, and `yes` the earlier
/// answer whose question he has said yes to. Missing facts count against the change.
///
/// Answers `{do, id, value, why, where, say}`, `do` being `change`, `ask`, `same`, `bad` or `refuse`; `change` and `ask`
/// also carry `of`, `of_id` and `value_id`.
pub fn decide(x: &Value) -> Value {
    let device = text(x, "device");
    let Some(s) = resolve(text(x, "setting")) else {
        let say = "There's no setting called that, so nothing was changed. All of them are in Me.";
        return answer("refuse", None, "", "unknown", "", say);
    };
    if let Some(no) = barred(s, device) {
        return no;
    }
    let place = where_of(s, device);
    let choices: Vec<String> = strs(&x["choices"]).map(str::to_owned).collect();
    let Some(v) = normal(s, text(x, "value"), &choices) else {
        let say = format!("{} can be: {}.{}", text(s, "name"), allowed(s, &choices), by_hand(s, device));
        return answer("bad", Some(s), "", "value", place, &say);
    };
    let of = match service(s, &x["of"], device) {
        Ok(of) => of,
        Err(no) => return no,
    };
    let at = choices.iter().position(|c| *c == v);
    let value_id = at.and_then(|i| x["choice_ids"][i].as_str()).unwrap_or("");
    let aim = Aim { of, of_id: text(x, "of_id"), value_id };
    let now = x["current"].as_str();
    if same_value(now, &v, text(x, "current_id"), value_id) {
        let say = format!("{} is already {}.", called(s, of), shown(s, &v));
        return answer("same", Some(s), &v, "", place, &say);
    }
    let why = if needs_yes(s, &v) {
        "choice"
    } else if x["hand"] != true {
        "hand"
    } else if x["sure"] != true {
        "unsure"
    } else if asked_for(s, &v, &own_words(text(x, "said")), x) {
        ""
    } else {
        "words"
    };
    settle(x, s, &v, now, &aim, why)
}

/// Whether two values are the same one: by id when both have one, else by what they read.
fn same_value(a: Option<&str>, b: &str, a_id: &str, b_id: &str) -> bool {
    if a_id.is_empty() || b_id.is_empty() { a == Some(b) } else { a_id == b_id }
}

/// What to say when none of Atlas's changes is the one he wants back.
fn nothing(named: Option<&'static Value>, history: &[Value], device: &str) -> Value {
    let last = history.first().and_then(|e| resolve(text(e, "id")).filter(|s| text(s, "id") == text(e, "id")));
    let last = last.filter(|s| barred(s, device).is_none());
    if let (Some(s), Some(l)) = (named, last) {
        let (name, l, way) = (text(s, "name"), text(l, "name"), by_hand(s, device));
        let say = format!(
            "I haven't changed {name}, so there's nothing to put back there. My last change was {l}: “put {l} back” undoes that.{way}"
        );
        return answer("refuse", Some(s), "", "nothing", where_of(s, device), &say);
    }
    let say = "There's no change of mine to put back. They can change anything by hand in Me.";
    answer("refuse", None, "", "nothing", "", say)
}

/// Decides "put it back".
///
/// `x`: `{device, history, now, of, said, hand, sure, yes}`, and by id `{choices, choice_ids, now_id, of_id}`. `history` is
/// Atlas's own changes, newest first: `{id, from, to, of, from_id, to_id, of_id}`. The rest maps the settings' ids to their
/// values, choices and services now. Which change: the newest, or, when his own words name settings, the newest of those.
/// The AI has no say in it. A value that needs his yes needs it here too, and so does one that was changed again since.
pub fn undo(x: &Value) -> Value {
    let device = text(x, "device");
    let history = x["history"].as_array().map_or(&[][..], Vec::as_slice);
    let own = own_words(text(x, "said"));
    let named: Vec<&'static Value> =
        ranked(&own, "").into_iter().map(|(_, s)| s).filter(|s| matches!(text(s, "who"), "free" | "ask")).collect();
    let entry = history.iter().find(|e| named.is_empty() || named.iter().any(|s| text(s, "id") == text(e, "id")));
    let found = entry.and_then(|e| resolve(text(e, "id")).filter(|s| text(s, "id") == text(e, "id")).map(|s| (e, s)));
    let Some((e, s)) = found else {
        return nothing(named.first().copied(), history, device);
    };
    if let Some(no) = barred(s, device) {
        return no;
    }
    let (id, name, place, way) = (text(s, "id"), text(s, "name"), where_of(s, device), by_hand(s, device));
    let mut v = text(e, "from");
    if matches!(text(s, "kind"), "flag" | "choice" | "language") && normal(s, v, &[]).as_deref() != Some(v) {
        return nothing(None, history, device);
    }
    let from_id = text(e, "from_id");
    if !from_id.is_empty() {
        // the one he had, whatever it is called now
        let at = strs(&x["choice_ids"][id]).position(|c| c == from_id);
        let Some(label) = at.and_then(|i| x["choices"][id][i].as_str()) else {
            let say = format!("{v} isn't there to go back to any more, so {name} wasn't changed.{way}");
            return answer("refuse", Some(s), "", "gone", place, &say);
        };
        v = label;
    }
    let of = match service(s, &x["of"][id], device) {
        Ok(of) => of,
        Err(no) => return no,
    };
    let of_id = text(&x["of_id"], id);
    if s["of"] == true && (text(e, "of_id") != of_id || (of_id.is_empty() && text(e, "of") != of)) {
        let was = text(e, "of");
        let was = if was.is_empty() { "another service" } else { was };
        let say =
            format!("I changed {name} for {was}, and {of} is in use now, so there's nothing to put back there.{way}");
        return answer("refuse", Some(s), "", "service", place, &say);
    }
    let now = x["now"][id].as_str();
    let now_id = text(&x["now_id"], id);
    if same_value(now, v, now_id, from_id) {
        return answer("same", Some(s), v, "", place, &format!("{} is already back as it was.", called(s, of)));
    }
    let why = if needs_yes(s, v) {
        "choice"
    } else if x["hand"] != true {
        "hand"
    } else if x["sure"] != true {
        "unsure"
    } else if !undo_asked(s, &own) {
        "words"
    } else if !same_value(now, text(e, "to"), now_id, text(e, "to_id")) {
        "moved"
    } else {
        ""
    };
    settle(x, s, v, now, &Aim { of, of_id, value_id: from_id }, why)
}

/// The host and port of a service's address, for showing; "" when that can't be told for sure.
///
/// Some services carry their key in the path, and a sign-in can stand before the host, so nothing else of an address is
/// ever shown: what is shown goes to the AI as well. An "@" anywhere but before the host leaves it unclear where the host
/// begins, and then nothing is shown at all.
pub fn address(base: &str) -> String {
    let base = base.trim_matches([' ', '\t', '\r', '\n']);
    let none = String::new();
    let Some((scheme, rest)) = base.split_once("://") else { return none };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return none;
    }
    let (front, after) = rest.split_at(rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len()));
    if after.contains('@') {
        return none;
    }
    let site = front.rsplit('@').next().unwrap_or("").to_ascii_lowercase();
    let (host, port) = match site.rsplit_once(':') {
        Some((h, p)) if !p.contains(']') => (h, Some(p)),
        _ => (site.as_str(), None),
    };
    if port.is_some_and(|p| !(1..=5).contains(&p.len()) || !p.bytes().all(|c| c.is_ascii_digit())) {
        return none;
    }
    let six = host.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
    let fine = match six {
        Some(h) => h.contains(':') && h.bytes().all(|c| c.is_ascii_hexdigit() || c == b':' || c == b'.'),
        None => host.split('.').all(|l| {
            (1..=40).contains(&l.len()) && l.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        }),
    };
    if fine { site } else { none }
}

/// What each of his AI services is called. `list`: `[{name, base}]`. Its name; when another has the same one, its host and
/// port too; and a number when that still doesn't tell them apart.
pub fn labels(list: &Value) -> Vec<String> {
    let low = |t: &str| t.trim_matches(' ').to_ascii_lowercase();
    let list = list.as_array().map_or(&[][..], Vec::as_slice);
    let names: Vec<&str> = list.iter().map(|p| text(p, "name")).collect();
    let twice = |l: &[String], t: &str| l.iter().filter(|y| low(y) == low(t)).count() > 1;
    let plain: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
    let full: Vec<String> = list
        .iter()
        .zip(&names)
        .map(|(p, name)| {
            let at = if twice(&plain, name) { address(text(p, "base")) } else { String::new() };
            if at.is_empty() { (*name).to_owned() } else { format!("{name} at {at}") }
        })
        .collect();
    full.iter()
        .enumerate()
        .map(|(i, t)| {
            let nth = full[..=i].iter().filter(|y| low(y) == low(t)).count();
            if twice(&full, t) { format!("{t} (number {nth})") } else { t.clone() }
        })
        .collect()
}

/// The settings with their values now, for the AI. `x`: `{device, now, choices, words}`; `now` maps ids to values,
/// `choices` ids to names. Without `words`, all he lets Atlas change, and the names of the rest; with them, what they
/// find, and where he does the rest by hand.
pub fn describe(x: &Value) -> String {
    let device = text(x, "device");
    let words = text(x, "words");
    let found = if words.is_empty() { None } else { Some(find(words, device)) };
    let mut out = String::new();
    let mut his: Vec<String> = Vec::new();
    for s in all().iter().filter(|s| here(s, device)) {
        let (id, name) = (text(s, "id"), text(s, "name"));
        if found.as_ref().is_some_and(|f| !f.iter().any(|i| i == id)) {
            continue;
        }
        if !matches!(text(s, "who"), "free" | "ask") {
            his.push(if found.is_some() { format!("{name} ({})", where_of(s, device)) } else { name.to_owned() });
            continue;
        }
        let choices: Vec<String> = strs(&x["choices"][id]).map(str::to_owned).collect();
        let values = match text(s, "kind") {
            "flag" => "on/off".to_owned(),
            "choice" | "pick" => allowed(s, &choices),
            _ => "text".to_owned(),
        };
        let now = x["now"][id].as_str().map_or("not known".to_owned(), |v| shown(s, v));
        let asks = if text(s, "who") == "ask" { "; needs their yes" } else { "" };
        let now = if now.is_empty() { "not set".to_owned() } else { now };
        let _ = writeln!(out, "- {id} ({values}): {name}, {} — now {now}{asks}", text(s, "about"));
    }
    if !his.is_empty() {
        let _ = writeln!(out, "- Only they can change, by hand: {}", his.join(", "));
    }
    if out.is_empty() { "- No setting like that here.".to_owned() } else { out.trim_end_matches('\n').to_owned() }
}
