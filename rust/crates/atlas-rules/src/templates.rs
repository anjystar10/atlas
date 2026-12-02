//! Ready-made standing bots (templates): making a bot from one, matching a request to one, and checking that every
//! template makes a valid standing bot.
//!
//! From `desktop/renderer/bottemplates.js` and `BotTemplates.kt`. The list itself is data: the PC's `TEMPLATES`,
//! written for the phone to `app/src/main/assets/bot-templates.json` (a test keeps them equal); these rules take it.

use crate::bots::{self, normalize_bot};
use crate::js::{self, js_re};
use crate::schedule;
use crate::triggers;
use crate::when::Zone;
use serde_json::{Map, Value, json};

/// What the user chose when making a bot from a template.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Opts {
    /// Its name (else the template's).
    pub name: Option<String>,
    /// A schedule in words, replacing the template's.
    pub schedule: Option<String>,
    /// The scheduled mission's goal.
    pub goal: Option<String>,
    /// More instructions from the user.
    pub extra_instructions: Option<String>,
    /// "user" when the user made it; anything else is Atlas.
    pub created_by: Option<String>,
}

/// A standing bot (the v2 shape) from template `t`, as `bottemplates.js` `instantiate` makes it.
pub fn instantiate(t: &Value, opts: &Opts, now: i64, id: &str, zone: &Zone) -> Value {
    let mut trigs: Vec<Value> = js::arr(t.get("triggers")).to_vec();
    let sched_text = opts.schedule.as_deref().filter(|s| !s.is_empty());
    let goal = opts.goal.as_deref().filter(|s| !s.is_empty());
    if sched_text.is_some() || goal.is_some() {
        let at = trigs.iter().position(|x| x.get("type").and_then(Value::as_str) == Some("schedule"));
        let at = at.unwrap_or_else(|| {
            trigs.insert(0, json!({ "id": "tr-1", "type": "schedule", "enabled": true, "config": { "schedule": sched_text.unwrap_or("every day at 9am"), "goal": "" } }));
            0
        });
        let tr = &mut trigs[at];
        if let Some(s) = sched_text {
            tr["config"]["schedule"] = json!(s);
            tr["enabled"] = json!(true);
        }
        if let Some(g) = goal {
            tr["config"]["goal"] = json!(js::take(g, 1000));
        }
    }
    for tr in &mut trigs {
        if tr.get("type").and_then(Value::as_str) == Some("schedule") {
            let words = js::str_or_empty(tr.get("config").and_then(|c| c.get("schedule")));
            if let Some(p) = schedule::parse(&words, now, zone).filter(|p| !js::truthy(p.get("error"))) {
                tr["config"]["parsed"] = p;
            }
        }
    }
    let base = js::str_unless_null(t.get("instructions"));
    let instructions = match opts.extra_instructions.as_deref().filter(|s| !s.is_empty()) {
        Some(x) => format!("{base}\n\nFrom the user when this bot was made: {}", js::take(x, 600)),
        None => base,
    };
    let (minutes, calls, money) = bots::DEFAULT_BUDGET;
    let name = opts
        .name
        .as_deref()
        .filter(|s| !s.is_empty())
        .map_or_else(|| t.get("name").cloned().unwrap_or(Value::Null), |n| json!(n));
    let bot = json!({
        "v": 2, "id": id, "name": name, "role": t.get("role"), "instructions": instructions, "icon": t.get("icon"), "home": t.get("home"),
        "access": t.get("access").cloned().unwrap_or_else(|| json!({})), "triggers": trigs,
        "budget": { "minutesPerDay": minutes, "callsPerDay": calls, "moneyPerDay": money },
        "notes": [], "log": [], "state": "active",
        "createdBy": if opts.created_by.as_deref() == Some("user") { "user" } else { "atlas" },
        "template": { "id": t.get("id"), "tv": t.get("tv") },
    });
    normalize_bot(&bot, now, id)
}

js_re!(NOT_WORDY, r"[^a-z0-9#@ ]+", "g");
js_re!(SPACES, r"\s+", "g");

fn words(s: &str) -> Vec<String> {
    js::split(&SPACES, &js::replace_all(&NOT_WORDY, &js::lower(s), " "))
        .into_iter()
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The templates that fit a request, best first, as (index into `templates`, score): phrases count 3, words 1.
pub fn match_templates(request: &str, templates: &[Value]) -> Vec<(usize, i64)> {
    let text = format!(" {} ", js::replace_all(&SPACES, &js::replace_all(&NOT_WORDY, &js::lower(request), " "), " "));
    let w = words(request);
    let mut out: Vec<(usize, i64)> = Vec::new();
    for (i, t) in templates.iter().enumerate() {
        let m = t.get("match");
        let mut score = 0;
        for p in js::arr(m.and_then(|m| m.get("phrases"))) {
            if text.contains(&format!(" {} ", js::to_str(Some(p)))) {
                score += 3;
            }
        }
        for x in js::arr(m.and_then(|m| m.get("words"))) {
            if w.contains(&js::to_str(Some(x))) {
                score += 1;
            }
        }
        if score > 0 {
            out.push((i, score));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

js_re!(
    SCHED_IN,
    r"\b(every\s+[a-z0-9: ]+?|daily(?:\s+at\s+[a-z0-9: ]+)?|each\s+(?:day|morning|evening|night|week)[a-z0-9: ]*?)(?=$|[.,;!?]| and | to | then )"
);
js_re!(EACH, r"^each\s+");
js_re!(PLAIN_DAY, r"^every (day|morning|evening|night)$");

/// The schedule a request asks for ("every day", "every weekday at 8am"…) as (words, parsed), or `None`.
pub fn schedule_in(request: &str, now: i64, zone: &Zone) -> Option<(String, Value)> {
    let t = js::lower(request);
    let m = js::exec(&SCHED_IN, &t)?;
    let mut s = js::replace(&EACH, js::trim(m[1].unwrap_or("")), false, "every ");
    if js::test(&PLAIN_DAY, &s) || s == "daily" {
        let part = if s.contains("morning") {
            "at 8am"
        } else if s.contains("evening") {
            "at 6pm"
        } else if s.contains("night") {
            "at 9pm"
        } else {
            ""
        };
        s = if part.is_empty() { "every day".into() } else { format!("every day {part}") };
    }
    let parsed = schedule::parse(&s, now, zone).filter(|p| !js::truthy(p.get("error")))?;
    Some((s, parsed))
}

/// Everything wrong with a template list: duplicate ids, a template that doesn't make a complete standing bot
/// (access outside off/read/write, an unknown trigger type, no budget), or a trigger setting its type would drop.
pub fn validate(templates: &[Value], now: i64) -> Vec<String> {
    let mut problems = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let utc = Zone::utc();
    for t in templates {
        let id = js::to_str(t.get("id"));
        if ids.contains(&id) {
            problems.push(format!("duplicate {id}"));
        }
        ids.push(id.clone());
        let bot =
            instantiate(t, &Opts { created_by: Some("user".into()), ..Opts::default() }, now, &format!("b-{id}"), &utc);
        if bot["v"] != json!(2)
            || bot["id"] != json!(format!("b-{id}"))
            || bot["name"] != t["name"]
            || bot["createdBy"] != "user"
        {
            problems.push(format!("{id}: the bot record is incomplete"));
        }
        for cap in bots::cap_ids() {
            if !matches!(bot["access"][cap].as_str(), Some("off" | "read" | "write")) {
                problems.push(format!("{id}: access {cap}"));
            }
        }
        for tr in js::arr(bot.get("triggers")) {
            let ty = js::to_str(tr.get("type"));
            if !triggers::TYPES.iter().any(|x| x.0 == ty) {
                problems.push(format!("{id}: trigger type {ty}"));
            }
        }
        if !(js::to_num(bot["budget"].get("minutesPerDay")) > 0.0 && js::to_num(bot["budget"].get("callsPerDay")) > 0.0)
        {
            problems.push(format!("{id}: no budget"));
        }
        for tr in js::arr(t.get("triggers")) {
            let cleaned = triggers::clean_trigger(tr, 0, now, &utc);
            let mut kept: Vec<String> =
                cleaned["config"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
            kept.extend(["schedule", "parsed", "text"].map(str::to_owned));
            if let Some(Value::Object(cfg)) = tr.get("config") {
                for k in cfg.keys().filter(|k| !kept.contains(k)) {
                    problems.push(format!(
                        "{id}/{}: \"{k}\" isn't a setting of a {} trigger",
                        js::to_str(tr.get("id")),
                        js::to_str(tr.get("type"))
                    ));
                }
            }
        }
    }
    let _ = Map::<String, Value>::new();
    problems
}
