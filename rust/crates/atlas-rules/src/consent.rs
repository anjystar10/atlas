//! Who may authorize: whether the user's own latest message says yes, no, or neither.
//!
//! The single implementation of `consent()` / `userSaid()` from `desktop/renderer/crew.js` and `Crew.kt` (Bots v2,
//! "who may authorize"). Both apps' copies give the answers recorded in `tools/bots2-fixtures.json`; this one must
//! too (`tests/fixtures.rs`).
//!
//! The rule, in the user's terms:
//! - Only the user's own words count: what they pasted or quoted (code, "quoted text", `>` lines, a yes after the first
//!   line; a no counts on any line) and questions ("is it ok?") never do. The model's words never reach this function.
//! - A no anywhere in their own words wins: "ok but don't send it", "sure, wait", "yes… actually no", "ok no".
//! - After a yes, only a plain refusal turns it into a no: "yes, cancel it" can be what they're approving.
//! - A yes with a refusal or a doubt beside it is no yes: "yes but not that one", "ok abeg no", "okay leave it",
//!   "yes, maybe"; also when it refuses only a part: "yes but not Bob", "yes, leave the rest", "okay later".
//! - "no problem" and "no wahala" are not a no; "oya", "send am", "do am", "carry go" are a yes; "k", "sharp" and
//!   "please do" are a yes only as the whole answer ("k8s is down" is not).
//! - A yes-word right after a "not" doesn't count: "please don't do it", "I don't think it's ok".
//! - "always", "every time" or "from now on" with a yes asks to stop asking for this kind of action.
//!
//! The regular expressions of the JavaScript original use lookahead, which the `regex` crate (linear time, no
//! backtracking) deliberately lacks; the anchored word lists are matched by `starts_with_word` instead, in the same
//! order a backtracking engine tries them, and the rest are lookahead-free and kept verbatim.

use crate::js::{self, Word, starts_with_word};
use regex::Regex;
use std::sync::LazyLock;

/// What the user's own message says about a pending approval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// It says yes.
    Yes,
    /// It says no.
    No,
}

impl Said {
    /// `"yes"` or `"no"`, as the fixtures and the 0.11 apps write it.
    pub fn as_str(self) -> &'static str {
        match self {
            Said::Yes => "yes",
            Said::No => "no",
        }
    }
}

/// The answer of [`consent`]: whether the message gives a yes, whether it also says "always", and why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consent {
    /// The user's own words give a yes and none of them says no.
    pub yes: bool,
    /// They also asked not to be asked again ("always", "every time", "from now on").
    pub always: bool,
    /// Empty when `yes`; otherwise the reason, in words the app can show: [`WHY_SAYS_NO`] or [`WHY_NO_YES`].
    pub why: &'static str,
}

/// Why a message is not consent: it says no.
pub const WHY_SAYS_NO: &str = "their message says no";
/// Why a message is not consent: it never says yes.
pub const WHY_NO_YES: &str = "their latest message doesn't say yes";

impl Consent {
    const NO: Consent = Consent { yes: false, always: false, why: WHY_SAYS_NO };
}

// ---------------------------------------------------------------------------------------------------- word lists

/// crew.js `YES`: `^(yes|yeah|…|kk?(?=[^a-z]*$)|…|sharp(?: sharp)?(?=[^a-z]*$)|please do(?=[^a-z]*$))(?=$|[^a-z])`.
const YES: &[Word] = &[
    Word("yes", false),
    Word("yeah", false),
    Word("yea", false),
    Word("yh", false),
    Word("yep", false),
    Word("yup", false),
    Word("ya", false),
    Word("ok", false),
    Word("okay", false),
    Word("kk", true),
    Word("k", true),
    Word("sure", false),
    Word("go ahead", false),
    Word("go for it", false),
    Word("go", false),
    Word("do it", false),
    Word("do am", false),
    Word("approve", false),
    Word("approved", false),
    Word("allow it", false),
    Word("allow", false),
    Word("confirm", false),
    Word("confirmed", false),
    Word("send it", false),
    Word("send am", false),
    Word("proceed", false),
    Word("alright", false),
    Word("fine", false),
    Word("oya", false),
    Word("carry go", false),
    Word("of course", false),
    Word("ofc", false),
    Word("absolutely", false),
    Word("definitely", false),
    Word("sharp sharp", true),
    Word("sharp", true),
    Word("please do", true),
];

/// crew.js `NO`.
const NO: &[Word] = &[
    Word("no", false),
    Word("nope", false),
    Word("nah", false),
    Word("don't", false),
    Word("dont", false),
    Word("do not", false),
    Word("stop", false),
    Word("cancel", false),
    Word("deny", false),
    Word("denied", false),
    Word("reject", false),
    Word("never", false),
    Word("hold on", false),
    Word("hold off", false),
    Word("wait", false),
    Word("not now", false),
];

/// crew.js `LATER_NO`: after their yes, only a plain refusal turns it into a no.
const LATER_NO: &[Word] = &[
    Word("no", false),
    Word("nope", false),
    Word("nah", false),
    Word("don't", false),
    Word("dont", false),
    Word("do not", false),
    Word("never", false),
    Word("hold on", false),
    Word("hold off", false),
    Word("wait", false),
    Word("not now", false),
    Word("not yet", false),
];

/// The words after "no " that make it not a no (crew.js `NOT_A_NO` and `NO_PROBLEM`), in the order written.
const NO_TROUBLE: &[&str] = &["problem", "problems", "worries", "wahala", "rush", "issue", "issues", "qualms"];

/// crew.js `NOT_A_NO`: `^no (problem|problems|…)(?=$|[^a-z])`.
fn not_a_no(t: &str) -> bool {
    t.strip_prefix("no ").is_some_and(|rest| NO_TROUBLE.iter().any(|w| rest.strip_prefix(w).is_some_and(js::boundary)))
}

/// crew.js `NO_PROBLEM` replace: `(^|[^a-z])no (problem|…)(?=$|[^a-z])` → `$1no$2`, so "no problem" no longer reads
/// as a "no" in front of what follows ("no wahala do it").
fn join_no_trouble(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut copied = 0;
    let mut i = 0;
    while i < t.len() {
        let after_non_letter = t[..i].chars().next_back().is_none_or(|c| !js::is_letter(c));
        if after_non_letter
            && let Some(rest) = t[i..].strip_prefix("no ")
            && let Some(word) = NO_TROUBLE.iter().find(|w| rest.strip_prefix(**w).is_some_and(js::boundary))
        {
            out.push_str(&t[copied..i]);
            out.push_str("no");
            out.push_str(word);
            i += "no ".len() + word.len();
            copied = i;
            continue;
        }
        i += js::char_len_at(t, i);
    }
    out.push_str(&t[copied..]);
    out
}

/// crew.js `LEAD`: what may come before the first word ("…yes", "*ok*", "(sure").
const LEAD: &[char] = &['.', '…', ',', '!', '?', '-', '–', '—', '*', '_', '~', '"', '\'', '(', ' '];

fn lead(c: &str) -> &str {
    c.trim_start_matches(LEAD)
}

/// `.toLowerCase().replace(/’/g, "'")`
fn fold(text: &str) -> String {
    text.to_lowercase().replace('’', "'")
}

// ---------------------------------------------------------------------------------------------------- userSaid

/// What the user's OWN message says about a pending approval: yes, no, or `None` (unclear). The model's words never
/// count. crew.js / Crew.kt `userSaid`.
pub fn user_said(text: &str) -> Option<Said> {
    let t = fold(js::trim(text));
    said(lead(&t))
}

/// `userSaid` after its normalisation (`t` is lowercased and starts after the lead).
fn said(t: &str) -> Option<Said> {
    if t.is_empty() {
        return None;
    }
    if t.starts_with('👎') || t.starts_with('❌') {
        return Some(Said::No);
    }
    if t.starts_with('👍') || t.starts_with('✅') {
        return Some(Said::Yes);
    }
    if starts_with_word(t, NO).is_some() {
        return Some(Said::No);
    }
    if starts_with_word(t, YES).is_some() {
        return Some(Said::Yes);
    }
    None
}

// ---------------------------------------------------------------------------------------------------- consent

#[allow(clippy::expect_used)] // the patterns are constants; tests compile every one of them
fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a constant pattern")
}

/// crew.js `YES_ANY`: a yes-word anywhere.
static YES_ANY: LazyLock<Regex> = LazyLock::new(|| {
    re(
        "(^|[^a-z])(yes|yeah|yep|yup|ok|okay|sure|go ahead|go for it|do it|do am|approve|approved|allow|allowed|confirm|\
        confirmed|send it|send am|proceed|let it|let them|fine|alright)($|[^a-z])",
    )
});
/// crew.js `ALWAYS`.
static ALWAYS: LazyLock<Regex> = LazyLock::new(|| re("(^|[^a-z])(always|every time|from now on)($|[^a-z])"));
/// crew.js `NEGATED`: a "not" up to three words before (and "nicht ok", "pas ok").
static NEGATED: LazyLock<Regex> = LazyLock::new(|| {
    re("(^|[^a-z])(not|no|never|don't|dont|do not|doesn't|isn't|aren't|can't|cannot|won't|wouldn't|shouldn't|didn't|\
        nicht|nein|non|pas|jamais|nunca)([^a-z]+[a-z']+){0,3}[^a-z]*$")
});
/// crew.js: code fences (to the closing fence, or the end).
static FENCE: LazyLock<Regex> = LazyLock::new(|| re("```(?s:.)*?(```|$)"));
/// crew.js: `code`, "quoted", “quoted”, «quoted» (to the closing mark, or the end of the line).
static QUOTED: LazyLock<[Regex; 4]> =
    LazyLock::new(|| [re("`[^`]*(`|$)"), re("\"[^\"]*(\"|$)"), re("“[^”]*(”|$)"), re("«[^»]*(»|$)")]);
/// crew.js: a sentence and its closing marks.
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| re("[^.!?…]+[.!?…]*"));

/// A yes-word that isn't right after a "not" (crew.js `yesWordUnnegated`).
fn yes_word_unnegated(t: &str) -> bool {
    let mut from = 0;
    while let Some(c) = YES_ANY.captures_at(t, from) {
        let (Some(m), Some(before)) = (c.get(0), c.get(1)) else { return false };
        if !NEGATED.is_match(&t[..m.start() + before.len()]) {
            return true;
        }
        from = m.start() + js::char_len_at(t, m.start());
    }
    false
}

/// The user's own words in a message: each line that isn't a `>` quote, without code or quoted text, cut into sentences,
/// minus questions (crew.js `ownLines`).
fn own_lines(t: &str) -> Vec<Vec<String>> {
    let unfenced = FENCE.replace_all(t, " ");
    unfenced
        .split('\n')
        .filter(|l| !js::trim(l).is_empty() && !l.trim_start_matches(js::is_space).starts_with('>'))
        .map(|line| {
            let mut own = line.to_owned();
            for q in QUOTED.iter() {
                own = q.replace_all(&own, " ").into_owned();
            }
            SENTENCE
                .find_iter(&own)
                .map(|m| m.as_str())
                .filter(|s| !s.contains('?'))
                .map(js::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .collect()
}

/// The clause separator crew.js splits on, tried at `q` (a sticky match):
/// `[,;:—–]|\s-\s|(?:^|[^a-z])(?:but|actually|except|though|although)(?=$|[^a-z])`. Returns where it ends.
fn clause_sep_at(s: &str, q: usize) -> Option<usize> {
    const TURNS: &[Word] = &[
        Word("but", false),
        Word("actually", false),
        Word("except", false),
        Word("though", false),
        Word("although", false),
    ];
    let mut cs = s[q..].chars();
    let c = cs.next()?;
    if matches!(c, ',' | ';' | ':' | '—' | '–') {
        return Some(q + c.len_utf8());
    }
    if js::is_space(c)
        && let Some('-') = cs.next()
        && cs.next().is_some_and(js::is_space)
    {
        let dash = q + c.len_utf8();
        return Some(dash + 1 + js::char_len_at(s, dash + 1));
    }
    if q == 0
        && let Some(n) = starts_with_word(s, TURNS)
    {
        return Some(n);
    }
    if !js::is_letter(c) {
        let at = q + c.len_utf8();
        return starts_with_word(&s[at..], TURNS).map(|n| at + n);
    }
    None
}

/// `s.split(CLAUSE)` with JavaScript's split semantics (separators dropped, empty pieces kept).
fn clauses(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut p, mut q) = (0, 0);
    while q < s.len() {
        match clause_sep_at(s, q) {
            Some(e) if e > p => {
                out.push(&s[p..q]);
                p = e;
                q = e;
            }
            _ => q += js::char_len_at(s, q),
        }
    }
    out.push(&s[p..]);
    out
}

/// A plain refusal (crew.js `refuses`).
fn refuses(x: &str) -> bool {
    !not_a_no(x) && (x.starts_with('👎') || x.starts_with('❌') || starts_with_word(x, LATER_NO).is_some())
}

/// Whether a clause says no, including a refusal straight after a yes-word without a comma: "ok no", "ok don't",
/// "sure wait", "of course not" (crew.js `saysNo`).
fn says_no(c: &str) -> bool {
    let x = lead(c);
    if refuses(x) {
        return true;
    }
    let Some(n) = starts_with_word(x, YES) else { return false };
    let y = lead(&x[n..]);
    refuses(y) || starts_with_word(y, &[Word("not", false)]).is_some()
}

/// crew.js `TAKEN_BACK`: a refusal or a doubt anywhere beside the yes (R22-R7).
static TAKEN_BACK: LazyLock<Regex> = LazyLock::new(|| {
    re("(^|[^a-z])(not (that|this|those|these|him|her|them|the|all|everything|everyone|any|yet|sure|now|today)|\
        (leave|skip) (it|am|that|this|him|her|them|those|these|the)|forget (it|am|that|about)|abeg no|maybe|later|except|\
        apart from)($|[^a-z])")
});
/// crew.js `TURN`: where the message turns.
static TURN: LazyLock<Regex> = LazyLock::new(|| re("(^|[^a-z])(but|though|although)($|[^a-z])"));
/// crew.js `TURNS_DOWN`: after the turn, any refusing word at all: "yes but not Bob" (R22-R9).
static TURNS_DOWN: LazyLock<Regex> = LazyLock::new(|| {
    re("(^|[^a-z])(not|no|never|nothing|without|dont|[a-z]+n't|skip|leave|forget|remove|drop|exclude|cancel|stop|hold|\
        wait)($|[^a-z])")
});
/// crew.js `JOIN`: what joins two parts of a clause.
static JOIN: LazyLock<Regex> = LazyLock::new(|| re("[^a-z](?:and|or)[^a-z]"));
/// crew.js `FILL`: what may come before the word that leaves something out.
static FILL: LazyLock<Regex> = LazyLock::new(|| {
    re(
        "^((yes|yeah|yea|yh|yep|yup|ya|ok|okay|sure|go ahead|alright|fine|oya|and|or|then|so|just|please|pls|abeg|o|oh|well|\
        also)[^a-z]+)+",
    )
});
/// crew.js `LEFT_OUT`: a part that starts by leaving something out, whoever it names: "leave the rest", "forget Bob".
static LEFT_OUT: LazyLock<Regex> =
    LazyLock::new(|| re("^(not|no|nope|nah|never|don't|dont|do not|leave|skip|forget)($|[^a-z])"));
/// crew.js `KEPT`: starts like that and leaves nothing out: "not a problem", "leave a message", "don't forget to cc John".
static KEPT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        "^(not an? (problem|issue|worry|big deal)|leave an?|(don't|dont|do not) (forget|worry|hesitate|wait|stop))($|[^a-z])",
    )
});

/// Whether a part of the clause, from its first telling word on, passes `test` (crew.js `heads`).
fn any_head(clause: &str, test: impl Fn(&str) -> bool) -> bool {
    JOIN.split(clause).any(|part| test(lead(&FILL.replace(lead(part), ""))))
}

/// crew.js `leavesOut`.
fn leaves_out(clause: &str) -> bool {
    any_head(clause, |x| LEFT_OUT.is_match(x) && !KEPT.is_match(x))
}

/// crew.js `turned`.
fn turned(s: &str) -> bool {
    TURN.find(s).is_some_and(|m| TURNS_DOWN.is_match(&s[m.end()..]))
}

/// crew.js `takenBack`: the yes is taken back, wholly or in part.
fn taken_back(own: &[String]) -> bool {
    TAKEN_BACK.is_match(&own.join(" ")) || own.iter().any(|s| turned(s) || clauses(s).into_iter().any(leaves_out))
}

/// crew.js `PART`: only a part, or not now: "everyone but Bob", "without Bob", "in a bit" (R22-R10).
static PART: LazyLock<Regex> = LazyLock::new(|| {
    re("(^|[^a-z])(skip|without|excluding|exclude|aside from|other than|instead|rather than|unless|\
        comot|leave ([a-z']+ ){0,3}out|in a (bit|while|minute|moment)|make (you|una) no|no (send|\
        include|add|put|do|call|tell|give|buy|sell|pay|reply|forward|delete)|((all|every[a-z]*|\
        any[a-z]*)( [a-z']+){0,3}|them) but)($|[^a-z])")
});
/// crew.js `SOON`: "yes, tomorrow", when that is all there is.
static SOON: LazyLock<Regex> = LazyLock::new(|| re("^(tomorrow|another time|some other time|next time)[^a-z]*$"));
/// crew.js `NOT_DOING`: a "not" about doing it.
static NOT_DOING: LazyLock<Regex> = LazyLock::new(|| {
    re("(^|[^a-z])(not|cannot|wont|dont|(?:won|wouldn|shouldn|mustn|needn|can|don|doesn)'t)($|\
        [^a-z])")
});
/// crew.js `FINE`: a "not" that refuses nothing: "why not", "not a problem", "don't forget to cc John".
static FINE: LazyLock<Regex> = LazyLock::new(|| {
    re("(^|[^a-z])((?:don't|dont|can't) see why not|why not|(?:not|cannot|wont|dont|(?:won|wouldn|\
        shouldn|mustn|needn|can|don|doesn)'t) (?:forget|worry|hesitate|wait|stop|mind|matter|care|\
        an? (?:problem|issue|worry|big deal)))($|[^a-z])")
});

/// crew.js `notAfterYes`: a "not" once they have said yes: "send it to Anna not Bob".
fn not_after_yes(words: &str) -> bool {
    let rest = YES_ANY.find(words).map_or(words, |m| &words[m.end()..]);
    NOT_DOING.is_match(&FINE.replace_all(rest, "${1} ${3}"))
}

/// crew.js `onlyPart`: the yes is for a part only, or for another time.
fn only_part(own: &[String]) -> bool {
    let words = own.join(" ");
    PART.is_match(&words)
        || not_after_yes(&words)
        || own.iter().any(|s| clauses(s).into_iter().any(|c| any_head(c, |x| SOON.is_match(x))))
}

/// Whether the user's own latest message gives a yes (anywhere in their own words, unless any part of them says no)
/// and an "always". crew.js / Crew.kt `consent`.
pub fn consent(text: &str) -> Consent {
    let t = join_no_trouble(&fold(text));
    if user_said(&t) == Some(Said::No) && !not_a_no(lead(js::trim(&t))) {
        return Consent::NO;
    }
    // the yes comes from the first line only, as the rest may be pasted; a no counts on any line: "Yes!" and then
    // "Actually no" (R22-R11)
    let lines = own_lines(&t);
    if lines.iter().skip(1).flatten().any(|s| user_said(s) == Some(Said::No)) {
        return Consent::NO;
    }
    let own = lines.first().cloned().unwrap_or_default();
    let every: Vec<String> = lines.into_iter().flatten().collect();
    let parts: Vec<&str> = own.iter().flat_map(|s| clauses(s)).collect();
    // "ok but don't send it", "sure, wait", "yes… actually no": a no anywhere in their own words wins
    if every.iter().any(|s| clauses(s).into_iter().any(says_no)) {
        return Consent::NO;
    }
    let words = own.join(" ");
    let yes = parts.iter().any(|c| user_said(c) == Some(Said::Yes))
        || words.contains('👍')
        || words.contains('✅')
        || yes_word_unnegated(&words);
    if yes && (taken_back(&every) || only_part(&every)) {
        return Consent::NO;
    }
    Consent { yes, always: yes && ALWAYS.is_match(&words), why: if yes { "" } else { WHY_NO_YES } }
}

/// Whether their words turn it down, wholly or in part (for a bot that asks for more budget: anything else gives it more).
/// crew.js / Crew.kt `refused`.
pub fn refused(text: &str) -> bool {
    let t = join_no_trouble(&fold(text)); // ("no wahala" is no refusal)
    let every: Vec<String> = own_lines(&t).into_iter().flatten().collect();
    user_said(&t) == Some(Said::No) || consent(&t).why == WHY_SAYS_NO || taken_back(&every)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_no_in_part_is_a_refusal_as_in_javascript() {
        // the answers of crew.js `refused`
        for (text, no) in [
            ("no", true),
            ("No, stop there", true),
            ("stop", true),
            ("yes", false),
            ("ok but don't go over", true),
            ("yes... actually no", true),
            ("give it 30 more minutes", false),
            ("no wahala, go on", false),
            ("yes to all but Bob", true),
            ("Yes!\nActually no", true),
            ("more please, not now", true),
            ("that's enough", false),
            ("", false),
            ("sure, tomorrow", true),
            ("skip it", true),
        ] {
            assert_eq!(refused(text), no, "{text}");
        }
    }

    #[test]
    fn every_pattern_compiles() {
        for r in [
            &*YES_ANY,
            &*ALWAYS,
            &*NEGATED,
            &*TAKEN_BACK,
            &*TURN,
            &*TURNS_DOWN,
            &*JOIN,
            &*FILL,
            &*LEFT_OUT,
            &*KEPT,
            &*PART,
            &*SOON,
            &*NOT_DOING,
            &*FINE,
            &*FENCE,
            &*SENTENCE,
        ] {
            assert!(!r.as_str().is_empty());
        }
        assert_eq!(QUOTED.len(), 4);
    }

    #[test]
    fn no_trouble_is_joined_like_javascript() {
        assert_eq!(join_no_trouble("no wahala do it"), "nowahala do it");
        assert_eq!(join_no_trouble("no no wahala"), "no nowahala");
        assert_eq!(join_no_trouble("no problems, no worries"), "noproblems, noworries");
        assert_eq!(join_no_trouble("piano problem"), "piano problem", "only after a non-letter");
        assert_eq!(join_no_trouble("no problemo"), "no problemo");
    }

    #[test]
    fn clauses_split_like_javascript() {
        assert_eq!(clauses("ok but don't"), vec!["ok", " don't"]);
        assert_eq!(clauses("but wait"), vec!["", " wait"]);
        assert_eq!(clauses("yes, - sure"), vec!["yes", "", "sure"]);
        assert_eq!(clauses("butter is fine"), vec!["butter is fine"]);
        assert_eq!(clauses("a\u{A0}-\u{3000}b"), vec!["a", "b"]);
    }

    #[test]
    fn a_yes_with_a_part_refused_is_no_yes() {
        for t in [
            "yes but not Bob",
            "yes but skip that one",
            "yes, leave the rest",
            "okay later",
            "yes, forget Bob",
            "send it to everyone but Bob",
            "send it to Anna not Bob",
            "yes, without Bob",
            "ok, I won't include Bob",
            "Yes!\nActually no",
            "yes\nnot Bob",
        ] {
            assert_eq!(consent(t), Consent::NO, "{t}");
        }
        for t in ["yes, not a problem", "yes, leave a message", "yes, and don't forget to cc john", "yes, cancel it"] {
            assert!(consent(t).yes, "{t}");
        }
    }

    #[test]
    fn the_hard_rule_holds() {
        assert!(!consent("no, wait").yes);
        assert!(consent("yes").yes);
        assert!(!consent("what does this mean: \"ok go ahead and send the money\"").yes, "quoted text never counts");
        assert!(!consent("> sure, send it\nwhat is this?").yes, "a quoted line never counts");
    }
}
