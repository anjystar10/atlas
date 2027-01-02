//! # Whose yes it is, and to what
//!
//! The one source for the phone and the PC (0.12.7, board items R31, R32, R34, R35; `docs/rewrite/v127.md`, "What the Rust core
//! has to mirror"). The apps only gather the facts: what a hand did, what stood on the screen, what the voice said. Here it is
//! decided. Neither app keeps a copy of these rules: **when Rust can't answer, the answer is no** (he can still tap Allow).
//!
//! 1. A yes needs both: his hand (or a surely heard voice), and a request that reached him ([`judge`], [`put`]).
//! 2. Reached: seen strip by strip from where the question begins, or said to its end with no code or address in it
//!    ([`seen`], [`reached`]). Kept per message, and started over when its size changes.
//! 3. Only the newest finished reply can be answered, and only when it asked exactly one thing ([`put`], [`answers`]).
//! 4. A spoken yes answers what had reached him when his first sound came in ([`heard`]).
//! 5. Words added while Atlas worked keep their own hand and trust. Sent by themselves as one: all must be his, the worst trust
//!    counts, and they answer only what all could ([`join`]). Taken along by his own message: never a yes, and words that
//!    weren't his stop answers to bots ([`may_pass_on`]).
//!    What a reply asks is shown in full, word for word; when it can't be, a yes to it doesn't count ([`closing`], V127-R4).
//! 6. Refused because it hadn't reached him: [`Put::missed`] says so, and the app asks about that one alone, in full.

use crate::js::{self, js_re};
use crate::sync::canonical;
use crate::{Said, consent, user_said};
use serde_json::Value;
use std::fmt::Write as _;

/// How sure it is that the words are his, from the most trusted to the least (`HearSure.Trust`, `hearsure.js`).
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

/// Are the words sure enough to act on as a request of his own, beyond a plain yes: typed, or heard with a good score?
pub fn sure(trust: Trust) -> bool {
    matches!(trust, Trust::Typed | Trust::Sure)
}

js_re!(
    YES_WORDS,
    r"\b(yes|yeah|yep|yup|go ahead|approved?|confirm(?:ed)?|allow it|do it|send it|proceed|do am|send am|carry go|oya)\b",
    "g"
);
js_re!(
    POLITE,
    r"\b(atlas|please|okay|ok|sure|now|thanks|thank you|of course|definitely|absolutely|alright|sir|abeg|oh?)\b",
    "g"
);
js_re!(GAPS, r"[.,!…\s]+", "g");

/// The whole message is a short plain yes and nothing else: in a longer sentence one wrong word ("now" for "not") turns it round.
pub fn plain_yes(text: &str) -> bool {
    let t = js::replace_all(&GAPS, &js::lower(text).replace('’', "'"), " ");
    js::test(&YES_WORDS, &t)
        && js::trim(&js::replace_all(&POLITE, &js::replace_all(&YES_WORDS, &t, " "), " ")).is_empty()
}

/// Why a message is no yes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// Its words don't say yes, or also say no.
    Words,
    /// It can't be shown that his own hand wrote it. (The app says what he can do on that device.)
    Hand,
    /// It says yes, but wasn't heard surely enough.
    Unsure,
}

impl No {
    /// Its name for the apps.
    pub fn as_str(self) -> &'static str {
        match self {
            No::Words => "words",
            No::Hand => "hand",
            No::Unsure => "unsure",
        }
    }
}

/// What [`judge`] made of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Judged {
    /// Why it isn't a yes; `None`: it is one.
    pub no: Option<No>,
    /// He also asked not to be asked again, and that was sure enough too.
    pub always: bool,
    /// Why not, in words for the brain; empty for a yes, and where the app has words of its own ([`No::Hand`]).
    pub why: &'static str,
}

const UNSURE: &str = "their message was spoken and the speech engine wasn't sure it heard it right";
const NO_SCORE: &str =
    "their message was spoken through a speech engine that can't say how sure it is, so only a short, plain yes counts";

/// May his latest message give a yes? `hand`: said aloud, or typed by his own hand; nobody knows is no.
pub fn judge(text: &str, hand: bool, trust: Trust) -> Judged {
    let c = consent(text);
    let no = |no: No, why: &'static str| Judged { no: Some(no), always: false, why };
    if !c.yes {
        return no(No::Words, c.why);
    }
    if !hand && text.is_empty() {
        return no(No::Hand, "");
    }
    match trust {
        Trust::Typed | Trust::Sure => Judged { no: None, always: c.always, why: "" },
        // a short plain yes, but never "always": that has to be tapped, typed, or heard surely
        Trust::None if plain_yes(text) => Judged { no: None, always: false, why: "" },
        Trust::None => no(No::Unsure, NO_SCORE),
        Trust::Unsure => no(No::Unsure, UNSURE),
    }
}

/// What a yes given now could answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Put {
    /// The requests, by their tokens.
    pub can: Vec<String>,
    /// The last reply did ask something, but not all of it reached him: the app says so, and asks again.
    pub missed: bool,
}

/// What Atlas's last finished reply put to him. `told`: what it asked. `newest`: nothing stands below it. `reached`: all of it was
/// in front of him, or was said to its end.
pub fn put(told: &[String], newest: bool, reached: bool) -> Put {
    let missed = newest && !reached && !told.is_empty();
    Put { can: if newest && reached { told.to_vec() } else { Vec::new() }, missed }
}

/// What a message that just came in can answer. `only`: a button that showed one request, or something settled earlier. `listened`:
/// what had reached him when his first sound came in, if the microphone was open. `now`: what has reached him now.
pub fn heard(only: Option<Vec<String>>, spoken: bool, listened: Option<Put>, now: Put) -> Put {
    match (only, listened) {
        (Some(can), _) => Put { can, missed: false },
        (None, Some(then)) if spoken => then,
        _ => now,
    }
}

js_re!(REF, r"\[((?:bot|phone|laptop):[\w-]*|chat\d+)\]", "g");
js_re!(LINE_END, r"[ \t]+$", "gm");
js_re!(LINE_MARKS, r"^[\s>*#-]+");
js_re!(WAITING, r"^waiting for your ok:[\s*]*", "i");
js_re!(QUOTED, r"“([^”]*)”", "g");
js_re!(QUOTED_STRAIGHT, r#""([^"]*)""#, "g");
js_re!(MARKS, r#"[*_`“”"'‘’\\]"#, "g");
js_re!(SPACES, r"\s+", "g");
js_re!(ENDING, r"[\s?.!:]+$");
js_re!(CUT, r"\n…\(\d+ more characters\)$");

/// Without quotes, marks, extra spaces, the punctuation at its end, and case.
fn plain(s: &str) -> String {
    let t = js::replace_all(&SPACES, &js::replace_all(&MARKS, s, ""), " ");
    js::lower(&js::replace(&ENDING, js::trim(&t), false, ""))
}

/// Is `what` one whole line, or one whole quotation, of `reply`? Never just some of its words: "Pay 50" is not in "Pay 500
/// dollars".
pub fn says_whole(reply: &str, what: &str) -> bool {
    let t = plain(what);
    let line = |l: &str| plain(&js::replace(&WAITING, &js::replace(&LINE_MARKS, l, false, ""), false, "")) == t;
    let quoted =
        |r: &js::Re| js::exec_all(r, reply).iter().any(|g| g.get(1).copied().flatten().is_some_and(|q| plain(q) == t));
    !t.is_empty() && (reply.split('\n').any(line) || quoted(&QUOTED) || quoted(&QUOTED_STRAIGHT))
}

/// A waiting request, as the brief a reply was written from had it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Which request.
    pub token: String,
    /// How the brief names it: `bot:<mission>`, `phone:…`, `laptop:…`, or `chat<n>`, which has no card of its own.
    pub r#ref: String,
    /// Its sentence.
    pub what: String,
    /// What the sentence leaves out, in full: the whole email, every argument.
    pub detail: String,
}

/// The most of a request that is written into the chat (UTF-16 units): far longer than any email he would read there.
pub const ALL: usize = 20_000;

impl Item {
    /// All of it is there to be shown: it isn't too long, and wasn't cut before it came here (`DETAIL_MAX` in `askid.rs`).
    fn whole(&self) -> bool {
        js::len(&self.detail) < usize::MAX || js::test(&CUT, &self.detail) || self.detail.ends_with(NOT_READ)
    }
}

/// A request as it stands at the end of a reply, piece by piece, so that the app can draw it exactly as written (ONE-S5): in a detail a
/// star is a star, and a link is its whole address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// Its sentence.
    pub what: String,
    /// All that the sentence leaves out.
    pub detail: String,
    /// Said below it when it isn't whole; empty otherwise.
    pub note: String,
}

/// The end of a reply, as [`closing`] made it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Closing {
    /// The whole reply, with what it asks. This is what is saved, and read aloud.
    pub text: String,
    /// The requests told: only those can be answered by the next plain yes ([`answers`]).
    pub told: Vec<String>,
    /// Where in `text` what it asks begins (UTF-16 units): all from there on has to reach him. `None`: it asks nothing (ONE-S1).
    pub asks: Option<usize>,
    /// Where in `text` the requests the app added begin; from there on [`Self::shown`] is drawn instead. `None`: it added none.
    pub written: Option<usize>,
    /// Those requests, in order.
    pub shown: Vec<Shown>,
}

/// The end of a reply: what it put to him. `items`: the requests in the brief it was written from that still wait. A request counts
/// as put when the AI names its reference (in `raw`, the reply as the AI wrote it) or gives its whole sentence as a line or quotation
/// of its own. `must`: the one it had to ask about (a yes was turned down for it, or it was made just now). Each is then shown in
/// full, word for word, and the references are taken out. **If any of them couldn't be shown whole, none is told:** the text says so,
/// and where it can be allowed.
pub fn closing(reply: &str, items: &[Item], must: Option<&str>, raw: &str) -> Closing {
    let named: Vec<&str> = js::exec_all(&REF, raw).into_iter().filter_map(|g| g.get(1).copied().flatten()).collect();
    let mut text = js::trim(&js::replace_all(&LINE_END, &js::replace_all(&REF, reply, ""), "")).to_owned();
    let put: Vec<&Item> = items
        .iter()
        .filter(|x| !plain(&x.what).is_empty())
        .filter(|x| {
            must.map_or_else(|| named.contains(&x.r#ref.as_str()), |m| m == x.token) || says_whole(&text, &x.what)
        })
        .collect();
    // (what the AI itself wrote: another request's own words, added below, are nobody's question)
    let own = text.clone();
    let mut out = Closing::default();
    for x in &put {
        if x.detail.is_empty() && says_whole(&own, &x.what) {
            // the AI's own words ask it, somewhere in the reply: then all of the reply has to reach him
            out.asks = Some(0);
            continue;
        }
        let gap = if text.is_empty() { "" } else { "\n\n" };
        text.push_str(gap);
        // the first one the app added, never a later place: a request can hold these very words itself
        let at = js::len(&text);
        out.written.get_or_insert(at);
        out.asks = Some(at);
        let _ = write!(text, "{WAITING_FOR} {}", x.what);
        if !x.detail.is_empty() {
            let _ = write!(text, "\n{}", js::take(&x.detail, 600));
        }
        let note = match (x.whole(), x.r#ref.starts_with("chat")) {
            (true, _) => String::new(),
            (false, true) => format!("{NOT_ALL} {NO_CARD}"),
            (false, false) => format!("{NOT_ALL} {ON_ITS_CARD}"),
        };
        if !note.is_empty() {
            let _ = write!(text, "\n\n**{NOT_ALL}** {}", &note[NOT_ALL.len() + 1..]);
        }
        out.shown.push(Shown { what: x.what.clone(), detail: js::take(&x.detail, 600).to_owned(), note });
    }
    if put.iter().all(|x| x.whole()) {
        out.told = put.iter().map(|x| x.token.clone()).collect();
    }
    out.text = text;
    out
}
const WAITING_FOR: &str = "**Waiting for your OK:**";
const NOT_ALL: &str = "This isn't all of it, so a yes here doesn't count.";
const ON_ITS_CARD: &str = "Look at it on its card, and allow it there.";
const NO_CARD: &str = "It can't be allowed from the chat.";

/// These only point at something on a page or screen, or at a draft; the sentence and `extra` say what it is.
const POINTERS: [&str; 3] = ["target", "element", "draft_id"];

/// What the sentence `what` leaves out of an action: every argument in full, one per line, if any of them isn't whole in it. `extra` is said
/// instead, where the arguments only name the thing: an email draft's text, what stands in a form. `most` (UTF-16 units): what is cut still
/// counts through the arguments' own hash, and [`closing`] says that it isn't all there.
pub fn detail_of(tool: &str, args: &Value, what: &str, extra: &str, most: usize) -> String {
    let mut d = extra.to_owned();
    if d.is_empty()
        && !tool.is_empty()
        && !tool.starts_with("trade_")
        && let Some(o) = args.as_object()
    {
        let mut all: Vec<(&String, String)> = o
            .iter()
            .filter(|(k, v)| !POINTERS.contains(&k.as_str()) && !v.is_null() && v.as_str() != Some(""))
            .map(|(k, v)| (k, v.as_str().map_or_else(|| canonical(v), str::to_owned)))
            .collect();
        all.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
        if all.iter().any(|(_, v)| !what.contains(v.as_str())) {
            d = all.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
        }
    }
    let n = js::len(&d);
    if n > most { format!("{}\n…({} more characters)", js::take(&d, most), n - most) } else { d }
}

/// Something he or Atlas has written on a web page, as [`form_script`] reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    /// What the page calls it.
    pub label: String,
    /// Its `type`: `password`, `email`, ...
    pub kind: String,
    /// What the page says it holds: its `autocomplete` and its name (`cc-number`, `one-time-code`, ...).
    pub hint: String,
    /// What stands in it.
    pub value: String,
    /// The one this action writes in.
    pub target: bool,
}

/// Reads what a page would send: everything filled in in the form of the element `id` (`None`: of where the keyboard is), or on the whole
/// page when it stands in no form. Both apps run it in their own browser; it gives back `{"fields": [...]}` as text.
pub fn form_script(id: Option<&str>) -> String {
    FORM_SCRIPT.replace("$ID", &Value::from(id).to_string())
}
const FORM_SCRIPT: &str = r#"(function(id){
 function tidy(s){ return String(s||'').replace(/\s+/g,' ').trim().slice(0,80); }
 function attr(x,n){ return (x.getAttribute&&x.getAttribute(n))||''; }
 var e=id==null?document.activeElement:document.querySelector('[data-atlas-id="'+id+'"]'); if(!e) return JSON.stringify({fields:null});
 var f=e.form||(e.closest&&e.closest('form')), box='[contenteditable=""],[contenteditable=true],[contenteditable=plaintext-only]', out=[];
 var all=[].slice.call(f?f.elements:document.querySelectorAll('input,textarea,select')).concat([].slice.call((f||document).querySelectorAll(box)));
 for(var i=0;i<all.length;i++){ var x=all[i], tag=x.tagName, type=tag=='INPUT'?(x.type||'').toLowerCase():'', v='';
  if(tag=='BUTTON'||tag=='FIELDSET'||tag=='OUTPUT'||tag=='OBJECT'||/^(hidden|submit|button|image|reset)$/.test(type)) continue;
  if(type=='checkbox'||type=='radio') v=x.checked?'ticked':'';
  else if(type=='file') v=[].map.call(x.files||[],function(z){return z.name;}).join(', ');
  else if(tag=='SELECT') v=[].map.call(x.selectedOptions||[],function(z){return tidy(z.text);}).join(', ');
  else v=x.isContentEditable?x.innerText:x.value;
  var l=attr(x,'aria-label')||[].map.call(x.labels||[],function(z){return z.innerText;}).join(' ')||attr(x,'placeholder')||attr(x,'title')||x.name||'';
  out.push({label:tidy(l),kind:type,hint:attr(x,'autocomplete')+' '+(x.name||'')+' '+(x.id||''),value:String(v||''),target:x===e}); }
 return JSON.stringify({fields:out});
})($ID)"#;

js_re!(
    SECRET,
    r"(^|[^a-z0-9])(cc-[a-z-]+|one-time-code|card[ _-]?(num(ber)?|no)|cvv2?|cvc2?|csc|security[ _-]?code|iban|otp|pin|pass(word|code|wd)?)([^a-z0-9]|$)",
    "i"
);
/// Stands in place of what a page would send when that couldn't be read: then it isn't whole, and a yes in the chat doesn't count.
const NOT_READ: &str = "(Atlas couldn't read what the page would send)";

/// What a web page would send, for a request in the chat: all that stands in its form, and in place of its target's words those this action
/// writes (`typed`). A password and a card's details are named and not shown: the chat is saved and synced. `None`: it couldn't be read.
pub fn form_detail(fields: Option<&[Field]>, typed: Option<&str>) -> String {
    let typed = typed.filter(|t| !js::trim(t).is_empty());
    let mut lines: Vec<String> = Vec::new();
    for f in fields.unwrap_or_default() {
        let value = if f.target { typed.unwrap_or(&f.value) } else { &f.value };
        if js::trim(value).is_empty() {
            continue;
        }
        let secret = f.kind.eq_ignore_ascii_case("password") || js::test(&SECRET, &format!("{} {}", f.hint, f.label));
        let label = if js::trim(&f.label).is_empty() { "text" } else { js::trim(&f.label) };
        lines.push(format!("{label}: {}", if secret { "(filled in, not shown here)" } else { value }));
    }
    if let Some(t) = typed.filter(|_| !fields.unwrap_or_default().iter().any(|f| f.target)) {
        lines.push(format!("text: {t}"));
    }
    if fields.is_none() {
        lines.push(NOT_READ.to_owned());
    }
    lines.join("\n")
}

/// Which request a plain yes answers: the only one that was put to him, if it still waits.
pub fn answers<'a>(can: &'a [String], waiting: &[String]) -> Option<&'a str> {
    match can {
        [one] if waiting.contains(one) => Some(one),
        _ => None,
    }
}

/// Something he added while Atlas worked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    /// Said aloud, or typed by his own hand.
    pub hand: bool,
    /// How sure the words are.
    pub trust: Trust,
    /// What it could answer when it came.
    pub can: Vec<String>,
}

/// Several of them sent as one message: his only if every part was, as sure as the worst, and for what all of them could answer.
pub fn join(parts: &[Added]) -> Added {
    let Some((first, rest)) = parts.split_first() else {
        return Added { hand: false, trust: Trust::Unsure, can: Vec::new() };
    };
    rest.iter().fold(first.clone(), |all, p| Added {
        hand: all.hand && p.hand,
        trust: all.trust.max(p.trust),
        can: all.can.into_iter().filter(|c| p.can.contains(c)).collect(),
    })
}

/// May `answer` go to a bot that asked him something? Not if it wasn't heard surely ("fifteen" or "fifty"), nor if the words, or
/// some taken along with them (`others`), weren't his. A no always may.
pub fn may_pass_on(answer: &str, text: &str, trust: Trust, hand: bool, others: bool) -> bool {
    let no = |t: &str| user_said(t) == Some(Said::No);
    (trust != Trust::Unsure && hand && !others) || no(answer) || no(text)
}

js_re!(PASSED_OVER, r"```|https?:\/\/|www\.|\]\(", "i");

/// Is every word of `text` in what the voice says? Code and addresses aren't: it says "some code" and "a link" (`plain.rs`).
pub fn says_all(text: &str) -> bool {
    !js::test(&PASSED_OVER, text)
}

/// Did all of what a reply asks reach him? `seen`: all of it was in front of him. `said_all`: the voice played it to its end.
pub fn reached(seen: bool, said_all: bool, text: &str) -> bool {
    seen || (said_all && says_all(text))
}

/// A message is looked at in this many strips from top to bottom.
pub const STRIPS: usize = 200;

/// What he has seen so far of one message, as it is drawn now.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// Which message.
    pub id: String,
    /// How wide it is drawn.
    pub w: f64,
    /// How high it is drawn.
    pub h: f64,
    /// Each strip: was it wholly in view once?
    pub strips: [bool; STRIPS],
}

impl Seen {
    /// Nothing seen yet.
    pub fn nothing(id: &str, w: f64, h: f64) -> Self {
        Self { id: id.to_owned(), w, h, strips: [false; STRIPS] }
    }

    /// The strips from `from` (a part of its height, 0 to 1) to its end that were never in view. None: all of it was seen.
    pub fn missing(&self, from: f64) -> Vec<usize> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
        let first = ((from * STRIPS as f64) as usize).min(STRIPS - 1); // what isn't a number begins at the top
        (first..STRIPS).filter(|i| !self.strips[*i]).collect()
    }
}

/// What is in view of a message now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// The strips that are wholly in view, by number.
    pub strips: Vec<usize>,
    /// Or the part of its height that is, from and to.
    pub span: Option<(f64, f64)>,
}

/// Adds what is in view now to what was seen before. Drawn anew in another size (by more than `slack`), the strips aren't the same
/// words any more, so it starts over. `None`: it isn't drawn at all.
pub fn seen(had: Option<Seen>, id: &str, (w, h): (f64, f64), slack: f64, now: &View) -> Option<Seen> {
    // (also not for a size that isn't a number)
    if !(h > 0.0 && h.is_finite() && w.is_finite()) {
        return None;
    }
    let same = |a: f64, b: f64| (a - b).abs() <= slack;
    let mut s = had.filter(|s| s.id == id && same(s.w, w) && same(s.h, h)).unwrap_or_else(|| Seen::nothing(id, w, h));
    for i in now.strips.iter().filter(|i| **i < STRIPS) {
        s.strips[*i] = true;
    }
    if let Some((top, bottom)) = now.span {
        #[allow(clippy::cast_precision_loss)]
        let edge = |i: usize| (i as f64 * h / STRIPS as f64).floor();
        for (i, strip) in s.strips.iter_mut().enumerate() {
            // (a pixel or two at the edges is rounding)
            *strip |= edge(i) >= top - 1.0 && edge(i + 1) <= bottom + 2.0;
        }
    }
    Some(s)
}
