//! Bots v2 triggers: what starts a standing bot's mission without the user (docs/BOTS_V2.md §5).
//!
//! From `desktop/renderer/trigrules.js` and `TriggerRules.kt` (cases: `tools/trigger-fixtures.json`). Triggers,
//! their configs, events and the watcher state are plain JSON (they're saved and synced as they are), so these rules
//! take and return [`serde_json::Value`]s with JavaScript's reading of loose values ("5" counts as 5).
//!
//! The parts that keep the two devices from doubling up: an event has one [`event_key`] whichever device saw it
//! ([`dedupe`] remembers it three days), and both claim [`claim_key`] in the cloud before starting the mission (a
//! price crossing's claim has no time in it, since each device sees the crossing at a slightly different moment).
//! Schedules fire on a fixed slot grid ([`crate::schedule::next_run`]), one firing per due slot ([`schedule_due`]).

use crate::js::{self, Obj};
use crate::schedule;
use crate::when::Zone;
use serde_json::{Value, json};

/// The config version.
pub const V: i64 = 1;
/// How long an event key is remembered.
pub const DEDUPE_MS: i64 = 3 * 24 * 3_600_000;
/// A file must keep its size and time this long before it counts as arrived.
pub const SETTLE_MS: i64 = 3000;
const HYSTERESIS: f64 = 0.002;

/// The trigger types this version knows: id, label, where it can be watched.
pub const TYPES: [(&str, &str, &str); 10] = [
    ("schedule", "On a schedule", "any"),
    ("email", "When an email arrives", "any"),
    ("price", "When a price moves", "any"),
    ("notification", "When a phone notification comes", "phone"),
    ("app", "When you open an app", "phone"),
    ("file", "When a file appears", "any"),
    ("remote", "When your other device sends it", "any"),
    ("thread", "When @mentioned in a group chat", "any"),
    ("link", "When your other device sends work", "any"),
    ("manual", "Only when you start it", "any"),
];

fn type_def(t: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    TYPES.iter().find(|x| x.0 == t)
}

/// `num(x)`: a finite number, or `None` for "", null, undefined and anything unreadable.
fn num(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        _ => Some(js::to_num(v)).filter(|x| x.is_finite()),
    }
}

fn num_json(x: Option<f64>) -> Value {
    x.map_or(Value::Null, js::num)
}

fn lc(v: Option<&Value>) -> String {
    js::lower(&js::str_or_empty(v))
}

fn clip(v: Option<&Value>, n: usize) -> String {
    js::clip(v, n)
}

/// `"a, b ,c"` or `["a","b"]` → `["a","b","c"]` (lower case, no blanks, at most 20).
pub fn words(x: Option<&Value>) -> Vec<String> {
    let list: Vec<String> = match x {
        Some(Value::Array(a)) => a.iter().map(|w| lc(Some(w))).collect(),
        _ => js::str_or_empty(x).split(',').map(js::lower).collect(),
    };
    list.iter().map(|w| js::trim(w).to_owned()).filter(|w| !w.is_empty()).take(20).collect()
}

fn clean_config(t: &str, c: &Value, now: i64, zone: &Zone) -> Obj {
    let g = |k: &str| c.get(k);
    let mut o = Obj::new();
    match t {
        "schedule" => {
            let text_src = if js::truthy(g("text")) {
                js::to_str(g("text"))
            } else if let Some(Value::String(s)) = g("schedule") {
                s.clone()
            } else {
                String::new()
            };
            let text = js::take(js::trim(&text_src), 120).to_owned();
            let s = match (g("schedule"), g("parsed")) {
                (Some(s @ Value::Object(_)), _) => Some(s.clone()),
                (_, Some(p @ Value::Object(_))) => Some(p.clone()),
                _ if !text.is_empty() => schedule::parse(&text, now, zone),
                _ => None,
            };
            o.insert("text".into(), json!(text));
            o.insert("schedule".into(), s.filter(|s| !js::truthy(s.get("error"))).unwrap_or(Value::Null));
        }
        "email" => {
            o.insert("from".into(), json!(clip(g("from"), 200)));
            o.insert("subject".into(), json!(clip(g("subject"), 200)));
            let folder = clip(g("folder"), 80);
            o.insert("folder".into(), json!(if folder.is_empty() { "INBOX".to_owned() } else { folder }));
            o.insert("unreadOnly".into(), json!(g("unreadOnly") != Some(&Value::Bool(false))));
        }
        "price" => {
            o.insert("symbol".into(), json!(js::upper(&clip(g("symbol"), 30))));
            o.insert("account".into(), json!(clip(g("account"), 60)));
            o.insert("above".into(), num_json(num(g("above"))));
            o.insert("below".into(), num_json(num(g("below"))));
            o.insert("movePct".into(), num_json(num(g("movePct"))));
            let w = num(g("windowMin")).filter(|x| *x != 0.0).unwrap_or(60.0);
            o.insert("windowMin".into(), js::num(w.clamp(5.0, 1440.0)));
        }
        "notification" => {
            o.insert("app".into(), json!(clip(g("app"), 120)));
            o.insert("contains".into(), json!(clip(g("contains"), 200)));
        }
        "app" => {
            o.insert("app".into(), json!(clip(g("app"), 120)));
        }
        "file" => {
            o.insert("folder".into(), json!(clip(g("folder"), 400)));
            let p = clip(g("pattern"), 80);
            o.insert("pattern".into(), json!(if p.is_empty() { "*".to_owned() } else { p }));
            let src = js::as_str(g("source"))
                .filter(|s| matches!(*s, "folder" | "downloads" | "screenshots"))
                .unwrap_or("folder");
            o.insert("source".into(), json!(src));
        }
        "remote" => {
            o.insert("name".into(), json!(clip(g("name"), 60)));
        }
        _ => {}
    }
    o
}

/// A trigger in the v2 shape, its config cleaned for its type (`cleanTrigger`). Unknown types are kept as they are
/// (a newer Atlas made them) but never fire here. `now` and `zone` only matter for a schedule written in words that
/// says "weekly" (it runs on today's weekday).
pub fn clean_trigger(t: &Value, i: usize, now: i64, zone: &Zone) -> Value {
    let ty = clip(t.get("type"), 30);
    let raw = match t.get("config") {
        Some(c @ (Value::Object(_) | Value::Array(_))) => c.clone(),
        _ => json!({}),
    };
    let config = if type_def(&ty).is_some() {
        let mut o = Obj::new();
        o.insert("v".into(), json!(V));
        for (k, v) in clean_config(&ty, &raw, now, zone) {
            o.insert(k, v);
        }
        o.insert("goal".into(), json!(clip(raw.get("goal"), 1000)));
        let ph = num(raw.get("perHour")).filter(|x| *x != 0.0).unwrap_or(12.0);
        o.insert("perHour".into(), js::num(ph.clamp(1.0, 120.0)));
        Value::Object(o)
    } else {
        raw
    };
    let id = clip(t.get("id"), 60);
    json!({
        "id": if id.is_empty() { format!("tr-{i}") } else { id },
        "type": ty,
        "config": config,
        "enabled": t.get("enabled") != Some(&Value::Bool(false)),
    })
}

/// The trigger in plain words for the bot's settings ("When an email from my bank arrives").
pub fn summary(t: &Value) -> String {
    let ty = js::as_str(t.get("type")).unwrap_or("");
    let empty = json!({});
    let c = t.get("config").filter(|c| js::truthy(Some(c))).unwrap_or(&empty);
    let g = |k: &str| c.get(k);
    let s = |k: &str| js::to_str(g(k));
    match ty {
        "schedule" => {
            if js::truthy(g("schedule")) {
                schedule::describe(g("schedule"))
            } else {
                "On a schedule (not set yet)".into()
            }
        }
        "email" => {
            let mut parts = Vec::new();
            if js::truthy(g("from")) {
                parts.push(format!("from {}", s("from")));
            }
            if js::truthy(g("subject")) {
                parts.push(format!("about “{}”", s("subject")));
            }
            let tail = if js::truthy(g("from")) || js::truthy(g("subject")) { " arrives" } else { "arrives" };
            format!("When an email {}{tail}", parts.join(" "))
        }
        "price" => {
            let mut p = Vec::new();
            let set = |k: &str| g(k).is_some_and(|v| !v.is_null());
            if set("above") {
                p.push(format!("goes above {}", s("above")));
            }
            if set("below") {
                p.push(format!("goes below {}", s("below")));
            }
            if set("movePct") {
                p.push(format!("moves {}% within {} min", s("movePct"), s("windowMin")));
            }
            let sym = if js::truthy(g("symbol")) { s("symbol") } else { "a price".into() };
            let what = if p.is_empty() { "moves".to_owned() } else { p.join(" or ") };
            format!("When {sym} {what}")
        }
        "notification" => {
            let app = if js::truthy(g("app")) { s("app") } else { "an app".into() };
            let contains =
                if js::truthy(g("contains")) { format!(" mentioning “{}”", s("contains")) } else { String::new() };
            format!("When {app} sends a notification{contains}")
        }
        "app" => format!("When you open {}", if js::truthy(g("app")) { s("app") } else { "an app".into() }),
        "file" => {
            let pat = if js::truthy(g("pattern")) && s("pattern") != "*" {
                format!("{} ", s("pattern"))
            } else {
                String::new()
            };
            let place = match js::as_str(g("source")) {
                Some("downloads") => "Downloads".to_owned(),
                Some("screenshots") => "Screenshots".to_owned(),
                _ if js::truthy(g("folder")) => s("folder"),
                _ => "a folder".to_owned(),
            };
            format!("When a new {pat}file appears in {place}")
        }
        "remote" => format!(
            "When your other device sends “{}”",
            if js::truthy(g("name")) { s("name") } else { "an event".into() }
        ),
        "thread" => "When @mentioned in a group chat".into(),
        "link" => "When your other device sends work".into(),
        "manual" => "Only when you start it".into(),
        _ => {
            let name = if js::truthy(t.get("type")) { js::to_str(t.get("type")) } else { "?".into() };
            format!("“{name}” (needs a newer Atlas)")
        }
    }
}

/// The mission goal: the trigger's own goal, then what happened (spec §5).
pub fn goal_for(bot: &Value, t: &Value, ev: &Value) -> String {
    let goal = t.get("config").and_then(|c| c.get("goal"));
    let base = if js::truthy(goal) {
        js::to_str(goal)
    } else if js::truthy(bot.get("instructions")) {
        "Do your job for this:".into()
    } else {
        "Handle this:".into()
    };
    let data = match ev.get("data") {
        Some(Value::Object(d)) => d
            .iter()
            .filter(|(_, v)| !v.is_null() && v.as_str() != Some(""))
            .map(|(k, v)| {
                let text =
                    if matches!(v, Value::Object(_) | Value::Array(_)) { json!(v.to_string()) } else { v.clone() };
                format!("{k}: {}", clip(Some(&text), 300))
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };
    let data = if data.is_empty() { String::new() } else { format!("\n{data}") };
    format!("{base}\n\nWhat happened: {}{data}", clip(ev.get("title"), 300))
}

/// Same event, same key, so one event never starts two missions (both devices may see it).
pub fn event_key(bot_id: &str, trig_id: &str, ev: &Value) -> String {
    let k = if js::truthy(ev.get("key")) { ev.get("key") } else { ev.get("title") };
    format!("{bot_id}|{trig_id}|{}", clip(k, 200))
}

/// The key both devices claim in the cloud before starting the mission.
pub fn claim_key(bot_id: &str, trig_id: &str, ev: &Value) -> String {
    if js::truthy(ev.get("claim")) {
        event_key(bot_id, trig_id, &json!({ "key": ev["claim"] }))
    } else {
        event_key(bot_id, trig_id, ev)
    }
}

/// `{ ...o, [k]: v }` where `v` may be `undefined` (then JSON leaves the key out, as JavaScript does).
fn put(o: &mut Obj, k: &str, v: Option<&Value>) {
    match v {
        Some(v) => {
            o.insert(k.to_owned(), v.clone());
        }
        None => {
            o.shift_remove(k);
        }
    }
}

fn obj_of(v: Option<&Value>) -> Obj {
    match v {
        Some(Value::Object(o)) => o.clone(),
        _ => Obj::new(),
    }
}

/// (fresh, state): whether `key` hasn't been seen in the last three days; remembers it. Keeps at most 2000 keys.
pub fn dedupe(state: &Value, key: &str, now: i64) -> (bool, Value) {
    let mut seen = obj_of(state.get("seen"));
    seen.retain(|_, at| (now as f64) - js::to_num(Some(at)) <= DEDUPE_MS as f64);
    let fresh = !seen.contains_key(key);
    seen.insert(key.to_owned(), json!(now));
    if seen.len() > 2000 {
        let mut keys: Vec<(String, f64)> = seen.iter().map(|(k, v)| (k.clone(), js::to_num(Some(v)))).collect();
        keys.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for (k, _) in keys.iter().take(keys.len() - 2000) {
            seen.shift_remove(k);
        }
    }
    let mut out = obj_of(Some(state));
    out.insert("seen".into(), Value::Object(seen));
    (fresh, Value::Object(out))
}

/// (ok, state): at most `per_hour` missions an hour from one trigger, and at least a minute apart.
pub fn rate_allow(state: &Value, trig_key: &str, per_hour: f64, now: i64) -> (bool, Value) {
    let mut hits: Vec<Value> = js::arr(state.get("hits").and_then(|h| h.get(trig_key)))
        .iter()
        .filter(|at| (now as f64) - js::to_num(Some(at)) < 3_600_000.0)
        .cloned()
        .collect();
    let ok =
        (hits.len() as f64) < per_hour && hits.last().is_none_or(|l| (now as f64) - js::to_num(Some(l)) >= 60_000.0);
    if ok {
        hits.push(json!(now));
    }
    let mut all = obj_of(state.get("hits"));
    all.insert(trig_key.to_owned(), Value::Array(hits));
    let mut out = obj_of(Some(state));
    out.insert("hits".into(), Value::Object(all));
    (ok, Value::Object(out))
}

/// `here` when this device (`phone` or `pc`) should run the bot's mission; `queue` to leave it for its home device.
pub fn where_(bot: &Value, device: &str) -> &'static str {
    let home = if js::truthy(bot.get("home")) { js::to_str(bot.get("home")) } else { "any".into() };
    if home == "any" || home == device { "here" } else { "queue" }
}

/// Honest label for a bot whose triggers can only run on one device.
pub fn awake_label(bot: &Value) -> &'static str {
    let any = js::arr(bot.get("triggers"))
        .iter()
        .any(|t| js::truthy(t.get("enabled")) && t.get("type").and_then(Value::as_str) != Some("manual"));
    if !any {
        return "";
    }
    match js::as_str(bot.get("home")) {
        Some("phone") => "Runs when your phone is awake",
        Some("pc") => "Runs when your laptop is on and Atlas is open",
        _ => "Runs when your phone or laptop is awake",
    }
}

/// Whether a trigger of this type can be watched on `device` (phone notifications only exist on the phone).
pub fn watchable(ty: &str, device: &str) -> bool {
    type_def(ty).is_some_and(|d| d.2 == "any" || d.2 == device)
}

/// (fire: the slot's time or `None`, state): one firing per due slot, even after a long sleep.
pub fn schedule_due(state: &Value, sched: Option<&Value>, now: i64, zone: &Zone) -> (Option<i64>, Value) {
    let Some(sched) = sched.filter(|s| js::truthy(Some(s))) else {
        return (None, if js::truthy(Some(state)) { state.clone() } else { json!({}) });
    };
    let mut s = obj_of(Some(state));
    if !js::truthy(s.get("nextAt")) {
        s.insert("nextAt".into(), json!(schedule::next_run(Some(sched), now, zone)));
        return (None, Value::Object(s));
    }
    let next_at = js::to_num(s.get("nextAt"));
    if (now as f64) < next_at {
        return (None, Value::Object(s));
    }
    s.insert("nextAt".into(), json!(schedule::next_run(Some(sched), now, zone)));
    s.insert("lastAt".into(), json!(now));
    (Some(next_at as i64), Value::Object(s))
}

/// (events, state) for a new look at the mailbox (`messages`: `[{uid, from, subject, unread, id}]`, any order).
/// The first look only sets the baseline (no flood of old mail).
pub fn email_events(state: &Value, messages: &[Value], cfg: &Value) -> (Vec<Value>, Value) {
    let uid = |m: &Value| js::to_num(m.get("uid"));
    let list: Vec<&Value> = messages.iter().filter(|m| uid(m).is_finite()).collect();
    let top = list.iter().fold(0.0_f64, |a, m| a.max(uid(m)));
    let base = |last_uid: f64| {
        let mut o = Obj::new();
        o.insert("lastUid".into(), js::num(last_uid));
        put(&mut o, "folder", cfg.get("folder"));
        Value::Object(o)
    };
    let last = state.get("lastUid").filter(|v| !v.is_null());
    if last.is_none() || !js::strict_eq(state.get("folder"), cfg.get("folder")) {
        return (vec![], base(top));
    }
    let last = js::to_num(last);
    let froms = words(cfg.get("from"));
    let subs = words(cfg.get("subject"));
    let unread_only = js::truthy(cfg.get("unreadOnly"));
    let mut picked: Vec<&Value> = list
        .iter()
        .copied()
        .filter(|m| uid(m) > last)
        .filter(|m| !unread_only || m.get("unread") != Some(&Value::Bool(false)))
        .filter(|m| froms.is_empty() || froms.iter().any(|f| lc(m.get("from")).contains(f.as_str())))
        .filter(|m| subs.is_empty() || subs.iter().any(|w| lc(m.get("subject")).contains(w.as_str())))
        .collect();
    picked.sort_by(|a, b| uid(a).partial_cmp(&uid(b)).unwrap_or(std::cmp::Ordering::Equal));
    let fs = js::to_str(cfg.get("folder"));
    let events = picked
        .iter()
        .map(|m| {
            let from = clip(m.get("from"), 120);
            let subject = clip(m.get("subject"), 160);
            json!({
                "type": "email",
                "key": format!("{fs}:{}", js::to_str(m.get("uid"))),
                "title": format!("New email from {}: {}", if from.is_empty() { "someone" } else { &from }, if subject.is_empty() { "(no subject)" } else { &subject }),
                "data": {
                    "email_id": if js::truthy(m.get("id")) { m["id"].clone() } else { Value::Null },
                    "from": if js::truthy(m.get("from")) { m["from"].clone() } else { json!("") },
                    "subject": if js::truthy(m.get("subject")) { m["subject"].clone() } else { json!("") },
                },
            })
        })
        .collect();
    (events, base(last.max(top)))
}

/// (events, state) for one new price: crossings only (the first look never fires), and a % move against a reference
/// that resets each window. A level re-arms once the price is 0.2% back on the other side.
pub fn price_events(state: &Value, price: &Value, now: i64, cfg: &Value) -> (Vec<Value>, Value) {
    let p = js::to_num(Some(price));
    if !p.is_finite() || p <= 0.0 {
        return (vec![], if js::truthy(Some(state)) { state.clone() } else { json!({}) });
    }
    let mut s = Obj::new();
    s.insert("armedAbove".into(), json!(true));
    s.insert("armedBelow".into(), json!(true));
    for (k, v) in obj_of(Some(state)) {
        s.insert(k, v);
    }
    let level = |k: &str| cfg.get(k).filter(|v| !v.is_null()).map(|v| js::to_num(Some(v)));
    let (above, below, move_pct) = (level("above"), level("below"), level("movePct"));
    let sym = if js::truthy(cfg.get("symbol")) { js::to_str(cfg.get("symbol")) } else { "the price".into() };
    let symbol = cfg.get("symbol").cloned().unwrap_or(Value::Null);
    let pv = js::num(p);
    let ps = js::num_str(p);
    let mut events = Vec::new();
    if s.get("last").is_none_or(Value::is_null) {
        s.insert("last".into(), pv.clone());
        s.insert("ref".into(), pv);
        s.insert("refAt".into(), json!(now));
        s.insert("armedAbove".into(), json!(!above.is_some_and(|a| p >= a)));
        s.insert("armedBelow".into(), json!(!below.is_some_and(|b| p <= b)));
        return (events, Value::Object(s));
    }
    let last = js::to_num(s.get("last"));
    let armed = |s: &Obj, k: &str| js::truthy(s.get(k));
    if let Some(a) = above {
        let a_s = js::num_str(a);
        if armed(&s, "armedAbove") && last < a && p >= a {
            events.push(json!({ "type": "price", "key": format!("above:{a_s}:{now}"), "claim": format!("above:{a_s}"),
                "title": format!("{sym} went above {a_s} (now {ps})"), "data": { "symbol": symbol, "price": js::num(p), "level": js::num(a) } }));
            s.insert("armedAbove".into(), json!(false));
        } else if !armed(&s, "armedAbove") && p < a * (1.0 - HYSTERESIS) {
            s.insert("armedAbove".into(), json!(true));
        }
    }
    if let Some(b) = below {
        let b_s = js::num_str(b);
        if armed(&s, "armedBelow") && last > b && p <= b {
            events.push(json!({ "type": "price", "key": format!("below:{b_s}:{now}"), "claim": format!("below:{b_s}"),
                "title": format!("{sym} went below {b_s} (now {ps})"), "data": { "symbol": symbol, "price": js::num(p), "level": js::num(b) } }));
            s.insert("armedBelow".into(), json!(false));
        } else if !armed(&s, "armedBelow") && p > b * (1.0 + HYSTERESIS) {
            s.insert("armedBelow".into(), json!(true));
        }
    }
    if let Some(mp) = move_pct.filter(|m| *m > 0.0) {
        let window = js::to_num(cfg.get("windowMin"));
        if (now as f64) - js::to_num(s.get("refAt")) > window * 60_000.0 {
            s.insert("ref".into(), s.get("last").cloned().unwrap_or(Value::Null));
            s.insert("refAt".into(), json!(now));
        }
        let r = js::to_num(s.get("ref"));
        let pct = (p - r) / r * 100.0;
        if pct.abs() >= mp {
            let fixed = js::to_fixed(pct, 2);
            events.push(json!({ "type": "price", "key": format!("move:{now}"), "claim": "move",
                "title": format!("{sym} moved {}{fixed}% (from {} to {ps})", if pct > 0.0 { "+" } else { "" }, js::to_str(s.get("ref"))),
                "data": { "symbol": symbol, "price": js::num(p), "from": s.get("ref").cloned().unwrap_or(Value::Null), "pct": js::num(js::str_to_num(&fixed)) } }));
            s.insert("ref".into(), js::num(p));
            s.insert("refAt".into(), json!(now));
        }
    }
    s.insert("last".into(), js::num(p));
    (events, Value::Object(s))
}

/// Whether a phone notification (`{pkg, app, title, text}`) matches: the app by package or by name in part; any of
/// the "contains" words in its title or text.
pub fn notification_matches(cfg: &Value, n: &Value) -> bool {
    if !js::truthy(Some(n)) {
        return false;
    }
    let app = js::trim(&lc(cfg.get("app"))).to_owned();
    if !app.is_empty() && lc(n.get("pkg")) != app && !lc(n.get("app")).contains(&app) {
        return false;
    }
    let ws = words(cfg.get("contains"));
    let body = js::lower(&format!("{} {}", js::str_or_empty(n.get("title")), js::str_or_empty(n.get("text"))));
    ws.is_empty() || ws.iter().any(|w| body.contains(w.as_str()))
}

/// A notification as an event. The same words again in a later hour are a new notification; a re-post within the
/// hour isn't.
pub fn notification_event(n: &Value, at: i64) -> Value {
    let hour = (at as f64 / 3_600_000.0).floor();
    let app = if js::truthy(n.get("app")) { n.get("app") } else { n.get("pkg") };
    let text = if js::truthy(n.get("text")) { format!(" — {}", clip(n.get("text"), 200)) } else { String::new() };
    json!({
        "type": "notification",
        "key": format!("{}:{}:{}:{}", js::to_str(n.get("pkg")), clip(n.get("title"), 80), clip(n.get("text"), 120), js::num_str(hour)),
        "title": format!("{}: {}{text}", js::to_str(app), clip(n.get("title"), 120)),
        "data": {
            "app": app.cloned().unwrap_or(Value::Null),
            "title": if js::truthy(n.get("title")) { n["title"].clone() } else { json!("") },
            "text": if js::truthy(n.get("text")) { n["text"].clone() } else { json!("") },
        },
    })
}

/// Whether an app opening (`{pkg, app}`) matches; an empty app never fires (it would fire on everything).
pub fn app_matches(cfg: &Value, o: &Value) -> bool {
    let app = js::trim(&lc(cfg.get("app"))).to_owned();
    if !js::truthy(Some(o)) || app.is_empty() {
        return false;
    }
    lc(o.get("pkg")) == app || lc(o.get("app")).contains(&app)
}

/// One app opening, as an event (de-duplicated per minute).
pub fn app_event(o: &Value, at: i64) -> Value {
    let minute = (at as f64 / 60_000.0).floor();
    let app = if js::truthy(o.get("app")) { o.get("app") } else { o.get("pkg") };
    json!({
        "type": "app",
        "key": format!("{}:{}", js::to_str(o.get("pkg")), js::num_str(minute)),
        "title": format!("You opened {}", js::to_str(app)),
        "data": { "app": app.cloned().unwrap_or(Value::Null), "pkg": o.get("pkg").cloned().unwrap_or(Value::Null) },
    })
}

fn is_line_end(u: u16) -> bool {
    matches!(u, 0x0A | 0x0D | 0x2028 | 0x2029)
}

fn fixed_eq(pat: &[u16], text: &[u16]) -> bool {
    pat.len() == text.len() && pat.iter().zip(text).all(|(&pc, &nc)| pc == 0x3F || pc == nc)
}

fn kmp_table(needle: &[u16]) -> Vec<usize> {
    let mut lps = vec![0usize; needle.len()];
    let mut matched = 0usize;
    let mut idx = 1usize;
    while idx < needle.len() {
        if needle[idx] == needle[matched] {
            matched += 1;
            lps[idx] = matched;
            idx += 1;
        } else if matched > 0 {
            matched = lps[matched - 1];
        } else {
            idx += 1;
        }
    }
    lps
}

fn kmp_find_from(hay: &[u16], needle: &[u16], lps: &[usize], start: usize) -> Option<usize> {
    let mut hi = start;
    let mut ni = 0usize;
    while hi < hay.len() {
        if hay[hi] == needle[ni] {
            hi += 1;
            ni += 1;
            if ni == needle.len() {
                return Some(hi - ni);
            }
        } else if ni > 0 {
            ni = lps[ni - 1];
        } else {
            hi += 1;
        }
    }
    None
}

fn find_fixed(hay: &[u16], needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if hay.len() < needle.len() {
        return None;
    }
    let lead_q = needle.iter().take_while(|&&u| u == 0x3F).count();
    if lead_q == needle.len() {
        return Some(0);
    }
    let trail_q = needle.iter().rev().take_while(|&&u| u == 0x3F).count();
    let core = &needle[lead_q..needle.len() - trail_q];
    let search_hay = &hay[lead_q..hay.len() - trail_q];

    // Longest literal run (no `?`) inside `core`, used as a KMP anchor when long enough.
    let (mut best_off, mut best_len) = (0usize, 0usize);
    let mut cur_start = 0usize;
    for (idx, &unit) in core.iter().enumerate() {
        if unit == 0x3F {
            if idx - cur_start > best_len {
                best_off = cur_start;
                best_len = idx - cur_start;
            }
            cur_start = idx + 1;
        }
    }
    if core.len() - cur_start > best_len {
        best_off = cur_start;
        best_len = core.len() - cur_start;
    }

    if best_len == core.len() {
        if core.len() >= 16 {
            let lps = kmp_table(core);
            return kmp_find_from(search_hay, core, &lps, 0);
        }
        let first = core[0];
        let last = core[core.len() - 1];
        return (0..=search_hay.len() - core.len()).find(|&pos| {
            search_hay[pos] == first
                && search_hay[pos + core.len() - 1] == last
                && &search_hay[pos..pos + core.len()] == core
        });
    }

    if best_len >= 8 {
        let anchor = &core[best_off..best_off + best_len];
        let tail_after_anchor = core.len() - best_off - best_len;
        let anchor_hay = &search_hay[best_off..search_hay.len() - tail_after_anchor];
        let lps = kmp_table(anchor);
        let mut from = 0usize;
        while from < anchor_hay.len() {
            let pos = kmp_find_from(anchor_hay, anchor, &lps, from)?;
            if fixed_eq(core, &search_hay[pos..pos + core.len()]) {
                return Some(pos);
            }
            from = pos + 1;
        }
        return None;
    }

    let first = core[0];
    let last = core[core.len() - 1];
    (0..=search_hay.len() - core.len()).find(|&pos| {
        search_hay[pos] == first
            && search_hay[pos + core.len() - 1] == last
            && fixed_eq(core, &search_hay[pos..pos + core.len()])
    })
}

fn glob_match_line(pat: &[u16], name: &[u16]) -> bool {
    let Some(first_star) = pat.iter().position(|&u| u == 0x2A) else {
        return fixed_eq(pat, name);
    };
    let last_star = pat.iter().rposition(|&u| u == 0x2A).unwrap_or(first_star);
    let prefix = &pat[..first_star];
    let suffix = &pat[last_star + 1..];
    if name.len() < prefix.len() + suffix.len() {
        return false;
    }
    if !fixed_eq(prefix, &name[..prefix.len()]) || !fixed_eq(suffix, &name[name.len() - suffix.len()..]) {
        return false;
    }
    if first_star < last_star {
        let mut rem = &name[prefix.len()..name.len() - suffix.len()];
        for mid in pat[first_star + 1..last_star].split(|&u| u == 0x2A).filter(|chunk| !chunk.is_empty()) {
            let Some(pos) = find_fixed(rem, mid) else {
                return false;
            };
            rem = &rem[pos + mid.len()..];
        }
    }
    true
}

/// "*.pdf", "report*", "*" → whether `name` matches (case-insensitive).
///
/// The same answer as trigrules.js, whose pattern becomes the regex `^…$` with `*` → `.*` and `?` → `.`: both
/// lowercased, `?` one UTF-16 unit and `*` any run of them, neither crossing a line terminator (JavaScript's `.`).
/// Splits both sides on line terminators (which neither wildcard can cross) and greedily matches each `*`-separated
/// chunk left-to-right with prefix/suffix checks and KMP-anchored literal scanning (linear in typical cases, zero
/// per-row heap allocations) rather than compiling a regex from user text.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p0 = js::lower(if pattern.is_empty() { "*" } else { pattern });
    let p = js::trim(&p0);
    let p: Vec<u16> = if p.is_empty() { "*" } else { p }.encode_utf16().collect();
    let n: Vec<u16> = js::lower(name).encode_utf16().collect();
    let mut ps = p.as_slice();
    let mut ns = n.as_slice();
    loop {
        let pi = ps.iter().position(|&u| is_line_end(u));
        let ni = ns.iter().position(|&u| is_line_end(u));
        match (pi, ni) {
            (Some(pi), Some(ni)) => {
                if ps[pi] != ns[ni] || !glob_match_line(&ps[..pi], &ns[..ni]) {
                    return false;
                }
                ps = &ps[pi + 1..];
                ns = &ns[ni + 1..];
            }
            (None, None) => return glob_match_line(ps, ns),
            _ => return false,
        }
    }
}

/// (events, state) for a new listing of the watched folder (`[{name, size, mtime, path}]`). A file fires once it's
/// new (not there at the first look) and its size and time have stopped changing for [`SETTLE_MS`].
pub fn file_events(state: &Value, listing: &[Value], now: i64, cfg: &Value) -> (Vec<Value>, Value) {
    let pattern = js::str_or_empty(cfg.get("pattern"));
    let items: Vec<&Value> = listing
        .iter()
        .filter(|f| {
            js::truthy(Some(f)) && js::truthy(f.get("name")) && glob_match(&pattern, &js::to_str(f.get("name")))
        })
        .collect();
    let entry = |f: &Value, done: bool| {
        let mut o = Obj::new();
        put(&mut o, "size", f.get("size"));
        put(&mut o, "mtime", f.get("mtime"));
        o.insert("done".into(), json!(done));
        o.insert("since".into(), json!(now));
        Value::Object(o)
    };
    if !js::truthy(Some(state)) || !js::truthy(state.get("base")) {
        let mut known = Obj::new();
        for f in &items {
            known.insert(js::to_str(f.get("name")), entry(f, true));
        }
        return (vec![], json!({ "base": true, "known": known }));
    }
    let mut known = obj_of(state.get("known"));
    let mut events = Vec::new();
    for f in &items {
        let name = js::to_str(f.get("name"));
        let k = known.get(&name).cloned();
        let changed = match &k {
            None => true,
            Some(k) => !js::strict_eq(k.get("size"), f.get("size")) || !js::strict_eq(k.get("mtime"), f.get("mtime")),
        };
        if changed {
            let done = k.as_ref().is_some_and(|k| js::truthy(k.get("done")));
            known.insert(name, entry(f, done));
            continue;
        }
        let Some(k) = k else { continue };
        if !js::truthy(k.get("done")) && (now as f64) - js::to_num(k.get("since")) >= SETTLE_MS as f64 {
            let mut k2 = obj_of(Some(&k));
            k2.insert("done".into(), json!(true));
            known.insert(name.clone(), Value::Object(k2));
            events.push(json!({
                "type": "file",
                "key": format!("{name}:{}:{}", js::to_str(f.get("size")), js::to_str(f.get("mtime"))),
                "title": format!("New file: {name}"),
                "data": { "file": name, "path": if js::truthy(f.get("path")) { f["path"].clone() } else { Value::Null }, "size": f.get("size").cloned().unwrap_or(Value::Null) },
            }));
        }
    }
    let names: Vec<String> = items.iter().map(|f| js::to_str(f.get("name"))).collect();
    known.retain(|k, _| names.contains(k));
    (events, json!({ "base": true, "known": known }))
}
