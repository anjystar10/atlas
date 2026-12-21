//! Small string helpers that read text the way the two apps do.
//!
//! The originals cut text with JavaScript's `slice(0, n)` and Kotlin's `take(n)`: both count UTF-16 units, not bytes
//! or characters. "Rust strings are UTF-8" would otherwise make a cut at 300 land somewhere else than on the phone, and
//! a report trimmed on the PC would differ from the same report trimmed in Rust. These helpers count the same units.
//! One difference is unavoidable: JavaScript can cut an emoji in half (leaving half a surrogate pair); Rust can't hold
//! half a character, so the cut stops just before it.

use serde_json::Value;

/// The first `n` UTF-16 units of `s` (JavaScript `slice(0, n)`, Kotlin `take(n)`), never splitting a character.
pub fn take(s: &str, n: usize) -> &str {
    let mut units = 0usize;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > n {
            return &s[..i];
        }
    }
    s
}

/// The length of `s` in UTF-16 units (JavaScript's `length`).
pub fn len16(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// JavaScript's `trim()`: whitespace and line terminators, including the Unicode spaces and the BOM.
pub fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// The first line of `s` (`split('\n')[0]`, Kotlin `lineSequence().first()`).
pub fn first_line(s: &str) -> &str {
    s.split('\n').next().unwrap_or("").trim_end_matches('\r')
}

/// A JSON value as text the way the originals read loose fields: strings as they are, null/absent as empty, numbers
/// and booleans as JavaScript prints them, objects and arrays as JSON.
pub fn as_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => {
            // 3.0 prints as 3 in JavaScript and Kotlin's optString of an integer
            match n.as_f64() {
                Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", f as i64),
                _ => n.to_string(),
            }
        }
        Some(Value::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}

/// A field as text (missing or null: empty).
pub fn field(v: &Value, k: &str) -> String {
    as_text(v.get(k))
}

/// Whether a JSON value is "truthy" in JavaScript's sense (null, false, 0, "" and absent are not).
pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// Collapses every run of whitespace into one space (JavaScript `replace(/\s+/g, ' ')`).
pub fn squash_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cuts_count_utf16_units_like_both_apps() {
        assert_eq!(take("abcdef", 3), "abc");
        assert_eq!(take("ab", 3), "ab");
        // ₦ is one UTF-16 unit, 😀 is two: "a😀b" is 4 units long
        assert_eq!(take("₦500k", 2), "₦5");
        assert_eq!(len16("a😀b"), 4);
        assert_eq!(take("a😀b", 3), "a😀");
        assert_eq!(take("a😀b", 2), "a", "never half an emoji");
        assert_eq!(take("", 5), "");
    }

    #[test]
    fn loose_fields_read_as_the_originals_read_them() {
        assert_eq!(as_text(Some(&json!(3))), "3");
        assert_eq!(as_text(Some(&json!(2.5))), "2.5");
        assert_eq!(as_text(Some(&json!(null))), "");
        assert_eq!(as_text(None), "");
        assert_eq!(as_text(Some(&json!(true))), "true");
        assert!(truthy(Some(&json!("x"))));
        assert!(!truthy(Some(&json!(""))));
        assert!(!truthy(Some(&json!(0))));
        assert_eq!(first_line("one\ntwo"), "one");
        assert_eq!(trim("  hi \n"), "hi");
        assert_eq!(squash_spaces("a \n\t b"), "a b");
    }
}
