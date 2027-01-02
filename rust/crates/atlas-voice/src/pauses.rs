//! # Where a long sentence may be cut
//!
//! Each piece of a reply is made into speech on its own, and the voice makes its tune from the words it has: half a
//! question sounds like a statement, half a list like a finished one. So a piece ends where a sentence ends, and only a
//! very long sentence is cut, where a speaker would really stop.
//!
//! The same rules as the phone's `Pauses.kt` and the PC's `pauses.js`; `tools/voice-stream.json` holds all three to them.

use std::sync::LazyLock;

use regex::Regex;

use crate::speech::{utf16_index_of, utf16_slice_end};

/// A piece shorter than this isn't worth a stop.
const LEAST: usize = 30;

type Pattern = LazyLock<Option<Regex>>;
/// A pattern that (impossibly) doesn't build never matches; the tests would say so.
fn has(p: &Pattern, s: &str) -> bool {
    p.as_ref().is_some_and(|r| r.is_match(s))
}

static ASKS: Pattern = LazyLock::new(|| {
    Regex::new(
        "(?i)^[\"“'‘(*_]*(?:who|whom|whose|what|when|where|why|how|which|is|are|am|was|were|do|does|did|can|could|shall|\
         should|will|would|may|might|have|has|had|isn't|aren't|don't|doesn't|didn't|can't|won't)(?-u:\\b)",
    )
    .ok()
});
static ASKED: Pattern = LazyLock::new(|| Regex::new("\\?[\"')”’*_]*[ \\t\\n\\x0B\\f\\r]*$").ok());
/// Two halves that lean on each other: a condition, a choice, a contrast.
static LEANS: Pattern = LazyLock::new(|| {
    Regex::new(
        "(?i)(?-u:\\b)(?:if|unless|whether|either|neither|not only|or|the (?:more|less|sooner|longer))(?-u:\\b)|\
         (?-u:\\b)not(?-u:\\b)[^.;:]*,[ \\t\\n\\x0B\\f\\r]+but(?-u:\\b)",
    )
    .ok()
});
static STRONG: Pattern =
    LazyLock::new(|| Regex::new("[;:][ \\t\\n\\x0B\\f\\r]+|[ \\t\\n\\x0B\\f\\r]+[—–][ \\t\\n\\x0B\\f\\r]+|—").ok());
static LIST: Pattern = LazyLock::new(|| Regex::new(";[ \\t\\n\\x0B\\f\\r]").ok());
/// What follows a comma when a new clause begins there, up to a word whose own letters [`clause`] looks at.
static JOINS: Pattern = LazyLock::new(|| {
    Regex::new(
        "^(?:and|but|so|yet|because|then)[ \\t\\n\\x0B\\f\\r]+(?:I|you|he|she|it|we|they|there|this|that|these|those|the|your|\
         my|his|her|our|their|nobody|everyone|nothing|everything)(?-u:\\b)",
    )
    .ok()
});
static JOINED: Pattern = LazyLock::new(|| Regex::new("(?i)^(?:if|unless|or)(?-u:\\b)").ok());
static NOT: Pattern = LazyLock::new(|| Regex::new("(?i)(?-u:\\b)not(?-u:\\b)").ok());
static BUT: Pattern = LazyLock::new(|| Regex::new("(?i)^but(?-u:\\b)").ok());

pub(crate) fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// Whether a clause of its own begins at `rest`, just after a comma and its space.
fn clause(rest: &str) -> bool {
    let after = |words: &[&str]| {
        words.iter().find_map(|w| {
            let r = rest.strip_prefix(w)?;
            let t = r.trim_start_matches(is_space);
            (t.len() < r.len()).then_some(t)
        })
    };
    if after(&["which", "where"]).is_some_and(|t| t.starts_with(char::is_lowercase)) || has(&JOINS, rest) {
        return true;
    }
    // "and Tunde…": a name
    after(&["and", "but", "so", "yet", "because", "then"]).is_some_and(|t| {
        let mut letters = t.chars();
        letters.next().is_some_and(|c| c.is_ascii_uppercase()) && {
            let small: String = letters.as_str().chars().take_while(|c| c.is_lowercase()).collect();
            let next = letters.as_str()[small.len()..].chars().next();
            !small.is_empty() && !next.is_some_and(|c| c.is_alphanumeric() || c == '_')
        }
    })
}

/// A comma that isn't the one in "21,400".
fn other_comma(s: &str) -> bool {
    s.match_indices(',').any(|(at, _)| !s[at + 1..].starts_with(|c: char| c.is_ascii_digit()))
}

fn even(s: &str) -> bool {
    let n = |c: char| s.matches(c).count();
    (n('"') + n('*')) % 2 == 0 && n('“') == n('”') && n('(') == n(')')
}

/// The places in `s`, one sentence (it may still be being written), where it may be cut: byte positions just after the pause.
pub fn strong(s: &str) -> Vec<usize> {
    if has(&ASKS, s.trim_start()) || has(&ASKED, s) {
        return Vec::new();
    }
    let list = LIST.as_ref().is_some_and(|r| r.find_iter(s).count() > 1); // "a; b; and c" is a list
    let mut at: Vec<usize> = STRONG
        .iter()
        .flat_map(|r| r.find_iter(s))
        .filter(|m| !(list && m.as_str().starts_with(';')))
        .map(|m| m.end())
        .collect();
    for (comma, _) in s.match_indices(',') {
        let rest = s[comma + 1..].trim_start_matches(is_space);
        let begins = s.len() - rest.len();
        if begins == comma + 1 || !clause(rest) {
            continue;
        }
        // another comma just before: a list
        let here = utf16_index_of(s, comma);
        let before = utf16_slice_end(s, here.saturating_sub(30));
        if !other_comma(&s[before..comma]) {
            at.push(begins);
        }
    }
    at.retain(|&n| {
        let (a, b) = s.split_at(n);
        utf16_index_of(s, n) >= LEAST
            && !b.is_empty()
            && even(a)
            && !has(&LEANS, a)
            && !has(&JOINED, b)
            && !(a.trim_end_matches(is_space).ends_with(',') && has(&NOT, a) && has(&BUT, b))
    });
    at.sort_unstable();
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_builds() {
        for p in [&ASKS, &ASKED, &LEANS, &STRONG, &LIST, &JOINS, &JOINED, &NOT, &BUT] {
            assert!(p.is_some());
        }
    }

    #[test]
    fn a_name_after_and_begins_a_clause() {
        assert!(clause("and Tunde will call") && clause("and the car") && clause("which gives"));
        assert!(!clause("and McDonald") && !clause("and onions") && !clause("which I") && !clause("android"));
    }
}
