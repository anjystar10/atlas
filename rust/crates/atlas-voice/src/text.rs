//! Small text helpers the speech rules share.

/// A letter, digit or underscore, in any alphabet.
pub(crate) fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `s` split after `prefix`, when it starts with it, in capitals or not.
pub(crate) fn strip_ascii_ci_prefix<'a>(s: &'a str, prefix: &str) -> Option<(&'a str, &'a str)> {
    let plen = prefix.len();
    if s.len() < plen || !s.is_char_boundary(plen) {
        return None;
    }
    if s[..plen].eq_ignore_ascii_case(prefix) { Some((&s[..plen], &s[plen..])) } else { None }
}
