//! Autonomy at run time: whether an action just happens, happens with 10 seconds to Undo, waits for the user's OK, or
//! never happens; and what the user's OK changes afterwards.
//!
//! The rules are [`atlas_rules::autonomy`] (phase 1, proven by `tools/autonomy-fixtures.json`); this module only
//! reads and writes the policy they work on. The policy lives in the app's synced bot store (the phone's
//! `BotExtras.policy`, the PC's `botx.json`), so it travels between devices: the runtime reads it from the app, applies
//! a rule, and hands the new policy back to be stored. Nothing here can make Atlas ask less on its own: grants are only
//! made from the user's own tap or words ([`grant`] is called from `approve`, which only the app's UI handlers and the
//! user's own consent reach), and `make_grant` refuses the high kinds and money outright.
//!
//! From the phone's `Autonomy.kt` and the PC's `botx.js` (`autonomy`).

use crate::host::Host;
use crate::text;
use atlas_rules::autonomy::{self as rules, Ctx, Decision, Grant, Policy, Where};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

fn strs(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a.iter().map(|x| text::as_text(Some(x))).filter(|s| !s.is_empty()).collect(),
        _ => Vec::new(),
    }
}

fn map(v: Option<&Value>) -> BTreeMap<String, String> {
    match v {
        Some(Value::Object(o)) => o.iter().map(|(k, v)| (k.clone(), text::as_text(Some(v)))).collect(),
        _ => BTreeMap::new(),
    }
}

fn nul(o: &Value, k: &str) -> Option<String> {
    match o.get(k) {
        None | Some(Value::Null) => None,
        v => Some(text::as_text(v)),
    }
}

fn grant_of(g: &Value) -> Grant {
    Grant {
        kind: text::field(g, "kind"),
        scope: text::field(g, "scope"),
        bot_id: nul(g, "botId"),
        mission_id: nul(g, "missionId"),
        day: nul(g, "day"),
        at: crate::job::int_of(g.get("at")),
    }
}

fn grant_json(g: &Grant) -> Value {
    let mut o = Map::new();
    o.insert("kind".into(), json!(g.kind));
    o.insert("scope".into(), json!(g.scope));
    o.insert("at".into(), json!(g.at));
    if let Some(d) = &g.day {
        o.insert("day".into(), json!(d));
    }
    if let Some(b) = &g.bot_id {
        o.insert("botId".into(), json!(b));
    }
    if let Some(m) = &g.mission_id {
        o.insert("missionId".into(), json!(m));
    }
    Value::Object(o)
}

/// The policy JSON (both apps' shape) as the rules' type.
pub fn policy_of(p: &Value) -> Policy {
    Policy {
        level: nul(p, "level"),
        bot_levels: map(p.get("botLevels")),
        grants: match p.get("grants") {
            Some(Value::Array(a)) => a.iter().filter(|g| g.is_object()).map(grant_of).collect(),
            _ => Vec::new(),
        },
        modes: map(p.get("modes")),
        recipients: strs(p.get("recipients")),
        suggested: strs(p.get("suggested")),
    }
}

/// Today as the grants count it (`YYYY-MM-DD`, local).
pub fn today(now: i64, offset_min: i64) -> String {
    atlas_rules::bots::day_of(now, offset_min)
}

/// The kind of an action, with what this device knows filled in (who was messaged before, an email draft's
/// recipients).
pub fn kind_for(
    host: &dyn Host,
    tool: Option<&str>,
    args: Option<&Value>,
    category: Option<&str>,
    what: &str,
    money: bool,
) -> &'static str {
    let a: BTreeMap<String, String> = match args {
        Some(Value::Object(o)) => o.iter().map(|(k, v)| (k.clone(), text::as_text(Some(v)))).collect(),
        _ => BTreeMap::new(),
    };
    let (to, reply) = if tool == Some("email_send") {
        a.get("draft_id").and_then(|d| host.draft_recipients(d)).map_or((None, false), |(to, r)| (Some(to), r))
    } else {
        (None, false)
    };
    let ctx = Ctx {
        known: host.policy().map(|p| policy_of(&p).recipients).unwrap_or_default(),
        reply_thread: reply,
        to,
        live: false,
        money,
        what: what.into(),
    };
    rules::kind_for(tool, &a, category, &ctx)
}

/// What to do with one action of `kind` by `bot_id` in mission `mission_id`.
pub fn decide(host: &dyn Host, kind: &str, must_ask: bool, bot_id: &str, mission_id: &str, day: &str) -> Decision {
    let Some(p) = host.policy() else {
        // the user's choices are unknown (it could be "never", or Careful): only they can say
        let d = rules::decide(None, kind, &Where { must_ask: true, ..Where::default() });
        return if d.act == "go" {
            d
        } else {
            Decision { act: "ask", why: "Atlas couldn't read your permissions", ..d }
        };
    };
    let p = policy_of(&p);
    let w = Where {
        must_ask,
        bot_id: Some(bot_id.into()),
        mission_id: Some(mission_id.into()),
        day: Some(day.into()),
        plan_kinds: None,
    };
    rules::decide(Some(&p), kind, &w)
}

/// Makes a standing permission (from the user's own tap or words). `Err(why)` when the rules refuse it (the high
/// kinds, money, free kinds, a missing target).
pub fn grant(
    host: &dyn Host,
    kind: &str,
    scope: &str,
    bot_id: Option<&str>,
    mission_id: Option<&str>,
    day: &str,
    now: i64,
) -> Result<(), String> {
    let g = rules::make_grant(kind, scope, bot_id, mission_id, Some(day), now)?;
    host.update_policy(&mut |p| {
        let list = rules::add_grant(&policy_of(p).grants, g.clone(), Some(day));
        set(p, "grants", Value::Array(list.iter().map(grant_json).collect()));
        set(p, "updatedAt", json!(now));
    });
    Ok(())
}

fn set(p: &mut Value, k: &str, v: Value) {
    if !p.is_object() {
        *p = json!({});
    }
    if let Value::Object(o) = p {
        o.insert(k.into(), v);
    }
}

/// After the user OK'd sending to these people, they're no longer "new" (the last 500 are kept).
pub fn remember_recipients(host: &dyn Host, to: &str, now: i64) {
    let add = rules::recipients_in(to);
    if add.is_empty() {
        return;
    }
    host.update_policy(&mut |p| {
        let mut list = strs(p.get("recipients"));
        for r in &add {
            if !list.contains(r) {
                list.push(r.clone());
            }
        }
        let skip = list.len().saturating_sub(500);
        set(p, "recipients", json!(list[skip..]));
        set(p, "updatedAt", json!(now));
    });
}

/// The user approved this kind: count it, and offer "Always allow this?" once after three.
pub fn approved(host: &dyn Host, kind: &str, now: i64) {
    let mut before = 0;
    host.update_approval_counts(&mut |c| {
        before = crate::job::int_of(c.get(kind));
        set(c, kind, json!(before.saturating_add(1)));
    });
    let (n, offer) =
        rules::after_approval(before, &host.policy().map(|p| policy_of(&p).suggested).unwrap_or_default(), kind);
    if !offer {
        return;
    }
    let mut first = false;
    host.update_policy(&mut |p| {
        let mut s = strs(p.get("suggested"));
        first = !s.iter().any(|x| x == kind);
        if first {
            s.push(kind.into());
            set(p, "suggested", json!(s));
            set(p, "updatedAt", json!(now));
        }
    });
    if first {
        host.offer_always(kind, n);
    }
}

/// The kinds a plan's steps need (approving the whole plan allows these for the mission; high kinds never).
pub fn plan_kinds(steps: &[String]) -> Vec<String> {
    let guess = |t: &str| Some(atlas_rules::approvals::guess_category(t).to_owned());
    rules::plan_kinds_of(steps, Some(&guess))
}
