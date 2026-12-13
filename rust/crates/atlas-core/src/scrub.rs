//! # The last-line scrubber (ARCHITECTURE §2.5)
//!
//! [`Secret`](crate::Secret) keeps the secrets Atlas *knows* it holds out of every log line. This catches the ones it
//! doesn't know about: a provider that echoes the key back in an error body, a URL with `?key=` in it, a token pasted
//! into a message. Every line [`crate::log`] writes passes through [`scrub`] first, and the apps run their own
//! messages through it before showing an error detail.
//!
//! What it masks:
//!
//! | Shape | Example | Becomes |
//! |---|---|---|
//! | AI key prefixes (as the phone's `KeyRouter.scrubKeys`) | `AIza…`, `sk-…`, `sk-ant-…`, `sk_…`, `gsk_…`, `xai-…` | `[key]` |
//! | A key a service already half-masked | `sk-ab***********yz` | `[key]` |
//! | Supabase secret keys | `sb_secret_…` | `[key]` |
//! | Bearer tokens | `Bearer eyJhbGci…` | `Bearer [key]` |
//! | Key headers | `x-api-key: …`, `apikey=…` | `x-api-key: [key]` |
//! | Keys in URLs | `?key=AIza…&alt=sse` | `?key=[key]&alt=sse` |
//! | JWTs (OAuth, Supabase) | `eyJ….eyJ….sig` | `[token]` |
//! | The sync / link code | `ATLS-ABCD-EFGH-…` | `ATLS-[code]` |
//!
//! It errs toward masking: a log line with one word too many masked costs nothing; one key too few costs the user a
//! key. If its patterns could not be built (they are tested, so this means a broken build), it withholds the whole
//! line rather than pass it through.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

/// What a withheld line becomes when the scrubber can't run.
const WITHHELD: &str = "[line withheld: scrubber unavailable]";

struct Patterns {
    /// Provider key prefixes; a match only counts when it starts a word (checked by hand: `regex` has no lookbehind).
    prefixed: Regex,
    masked: Regex,
    bearer: Regex,
    header: Regex,
    query: Regex,
    jwt: Regex,
    code: Regex,
}

static PATTERNS: LazyLock<Option<Patterns>> = LazyLock::new(|| {
    // ASCII classes on purpose (no \w, \s): keys are ASCII, and the workspace's regex has no Unicode Perl classes
    Some(Patterns {
        prefixed: Regex::new(r"(?:sk-|sk_|gsk_|xai-|AIza|sb_secret_)[A-Za-z0-9_*-]+").ok()?,
        masked: Regex::new(r"[A-Za-z0-9_-]*\*{3,}[A-Za-z0-9_*-]*").ok()?,
        bearer: Regex::new(r"(?i)(bearer[ \t]+)[A-Za-z0-9._~+/=-]+").ok()?,
        header: Regex::new(
            r#"(?i)((?:x-api-key|x-goog-api-key|api-key|apikey|authorization)"?[ \t]*[:=][ \t]*"?)[^ \t\r\n",;]+"#,
        )
        .ok()?,
        query: Regex::new(
            r#"(?i)([?&](?:key|api_key|apikey|access_token|refresh_token|token|secret)=)[^& \t\r\n"'#]+"#,
        )
        .ok()?,
        jwt: Regex::new(r"eyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]*").ok()?,
        code: Regex::new(r"(?i)ATLS(?:-?[A-Z0-9]{4}){5}").ok()?,
    })
});

/// `text` with every key-shaped string masked. Borrowed (no copy) when there was nothing to mask.
pub fn scrub(text: &str) -> Cow<'_, str> {
    let Some(p) = PATTERNS.as_ref() else {
        return Cow::Borrowed(WITHHELD);
    };
    let mut out = Cow::Borrowed(text);
    // the order matters: whole tokens (JWT, Bearer) before the shorter shapes that could eat part of them
    replace(&mut out, &p.jwt, "[token]");
    replace(&mut out, &p.bearer, "${1}[key]");
    replace(&mut out, &p.header, "${1}[key]");
    replace(&mut out, &p.query, "${1}[key]");
    replace(&mut out, &p.code, "ATLS-[code]");
    prefixed(&mut out, &p.prefixed);
    replace(&mut out, &p.masked, "[key]");
    out
}

fn replace(text: &mut Cow<'_, str>, re: &Regex, with: &str) {
    if let Cow::Owned(s) = re.replace_all(text, with) {
        *text = Cow::Owned(s);
    }
}

/// `(?<![\w-])(?:sk-|…)[-\w*]+` as in `KeyRouter.kt`, with the lookbehind done by hand.
fn prefixed(text: &mut Cow<'_, str>, re: &Regex) {
    let s: &str = text;
    let mut out = String::new();
    let mut last = 0;
    for m in re.find_iter(s) {
        let starts_word =
            s[..m.start()].bytes().next_back().is_none_or(|b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-'));
        if starts_word {
            out.push_str(&s[last..m.start()]);
            out.push_str("[key]");
            last = m.end();
        }
    }
    if last > 0 {
        out.push_str(&s[last..]);
        *text = Cow::Owned(out);
    }
}

#[cfg(test)]
mod tests {
    use super::scrub;

    #[test]
    fn masks_every_shape() {
        let cases = [
            ("key AIzaSyA1b2C3d4E5f6G7h8 refused", "key [key] refused"),
            ("sk-ant-api03-abcDEF_123-xyz and sk-proj-QQ", "[key] and [key]"),
            ("groq gsk_abcdef12345 xai-zzz9", "groq [key] [key]"),
            ("Incorrect API key provided: sk-ab*************************yz12.", "Incorrect API key provided: [key]."),
            ("Authorization: Bearer abc.def-ghi", "Authorization: [key] [key]"),
            ("got bearer ya29.a0AfH6SMB", "got bearer [key]"),
            ("GET https://x/v1beta/models?key=AIzaSyQQQ&alt=sse", "GET https://x/v1beta/models?key=[key]&alt=sse"),
            ("x-api-key: s3cr3t-value", "x-api-key: [key]"),
            ("{\"apikey\": \"abcdef\"}", "{\"apikey\": \"[key]\"}"),
            ("token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig-nat_ure end", "token [token] end"),
            ("code ATLS-AB12-CD34-EF56-GH78-JK9L here", "code ATLS-[code] here"),
            ("lower atls-ab12-cd34-ef56-gh78-jk9l", "lower ATLS-[code]"),
            ("joined ATLSAB12CD34EF56GH78JK9L", "joined ATLS-[code]"),
            ("supabase sb_secret_AbC123", "supabase [key]"),
        ];
        for (input, want) in cases {
            assert_eq!(scrub(input), want, "{input}");
        }
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        for s in ["task-force meeting", "risk-free ask-me desk_top", "Bearer", "a * b ** c", "ATLS is the code prefix"]
        {
            assert_eq!(scrub(s), s);
            assert!(matches!(scrub(s), std::borrow::Cow::Borrowed(_)), "{s} was copied");
        }
    }
}
