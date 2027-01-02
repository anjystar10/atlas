//! Autonomy: when Atlas acts on its own and when it asks.
//!
//! The single implementation of `desktop/renderer/autonomy.js` and `AutonomyRules.kt`, proven by
//! `tools/autonomy-fixtures.json`. Pure: no storage, no clock.
//!
//! The safety rules, never weakened here (and stated as property tests in `tests/properties.rs`):
//! - the high tier always asks: no level, grant, older "allow" mode or approved plan covers it;
//! - money (`must_ask`) always asks;
//! - a category the user set to "never" is denied for anything that isn't free;
//! - only the user's own tap or own words make Atlas bolder ([`can_change_level`]); high kinds can't be granted
//!   ([`make_grant`]).

use crate::js::{self, js_re};
use std::collections::BTreeMap;

/// The levels, most careful first.
pub const LEVELS: [&str; 3] = ["careful", "balanced", "autopilot"];
/// The level when none (or an unknown one) is set.
pub const DEFAULT_LEVEL: &str = "balanced";
/// The tiers, least risky first.
pub const TIERS: [&str; 4] = ["free", "low", "medium", "high"];
/// How long a low-tier action waits for Undo.
pub const UNDO_MS: i64 = 10_000;
/// Approvals of a kind before "always allow?" is offered.
pub const SUGGEST_AFTER: i64 = 3;

/// Every kind of action that could need an OK: its id, tier and label. The one table both devices follow.
pub const KINDS: [(&str, &str, &str); 25] = [
    ("read", "free", "Read or look things up"),
    ("draft", "free", "Write a draft"),
    ("organize", "free", "Organise (mark read, move, label)"),
    ("open_app", "free", "Open an app or page"),
    ("note", "free", "Save a note or reminder"),
    ("demo_trade", "free", "Trade on a demo or paper account"),
    ("screen", "low", "Use your screen to work in an app"),
    ("trash_email", "low", "Move emails to the trash"),
    ("reminder_change", "low", "Cancel or delete one of your reminders"),
    ("message_send", "medium", "Send a message or email to someone you have messaged before"),
    ("message_reply", "medium", "Reply in a conversation you already have"),
    ("publish", "medium", "Post or publish something"),
    ("terms", "medium", "Accept terms or sign up"),
    ("sign_in", "medium", "Sign in with a saved password"),
    ("command", "medium", "Run a command that changes things"),
    ("write_file", "medium", "Write or overwrite a file"),
    ("calendar_change", "medium", "Change or delete a calendar event"),
    ("forget_memory", "medium", "Delete a saved memory"),
    ("other", "medium", "Anything else that changes things"),
    ("message_new", "high", "Message someone Atlas has never sent to"),
    ("purchase", "high", "Buy or pay"),
    ("live_trade", "high", "A LIVE (real money) trade outside your pre-approved limits"),
    ("delete", "high", "Delete or overwrite something for good"),
    ("account", "high", "Change a password, permission or security setting"),
    ("install", "high", "Install an app or software"),
];

fn kind_entry(kind: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    KINDS.iter().find(|k| k.0 == kind)
}

/// Whether `kind` is one of the known kinds.
pub fn is_kind(kind: &str) -> bool {
    kind_entry(kind).is_some()
}

/// The known kind ids, in table order.
pub fn kind_ids() -> impl Iterator<Item = &'static str> {
    KINDS.iter().map(|k| k.0)
}

/// A kind's tier (unknown kinds count as `other`: medium).
pub fn tier_of(kind: &str) -> &'static str {
    kind_entry(kind).map_or("medium", |k| k.1)
}

/// A kind's label (unknown kinds get `other`'s).
pub fn kind_label(kind: &str) -> &'static str {
    kind_entry(kind).map_or("Anything else that changes things", |k| k.2)
}

/// The older approval categories as kinds (`CATEGORY_KIND`).
pub fn category_kind(category: &str) -> Option<&'static str> {
    Some(match category {
        "message" => "message_send",
        "publish" => "publish",
        "purchase" => "purchase",
        "delete" => "delete",
        "account" => "account",
        "terms" => "terms",
        "command" => "command",
        "screen" => "screen",
        "other" => "other",
        _ => return None,
    })
}

/// The category a kind's "always / never" choice is stored under in the older modes (`KIND_CATEGORY`).
pub fn kind_category(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "message_send" | "message_reply" | "message_new" => "message",
        "publish" => "publish",
        "purchase" | "live_trade" => "purchase",
        "delete" | "forget_memory" | "calendar_change" | "write_file" | "trash_email" | "reminder_change" => "delete",
        "account" | "sign_in" => "account",
        "install" | "command" => "command",
        "terms" => "terms",
        "screen" => "screen",
        "other" => "other",
        _ => return None,
    })
}

const RISKY_SCHEMES: [&str; 6] = ["tel:", "sms:", "smsto:", "mailto:", "mms:", "whatsapp:"];

js_re!(EMAIL, r"[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}");
js_re!(NOT_DIGIT_PLUS, r"[^\d+]", "g");
js_re!(NOT_DIGIT, r"\D", "g");
js_re!(INNER_PLUS, r"(?!^)\+", "g");
js_re!(SPACES, r"\s+", "g");
js_re!(TO_SPLIT, r"[,;]+");
js_re!(ANGLE, r"<([^>]+)>");
js_re!(INSTALL, r"\binstall\b", "i");

/// Normalises an email address or phone number so "Bob@X.com" and "bob@x.com", "+234 801…" and "+234801…" match.
pub fn norm_recipient(r: &str) -> String {
    let s = js::lower(js::trim(r));
    if s.is_empty() {
        return s;
    }
    if let Some(m) = js::exec(&EMAIL, &s) {
        return m[0].unwrap_or("").to_owned();
    }
    let digits = js::replace_all(&NOT_DIGIT_PLUS, &s, "");
    if js::len(&js::replace_all(&NOT_DIGIT, &digits, "")) >= 6 {
        js::replace_all(&INNER_PLUS, &digits, "")
    } else {
        js::replace_all(&SPACES, &s, " ")
    }
}

/// Every recipient named in a "to" field (commas, semicolons, "Name <a@b.c>").
pub fn recipients_in(to: &str) -> Vec<String> {
    js::split(&TO_SPLIT, to)
        .into_iter()
        .map(|p| {
            let inner = js::exec(&ANGLE, p).and_then(|m| m[1]);
            norm_recipient(inner.unwrap_or(p))
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// All of them already known (sent to before with the user's OK)? An empty list is never "known".
pub fn all_known(recipients: &[String], known: &[String]) -> bool {
    let set: Vec<String> = known.iter().map(|k| norm_recipient(k)).collect();
    !recipients.is_empty() && recipients.iter().all(|r| set.contains(&norm_recipient(r)))
}

/// What [`kind_for`] knows about the action beyond the tool and its arguments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ctx {
    /// Recipients the user has approved sending to before.
    pub known: Vec<String>,
    /// It replies in an existing conversation.
    pub reply_thread: bool,
    /// The "to" field when it isn't in the arguments.
    pub to: Option<String>,
    /// A LIVE trading account.
    pub live: bool,
    /// Money is involved.
    pub money: bool,
    /// What the action says it does.
    pub what: String,
}

/// The kind of an action from the tool, its arguments (`to`, `action`, `url`) and what it says. `category`: the
/// older guess, if already made.
pub fn kind_for(
    tool: Option<&str>,
    args: &BTreeMap<String, String>,
    category: Option<&str>,
    ctx: &Ctx,
) -> &'static str {
    let arg = |k: &str| args.get(k).map_or("", String::as_str);
    match tool.unwrap_or("") {
        "email_send" => {
            if ctx.reply_thread {
                return "message_reply";
            }
            let to = ctx.to.as_deref().filter(|s| !s.is_empty()).unwrap_or(arg("to"));
            return if all_known(&recipients_in(to), &ctx.known) { "message_send" } else { "message_new" };
        }
        "send_sms" => {
            return if all_known(&recipients_in(arg("to")), &ctx.known) { "message_send" } else { "message_new" };
        }
        "reply_message" => return "message_reply",
        "email_delete" => return "trash_email",
        "email_archive" | "email_mark" | "email_move" | "mark_read" => return "organize",
        "email_draft" => return "draft",
        "forget" => return "forget_memory",
        "update_reminder" => {
            return if matches!(arg("action"), "delete" | "cancel") { "reminder_change" } else { "note" };
        }
        "calendar_change" => return "calendar_change",
        "run_command" => return "command",
        "write_file" => return "write_file",
        "browser_fill_login" => return if ctx.money { "purchase" } else { "sign_in" },
        "open_link" => {
            let u = js::lower(js::trim(arg("url")));
            return if RISKY_SCHEMES.iter().any(|s| u.starts_with(s)) { "message_send" } else { "open_app" };
        }
        // only LIVE orders the user hasn't pre-approved ever reach here as needing an OK; money always means LIVE
        "trade_order" | "trade_close" | "trade_plan" => {
            return if ctx.live || ctx.money { "live_trade" } else { "demo_trade" };
        }
        _ => {}
    }
    if ctx.money {
        return "purchase";
    }
    if let Some(k) = category.and_then(category_kind) {
        // "install" said in a command-ish action is the high kind, not just a command
        if category == Some("command") && js::test(&INSTALL, &ctx.what) {
            return "install";
        }
        return k;
    }
    "other"
}

/// One standing permission.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grant {
    /// The kind it allows.
    pub kind: String,
    /// `always`, `today`, `bot` or `mission`.
    pub scope: String,
    /// For `bot` grants.
    pub bot_id: Option<String>,
    /// For `mission` grants.
    pub mission_id: Option<String>,
    /// For `today` grants: the local day, YYYY-MM-DD.
    pub day: Option<String>,
    /// When it was made.
    pub at: i64,
}

/// The autonomy part of the bot policy (synced between the devices).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    /// `careful`, `balanced` or `autopilot`; anything else reads as balanced.
    pub level: Option<String>,
    /// Per-bot levels (a bot can only be the same or more careful).
    pub bot_levels: BTreeMap<String, String>,
    /// Standing permissions.
    pub grants: Vec<Grant>,
    /// The older per-category ask / allow / deny choices.
    pub modes: BTreeMap<String, String>,
    /// People Atlas has sent to with the user's OK.
    pub recipients: Vec<String>,
    /// Kinds already offered "always allow?" once.
    pub suggested: Vec<String>,
}

/// Where an action happens, for [`decide`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Where {
    /// Money is involved: always asks.
    pub must_ask: bool,
    /// The bot doing it.
    pub bot_id: Option<String>,
    /// Its mission.
    pub mission_id: Option<String>,
    /// Today, YYYY-MM-DD local (for "today" grants).
    pub day: Option<String>,
    /// Kinds the user approved with the whole plan.
    pub plan_kinds: Option<Vec<String>>,
}

/// What to do with one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    /// `go` (just do it), `undo` (do it after [`UNDO_MS`] unless the user taps Undo), `ask` or `deny`.
    pub act: &'static str,
    /// The tier it was judged at.
    pub tier: &'static str,
    /// The kind (unknown kinds become `other`).
    pub kind: &'static str,
    /// Why, in words the app can show.
    pub why: &'static str,
}

fn rank(lv: &str) -> usize {
    LEVELS.iter().position(|l| *l == lv).unwrap_or(0)
}

/// The global level (unknown or missing: balanced).
pub fn level_of(p: Option<&Policy>) -> &'static str {
    p.and_then(|p| p.level.as_deref()).and_then(|l| LEVELS.iter().find(|x| **x == l).copied()).unwrap_or(DEFAULT_LEVEL)
}

/// The level a bot works at: its own choice, but never bolder than the global level.
pub fn effective_level(p: Option<&Policy>, bot_id: Option<&str>) -> &'static str {
    let g = level_of(p);
    let b = bot_id.filter(|s| !s.is_empty()).and_then(|id| p.and_then(|p| p.bot_levels.get(id)));
    match b.and_then(|b| LEVELS.iter().find(|x| **x == b.as_str())) {
        Some(b) if rank(b) < rank(g) => b,
        _ => g,
    }
}

fn set(x: Option<&str>) -> Option<&str> {
    x.filter(|s| !s.is_empty())
}

/// Does a grant cover this action?
pub fn grant_covers(g: &Grant, kind: &str, bot_id: Option<&str>, mission_id: Option<&str>, day: Option<&str>) -> bool {
    if g.kind != kind {
        return false;
    }
    match g.scope.as_str() {
        "always" => true,
        "today" => set(day).is_some_and(|d| g.day.as_deref() == Some(d)),
        "bot" => set(bot_id).is_some_and(|b| g.bot_id.as_deref() == Some(b)),
        "mission" => set(mission_id).is_some_and(|m| g.mission_id.as_deref() == Some(m)),
        _ => false,
    }
}

/// The grant that covers it, if any.
pub fn covering_grant<'a>(p: Option<&'a Policy>, kind: &str, w: &Where) -> Option<&'a Grant> {
    p?.grants.iter().find(|g| grant_covers(g, kind, w.bot_id.as_deref(), w.mission_id.as_deref(), w.day.as_deref()))
}

/// What to do with one action of `kind`.
pub fn decide(p: Option<&Policy>, kind: &str, w: &Where) -> Decision {
    let k: &'static str = kind_entry(kind).map_or("other", |e| e.0);
    let tier = if w.must_ask { "high" } else { tier_of(k) };
    let d = |act, why| Decision { act, tier, kind: k, why };
    let mode = kind_category(k).and_then(|c| p.and_then(|p| p.modes.get(c))).map(String::as_str);
    if mode == Some("deny") && tier != "free" {
        return d("deny", "you never allow this kind");
    }
    if tier == "free" {
        return d("go", "nothing to approve");
    }
    if tier == "high" {
        return d("ask", if w.must_ask { "money is involved" } else { "it always needs your OK" });
    }
    let level = effective_level(p, w.bot_id.as_deref());
    let granted = covering_grant(p, k, w).is_some()
        || mode == Some("allow")
        || w.plan_kinds.as_ref().is_some_and(|pk| pk.iter().any(|x| x == k));
    if level == "careful" {
        return if granted { d("go", "you allowed this kind") } else { d("ask", "Careful mode asks") };
    }
    if tier == "low" {
        return d(if level == "autopilot" { "go" } else { "undo" }, "a small, private action");
    }
    if granted {
        return d("undo", "you allowed this kind");
    }
    if level == "autopilot" {
        return d("undo", "Autopilot");
    }
    d("ask", "first time for this kind")
}

/// The category guess for a step's words.
pub type Guess = dyn Fn(&str) -> Option<String>;

/// The kinds a plan's steps need (approving the plan approves these for that mission; high kinds never).
/// `guess`: the category guess for a step's words (the apps pass [`crate::approvals::guess_category`]).
pub fn plan_kinds_of(steps: &[String], guess: Option<&Guess>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for text in steps {
        let category = guess.and_then(|g| g(text));
        let ctx = Ctx { what: text.clone(), ..Ctx::default() };
        let k = kind_for(None, &BTreeMap::new(), category.as_deref(), &ctx);
        // only named kinds: a step that says nothing specific ('other') never pre-approves anything
        if k != "other" && matches!(tier_of(k), "medium" | "low") && !out.iter().any(|x| x == k) {
            out.push(k.to_owned());
        }
    }
    out
}

/// A new grant, or why it can't be made. High kinds can't be granted; free kinds never need one.
pub fn make_grant(
    kind: &str,
    scope: &str,
    bot_id: Option<&str>,
    mission_id: Option<&str>,
    day: Option<&str>,
    at: i64,
) -> Result<Grant, String> {
    let set = |x: Option<&str>| x.filter(|s| !s.is_empty()).map(str::to_owned);
    if !is_kind(kind) {
        return Err("unknown kind".into());
    }
    if tier_of(kind) == "high" {
        return Err(format!("“{}” always asks; it can't be allowed in advance.", kind_label(kind)));
    }
    if tier_of(kind) == "free" {
        return Err("That never needs an OK.".into());
    }
    match scope {
        "today" if set(day).is_none() => return Err("no day".into()),
        "bot" if set(bot_id).is_none() => return Err("no bot".into()),
        "mission" if set(mission_id).is_none() => return Err("no mission".into()),
        "always" | "today" | "bot" | "mission" => {}
        _ => return Err("unknown scope".into()),
    }
    Ok(Grant {
        kind: kind.into(),
        scope: scope.into(),
        at,
        day: if scope == "today" { set(day) } else { None },
        bot_id: if scope == "bot" { set(bot_id) } else { None },
        mission_id: if scope == "mission" { set(mission_id) } else { None },
    })
}

/// The grants with `g` added (replacing the same kind + scope + target), old "today" grants dropped, capped at 100.
pub fn add_grant(grants: &[Grant], g: Grant, today: Option<&str>) -> Vec<Grant> {
    let norm = |x: &Option<String>| x.clone().filter(|s| !s.is_empty());
    let same = |x: &Grant| {
        x.kind == g.kind
            && x.scope == g.scope
            && norm(&x.bot_id) == norm(&g.bot_id)
            && norm(&x.mission_id) == norm(&g.mission_id)
    };
    let today = today.filter(|s| !s.is_empty());
    let mut out: Vec<Grant> = grants
        .iter()
        .filter(|x| !same(x) && (x.scope != "today" || today.is_none() || x.day.as_deref() == today))
        .cloned()
        .collect();
    out.push(g);
    let n = out.len();
    out.split_off(n.saturating_sub(100))
}

/// A grant in words for the settings list. `bot_name`: a bot's name from its id.
pub fn grant_text(g: &Grant, bot_name: &dyn Fn(&str) -> String) -> String {
    let what = kind_label(&g.kind);
    match g.scope.as_str() {
        "always" => format!("{what}: always allowed"),
        "today" => format!("{what}: allowed today ({})", g.day.as_deref().unwrap_or("undefined")),
        "bot" => format!("{what}: allowed for {}", bot_name(g.bot_id.as_deref().unwrap_or(""))),
        "mission" => format!("{what}: allowed for one mission"),
        _ => what.to_owned(),
    }
}

/// After the user approves a kind: the new count, and whether to offer "Always allow this?" now (once per kind,
/// after [`SUGGEST_AFTER`] approvals, never for high or free kinds).
pub fn after_approval(count_before: i64, suggested: &[String], kind: &str) -> (i64, bool) {
    let n = count_before.saturating_add(1);
    (n, n >= SUGGEST_AFTER && tier_of(kind) == "medium" && !suggested.iter().any(|s| s == kind))
}

/// A waiting approval, for [`batch`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pending {
    /// Its reference.
    pub r#ref: String,
    /// Its kind (missing: other).
    pub kind: Option<String>,
    /// Money: never in a bulk approval.
    pub must_ask: bool,
    /// A question rather than an approval.
    pub question: bool,
}

/// Pending approvals into one batch: the refs "Approve all" may cover, those that need their own tap, and the title.
pub fn batch(pending: &[Pending]) -> (Vec<String>, Vec<String>, String) {
    let (bulk, single): (Vec<&Pending>, Vec<&Pending>) = pending
        .iter()
        .partition(|p| !p.question && !p.must_ask && tier_of(p.kind.as_deref().unwrap_or("other")) != "high");
    let title = if pending.len() == 1 {
        "1 thing needs your OK".to_owned()
    } else {
        format!("{} things need your OK", pending.len())
    };
    (bulk.into_iter().map(|p| p.r#ref.clone()).collect(), single.into_iter().map(|p| p.r#ref.clone()).collect(), title)
}

/// How long an approval raised while the user is away stays answerable (`chat`, `bot`, `laptop`; others: bot's).
pub fn ask_ttl_ms(where_: &str) -> i64 {
    match where_ {
        "chat" => 30 * 60_000,
        _ => 12 * 3_600_000,
    }
}

/// Is a waiting approval too old to act on?
pub fn expired(asked_at: i64, now: i64, where_: &str) -> bool {
    // saturating: JavaScript subtracts doubles, so a nonsense time is long expired rather than wrapping round to "fresh"
    asked_at != 0 && now.saturating_sub(asked_at) > ask_ttl_ms(where_)
}

/// Who may change autonomy: the user's tap in Me, or their own message (`consent_yes`) to make Atlas bolder; a
/// more careful level is always fine. `Err(why)` when it's refused.
pub fn can_change_level(from: &str, to: &str, by_tap: bool, consent_yes: bool) -> Result<(), &'static str> {
    if !LEVELS.contains(&to) {
        return Err("unknown level");
    }
    if by_tap || rank(to) <= rank(from) || consent_yes {
        return Ok(());
    }
    Err("only the user's own words can make Atlas ask less")
}

js_re!(
    NOT_DONE,
    r"^\s*(error\b|nothing |not (done|sent)\b|(the|that) (page|draft|screen|user|message|request) (changed|clicked|tapped|said|isn't)|this (mailbox|app|phone) has no\b|that's a password field)",
    "i"
);

js_re!(NOT_SURE, r"^\s*not sure\b", "i");

/// How an action Atlas took without asking stands under "Done without asking": `what`, if the tool itself said that it did it (`step`, its
/// own line) and what came back doesn't say otherwise. `None`: it isn't listed. An order nobody knows the fate of is listed as just that.
pub fn listed(what: &str, result: Option<&str>, step: Option<&str>) -> Option<String> {
    let result = result?;
    if step.is_none_or(|s| js::trim(s).is_empty()) || js::test(&NOT_DONE, result) {
        return None;
    }
    Some(if js::test(&NOT_SURE, result) { format!("{what} (sent, but not sure it arrived)") } else { what.to_owned() })
}

/// One short line for the brief, so Atlas knows how freely it may act. The fact alone: what always asks is a rule, and stands in the instructions (FAST-R1).
pub fn brief_line(p: Option<&Policy>) -> String {
    let lv = level_of(p);
    let n = p.map_or(0, |p| p.grants.len());
    let grants =
        if n == 0 { String::new() } else { format!(" ({n} standing permission{})", if n == 1 { "" } else { "s" }) };
    format!("Autonomy: {lv}{grants}. Money, deleting, new people and security always ask.")
}

/// The level labels for the settings screen.
pub fn level_label(level: &str) -> &'static str {
    match level {
        "careful" => "Careful: asks before anything that changes things (like before)",
        "autopilot" => "Autopilot: only asks for money, deleting, new people and security",
        _ => {
            "Balanced: small things just happen (with Undo); asks once per kind of bigger thing; always asks for money, deleting, new people and security"
        }
    }
}
