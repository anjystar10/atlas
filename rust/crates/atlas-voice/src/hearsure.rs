//! How far something heard can be trusted, "Atlas" put right without rewriting real words, and the laptop's answer.
//!
//! Port of `HearSure.kt` and of `LaptopHear.decode` (board items R22 and R28). The rule it serves: an unsure hearing never
//! approves anything. `tools/hearing-fixtures.json` holds the phone, the PC (`hearsure.js`) and this to the same answers.
//!
//! Written without lookahead: the workspace's `regex` has none, so what follows a match is looked at by hand.

use crate::speech::{Transcript, iso_name};
use crate::text::{is_word_char, strip_ascii_ci_prefix};
use serde_json::Value;

/// How sure it is that the words are his, from the most trusted to the least (`HearSure.Trust`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trust {
    /// He typed it or tapped a button.
    Typed,
    /// The speech engine scored its own words, and every part scored well.
    Sure,
    /// The engine gives no score, so nobody knows: only a short, plain yes counts.
    None,
    /// Some part scored badly, two engines disagreed, or it's an old recording written down late.
    Unsure,
}

impl Trust {
    /// Its name, as the fixtures and both apps write it.
    pub fn as_str(self) -> &'static str {
        match self {
            Trust::Typed => "typed",
            Trust::Sure => "sure",
            Trust::None => "none",
            Trust::Unsure => "unsure",
        }
    }

    /// The one with this name. A name nobody knows is the least trusted.
    pub fn named(name: &str) -> Self {
        [Trust::Typed, Trust::Sure, Trust::None].into_iter().find(|t| t.as_str() == name).unwrap_or(Trust::Unsure)
    }
}

/// Whisper's and OpenAI's scores are log-probabilities: -0.7 is about an even chance that the words are right.
pub const LOW: f64 = -0.7;

fn num(o: &Value, k: &str) -> Option<f64> {
    o.get(k).and_then(Value::as_f64)
}

/// Whether a part of the answer that says how sure it was is there but can't be read: a part that is nothing, a score that is
/// text, a word without one. Then nobody knows what it said, which is never "sure" (014-R10).
pub fn damaged(o: &Value) -> bool {
    let there = |x: Option<&Value>| x.is_some_and(|x| !x.is_null());
    let unreadable = |g: &Value, k: &str| there(g.get(k)) && num(g, k).is_none();
    let parts = match o.get("segments") {
        None | Some(Value::Null) => false,
        Some(Value::Array(list)) => list.iter().any(|g| {
            !g.is_object() || ["avg_logprob", "compression_ratio", "no_speech_prob"].iter().any(|k| unreadable(g, k))
        }),
        Some(_) => true,
    };
    let words = match o.get("logprobs") {
        None | Some(Value::Null) => false,
        Some(Value::Array(list)) => list.iter().any(|t| match t.get("token").and_then(Value::as_str) {
            Some(w) if w.chars().any(char::is_alphanumeric) => num(t, "logprob").is_none(),
            Some(_) => unreadable(t, "logprob"),
            None => true,
        }),
        Some(_) => true,
    };
    parts || words
}

/// The scores of an OpenAI answer's words (punctuation says nothing about them).
fn tokens(o: &Value) -> Vec<f64> {
    let list = o.get("logprobs").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .filter(|t| t.get("token").and_then(Value::as_str).is_some_and(|w| w.chars().any(char::is_alphanumeric)))
        .filter_map(|t| num(t, "logprob"))
        .collect()
}

/// How far an OpenAI-style answer (Groq's Whisper, OpenAI) can be trusted: by its worst part, not its average.
pub fn trust_of(o: &Value) -> Trust {
    if damaged(o) {
        return Trust::Unsure;
    }
    if let Some(segs) = o.get("segments").and_then(Value::as_array) {
        let scored: Vec<&Value> = segs.iter().filter(|s| num(s, "avg_logprob").is_some()).collect();
        if !scored.is_empty() {
            let bad = scored.iter().any(|s| {
                num(s, "avg_logprob").unwrap_or(0.0) < LOW
                    || num(s, "compression_ratio").unwrap_or(1.0) > 2.4
                    || num(s, "no_speech_prob").unwrap_or(0.0) >= 0.6
            });
            return if bad || scored.len() < segs.len() { Trust::Unsure } else { Trust::Sure };
        }
    }
    let t = tokens(o);
    if t.is_empty() {
        Trust::None
    } else if t.iter().any(|&x| x < LOW) {
        Trust::Unsure
    } else {
        Trust::Sure
    }
}

/// OpenAI's word scores say it may have misheard as a whole.
#[allow(clippy::cast_precision_loss)] // a count of words
pub fn unsure_tokens(o: &Value) -> bool {
    let t = tokens(o);
    !t.is_empty() && t.iter().sum::<f64>() / (t.len() as f64) < LOW
}

// ---------------------------------------------------------------- "Atlas" misheard

/// What a request to Atlas starts with; after a real phrase like "at last" only these show that the name was meant.
const ASKS: &[&str] = &[
    "what",
    "whats",
    "what's",
    "when",
    "when's",
    "where",
    "where's",
    "who",
    "who's",
    "how",
    "how's",
    "why",
    "which",
    "can you",
    "could you",
    "will you",
    "would you",
    "do you",
    "did you",
    "are you",
    "can i",
    "should i",
    "is it",
    "is there",
    "are there",
    "please",
    "set",
    "remind",
    "call",
    "send",
    "open",
    "play",
    "turn",
    "tell",
    "show",
    "read",
    "check",
    "find",
    "search",
    "text",
    "message",
    "start",
    "stop",
    "cancel",
    "add",
    "make",
    "create",
    "write",
    "wake",
    "take",
    "give",
    "look",
    "close",
    "pause",
    "resume",
    "mute",
    "schedule",
    "remember",
    "translate",
    "summarise",
    "summarize",
];
/// The ones that are enough without a comma or a stop before them.
const STRONG_ASKS: &[&str] = &[
    "what",
    "whats",
    "what's",
    "when",
    "where",
    "who",
    "how",
    "why",
    "can you",
    "could you",
    "will you",
    "would you",
    "please",
    "set",
    "remind",
];

/// `s` after `word`, when it starts with it as a whole word, in capitals or not.
fn after_word<'a>(s: &'a str, word: &str) -> Option<&'a str> {
    strip_ascii_ci_prefix(s, word).map(|(_, rest)| rest).filter(|r| !r.chars().next().is_some_and(is_word_char))
}
fn after_any<'a>(s: &'a str, words: &[&str]) -> Option<&'a str> {
    words.iter().find_map(|w| after_word(s, w))
}
fn starts_with_any(s: &str, words: &[&str]) -> bool {
    after_any(s, words).is_some()
}
/// `s` without the comma, stop or exclamation mark it starts with.
fn after_mark(s: &str) -> &str {
    s.strip_prefix([',', '.', '!']).unwrap_or(s)
}
/// `s` after the spaces and commas it starts with; `None` when there are none.
fn after_gap(s: &str) -> Option<&str> {
    let rest = s.trim_start_matches([' ', ',']);
    (rest.len() < s.len()).then_some(rest)
}

/// What follows "hey at last" and the like, when that was "Hey Atlas".
fn after_misheard_name<'a>(hello: &str, rest: &'a str) -> Option<&'a str> {
    // not words at all
    if let Some(r) = after_gap(rest).and_then(|r| after_any(r, &["atlus", "atlass", "atlis", "atless", "at las"])) {
        return Some(after_mark(r));
    }
    if !matches!(hello, "hey" | "hi" | "yo") {
        return None;
    }
    // a real phrase, and then a request
    if let Some(r) = after_gap(rest).and_then(|r| after_any(r, &["at last", "alas", "outlast", "atlas's"])) {
        let r = after_mark(r);
        if r.starts_with(char::is_whitespace) && starts_with_any(r.trim_start(), ASKS) {
            return Some(r);
        }
    }
    // or nothing else
    let r = after_any(rest.strip_prefix(' ')?, &["at last", "alas", "outlast"])?;
    r.strip_prefix(['.', '!']).unwrap_or(r).is_empty().then_some("")
}

/// "Hey Atlas" at the start put right when it was written as something that isn't a word ("hey atlus"), or as a real phrase
/// that a request follows ("hey at last what's the time"). "Okay, at last we can release it" stays as he said it.
pub(crate) fn fix_hey(text: &str) -> String {
    for hello in ["okay", "hey", "ok", "hi", "yo"] {
        let Some((said, rest)) = strip_ascii_ci_prefix(text, hello) else { continue };
        if let Some(after) = after_misheard_name(hello, rest) {
            return format!("{} Atlas,{after}", capital(said));
        }
    }
    text.to_owned()
}

fn capital(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// What's left of "Hey Atlas" at the start of the words after it, taken off ("las, set a reminder" → "Set a reminder");
/// real words stay ("Less than fifty dollars").
pub fn drop_wake_leftover(text: &str) -> String {
    let after_hey = |s: &str| -> String {
        let s = s.trim_start();
        strip_ascii_ci_prefix(s, "hey").and_then(|(_, r)| after_gap(r)).unwrap_or(s).to_owned()
    };
    // the name itself
    let once = after_hey(text);
    let once = after_any(&once, &["atlas", "at las"])
        .map_or_else(|| text.to_owned(), |r| after_mark(r).trim_start().to_owned());
    // a piece of it, which is a word too: only before a request, or alone
    let twice = after_hey(&once);
    let left = after_any(&twice, &["las", "lass", "les", "less", "lis"]).filter(|r| {
        let after = after_mark(r);
        let marked = after.len() < r.len();
        after.trim().is_empty()
            || (marked && starts_with_any(after.trim_start(), ASKS))
            || (r.starts_with(char::is_whitespace) && starts_with_any(r.trim_start(), STRONG_ASKS))
    });
    let t = left.map_or(once.as_str(), after_mark).trim();
    if t.is_empty() { text.trim().to_owned() } else { capital(t) }
}

// ---------------------------------------------------------------- the laptop

/// Why the laptop's answer holds no words (`LaptopHear.decode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaptopFail {
    /// It doesn't know this language: not a fault.
    Unsupported,
    /// Loading its engine, or writing something else down: worth asking again in a moment.
    Busy,
    /// It broke. Its own words for what went wrong aren't passed on: they could hold something he said.
    Broke,
    /// Neither words nor an error.
    NoWords,
}

/// The laptop's answer. Never better than [`Trust::None`], whatever it says about itself: Qwen3-ASR's own score doesn't
/// tell right words from wrong ones, so nothing it hears approves more than a short plain yes. An answer that doesn't say
/// whether it was unsure counts as unsure.
pub fn laptop_reply(reply: &Value) -> Result<Transcript, LaptopFail> {
    let yes = |k: &str| match reply.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    };
    if yes("unsupported") {
        return Err(LaptopFail::Unsupported);
    }
    if yes("busy") {
        return Err(LaptopFail::Busy);
    }
    if reply.get("error").is_some_and(|e| !e.is_null()) {
        return Err(LaptopFail::Broke);
    }
    let text = reply.get("text").and_then(Value::as_str).ok_or(LaptopFail::NoWords)?;
    let unsure = reply.get("unsure") != Some(&Value::Bool(false));
    Ok(Transcript {
        text: text.trim().to_owned(),
        language: iso_name(reply.get("language").and_then(Value::as_str)),
        unsure,
        trust: if unsure { Trust::Unsure } else { Trust::None },
    })
}
