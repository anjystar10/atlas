//! The few JavaScript string semantics the rules depend on, written down once.
//!
//! The fixtures in `tools/*.json` are produced by running the PC's JavaScript, so where JavaScript, Kotlin and Rust
//! disagree about a string operation, JavaScript is the oracle. Today's two apps already disagree on a few of these
//! (Kotlin's `trim()` also strips U+001C–U+001F and keeps U+FEFF; Rust's `trim()` strips U+0085 and keeps U+FEFF), so
//! the rules use these helpers instead of the language's own.

/// JavaScript's `\s` and `String.prototype.trim` set: WhiteSpace plus LineTerminator (ECMA-262 §12.2, §12.3).
pub(crate) fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{B}' | '\u{C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

/// `s.trim()` in JavaScript.
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `/[a-z]/` in JavaScript: the rules' only notion of a letter (the text is lowercased first).
pub(crate) fn is_letter(c: char) -> bool {
    c.is_ascii_lowercase()
}

/// `(?=$|[^a-z])`: the end of the text or anything but a letter comes next.
pub(crate) fn boundary(rest: &str) -> bool {
    rest.chars().next().is_none_or(|c| !is_letter(c))
}

/// `(?=[^a-z]*$)`: no letter anywhere in the rest.
pub(crate) fn no_letters(rest: &str) -> bool {
    !rest.chars().any(is_letter)
}

/// The byte length of the character starting at `i` (JavaScript's `lastIndex + 1`, at a character boundary).
pub(crate) fn char_len_at(s: &str, i: usize) -> usize {
    s[i..].chars().next().map_or(1, char::len_utf8)
}

/// One alternative of an anchored word list such as `^(yes|ok|kk?(?=[^a-z]*$)|…)(?=$|[^a-z])`: the literal, and
/// whether it only counts as the whole answer (`(?=[^a-z]*$)`).
#[derive(Clone, Copy)]
pub(crate) struct Word(pub &'static str, pub bool);

/// `^(w1|w2|…)(?=$|[^a-z])` with JavaScript's backtracking order: the first alternative, in the order written, that
/// is a prefix of `t` and whose lookaheads hold. Returns the length it matched. (`kk?` and `sharp(?: sharp)?` are
/// written out as their greedy expansions, longest first, which is the order a backtracking engine tries them.)
pub(crate) fn starts_with_word(t: &str, words: &[Word]) -> Option<usize> {
    words.iter().find_map(|&Word(w, whole)| {
        let rest = t.strip_prefix(w)?;
        (boundary(rest) && (!whole || no_letters(rest))).then_some(w.len())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_is_javascripts() {
        assert_eq!(trim("\u{FEFF} yes\u{3000}"), "yes");
        assert_eq!(trim("\u{85}yes"), "\u{85}yes", "JavaScript keeps U+0085 (NEL)");
        assert_eq!(trim("\u{1C}yes"), "\u{1C}yes", "JavaScript keeps U+001C");
    }

    #[test]
    fn words_follow_backtracking_order() {
        let w = [Word("ok", false), Word("okay", false), Word("kk", true), Word("k", true)];
        assert_eq!(starts_with_word("okay then", &w), Some(4), "ok + 'a' fails, okay fits");
        assert_eq!(starts_with_word("ok then", &w), Some(2));
        assert_eq!(starts_with_word("kk.", &w), Some(2));
        assert_eq!(starts_with_word("k8s is down", &w), None, "k only as the whole answer");
        assert_eq!(starts_with_word("oki", &w), None);
    }
}
