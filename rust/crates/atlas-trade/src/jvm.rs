//! # How the phone's Kotlin reads numbers and JSON (Android `org.json`, Java's number rules)
//!
//! The shadow has to reach the same answer as `Trading.kt` from the same bytes. Kotlin reads exchange replies with
//! Android's `org.json` and Java's number parsing, and both have habits a Rust programmer wouldn't guess:
//!
//! - `optString` of a JSON `null` is the text `"null"` on Android (not `""`), and of a number it is Java's own way of
//!   writing that number (`0.25`, `1.0E-5`, `5` for an integer, `5.0` for a decimal).
//! - `optDouble` of the string `"NaN"` is NaN; of `"1.5d"` is 1.5 (Java accepts a type suffix); of `"abc"` is NaN.
//! - `String.toDouble()` throws for `""` with the message `empty String`, and `put("x", NaN)` throws too: in
//!   `Trading.kt` both end the tool run with "something went wrong", before anything is sent.
//! - `JSONObject(text)` reads the first value and ignores whatever follows it.
//!
//! Every function here copies one of those habits, and says which. Nothing here decides anything about money; it
//! only makes sure Rust reads the same numbers Kotlin read.

use std::fmt::Write as _;

use serde_json::{Map, Value};

/// A JSON object as `org.json` holds one.
pub type Obj = Map<String, Value>;

/// Android's `JSONObject(text)`: the first JSON value in the text must be an object; anything after it is ignored.
/// `None` is "unreadable" (`Trading.kt`'s `json()` turns it into "… sent back something unreadable").
pub fn parse_object(text: &str) -> Option<Obj> {
    match serde_json::Deserializer::from_str(text).into_iter::<Value>().next() {
        Some(Ok(Value::Object(m))) => Some(m),
        _ => None,
    }
}

// ---------------------------------------------------------------- reading fields (Android's org.json `opt*`)

/// `optString(name)`: missing is `""`; a string is itself; anything else is Java's `String.valueOf` of it (a JSON
/// `null` is `"null"` on Android).
pub fn opt_string(o: &Obj, k: &str) -> String {
    o.get(k).map_or_else(String::new, java_string)
}

/// Java's `String.valueOf` of a parsed JSON value.
pub fn java_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => number_string(n),
        // org.json writes nested values compactly; exchanges never put one where Kotlin reads a string
        Value::Object(_) | Value::Array(_) => v.to_string(),
    }
}

/// A parsed JSON number written as Java writes it: an integer literal became an `Integer`/`Long` (plain digits), a
/// literal with a point or an exponent became a `Double` ([`double_string`]).
pub fn number_string(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        i.to_string()
    } else if let Some(u) = n.as_u64() {
        // beyond Long: Java's Long.parseLong failed and org.json made a Double of it
        #[allow(clippy::cast_precision_loss)]
        double_string(u as f64)
    } else {
        double_string(n.as_f64().unwrap_or(f64::NAN))
    }
}

/// `optDouble(name)` (NaN when missing or unreadable), or `optDouble(name, fallback)`.
pub fn opt_double_or(o: &Obj, k: &str, fallback: f64) -> f64 {
    match o.get(k) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(fallback),
        Some(Value::String(s)) => parse_double(s).unwrap_or(fallback),
        _ => fallback,
    }
}

/// `optDouble(name)`: NaN when missing or unreadable.
pub fn opt_double(o: &Obj, k: &str) -> f64 {
    opt_double_or(o, k, f64::NAN)
}

/// `optInt(name, fallback)`: an integer is cut to 32 bits as Java's `intValue()` does, a decimal is truncated
/// (saturating, NaN is 0), a string is read as a double first.
#[allow(clippy::cast_possible_truncation)]
pub fn opt_int_or(o: &Obj, k: &str, fallback: i32) -> i32 {
    match o.get(k) {
        Some(Value::Number(n)) => n.as_i64().map_or_else(|| n.as_f64().unwrap_or(0.0) as i32, |i| i as i32),
        Some(Value::String(s)) => parse_double(s).map_or(fallback, |d| d as i32),
        _ => fallback,
    }
}

/// `optInt(name)`: 0 when missing or unreadable.
pub fn opt_int(o: &Obj, k: &str) -> i32 {
    opt_int_or(o, k, 0)
}

/// `optLong(name, fallback)`, as [`opt_int_or`] with 64 bits.
#[allow(clippy::cast_possible_truncation)]
pub fn opt_long_or(o: &Obj, k: &str, fallback: i64) -> i64 {
    match o.get(k) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64),
        Some(Value::String(s)) => parse_double(s).map_or(fallback, |d| d as i64),
        _ => fallback,
    }
}

/// `optLong(name)`: 0 when missing or unreadable.
pub fn opt_long(o: &Obj, k: &str) -> i64 {
    opt_long_or(o, k, 0)
}

/// `optBoolean(name, fallback)`: a boolean, or the strings "true"/"false" in any case.
pub fn opt_bool_or(o: &Obj, k: &str, fallback: bool) -> bool {
    match o.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) if s.eq_ignore_ascii_case("true") => true,
        Some(Value::String(s)) if s.eq_ignore_ascii_case("false") => false,
        _ => fallback,
    }
}

/// `optBoolean(name)`: false when missing or unreadable.
pub fn opt_bool(o: &Obj, k: &str) -> bool {
    opt_bool_or(o, k, false)
}

/// `optJSONObject(name)`.
pub fn opt_object<'a>(o: &'a Obj, k: &str) -> Option<&'a Obj> {
    o.get(k).and_then(Value::as_object)
}

/// `optJSONArray(name)`.
pub fn opt_array<'a>(o: &'a Obj, k: &str) -> Option<&'a Vec<Value>> {
    o.get(k).and_then(Value::as_array)
}

/// `isNull(name)`: missing or JSON null.
pub fn is_null(o: &Obj, k: &str) -> bool {
    o.get(k).is_none_or(Value::is_null)
}

// ---------------------------------------------------------------- Java's numbers

/// Why a number couldn't be read: the message Java's `NumberFormatException` carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotANumber(pub String);

/// Java's `Double.parseDouble` (Kotlin's `String.toDouble()`, org.json's string-to-double): leading and trailing
/// characters up to U+0020 are ignored; then an optional sign and `NaN`, `Infinity`, a decimal number with an
/// optional exponent, or a hexadecimal one (`0x1.8p1`); then an optional `f`/`F`/`d`/`D`. Anything else fails with
/// Java's message.
pub fn parse_double(s: &str) -> Result<f64, NotANumber> {
    let t = s.trim_matches(|c: char| c <= ' ');
    if t.is_empty() {
        return Err(NotANumber("empty String".into()));
    }
    let bad = || NotANumber(format!("For input string: \"{t}\""));
    let (neg, body) = match t.as_bytes()[0] {
        b'-' => (true, &t[1..]),
        b'+' => (false, &t[1..]),
        _ => (false, t),
    };
    let sign = if neg { -1.0 } else { 1.0 };
    if body == "NaN" {
        return Ok(f64::NAN);
    }
    if body == "Infinity" {
        return Ok(sign * f64::INFINITY);
    }
    let body = body.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(body);
    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        return parse_hex(hex).map(|v| sign * v).ok_or_else(bad);
    }
    // decimal: digits [. digits] [e|E [+-] digits], at least one digit before the exponent
    let b = body.as_bytes();
    let mut i = 0;
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - int_start;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let f = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - f;
    }
    if digits == 0 {
        return Err(bad());
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let e = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == e {
            return Err(bad());
        }
    }
    if i != b.len() {
        return Err(bad());
    }
    // the grammar is checked; Rust's parser is correctly rounded, as Java's is
    let v: f64 = body.parse().map_err(|_| bad())?;
    Ok(sign * v)
}

/// The hexadecimal form after `0x`: hex digits, an optional point and more, then a binary exponent (`p`, required).
fn parse_hex(s: &str) -> Option<f64> {
    let (mant, exp) = s.split_once(['p', 'P'])?;
    let (int, frac) = mant.split_once('.').unwrap_or((mant, ""));
    if int.is_empty() && frac.is_empty() {
        return None;
    }
    let exp: i32 = {
        let e = exp.strip_prefix('+').unwrap_or(exp);
        if e.is_empty() || !e.trim_start_matches('-').bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        e.parse::<i64>().ok()?.clamp(-10_000, 10_000).try_into().ok()?
    };
    let mut m: u128 = 0;
    let mut scale: i32 = 0;
    for (k, c) in int.chars().chain(frac.chars()).enumerate() {
        let d = u128::from(c.to_digit(16)?);
        if m >> 120 == 0 {
            m = m * 16 + d;
            if k >= int.len() {
                scale -= 4;
            }
        } else if k < int.len() {
            scale += 4; // digits past what u128 holds: their weight only (sticky bits dropped; garbage-level input)
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let v = m as f64;
    Some(v * 2f64.powi(exp + scale))
}

/// Kotlin's `String.toDoubleOrNull()`: Java's grammar, `None` instead of the exception.
pub fn to_double_or_null(s: &str) -> Option<f64> {
    parse_double(s).ok()
}

/// Kotlin's `String.toLongOrNull()`: an optional sign, then decimal digits only, no spaces, within 64 bits.
pub fn to_long_or_null(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Java's `Long.parseLong` (Kotlin's `String.toLong()`): as [`to_long_or_null`], failing with Java's message.
pub fn to_long(s: &str) -> Result<i64, NotANumber> {
    to_long_or_null(s).ok_or_else(|| NotANumber(format!("For input string: \"{s}\"")))
}

/// The shortest decimal digits that name `d` exactly, and the power of ten of the first one (`1.234e-5` →
/// ("1234", -5)). `d` must be finite and not zero.
fn shortest(d: f64) -> (String, i32) {
    let sci = format!("{:e}", d.abs());
    let (mant, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    (mant.replace('.', ""), exp.parse().unwrap_or(0))
}

/// Java's `Double.toString(d)` (also Kotlin's `"$d"`): `NaN`, `Infinity`, `0.0`; plain with at least one decimal
/// between 10⁻³ and 10⁷ (`0.25`, `123.0`); otherwise `1.0E7`, `1.234E-5`.
pub fn double_string(d: f64) -> String {
    if d.is_nan() {
        return "NaN".into();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if d == 0.0 {
        return if d.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    let neg = if d < 0.0 { "-" } else { "" };
    let (digits, exp) = shortest(d);
    let a = d.abs();
    if (1e-3..1e7).contains(&a) {
        let point = exp + 1;
        let body = if point <= 0 {
            format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
        } else {
            let p = point.unsigned_abs() as usize;
            if p >= digits.len() {
                format!("{digits}{}.0", "0".repeat(p - digits.len()))
            } else {
                format!("{}.{}", &digits[..p], &digits[p..])
            }
        };
        format!("{neg}{body}")
    } else {
        let (first, rest) = digits.split_at(1);
        format!("{neg}{first}.{}E{exp}", if rest.is_empty() { "0" } else { rest })
    }
}

/// `BigDecimal(d.toString()).stripTrailingZeros().toPlainString()` (`Trading.kt`'s `BigStr`, a ProjectX tick size
/// as text): plain digits, no exponent, no trailing zeros, `0` for zero. A NaN or an infinity makes Java's
/// `BigDecimal` throw.
pub fn big_str(d: f64) -> Result<String, NotANumber> {
    if !d.is_finite() {
        return Err(NotANumber(format!(
            "Character {} is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark.",
            if d.is_nan() { 'N' } else { 'I' }
        )));
    }
    if d == 0.0 {
        return Ok("0".into());
    }
    let neg = if d < 0.0 { "-" } else { "" };
    let (digits, exp) = shortest(d);
    let digits = digits.trim_end_matches('0');
    let point = exp + 1;
    let body = if point <= 0 {
        format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
    } else {
        let p = point.unsigned_abs() as usize;
        if p >= digits.len() {
            format!("{digits}{}", "0".repeat(p - digits.len()))
        } else {
            format!("{}.{}", &digits[..p], &digits[p..])
        }
    };
    Ok(format!("{neg}{body}"))
}

/// Java's `Math.round(double)`: the nearest long, halves toward positive infinity, NaN is 0, saturating at the ends.
/// The bit-level algorithm of OpenJDK (and Android's libcore), so 0.49999999999999994 rounds to 0, as there.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_sign_loss)]
pub fn math_round(a: f64) -> i64 {
    const SIGNIFICAND_WIDTH: i64 = 53;
    const EXP_BIAS: i64 = 1023;
    const EXP_BIT_MASK: i64 = 0x7FF0_0000_0000_0000;
    const SIGNIF_BIT_MASK: i64 = 0x000F_FFFF_FFFF_FFFF;
    let long_bits = a.to_bits() as i64;
    let biased_exp = (long_bits & EXP_BIT_MASK) >> (SIGNIFICAND_WIDTH - 1);
    let shift = (SIGNIFICAND_WIDTH - 2 + EXP_BIAS) - biased_exp;
    if (shift & -64) == 0 {
        let mut r = (long_bits & SIGNIF_BIT_MASK) | (SIGNIF_BIT_MASK + 1);
        if long_bits < 0 {
            r = -r;
        }
        ((r >> shift) + 1) >> 1
    } else {
        a as i64 // Java's (long) cast: NaN is 0, saturating
    }
}

// ---------------------------------------------------------------- Kotlin's strings

/// Kotlin's `Char.isWhitespace()`: Java's `isWhitespace` or `isSpaceChar` (so no-break spaces count, and so do the
/// four separator controls U+001C–U+001F).
pub fn kt_is_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}' | ' ' | '\u{A0}' | '\u{1680}')
        || matches!(c, '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
}

/// Kotlin's `trim()`.
pub fn kt_trim(s: &str) -> &str {
    s.trim_matches(kt_is_whitespace)
}

/// Kotlin's `isBlank()` (and `isNullOrBlank()` for a present string).
pub fn kt_is_blank(s: &str) -> bool {
    s.chars().all(kt_is_whitespace)
}

/// Kotlin's `take(n)`: the first `n` UTF-16 units. A cut through a surrogate pair drops the half (Kotlin would keep a
/// lone surrogate, which can't exist in a Rust string; only for text with emoji at exactly that place).
pub fn kt_take(s: &str, n: usize) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in s.chars() {
        units += c.len_utf16();
        if units > n {
            break;
        }
        out.push(c);
    }
    out
}

/// Java's `String.compareTo`: by UTF-16 units (Kotlin's `maxByOrNull` over strings uses it).
pub fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Java's `URLEncoder.encode(s, "UTF-8")`: letters, digits and `.-*_` stay, a space becomes `+`, every other byte
/// of the UTF-8 is `%XX` (upper-case hex). Bybit signs the query exactly as it is sent, so this must match.
pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => out.push(char::from(b)),
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn o(v: Value) -> Obj {
        match v {
            Value::Object(m) => m,
            _ => Obj::new(),
        }
    }

    #[test]
    fn doubles_print_as_java_prints_them() {
        for (d, s) in [
            (0.25, "0.25"),
            (1.0, "1.0"),
            (123.0, "123.0"),
            (0.001, "0.001"),
            (0.0001, "1.0E-4"),
            (1e7, "1.0E7"),
            (9_999_999.0, "9999999.0"),
            (1.234e-5, "1.234E-5"),
            (-2.5, "-2.5"),
            (100.0, "100.0"),
            (67_000.1, "67000.1"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
            (-0.0, "-0.0"),
        ] {
            assert_eq!(double_string(d), s, "{d}");
        }
    }

    #[test]
    fn big_str_is_plain_without_trailing_zeros() {
        for (d, s) in [
            (0.25, "0.25"),
            (1.0, "1"),
            (10.0, "10"),
            (0.0001, "0.0001"),
            (0.0, "0"),
            (12.5, "12.5"),
            (1e7, "10000000"),
        ] {
            assert_eq!(big_str(d).unwrap(), s, "{d}");
        }
        assert!(big_str(f64::NAN).is_err());
    }

    #[test]
    fn parse_double_follows_java() {
        assert_eq!(parse_double("  12.5 "), Ok(12.5));
        assert_eq!(parse_double("1.5d"), Ok(1.5));
        assert_eq!(parse_double("+.5"), Ok(0.5));
        assert_eq!(parse_double("5."), Ok(5.0));
        assert_eq!(parse_double("1e3"), Ok(1000.0));
        assert!(parse_double("NaN").unwrap().is_nan());
        assert_eq!(parse_double("-Infinity"), Ok(f64::NEG_INFINITY));
        assert_eq!(parse_double("0x1.8p1"), Ok(3.0));
        assert_eq!(parse_double(""), Err(NotANumber("empty String".into())));
        assert_eq!(parse_double("abc"), Err(NotANumber("For input string: \"abc\"".into())));
        for bad in [".", "e5", "1e", "--1", "1.2.3", "inf", "nan", "0x1.8", "1_000", "١٢"] {
            assert!(parse_double(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn org_json_reads_fields_as_android_does() {
        let x = o(
            json!({ "s": "a", "n": null, "i": 5, "f": 5.0, "e": 0.00001, "b": "TRUE", "ds": "1.5", "big": 3_000_000_000_i64 }),
        );
        assert_eq!(opt_string(&x, "s"), "a");
        assert_eq!(opt_string(&x, "n"), "null");
        assert_eq!(opt_string(&x, "i"), "5");
        assert_eq!(opt_string(&x, "f"), "5.0");
        assert_eq!(opt_string(&x, "e"), "1.0E-5");
        assert_eq!(opt_string(&x, "missing"), "");
        assert!(opt_bool(&x, "b"));
        assert!((opt_double(&x, "ds") - 1.5).abs() < 1e-12);
        assert!(opt_double(&x, "s").is_nan());
        assert_eq!(opt_int_or(&x, "s", -1), -1);
        assert_eq!(opt_int_or(&x, "ds", -1), 1);
        assert_eq!(opt_int(&x, "big"), -1_294_967_296, "Long.intValue() wraps");
        assert!(is_null(&x, "n") && is_null(&x, "missing") && !is_null(&x, "s"));
    }

    #[test]
    fn round_and_strings() {
        assert_eq!(math_round(0.5), 1);
        assert_eq!(math_round(-0.5), 0);
        assert_eq!(math_round(0.499_999_999_999_999_94), 0);
        assert_eq!(math_round(f64::NAN), 0);
        assert_eq!(math_round(f64::INFINITY), i64::MAX);
        assert_eq!(url_encode("a b&c=é*"), "a+b%26c%3D%C3%A9*");
        assert_eq!(kt_trim("\u{a0} x \u{1c}"), "x");
        assert!(kt_is_blank(" \u{2003}\t"));
        assert_eq!(kt_take("ab😀c", 3), "ab");
        assert_eq!(parse_object("{\"a\":1} trailing"), Some(o(json!({ "a": 1 }))));
        assert_eq!(parse_object("<html>"), None);
        assert_eq!(parse_object(""), None);
        assert_eq!(to_long("12"), Ok(12));
        assert!(to_long("1.0").is_err() && to_long_or_null("+7") == Some(7));
    }
}
