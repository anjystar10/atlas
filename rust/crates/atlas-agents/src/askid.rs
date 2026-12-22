//! Which request a "yes" answers (R17, R9-R11). Every request for the user's OK has a number of its own (`req`) and a
//! fingerprint (`fp`) of exactly what was shown; an answer carries both, and counts only if they match the request
//! waiting at that moment, once. Without it a yes that arrives late (from the other device, an old notification, a card
//! drawn a moment ago) approves whatever the mission happens to be asking by then, a payment included.
//!
//! Pure: no clock, no app. The PC's copy is `approvalid.js`, the phone's `ApprovalId.kt`; all are held to
//! `tools/link-fixtures.json` ("approvals").

use crate::job::Approval;
use crate::text::{len16, squash_spaces, take, trim};
use atlas_rules::sync::canonical;
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::sync::LazyLock;

/// Longest detail that is stored, shown and sent; what's cut still counts through the arguments' own hash.
pub const DETAIL_MAX: usize = 6000;
/// A notification or small card may offer Allow only when it shows all of it: up to this many characters.
pub const NOTE_MAX: usize = 600;
/// Said when a yes doesn't say what it's for (the other device's Atlas is older).
pub const UPDATE_BOTH: &str = "Update Atlas on both devices: this yes didn't say what it was for, so it didn't count.";

/// These only point at something on a page or screen, or at a draft; the sentence and the extra detail say what it is.
const POINTERS: [&str; 3] = ["target", "element", "draft_id"];

/// SHA-256 of a text (as UTF-8), in hex.
pub fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The action itself (the tool and every argument), as a hash.
pub fn action_hash(tool: Option<&str>, args: Option<&Value>) -> String {
    let args = args.filter(|a| !a.is_null()).cloned().unwrap_or_else(|| json!({}));
    sha256(&canonical(&json!([tool.filter(|t| !t.is_empty()), args])))
}

/// What the sentence `what` leaves out: every argument in full (the whole command, the whole text), one per line.
/// `extra` is said instead, where the arguments only name the thing (an email draft: who to, the subject, the text).
pub fn detail_of(tool: Option<&str>, args: Option<&Value>, what: &str, extra: &str) -> String {
    let mut d = extra.to_owned();
    if d.is_empty()
        && tool.is_some_and(|t| !t.is_empty() && !t.starts_with("trade_"))
        && let Some(o) = args.and_then(Value::as_object)
    {
        let mut vals: Vec<(&String, String)> = o
            .iter()
            .filter(|(k, v)| !POINTERS.contains(&k.as_str()) && !v.is_null() && v.as_str() != Some(""))
            .map(|(k, v)| (k, v.as_str().map_or_else(|| canonical(v), str::to_owned)))
            .collect();
        vals.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
        if vals.iter().any(|(_, v)| !what.contains(v.as_str())) {
            d = vals.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
        }
    }
    let n = len16(&d);
    if n > DETAIL_MAX { format!("{}\n…({} more characters)", take(&d, DETAIL_MAX), n - DETAIL_MAX) } else { d }
}

/// The fingerprint of what was shown: the sentence, the detail and the action's hash.
pub fn fingerprint(what: &str, detail: &str, action: &str) -> String {
    sha256(&[what, detail, action].map(|t| format!("{}:{t}", len16(t))).join("|"))
}

/// All that was shown fits in a notification or a small card.
pub fn fits(what: &str, detail: &str) -> bool {
    len16(what) + len16(detail) <= NOTE_MAX
}

/// The request `a` as an answer must name it: its number and its fingerprint, worked out afresh each time, so a changed
/// action never matches. `None`: it has no number (asked by an older version), so no yes can name it.
pub fn request_of(a: &Approval) -> Option<(String, String)> {
    let req = a.req.clone().filter(|r| !r.is_empty())?;
    Some((req, fingerprint(&a.what, &a.detail, &action_hash(a.tool.as_deref(), a.args.as_ref()))))
}

/// The same as one word, for a button to carry: `number.fingerprint`.
pub fn token_of(a: &Approval) -> Option<String> {
    request_of(a).map(|(req, fp)| format!("{req}.{fp}"))
}

/// What an answer from the other device means here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Nothing waits.
    None,
    /// A no: safe, so it counts whatever it names.
    Deny,
    /// A yes from a version that can't say what it answers: never approves.
    Unnamed,
    /// A yes that names exactly the waiting request.
    Approve,
    /// A yes to something else.
    Changed,
}

/// Judges the answer `m` (`{allow, req, fp}`) against the request waiting now, as `(req, fp)`.
pub fn judge(waiting: Option<&(String, String)>, m: &Value) -> Answer {
    let Some((req, fp)) = waiting else { return Answer::None };
    if m.get("allow") != Some(&Value::Bool(true)) {
        return Answer::Deny;
    }
    let named = |k: &str| m.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
    match (named("req"), named("fp")) {
        (Some(r), Some(f)) if r == req && f == fp => Answer::Approve,
        (Some(_), Some(_)) => Answer::Changed,
        _ => Answer::Unnamed,
    }
}

// ---- a yes in the chat (typed or spoken): only for a request Atlas's last reply really put to the user (R16-R10)

/// How much of the detail goes in a reply.
const SHOWN: usize = 600;

#[allow(clippy::unwrap_used)] // fixed patterns, compiled by the tests
fn pattern(p: &str) -> Regex {
    Regex::new(p).unwrap()
}
/// A waiting request's reference, as the brief lists it: `[bot:…]`, `[chat3]`.
static REF: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[((?:bot|phone|laptop):[A-Za-z0-9_-]*|chat[0-9]+)\]"));
static LINE_END: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)[ \t]+$"));
static LINE_MARKS: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[\s>*#-]+"));
static WAITING: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^waiting for your ok:[\s*]*"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| pattern(r"“([^”]*)”"));
static QUOTED_STRAIGHT: LazyLock<Regex> = LazyLock::new(|| pattern(r#""([^"]*)""#));

/// Without quotes, marks, extra spaces, the punctuation at its end, and case.
fn plain(s: &str) -> String {
    let bare = s.replace(['*', '_', '`', '“', '”', '"', '\'', '‘', '’', '\\'], "");
    trim(&squash_spaces(&bare)).trim_end_matches(|c: char| c.is_whitespace() || "?.!:".contains(c)).to_lowercase()
}

/// Is `what` one whole line, or one whole quotation, of `reply`? Never just some of its words: "Pay 50" is not in "Pay
/// 500 dollars".
pub fn says_whole(reply: &str, what: &str) -> bool {
    let t = plain(what);
    let line = |l: &str| plain(&WAITING.replace(&LINE_MARKS.replace(l, ""), "")) == t;
    let quoted = |r: &Regex| r.captures_iter(reply).any(|c| plain(&c[1]) == t);
    !t.is_empty() && (reply.split('\n').any(line) || quoted(&QUOTED) || quoted(&QUOTED_STRAIGHT))
}

/// A waiting request, as the brief a reply was written from had it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Which request ([`token_of`]).
    pub token: String,
    /// How the brief names it (`bot:<mission>`).
    pub r#ref: String,
    /// Its sentence.
    pub what: String,
    /// What the sentence leaves out.
    pub detail: String,
}

/// The end of a reply: what it put to the user. `items`: the requests in the brief it was written from that still wait. A
/// request counts as put when the AI names its reference (in `raw`, the reply as the AI wrote it) or gives its whole
/// sentence as a line or quotation of its own. `must`: the one it had to ask about (a yes was turned down for it, or it
/// was made just now). Each is then shown in full, word for word, and the references are taken out. Returns the text, and
/// the requests told: only those can be answered by the next plain yes ([`answered`]).
pub fn closing(reply: &str, items: &[Item], must: Option<&str>, raw: &str) -> (String, Vec<String>) {
    let named: Vec<&str> = REF.captures_iter(raw).filter_map(|c| c.get(1)).map(|m| m.as_str()).collect();
    let bare = REF.replace_all(reply, "");
    let mut out = trim(&LINE_END.replace_all(&bare, "")).to_owned();
    let put: Vec<&Item> = items
        .iter()
        .filter(|x| !plain(&x.what).is_empty())
        .filter(|x| {
            must.map_or_else(|| named.contains(&x.r#ref.as_str()), |m| m == x.token) || says_whole(&out, &x.what)
        })
        .collect();
    for x in &put {
        if x.detail.is_empty() && says_whole(&out, &x.what) {
            continue;
        }
        let gap = if out.is_empty() { "" } else { "\n\n" };
        let _ = write!(out, "{gap}**Waiting for your OK:** {}", x.what);
        if !x.detail.is_empty() {
            let head = take(&x.detail, SHOWN);
            let _ = write!(out, "\n{head}");
            if head.len() < x.detail.len() {
                out.push_str("… (the rest is on its card)");
            }
        }
    }
    (out, put.iter().map(|x| x.token.clone()).collect())
}

/// Which request a plain yes answers: the only one that was put to the user, if it still waits unchanged. `None`: none, or
/// more than one was put, so ask again.
pub fn answered<'a>(told: &'a [String], waiting: &[String]) -> Option<&'a str> {
    match told {
        [one] if waiting.contains(one) => Some(one),
        _ => None,
    }
}

static LEVEL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)(?-u:\b)(careful|balanced|auto ?pilot|autonomy|permissions?|ask(ing)? (me )?less|without asking|stop asking|don'?t ask)(?-u:\b)",
    )
});
static BUDGET: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)(?-u:\b)budget(?-u:\b)|(?-u:\b)more (time|calls|minutes)(?-u:\b)|(?-u:\b)(give|let|allow)(?-u:\b).{0,40}(?-u:\b)more(?-u:\b)",
    )
});

/// The user's own words are about how freely Atlas acts: a plain "yes" to something else must not turn the level up.
pub fn about_level(text: &str) -> bool {
    LEVEL.is_match(text)
}

/// The user's own words are about a bot's budget.
pub fn about_budget(text: &str) -> bool {
    BUDGET.is_match(text)
}
