//! Conversations with bots: a bot's own conversation (`dm-<botId>`) and group chats (the user and up to six bots).
//!
//! From `desktop/renderer/threadcore.js` and `ThreadRules.kt` (cases: `tools/threads-fixtures.json`). The user
//! @mentions a bot to give it the job; bots may @mention each other to hand work on, but only within limits, so two
//! bots can never keep each other going forever: after [`MAX_BOT_TURNS`] bot messages without the user, or
//! [`MAX_PAIR_HOPS`] hand-offs between the same two bots, the thread waits on the user. Only messages from the user
//! can authorize anything. Threads are plain JSON (saved and synced as they are; unknown fields kept).

use crate::js::{self, Obj, js_re};
use serde_json::{Value, json};

/// The thread shape version.
pub const V: i64 = 2;
/// Messages kept per thread (and synced).
pub const MAX_MESSAGES: usize = 200;
/// The longest message, in UTF-16 units.
pub const MAX_TEXT: usize = 8000;
/// Bot messages in a row without the user before the thread waits on them.
pub const MAX_BOT_TURNS: usize = 8;
/// Hand-offs between the same two bots since the user last spoke.
pub const MAX_PAIR_HOPS: usize = 3;
/// The user plus up to six bots.
pub const MAX_PARTICIPANTS: usize = 7;
/// The user's id in a thread.
pub const USER: &str = "user";
/// Atlas's id in a thread.
pub const ATLAS: &str = "atlas";
/// A bot's own conversation has the id `dm-<botId>` (the same on both devices).
pub const DIRECT: &str = "dm-";

fn clip(v: Option<&Value>, n: usize) -> String {
    js::clip(v, n)
}

/// The id of `bot_id`'s own conversation.
pub fn direct_id(bot_id: &str) -> String {
    format!("{DIRECT}{}", clip(Some(&json!(bot_id)), 56))
}

/// The bot a conversation belongs to, or `None` for a group chat.
pub fn direct_bot(t: &Value) -> Option<String> {
    if t.get("kind").and_then(Value::as_str) != Some("direct") {
        return None;
    }
    t.get("participants").and_then(|p| p.get(1)).filter(|p| js::truthy(Some(p))).map(|p| js::to_str(Some(p)))
}

fn messages(t: &Value) -> &[Value] {
    js::arr(t.get("messages"))
}

/// Messages since `seen_at` that the user hasn't read (anything not from the user).
pub fn unread_count(thread: &Value, seen_at: f64) -> usize {
    messages(thread)
        .iter()
        .filter(|m| m.get("from").and_then(Value::as_str) != Some(USER) && js::num_or0(m.get("at")) > seen_at)
        .count()
}

/// The newest message worth showing in a list row (notes from Atlas count; empty ones don't).
pub fn preview(thread: &Value) -> Option<&Value> {
    messages(thread).iter().rev().find(|m| !js::trim(&js::str_or_empty(m.get("text"))).is_empty())
}

/// A message in the v2 shape (unknown fields kept).
pub fn clean_message(m: &Value) -> Value {
    let mut out = match m {
        Value::Object(o) => o.clone(),
        _ => Obj::new(),
    };
    out.insert("id".into(), json!(clip(m.get("id"), 60)));
    out.insert("at".into(), js::num(js::num_or0(m.get("at"))));
    let from = clip(m.get("from"), 60);
    out.insert("from".into(), json!(if from.is_empty() { USER.to_owned() } else { from }));
    out.insert("text".into(), json!(js::take(&js::str_unless_null(m.get("text")), MAX_TEXT)));
    let mentions: Vec<String> =
        js::arr(m.get("mentions")).iter().map(|x| clip(Some(x), 60)).filter(|x| !x.is_empty()).collect();
    out.insert("mentions".into(), json!(mentions));
    let mission = if js::truthy(m.get("mission")) { json!(clip(m.get("mission"), 60)) } else { Value::Null };
    out.insert("mission".into(), mission);
    if js::truthy(m.get("kind")) {
        out.insert("kind".into(), json!(clip(m.get("kind"), 20)));
    }
    Value::Object(out)
}

/// A thread in the v2 shape (unknown fields kept, messages kept to the last [`MAX_MESSAGES`]).
pub fn clean_thread(x: &Value, now: i64, id: &str) -> Value {
    let empty = json!({});
    let src = if js::truthy(Some(x)) { x } else { &empty };
    let mut out = match src {
        Value::Object(o) => o.clone(),
        _ => Obj::new(),
    };
    let cid = clip(src.get("id"), 60);
    let tid = if cid.is_empty() { id.to_owned() } else { cid };
    out.insert("id".into(), json!(tid));
    out.insert("v".into(), json!(V));
    let direct = src.get("kind").and_then(Value::as_str) == Some("direct") || tid.starts_with(DIRECT);
    out.insert("kind".into(), json!(if direct { "direct" } else { "group" }));
    let ps: Vec<String> =
        js::arr(src.get("participants")).iter().map(|p| clip(Some(p), 60)).filter(|p| !p.is_empty()).collect();
    if direct {
        // a bot's own conversation: the user and that one bot (Atlas included: its conversation is "dm-atlas")
        let b = if let Some(b) = tid.strip_prefix(DIRECT) {
            b.to_owned()
        } else {
            ps.iter().find(|p| *p != USER).cloned().unwrap_or_else(|| ATLAS.into())
        };
        out.insert("participants".into(), json!([USER, b]));
        let title = clip(src.get("title"), 80);
        out.insert("title".into(), json!(if title.is_empty() { "Conversation".to_owned() } else { title }));
    } else {
        let title = clip(src.get("title"), 80);
        out.insert("title".into(), json!(if title.is_empty() { "Group chat".to_owned() } else { title }));
        let mut list = vec![USER.to_owned()];
        for p in ps.iter().filter(|p| *p != USER && *p != ATLAS) {
            if !list[1..].contains(p) {
                list.push(p.clone());
            }
        }
        list.truncate(MAX_PARTICIPANTS);
        out.insert("participants".into(), json!(list));
    }
    let ms: Vec<Value> = js::arr(src.get("messages"))
        .iter()
        .filter(|m| {
            js::truthy(Some(m)) && js::truthy(m.get("id")) && (js::truthy(m.get("text")) || js::truthy(m.get("kind")))
        })
        .map(clean_message)
        .collect();
    let skip = ms.len().saturating_sub(MAX_MESSAGES);
    out.insert("messages".into(), Value::Array(ms[skip..].to_vec()));
    let updated = js::num_or0(src.get("updatedAt"));
    out.insert("updatedAt".into(), js::num(if updated == 0.0 { now as f64 } else { updated }));
    Value::Object(out)
}

js_re!(WORDISH_BEFORE, r"[\w.]");
js_re!(WORD_AFTER, r"[a-z0-9_]");

/// The bots @mentioned in `text`, in the order they appear (`bots`: `[{id, name}]`). A mention is "@" and a bot's
/// name (any case; the longest name that fits wins, so "@Reel Poster" isn't "@Reel") or its id; "@Atlas" is Atlas.
/// An "@" right after a letter, digit, `_` or `.` is an email address, not a mention.
pub fn mentions_in(text: &str, bots: &[Value]) -> Vec<String> {
    let mut names: Vec<(String, String)> = Vec::new();
    for b in bots {
        if !js::truthy(b.get("id")) {
            continue;
        }
        let id = js::to_str(b.get("id"));
        names.push((js::lower(&js::str_or_empty(b.get("name"))), id.clone()));
        names.push((js::lower(&id), id));
    }
    names.push(("atlas".into(), ATLAS.into()));
    let mut list: Vec<(String, String)> = names.into_iter().filter(|n| !n.0.is_empty()).collect();
    list.sort_by_key(|n| std::cmp::Reverse(js::len(&n.0)));
    let lower = js::lower(text);
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(off) = lower[i..].find('@') {
        let at = i + off;
        let before = lower[..at].chars().next_back();
        if before.is_some_and(|c| js::test(&WORDISH_BEFORE, &c.to_string())) {
            i = at + 1;
            continue;
        }
        let rest = &lower[at + 1..];
        let hit = list.iter().find(|(key, _)| {
            rest.starts_with(key.as_str())
                && rest[key.len()..].chars().next().is_none_or(|c| !js::test(&WORD_AFTER, &c.to_string()))
        });
        match hit {
            Some((key, id)) => {
                if !out.contains(id) {
                    out.push(id.clone());
                }
                i = at + 1 + key.len();
            }
            None => i = at + 1,
        }
    }
    out
}

js_re!(SPACES2, r"\s{2,}", "g");

/// The message with the @mentions taken out (what the bot is asked to do).
pub fn strip_mentions(text: &str, bots: &[Value]) -> String {
    let mut t = text.to_owned();
    let mut keys: Vec<String> = Vec::new();
    for b in bots {
        if js::truthy(b.get("name")) {
            keys.push(js::to_str(b.get("name")));
        }
        if js::truthy(b.get("id")) {
            keys.push(js::to_str(b.get("id")));
        }
    }
    keys.push("Atlas".into());
    keys.sort_by_key(|k| std::cmp::Reverse(js::len(k)));
    for k in keys {
        let r = js::re(&format!(r"(^|[^\w.])@{}(?![\w])[,:]?", js::escape(&k)), "gi");
        t = js::replace_all(&r, &t, "$1");
    }
    js::trim(&js::replace_all(&SPACES2, &t, " ")).to_owned()
}

fn is_turn(m: &Value) -> bool {
    match m.get("kind") {
        None | Some(Value::Null) => true,
        Some(k) => !js::truthy(Some(k)) || matches!(k.as_str(), Some("message" | "report")),
    }
}

/// Bot (and Atlas) messages since the user last spoke.
pub fn bot_turns_since_user(thread: &Value) -> usize {
    let mut n = 0;
    for m in messages(thread).iter().rev() {
        if m.get("from").and_then(Value::as_str) == Some(USER) {
            break;
        }
        if is_turn(m) {
            n += 1;
        }
    }
    n
}

fn mentions_of(m: &Value) -> Vec<String> {
    js::arr(m.get("mentions")).iter().map(|x| js::to_str(Some(x))).collect()
}

/// Hand-offs from `a` to `b` or `b` to `a` since the user last spoke.
pub fn pair_hops(thread: &Value, a: &str, b: &str) -> usize {
    let mut n = 0;
    for m in messages(thread).iter().rev() {
        let from = m.get("from").and_then(Value::as_str);
        if from == Some(USER) {
            break;
        }
        let ms = mentions_of(m);
        if (from == Some(a) && ms.iter().any(|x| x == b)) || (from == Some(b) && ms.iter().any(|x| x == a)) {
            n += 1;
        }
    }
    n
}

/// What a new message sets going: the bots to start, whether the thread now waits on the user (`limit`), and a
/// hint for the user (`mention`: several bots and none named).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    /// Bot ids (or `atlas`) that get the job.
    pub starts: Vec<String>,
    /// `Some("limit")` when the thread ran out of turns without the user.
    pub waiting: Option<&'static str>,
    /// `Some("mention")` when the user should @mention a bot.
    pub hint: Option<&'static str>,
}

/// What a new message should set going (`thread` already includes `msg` as its last message).
/// - From the user: every @mentioned bot gets the job (Atlas included); with no mention, the only bot in the thread
///   gets it; with several bots, Atlas takes it.
/// - From a bot (or Atlas): each other bot it @mentions gets a hand-off, unless the thread has run out of turns
///   without the user (then nothing starts and the thread waits on the user).
pub fn decide(thread: &Value, msg: &Value, bots: &[Value]) -> Decision {
    let none = Decision { starts: vec![], waiting: None, hint: None };
    let known: Vec<String> = bots.iter().filter_map(|b| b.get("id")).map(|x| js::to_str(Some(x))).collect();
    let mut in_thread: Vec<String> = Vec::new();
    for p in js::arr(thread.get("participants")) {
        let p = js::to_str(Some(p));
        if p != USER && !in_thread.contains(&p) {
            in_thread.push(p);
        }
    }
    let given = mentions_of(msg);
    let mentions = if given.is_empty() { mentions_in(&js::str_or_empty(msg.get("text")), bots) } else { given };
    if js::truthy(msg.get("kind")) && msg.get("kind").and_then(Value::as_str) != Some("message") {
        return none;
    }
    let from = msg.get("from").map(|f| js::to_str(Some(f)));
    if from.as_deref() == Some(USER) {
        if thread.get("kind").and_then(Value::as_str) == Some("direct") {
            let b = thread
                .get("participants")
                .and_then(|p| p.get(1))
                .map_or(String::from("undefined"), |b| js::to_str(Some(b)));
            return Decision { starts: vec![b], ..none };
        }
        let picked: Vec<String> = mentions.iter().filter(|id| *id == ATLAS || known.contains(id)).cloned().collect();
        if !picked.is_empty() {
            return Decision { starts: picked, ..none };
        }
        let bs: Vec<String> = in_thread.iter().filter(|id| known.contains(id)).cloned().collect();
        if bs.len() == 1 {
            return Decision { starts: bs, ..none };
        }
        return Decision {
            starts: vec![ATLAS.into()],
            waiting: None,
            hint: if bs.is_empty() { None } else { Some("mention") },
        };
    }
    let from = from.unwrap_or_default();
    let targets: Vec<String> = mentions
        .iter()
        .filter(|id| **id != from && *id != USER && (*id == ATLAS || (known.contains(id) && in_thread.contains(id))))
        .cloned()
        .collect();
    if targets.is_empty() {
        return none;
    }
    if bot_turns_since_user(thread) >= MAX_BOT_TURNS {
        return Decision { starts: vec![], waiting: Some("limit"), hint: None };
    }
    let ok: Vec<String> = targets.iter().filter(|id| pair_hops(thread, &from, id) <= MAX_PAIR_HOPS).cloned().collect();
    let waiting = if ok.len() < targets.len() { Some("limit") } else { None };
    Decision { starts: ok, waiting, hint: None }
}

js_re!(SPACE_NEWLINE, r"\s+\n", "g");

/// The conversation as text for a bot (or for Atlas's summary): newest last, kept under `max` UTF-16 units.
pub fn transcript(thread: &Value, bots: &[Value], max: usize) -> String {
    let name_of = |id: &str| -> String {
        if id == USER {
            return "You (the user)".into();
        }
        if id == ATLAS {
            return "Atlas".into();
        }
        let name =
            bots.iter().find(|b| b.get("id").is_some_and(|x| js::to_str(Some(x)) == id)).and_then(|b| b.get("name"));
        if js::truthy(name) { js::to_str(name) } else { id.to_owned() }
    };
    let lines: Vec<String> = messages(thread)
        .iter()
        .filter(|m| m.get("kind").and_then(Value::as_str) != Some("approval"))
        .map(|m| {
            let text = js::replace_all(&SPACE_NEWLINE, &js::str_or_empty(m.get("text")), "\n");
            format!("{}: {}", name_of(&js::to_str(m.get("from"))), js::trim(&text))
        })
        .collect();
    let mut out = String::new();
    for l in lines.iter().rev() {
        let next = if out.is_empty() { l.clone() } else { format!("{l}\n\n{out}") };
        if js::len(&next) > max {
            out = format!("(earlier messages left out)\n\n{out}");
            break;
        }
        out = next;
    }
    out
}

/// The goal a bot gets from a message in a thread (the words without the @mentions).
pub fn goal_from(msg: &Value, bots: &[Value], from_name: Option<&str>) -> String {
    let stripped = strip_mentions(&js::str_or_empty(msg.get("text")), bots);
    let g = if stripped.is_empty() { "Pick up from the conversation.".to_owned() } else { stripped };
    if msg.get("from").and_then(Value::as_str) == Some(USER) {
        g
    } else {
        format!("{} handed this to you: {g}", from_name.filter(|s| !s.is_empty()).unwrap_or("Another bot"))
    }
}
