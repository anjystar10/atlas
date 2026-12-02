//! The JavaScript semantics the rules depend on, written down once.
//!
//! The fixtures in `tools/*.json` are produced by running the PC's JavaScript, so where JavaScript, Kotlin and Rust
//! disagree about an operation (whitespace, lowercasing, string length, rounding, number formatting, regular
//! expressions), JavaScript is the oracle. Today's two apps already disagree on a few of these (Kotlin's `trim()` also
//! strips U+001C–U+001F and keeps U+FEFF; Rust's `trim()` strips U+0085 and keeps U+FEFF), so the rules use these
//! helpers instead of the language's own.
//!
//! What can't be copied exactly, and is documented where it matters:
//! - JavaScript strings are UTF-16 and may hold half of a surrogate pair; Rust strings can't. Lengths and slices are
//!   counted in UTF-16 units here too, and a cut that would split a pair drops the half (JavaScript would keep a lone
//!   surrogate, which no other part of Atlas can store or send anyway).
//! - Case-insensitive patterns fold with Unicode's simple case folding (JavaScript's non-`u` mode folds through
//!   `toUpperCase`): they differ only on a handful of letters such as the Kelvin sign and the long s.

use serde_json::{Map, Value};
use std::fmt::Write as _;

// ------------------------------------------------------------------------------------------------------------ text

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

/// `s.trimStart()` in JavaScript.
pub(crate) fn trim_start(s: &str) -> &str {
    s.trim_start_matches(is_space)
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

/// `s.length`: UTF-16 code units.
pub(crate) fn len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// The byte offset of UTF-16 unit `units` (rounded down to a whole character).
fn byte_at(s: &str, units: usize) -> usize {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        if n + c.len_utf16() > units {
            return i;
        }
        n += c.len_utf16();
    }
    s.len()
}

/// `s.slice(0, n)`.
pub(crate) fn take(s: &str, n: usize) -> &str {
    &s[..byte_at(s, n)]
}

/// `s.slice(n)`.
pub(crate) fn skip(s: &str, n: usize) -> &str {
    &s[byte_at(s, n)..]
}

/// `s.toLowerCase()`.
pub(crate) fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// `s.toUpperCase()`.
pub(crate) fn upper(s: &str) -> String {
    s.to_uppercase()
}

/// `s.padStart(2, '0')` for small numbers.
pub(crate) fn pad2(n: i64) -> String {
    format!("{n:02}")
}

// ------------------------------------------------------------------------------------------------------------ numbers

/// `Math.round`: halves go up (towards +∞), unlike Rust's `round`.
pub(crate) fn round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `Number.isInteger(x)`.
pub(crate) fn is_integer(x: f64) -> bool {
    x.is_finite() && x.fract() == 0.0
}

/// `String(x)` for a number: JavaScript's Number::toString (shortest round-trip digits, exponent outside 1e-7..1e21).
pub(crate) fn num_str(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x == 0.0 {
        return "0".into();
    }
    // Rust's `{:e}` gives the shortest round-trip digits: "1.2345e3"
    let sci = format!("{:e}", x.abs());
    let (mant, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mant.chars().filter(char::is_ascii_digit).collect();
    let k = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    let n = exp + 1; // the decimal point sits after n digits
    let sign = if x < 0.0 { "-" } else { "" };
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat(usize::try_from(n - k).unwrap_or(0)))
    } else if 0 < n && n <= 21 {
        let (a, b) = digits.split_at(usize::try_from(n).unwrap_or(0));
        format!("{a}.{b}")
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat(usize::try_from(-n).unwrap_or(0)))
    } else {
        let e = n - 1;
        let es = if e >= 0 { format!("+{e}") } else { e.to_string() };
        if k == 1 { format!("{digits}e{es}") } else { format!("{}.{}e{es}", &digits[..1], &digits[1..]) }
    };
    format!("{sign}{body}")
}

/// `x.toFixed(d)`: the exact binary value rounded half-up at `d` decimals (Rust's own formatting rounds ties to even).
pub(crate) fn to_fixed(x: f64, d: usize) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return num_str(x);
    }
    // 1100 decimals hold any double's exact expansion, so the digit after `d` and everything past it are exact
    let exact = format!("{:.1100}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().take(d)).map(|b| b - b'0').collect();
    let round_up = frac.as_bytes().get(d).is_some_and(|&b| b >= b'5');
    if round_up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, 1);
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let int_len = digits.len() - d;
    let mut s = String::new();
    // JavaScript: "if x < 0, then let s be '-'", even when every digit shown is 0 ((-0.0001).toFixed(2) is "-0.00");
    // -0 is not < 0, so it has no sign
    if x < 0.0 {
        s.push('-');
    }
    for (i, g) in digits.iter().enumerate() {
        if i == int_len {
            s.push('.');
        }
        s.push(char::from(b'0' + g));
    }
    s
}

/// `Number(s)` for a string: JavaScript's StringToNumber (whitespace trimmed, "" is 0, hex/octal/binary prefixes,
/// "Infinity"; anything else is NaN).
pub(crate) fn str_to_num(s: &str) -> f64 {
    let t = trim(s);
    if t.is_empty() {
        return 0.0;
    }
    // digits only: Rust's from_str_radix also takes a leading '+' ("0x+10" is NaN in JavaScript)
    let radix = |p: &str, r: u32| {
        if p.is_empty() || !p.chars().all(|c| c.is_digit(r)) {
            return f64::NAN;
        }
        u128::from_str_radix(p, r).map_or(f64::NAN, |v| v as f64)
    };
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return radix(h, 16);
    }
    if let Some(o) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        return radix(o, 8);
    }
    if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        return radix(b, 2);
    }
    let (sign, rest) = match t.as_bytes()[0] {
        b'-' => (-1.0, &t[1..]),
        b'+' => (1.0, &t[1..]),
        _ => (1.0, t),
    };
    if rest == "Infinity" {
        return sign * f64::INFINITY;
    }
    // a JavaScript StrDecimalLiteral: digits, one dot, an exponent; Rust's parser also takes "inf", "nan", "1_0"…
    // one sign at most: Rust's parser would take a second one ("--5" is NaN in JavaScript)
    let ok = !rest.is_empty()
        && !rest.starts_with(['+', '-'])
        && rest.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'))
        && rest.bytes().any(|b| b.is_ascii_digit());
    if !ok {
        return f64::NAN;
    }
    rest.parse::<f64>().map_or(f64::NAN, |v| sign * v)
}

/// A JSON number the way `JSON.stringify` writes it: integers without ".0"; NaN and ±∞ become null.
pub(crate) fn num(x: f64) -> Value {
    if !x.is_finite() {
        return Value::Null;
    }
    #[allow(clippy::cast_possible_truncation)]
    if is_integer(x) && x.abs() < 9.007_199_254_740_992e15 {
        return Value::from(x as i64);
    }
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}

// ------------------------------------------------------------------------------------------------------------ values

/// A JSON object.
pub(crate) type Obj = Map<String, Value>;

/// `!!v` in JavaScript (a missing value is `undefined`: false).
pub(crate) fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `String(v)`; `None` is `undefined`.
pub(crate) fn to_str(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => {
            a.iter().map(|x| if x.is_null() { String::new() } else { to_str(Some(x)) }).collect::<Vec<_>>().join(",")
        }
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// `String(v || '')`.
pub(crate) fn str_or_empty(v: Option<&Value>) -> String {
    if truthy(v) { to_str(v) } else { String::new() }
}

/// `String(v == null ? '' : v)` (0 and false stay "0" and "false").
pub(crate) fn str_unless_null(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        _ => to_str(v),
    }
}

/// `clip(s, n)` as every JavaScript rule writes it: `String(s == null ? '' : s).trim().slice(0, n)`.
pub(crate) fn clip(v: Option<&Value>, n: usize) -> String {
    take(trim(&str_unless_null(v)), n).to_owned()
}

/// `Number(v)`; `None` is `undefined` (NaN).
pub(crate) fn to_num(v: Option<&Value>) -> f64 {
    match v {
        None | Some(Value::Object(_)) => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => str_to_num(s),
        Some(Value::Array(a)) => match a.len() {
            0 => 0.0,
            1 => to_num(Some(&Value::String(to_str(a.first())))),
            _ => f64::NAN,
        },
    }
}

/// `Number(v) || 0`.
pub(crate) fn num_or0(v: Option<&Value>) -> f64 {
    let x = to_num(v);
    if x.is_nan() { 0.0 } else { x }
}

/// The string inside `v`, if it is one.
pub(crate) fn as_str(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str)
}

/// `Array.isArray(v) ? v : []`.
pub(crate) fn arr(v: Option<&Value>) -> &[Value] {
    match v {
        Some(Value::Array(a)) => a,
        _ => &[],
    }
}

/// JavaScript's `===` on JSON values: numbers by value, objects and arrays never equal (they would be different objects).
pub(crate) fn strict_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) | (Some(Value::Null), Some(Value::Null)) => true,
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        _ => false,
    }
}

// ------------------------------------------------------------------------------------------------------------ regex

/// A JavaScript regular expression, compiled once (see [`re`]). Patterns without lookaround or back-references run on
/// the `regex` crate (linear time, whatever the input); the others on `fancy-regex`, which hands every part it can to
/// the same engine and backtracks only inside those constructs, within a step limit.
pub(crate) enum Re {
    /// Lookaround-free: linear time.
    Plain(regex::Regex),
    /// Uses lookaround or a back-reference.
    Fancy(fancy_regex::Regex),
}

/// One match: the byte spans of each group (0 = the whole match; `None` = took no part).
type Spans = Vec<Option<(usize, usize)>>;

impl Re {
    /// The first match at or after byte `pos` (the text before `pos` still counts for `^`, `\b` and lookbehind).
    fn captures_at(&self, s: &str, pos: usize) -> Option<Spans> {
        match self {
            Re::Plain(r) => {
                let c = r.captures_at(s, pos)?;
                Some((0..c.len()).map(|i| c.get(i).map(|m| (m.start(), m.end()))).collect())
            }
            // a pattern that gives up (the backtracking limit) counts as no match: every rule then takes its safe branch
            Re::Fancy(r) => {
                let c = r.captures_from_pos(s, pos).ok().flatten()?;
                Some((0..c.len()).map(|i| c.get(i).map(|m| (m.start(), m.end()))).collect())
            }
        }
    }
}

/// The class JavaScript's `\s` stands for, without brackets.
const SPACE: &str = r"\t\n\x0B\x0C\r \xA0\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";
/// JavaScript's `\b` (ASCII words) for the backtracking engine, which can't switch Unicode off inline.
const WORD_EDGE: &str = r"(?:(?<=[0-9A-Za-z_])(?![0-9A-Za-z_])|(?<![0-9A-Za-z_])(?=[0-9A-Za-z_]))";
const NOT_WORD_EDGE: &str = r"(?:(?<=[0-9A-Za-z_])(?=[0-9A-Za-z_])|(?<![0-9A-Za-z_])(?![0-9A-Za-z_]))";

/// Whether a JavaScript pattern needs the backtracking engine (lookaround or a back-reference).
fn needs_fancy(src: &str) -> bool {
    let b = src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            if b.get(i + 1).is_some_and(|c| (b'1'..=b'9').contains(c)) {
                return true;
            }
            i += 2;
            continue;
        }
        if b[i] == b'(' && b.get(i + 1) == Some(&b'?') {
            let rest = &src[i + 2..];
            if rest.starts_with('=') || rest.starts_with('!') || rest.starts_with("<=") || rest.starts_with("<!") {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// A JavaScript regular expression literal (`/src/flags`) as the same pattern for the Rust engines: `\s`, `\w`, `\d`,
/// `\b` and `.` mean what they mean in JavaScript (ASCII words and digits, JavaScript's whitespace, `.` stopping at
/// all four line terminators), a literal `{`, a `[` inside a class and the class operators `&&`/`~~` are escaped, and
/// `\uXXXX` becomes `\u{XXXX}`. Flags: `i`, `m`, `s`, and `u` with `i` (Unicode simple case folding, as `/iu` does:
/// ſ is an s, the Kelvin sign a k); `g` changes nothing at compile time.
pub(crate) fn translate(src: &str, flags: &str, fancy: bool) -> String {
    let dot_all = flags.contains('s');
    // `i` without `u` folds through toUpperCase and never maps a non-ASCII letter to an ASCII one (Canonicalize), so
    // ASCII letters become `[sS]` (no ſ, no Kelvin sign) and only non-ASCII letters get Unicode folding, one by one
    // `iu` folds through Unicode simple case folding (Canonicalize with u), which is the regex crate's own `(?i)`
    let unicode_ci = flags.contains('i') && flags.contains('u');
    let ci = flags.contains('i') && !unicode_ci;
    let mut out = String::new();
    for f in ['m', 's'] {
        if flags.contains(f) {
            let _ = write!(out, "(?{f})");
        }
    }
    if unicode_ci {
        out.push_str("(?i)");
    }
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut in_class = false;
    while i < cs.len() {
        let c = cs[i];
        i += 1;
        match c {
            '\\' => {
                let Some(&n) = cs.get(i) else {
                    out.push_str(r"\\");
                    break;
                };
                i += 1;
                match n {
                    's' if in_class => out.push_str(SPACE),
                    's' => {
                        let _ = write!(out, "[{SPACE}]");
                    }
                    'S' => {
                        let _ = write!(out, "[^{SPACE}]");
                    }
                    'w' => out.push_str(if in_class { "0-9A-Za-z_" } else { "[0-9A-Za-z_]" }),
                    'W' => out.push_str("[^0-9A-Za-z_]"),
                    'd' => out.push_str(if in_class { "0-9" } else { "[0-9]" }),
                    'D' => out.push_str("[^0-9]"),
                    'b' if in_class => out.push_str(r"\x08"),
                    'b' => out.push_str(if fancy { WORD_EDGE } else { r"(?-u:\b)" }),
                    'B' => out.push_str(if fancy { NOT_WORD_EDGE } else { r"(?-u:\B)" }),
                    'v' => out.push_str(r"\x0B"),
                    '0' => out.push_str(r"\x00"),
                    'u' => {
                        let hex: String = cs[i..(i + 4).min(cs.len())].iter().collect();
                        i += 4;
                        let _ = write!(out, r"\u{{{hex}}}");
                    }
                    'x' => {
                        let hex: String = cs[i..(i + 2).min(cs.len())].iter().collect();
                        i += 2;
                        let _ = write!(out, r"\x{hex}");
                    }
                    'n' | 'r' | 't' | 'f' => {
                        out.push('\\');
                        out.push(n);
                    }
                    '1'..='9' if !in_class => {
                        out.push('\\');
                        out.push(n);
                    }
                    c2 if "\\.+*?()|[]{}^$#&-~".contains(c2) => {
                        out.push('\\');
                        out.push(c2);
                    }
                    // `\/`, `\'`, `\"`, `\<`…: the character itself
                    c2 => out.push(c2),
                }
            }
            '[' if !in_class => {
                if cs.get(i) == Some(&'^') && cs.get(i + 1) == Some(&']') {
                    // `[^]`: any character at all
                    out.push_str("(?s:.)");
                    i += 2;
                    continue;
                }
                in_class = true;
                out.push('[');
                if cs.get(i) == Some(&'^') {
                    out.push('^');
                    i += 1;
                }
            }
            ']' if in_class => {
                in_class = false;
                out.push(']');
            }
            ']' => out.push_str(r"\]"),
            '[' | '&' | '~' if in_class => {
                out.push('\\');
                out.push(c);
            }
            '.' if !in_class => out.push_str(if dot_all { "(?s:.)" } else { r"[^\n\r\u{2028}\u{2029}]" }),
            '{' if !in_class => {
                // a quantifier only when it reads as one; otherwise JavaScript takes the brace literally
                let rest: String = cs[i..].iter().collect();
                let body = rest.find('}').map(|e| &rest[..e]);
                let quant = body.is_some_and(|body| {
                    let mut parts = body.split(',');
                    let a = parts.next().unwrap_or("");
                    let b = parts.next();
                    parts.next().is_none()
                        && !a.is_empty()
                        && a.bytes().all(|x| x.is_ascii_digit())
                        && b.is_none_or(|b| b.bytes().all(|x| x.is_ascii_digit()))
                });
                match body {
                    Some(body) if quant => {
                        out.push('{');
                        out.push_str(body);
                        out.push('}');
                        i += body.chars().count() + 1;
                    }
                    _ => out.push_str(r"\{"),
                }
            }
            '}' if !in_class => out.push_str(r"\}"),
            '#' => out.push_str(r"\#"),
            c if ci && in_class && c.is_ascii_alphabetic() => {
                // a range of letters takes the other case's range too; a single letter both cases
                if cs.get(i) == Some(&'-') && cs.get(i + 1).is_some_and(|h| *h != ']' && *h != '\\') {
                    let h = cs[i + 1];
                    i += 2;
                    let _ = write!(out, "{c}-{h}");
                    if h.is_ascii_alphabetic() && c.is_ascii_lowercase() == h.is_ascii_lowercase() {
                        let _ = write!(out, "{}-{}", swap_case(c), swap_case(h));
                    }
                } else {
                    out.push(c);
                    out.push(swap_case(c));
                }
            }
            c if ci && c.is_ascii_alphabetic() => {
                let _ = write!(out, "[{c}{}]", swap_case(c));
            }
            c if ci && !in_class && c.is_alphabetic() => {
                let _ = write!(out, "(?i:{c})");
            }
            c => out.push(c),
        }
    }
    out
}

fn swap_case(c: char) -> char {
    if c.is_ascii_lowercase() { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() }
}

/// Compiles a JavaScript regular expression (see [`translate`]). The patterns are constants of the rules, so a pattern
/// that doesn't compile is a bug caught by the first test that touches it.
pub(crate) fn re(src: &str, flags: &str) -> Re {
    // under `iu`, ſ and the Kelvin sign are word characters for `\b` (they fold to s and k), which only the
    // lookaround form of `\b` can say: its classes fold under `(?i)`
    let fancy = needs_fancy(src)
        || (flags.contains('i') && flags.contains('u') && (src.contains(r"\b") || src.contains(r"\B")));
    let pattern = translate(src, flags, fancy);
    let built = if fancy {
        fancy_regex::Regex::new(&pattern).map(Re::Fancy).map_err(|e| e.to_string())
    } else {
        regex::Regex::new(&pattern).map(Re::Plain).map_err(|e| e.to_string())
    };
    match built {
        Ok(r) => r,
        Err(e) => panic!("bad pattern /{src}/{flags} → {pattern}: {e}"),
    }
}

/// `static NAME: LazyLock<Re> = re(src, flags)`.
macro_rules! js_re {
    ($name:ident, $src:expr) => {
        js_re!($name, $src, "");
    };
    ($name:ident, $src:expr, $flags:expr) => {
        static $name: std::sync::LazyLock<$crate::js::Re> = std::sync::LazyLock::new(|| $crate::js::re($src, $flags));
    };
}
pub(crate) use js_re;

/// `re.test(s)`.
pub(crate) fn test(r: &Re, s: &str) -> bool {
    r.captures_at(s, 0).is_some()
}

/// The groups of the first match (`s.match(re)` without `g`): index 0 is the whole match; a group that took no part
/// is `None` (JavaScript's `undefined`).
pub(crate) fn exec<'a>(r: &Re, s: &'a str) -> Option<Vec<Option<&'a str>>> {
    exec_at(r, s, 0).map(|(g, _)| g)
}

/// A match's groups: 0 is the whole match; `None` took no part.
pub(crate) type Groups<'a> = Vec<Option<&'a str>>;

/// The first match at or after byte `pos`, and the byte where it ends (`re.exec` with `lastIndex`).
pub(crate) fn exec_at<'a>(r: &Re, s: &'a str, pos: usize) -> Option<(Groups<'a>, (usize, usize))> {
    let spans = r.captures_at(s, pos)?;
    let whole = spans.first().copied().flatten()?;
    Some((spans.iter().map(|g| g.map(|(a, b)| &s[a..b])).collect(), whole))
}

/// Every match of a `g` regex, as `matchAll` gives them.
pub(crate) fn exec_all<'a>(r: &Re, s: &'a str) -> Vec<Vec<Option<&'a str>>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at <= s.len() {
        let Some((g, (a, b))) = exec_at(r, s, at) else { break };
        out.push(g);
        at = if a == b {
            if b >= s.len() {
                break;
            }
            b + char_len_at(s, b)
        } else {
            b
        };
    }
    out
}

/// `s.replace(re, f)`: `f` gets the groups (0 = the whole match) and returns the replacement. `global`: every match
/// (`/g`), else the first. Empty matches advance by one character, as JavaScript's do.
pub(crate) fn replace_with(r: &Re, s: &str, global: bool, mut f: impl FnMut(&[Option<&str>]) -> String) -> String {
    let mut out = String::new();
    let mut last = 0;
    let mut at = 0;
    while at <= s.len() {
        let Some((groups, (a, b))) = exec_at(r, s, at) else { break };
        out.push_str(&s[last..a]);
        out.push_str(&f(&groups));
        last = b;
        if !global {
            break;
        }
        at = if a == b {
            if b >= s.len() {
                break;
            }
            // JavaScript copies the skipped character through untouched
            let n = char_len_at(s, b);
            out.push_str(&s[b..b + n]);
            last = b + n;
            b + n
        } else {
            b
        };
    }
    out.push_str(&s[last.min(s.len())..]);
    out
}

/// `s.replace(re, 'text with $1 and $&')`: JavaScript's replacement patterns (`$$`, `$&`, `$1`–`$99`).
pub(crate) fn replace(r: &Re, s: &str, global: bool, with: &str) -> String {
    replace_with(r, s, global, |g| expand(with, g))
}

/// `s.replace(re, …)` for a `/g` pattern.
pub(crate) fn replace_all(r: &Re, s: &str, with: &str) -> String {
    replace(r, s, true, with)
}

/// JavaScript's GetSubstitution for `$$`, `$&` and numbered groups.
fn expand(with: &str, g: &[Option<&str>]) -> String {
    let b = with.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'$' && i + 1 < b.len() {
            match b[i + 1] {
                b'$' => {
                    out.push('$');
                    i += 2;
                    continue;
                }
                b'&' => {
                    out.push_str(g.first().copied().flatten().unwrap_or(""));
                    i += 2;
                    continue;
                }
                d @ b'0'..=b'9' => {
                    // two digits when that group exists, else one
                    let one = usize::from(d - b'0');
                    let two = b.get(i + 2).filter(|x| x.is_ascii_digit()).map(|x| one * 10 + usize::from(x - b'0'));
                    if let Some(n) = two.filter(|&n| n >= 1 && n < g.len()) {
                        out.push_str(g[n].unwrap_or(""));
                        i += 3;
                        continue;
                    }
                    if one >= 1 && one < g.len() {
                        out.push_str(g[one].unwrap_or(""));
                        i += 2;
                        continue;
                    }
                }
                _ => {}
            }
        }
        let ch_len = char_len_at(with, i);
        out.push_str(&with[i..i + ch_len]);
        i += ch_len;
    }
    out
}

/// `s.split(re)` (patterns without capture groups).
pub(crate) fn split<'a>(r: &Re, s: &'a str) -> Vec<&'a str> {
    if s.is_empty() {
        return if test(r, "") { vec![] } else { vec![""] };
    }
    // ECMA-262 §22.2.6.14: try each position q; an empty match, or one ending at the last split, moves q on by one
    let mut out = Vec::new();
    let mut p = 0;
    let mut q = 0;
    while q < s.len() {
        let Some((_, (a, e))) = exec_at(r, s, q) else { break };
        if a >= s.len() {
            break;
        }
        if e == p || (a == e && a == p) {
            q = a + char_len_at(s, a);
            continue;
        }
        if a == e {
            out.push(&s[p..a]);
            p = a;
            q = a + char_len_at(s, a);
            continue;
        }
        out.push(&s[p..a]);
        p = e;
        q = e;
    }
    out.push(&s[p..]);
    out
}

/// Escapes text for use inside a pattern (JavaScript's `s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')`).
pub(crate) fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if ".*+?^${}()|[]\\".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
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

    #[test]
    fn numbers_print_as_javascript_prints_them() {
        for (x, s) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (0.5, "0.5"),
            (-12.0, "-12"),
            (1e21, "1e+21"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (0.000_001, "0.000001"),
            (1.5e-10, "1.5e-10"),
            (0.1 + 0.2, "0.30000000000000004"),
            (100_000.0, "100000"),
            (f64::NAN, "NaN"),
        ] {
            assert_eq!(num_str(x), s, "{x:e}");
        }
    }

    #[test]
    fn to_fixed_rounds_ties_up_on_the_exact_value() {
        assert_eq!(to_fixed(0.125, 2), "0.13", "exact tie: JavaScript goes up");
        assert_eq!(to_fixed(1.005, 2), "1.00", "1.005 is really 1.00499…");
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(-2.5, 0), "-3");
        assert_eq!(to_fixed(-0.0001, 2), "-0.00", "JavaScript keeps the sign of a negative number (node: '-0.00')");
        assert_eq!(to_fixed(-1e-7, 0), "-0");
        assert_eq!(to_fixed(-0.0, 2), "0.00", "-0 < 0 is false, so -0 has no sign");
        assert_eq!(to_fixed(67_000.15, 2), "67000.15");
        assert_eq!(to_fixed(9.995, 2), "9.99");
        assert_eq!(to_fixed(99.995, 2), "100.00");
        assert_eq!(to_fixed(1234.5678, 0), "1235");
    }

    #[test]
    fn math_round_goes_up_on_halves() {
        assert!((round(-2.5) - -2.0).abs() < f64::EPSILON);
        assert!((round(2.5) - 3.0).abs() < f64::EPSILON);
        assert!((round(-2.6) - -3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn strings_become_numbers_as_in_javascript() {
        assert!((str_to_num(" 42 ") - 42.0).abs() < f64::EPSILON);
        assert!(str_to_num("").abs() < f64::EPSILON);
        assert!(str_to_num("inf").is_nan());
        assert!(str_to_num("1_0").is_nan());
        assert!((str_to_num("0x10") - 16.0).abs() < f64::EPSILON);
        assert!((str_to_num("-1.5e2") + 150.0).abs() < f64::EPSILON);
        assert!(str_to_num("12px").is_nan());
        assert!(str_to_num("Infinity").is_infinite());
        // one sign at most, and none inside a 0x/0o/0b literal (Rust's parsers take a second one; node says NaN)
        for s in ["--5", "-+5", "+-5", "++5", "--0.001", "0x+10", "0x-10", "0b+1", "0o+7"] {
            assert!(str_to_num(s).is_nan(), "Number({s:?}) is NaN in JavaScript");
        }
    }

    #[test]
    fn utf16_lengths_and_slices() {
        assert_eq!(len("a😀"), 3);
        assert_eq!(take("a😀b", 2), "a", "half a pair is dropped");
        assert_eq!(take("a😀b", 3), "a😀");
    }

    #[test]
    fn regexes_mean_what_they_mean_in_javascript() {
        let w = re(r"^\w+$", "");
        assert!(test(&w, "abc_1"));
        assert!(!test(&w, "café"), "\\w is ASCII");
        let s = re(r"^\s+$", "");
        assert!(test(&s, "\u{FEFF}\u{A0}"), "\\s includes the BOM and no-break space");
        assert!(!test(&s, "\u{85}"), "but not NEL");
        let b = re(r"\bok\b", "i");
        assert!(test(&b, "is it OK?"));
        assert!(test(&b, "éok"), "\\b is ASCII: é is not a word character");
        let dot = re(r"^a.b$", "");
        assert!(!test(&dot, "a\u{2028}b"));
        assert!(test(&dot, "a😀b"));
        let brace = re(r"^{x}$", "");
        assert!(test(&brace, "{x}"));
        let q = re(r"^a{2,3}$", "");
        assert!(test(&q, "aaa") && !test(&q, "a"));
        let look = re(r"^(?:(?!no).)*$", "");
        assert!(test(&look, "yes") && !test(&look, "say no"));
        let back = re(r"<(b|i)>.*?</\1>", "");
        assert!(test(&back, "<b>x</b>") && !test(&back, "<b>x</i>"));
        let cls = re(r"[\s,]+", "");
        assert_eq!(split(&cls, "a, b ,c"), vec!["a", "b", "c"]);
        let esc = re(r"[\/\-&~\[]", "");
        assert!(test(&esc, "/") && test(&esc, "-") && test(&esc, "&") && test(&esc, "~") && test(&esc, "["));
    }

    #[test]
    fn ignore_case_with_u_folds_unicode_as_javascript_does() {
        // node: /^ok$/iu.test("o\u212A") true, /^ok$/i false, /^\w+$/iu.test("ſ") true, /^[a-z]+$/iu.test("ſK") true,
        // /^[^a-z]$/iu.test("K") false
        assert!(test(&re(r"^ok$", "iu"), "o\u{212A}") && !test(&re(r"^ok$", "i"), "o\u{212A}"));
        assert!(test(&re(r"^\w+$", "iu"), "\u{17F}"));
        assert!(test(&re(r"^[a-z]+$", "iu"), "\u{17F}\u{212A}") && !test(&re(r"^[^a-z]$", "iu"), "\u{212A}"));
        assert!(test(&re(r"^OK$", "iu"), "ok"));
        // node: /\bsend\b/iu.test("ſend it") true (ſ is a word character under iu), /\Bk/iu.test("oK") true
        assert!(test(&re(r"\bsend\b", "iu"), "\u{17F}end it") && !test(&re(r"\bsend\b", "i"), "\u{17F}end it"));
        assert!(test(&re(r"\Bk", "iu"), "o\u{212A}") && test(&re(r"\bok\b", "iu"), "x\u{212A} ok"));
    }

    #[test]
    fn ignore_case_folds_ascii_letters_only_as_javascript_does() {
        let s = re(r"\binstall\b", "i");
        assert!(test(&s, "INSTALL it") && !test(&s, "inſtall"), "the long s is not an s");
        let k = re(r"^ok$", "i");
        assert!(test(&k, "OK") && !test(&k, "o\u{212A}"), "the Kelvin sign is not a K");
        let cls = re(r"^[a-c]+$", "i");
        assert!(test(&cls, "aBc") && !test(&cls, "d"));
        let e = re(r"^café$", "i");
        assert!(test(&e, "CAFÉ"), "non-ASCII letters still fold");
    }

    #[test]
    fn replacements_follow_javascript() {
        let r = re(r"(\d)(\d)?", "g");
        assert_eq!(replace_all(&r, "a1b23", "[$1|$2|$&|$$]"), "a[1||1|$]b[2|3|23|$]");
        assert_eq!(replace(&r, "a1b23", false, "<$1x>"), "a<1x>b23", "$1x is group 1, then x");
        let e = re(r"x*", "g");
        assert_eq!(replace_all(&e, "abc", "-"), "-a-b-c-");
    }

    #[test]
    fn splits_follow_javascript() {
        let comma = re(r",", "");
        assert_eq!(split(&comma, ""), vec![""]);
        assert_eq!(split(&comma, "a,,b,"), vec!["a", "", "b", ""]);
        let sp = re(r"\s+", "");
        assert_eq!(split(&sp, " a b "), vec!["", "a", "b", ""]);
    }
}
