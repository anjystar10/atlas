//! One mission (or agent) as it is saved in the journal: plain JSON, no secrets, readable by both 0.12 apps.
//!
//! A *mission* is one job a standing bot runs; an *agent* is a mission with a `parent` (docs/BOTS_V2.md §2). Both apps
//! save them in `bots.json` as a list of objects with the same field names; the phone's `BotJob` (`BotJournal.kt`)
//! and the PC's `newJob` (`bots.js`) write a few fields only they use (the phone's `memo` and `suggestPc`, the PC's
//! `handover` and `browser`). This record reads either, keeps every field it doesn't know in [`Job::rest`], and
//! writes them back, so a journal moves between the Rust runtime and the Kotlin or JavaScript one without losing
//! anything: switching back to the old runtime is a reinstall, never a repair (ARCHITECTURE §6).
//!
//! Reading is lenient, as `BotJob.from` is: a field of the wrong type reads as its default instead of losing the
//! whole mission.

use crate::states;
use crate::text;
use serde_json::{Map, Value, json};

/// One step of a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanItem {
    /// What the step is.
    pub text: String,
    /// Ticked off.
    pub done: bool,
    /// 0 = a top step, 1 = a sub-step, …
    pub depth: i64,
}

/// An action that needs (or needed) the user's OK.
#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    /// What would happen, in words (the card's text).
    pub what: String,
    /// The tool it would run; `None` when the bot asked for approval itself.
    pub tool: Option<String>,
    /// The tool's arguments.
    pub args: Option<Value>,
    /// On the phone: what the tapped element said when it was asked (it must still say it when the OK comes).
    pub element_label: Option<String>,
    /// `approved`, `denied` or `undone`, once decided.
    pub decision: Option<String>,
    /// The older approval category (message, purchase, delete…).
    pub category: Option<String>,
    /// Decided by a standing rule (autonomy) rather than a tap.
    pub auto: bool,
    /// Money is involved: no standing rule may allow it.
    pub must_ask: bool,
    /// The autonomy kind.
    pub kind: Option<String>,
    /// When the user was asked (an old ask expires).
    pub asked_at: i64,
    /// This request's own number ([`crate::askid`]); a yes must name it. `None`: asked by an older version.
    pub req: Option<String>,
    /// What the sentence leaves out, shown with it: the whole command, text or email.
    pub detail: String,
    /// The request the user (or their standing rule) said yes to, compared again just before the action runs.
    pub ok: Option<String>,
    /// Fields this version doesn't know (the PC's `riskText`, …).
    pub rest: Map<String, Value>,
}

impl Approval {
    /// A new approval for `what`.
    pub fn new(what: impl Into<String>, tool: Option<String>, args: Option<Value>) -> Self {
        Approval {
            what: what.into(),
            tool,
            args,
            element_label: None,
            decision: None,
            category: None,
            auto: false,
            must_ask: false,
            kind: None,
            asked_at: 0,
            req: None,
            detail: String::new(),
            ok: None,
            rest: Map::new(),
        }
    }

    /// An approval as the journal keeps it.
    pub fn from_value(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        let mut rest = o.clone();
        for k in [
            "what",
            "tool",
            "args",
            "elementLabel",
            "decision",
            "category",
            "auto",
            "mustAsk",
            "kind",
            "askedAt",
            "req",
            "detail",
            "ok",
        ] {
            rest.remove(k);
        }
        Some(Approval {
            what: text::as_text(o.get("what")),
            tool: opt_str(o.get("tool")),
            args: o.get("args").filter(|a| a.is_object()).cloned(),
            element_label: opt_str(o.get("elementLabel")),
            decision: opt_str(o.get("decision")),
            category: opt_str(o.get("category")),
            auto: bool_of(o.get("auto")),
            must_ask: bool_of(o.get("mustAsk")),
            kind: opt_str(o.get("kind")),
            asked_at: int_of(o.get("askedAt")),
            req: opt_str(o.get("req")).filter(|r| !r.is_empty()),
            detail: text::as_text(o.get("detail")),
            ok: opt_str(o.get("ok")),
            rest,
        })
    }

    /// The same, as JSON.
    pub fn to_value(&self) -> Value {
        let mut o = Map::new();
        o.insert("what".into(), json!(self.what));
        o.insert("tool".into(), json!(self.tool));
        o.insert("args".into(), self.args.clone().unwrap_or(Value::Null));
        o.insert("elementLabel".into(), json!(self.element_label));
        o.insert("decision".into(), json!(self.decision));
        o.insert("category".into(), json!(self.category));
        o.insert("auto".into(), json!(self.auto));
        o.insert("mustAsk".into(), json!(self.must_ask));
        o.insert("kind".into(), json!(self.kind));
        o.insert("askedAt".into(), json!(self.asked_at));
        o.insert("req".into(), json!(self.req.as_deref().unwrap_or_default()));
        o.insert("detail".into(), json!(self.detail));
        o.insert("ok".into(), json!(self.ok));
        for (k, v) in &self.rest {
            o.entry(k.clone()).or_insert_with(|| v.clone());
        }
        Value::Object(o)
    }
}

/// What a mission cost: every model call and its tokens (from the provider's usage, else estimated as chars/4).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    /// Model calls.
    pub calls: i64,
    /// Tokens sent.
    pub tokens_in: i64,
    /// Tokens received.
    pub tokens_out: i64,
    /// Working time (the PC keeps it here; the phone writes `workMs`).
    pub ms: i64,
    /// The PC marks estimated token counts.
    pub estimated: bool,
}

/// The checker's verdict so far (docs/BOTS_V2.md §9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verify {
    /// `none`, `checking`, `passed`, `failed` or `skipped`.
    pub status: String,
    /// Checks that found problems.
    pub rounds: i64,
    /// What they found (the last five).
    pub notes: Vec<String>,
}

impl Default for Verify {
    fn default() -> Self {
        Verify { status: "none".into(), rounds: 0, notes: Vec::new() }
    }
}

/// One mission or agent. Field names in the comments are the JSON ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// `id`.
    pub id: String,
    /// `goal`: one line, what to do.
    pub goal: String,
    /// `details`.
    pub details: String,
    /// `createdAt` (ms).
    pub created_at: i64,
    /// `device`: the device running it.
    pub device: String,
    /// `state`: one of [`states::ALL`].
    pub state: String,
    /// `updatedAt` (ms); also written as `updated_ms` for sync.
    pub updated_at: i64,
    /// `history`: every change of state with its time (the last 60).
    pub history: Vec<(i64, String)>,
    /// `plan`.
    pub plan: Vec<PlanItem>,
    /// `notes`: what it found and what's left, kept for the whole job.
    pub notes: Vec<String>,
    /// `steps`: what it did, in plain words (the last 200).
    pub steps: Vec<String>,
    /// `sources`: pages it read.
    pub sources: Vec<String>,
    /// `recent`: the latest tool results, cut short.
    pub recent: Vec<String>,
    /// `toolCalls`.
    pub tool_calls: i64,
    /// `workMs`: time spent working, across restarts.
    pub work_ms: i64,
    /// `provider`: the AI service's name.
    pub provider: Option<String>,
    /// `pending`: set just before an action runs and cleared after; if Atlas dies in between, the outcome is unknown.
    pub pending: Option<String>,
    /// `approval`.
    pub approval: Option<Approval>,
    /// `question`.
    pub question: Option<String>,
    /// `answer`.
    pub answer: Option<String>,
    /// `report`.
    pub report: Option<String>,
    /// `error`.
    pub error: Option<String>,
    /// `retryAt`.
    pub retry_at: i64,
    /// `retries`: failures in a row.
    pub retries: i64,
    /// `current`: what it's doing right now.
    pub current: Option<String>,
    /// `posted`: its report is in the chat.
    pub posted: bool,
    /// `inbox`: the user's messages while it works (the phone writes strings, the PC `{at, text}`).
    pub inbox: Vec<Value>,
    /// `wrapUp`: "wrap up now".
    pub wrap_up: bool,
    /// `specialist`: the standing bot it works as (older name of `bot`).
    pub specialist: Option<String>,
    /// `parent`: the mission or agent that started it.
    pub parent: Option<String>,
    /// `depth`: 0 = mission, 1 = agent, 2 = sub-agent, …
    pub depth: i64,
    /// `children`: its agents and helpers.
    pub children: Vec<String>,
    /// `routine`.
    pub routine: Option<String>,
    /// `maxCalls`: an agent's share of tool steps (0: none).
    pub max_calls: i64,
    /// `maxMs`: an agent's share of time (0: none).
    pub max_ms: i64,
    /// `reported`: a helper whose report its parent has taken in.
    pub reported: bool,
    /// `finishNudged`.
    pub finish_nudged: bool,
    /// `planNudged`.
    pub plan_nudged: bool,
    /// `bot`: its standing bot (`atlas` or none for the general one).
    pub bot: Option<String>,
    /// `source`: `{type, ref, at}`.
    pub source: Value,
    /// `cost`.
    pub cost: Cost,
    /// `dryRun`.
    pub dry_run: bool,
    /// `role`: an ad-hoc agent's role.
    pub role: Option<String>,
    /// `access`: an agent's own capability map (never wider than its parent's).
    pub access: Option<Value>,
    /// `intended`: in a dry run, what it would have done.
    pub intended: Vec<String>,
    /// `budgetStop`: waiting because today's budget is used up.
    pub budget_stop: bool,
    /// `verify`.
    pub verify: Verify,
    /// Every field this version doesn't know (and the device-only ones: `memo`, `suggestPc`, `handover`, `browser`).
    pub rest: Map<String, Value>,
}

/// The fields [`Job`] reads itself; everything else stays in `rest`.
const KNOWN: [&str; 52] = [
    "id",
    "goal",
    "details",
    "createdAt",
    "device",
    "state",
    "updatedAt",
    "updated_ms",
    "history",
    "plan",
    "notes",
    "steps",
    "sources",
    "recent",
    "toolCalls",
    "workMs",
    "provider",
    "pending",
    "approval",
    "question",
    "answer",
    "report",
    "error",
    "retryAt",
    "retries",
    "current",
    "posted",
    "inbox",
    "wrapUp",
    "specialist",
    "parent",
    "depth",
    "children",
    "routine",
    "maxCalls",
    "maxMs",
    "reported",
    "finishNudged",
    "planNudged",
    "v",
    "bot",
    "source",
    "cost",
    "dryRun",
    "role",
    "access",
    "intended",
    "budgetStop",
    "verify",
    // read through `rest` helpers, listed so a test can check nothing is read twice
    "memo",
    "suggestPc",
    "handover",
];

fn opt_str(v: Option<&Value>) -> Option<String> {
    match v {
        None | Some(Value::Null) => None,
        Some(x) => Some(text::as_text(Some(x))),
    }
}

/// A whole number from a loose JSON value (a float is cut, a numeric string read, anything else 0).
pub(crate) fn int_of(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => {
            n.as_i64().unwrap_or_else(|| n.as_f64().map_or(0, |f| if f.is_finite() { f as i64 } else { 0 }))
        }
        Some(Value::String(s)) => text::trim(s).parse::<f64>().map_or(0, |f| if f.is_finite() { f as i64 } else { 0 }),
        Some(Value::Bool(b)) => i64::from(*b),
        _ => 0,
    }
}

fn bool_of(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true",
        _ => false,
    }
}

fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a.iter().map(|x| text::as_text(Some(x))).collect(),
        _ => Vec::new(),
    }
}

impl Job {
    /// A fresh mission in the queue, as both apps make one. `pc` adds the PC's own fields (`handover`, `browser`,
    /// `bot: "atlas"`); the phone's adds `memo` and `suggestPc`.
    pub fn new(id: &str, goal: &str, details: &str, now: i64, device: &str, pc: bool) -> Self {
        let mut rest = Map::new();
        if pc {
            rest.insert("handover".into(), json!(false));
            rest.insert("browser".into(), json!(false));
        } else {
            rest.insert("suggestPc".into(), Value::Null);
            rest.insert("memo".into(), json!(false));
        }
        Job {
            id: id.into(),
            goal: goal.into(),
            details: details.into(),
            created_at: now,
            device: device.into(),
            state: states::QUEUED.into(),
            updated_at: now,
            history: vec![(now, states::QUEUED.into())],
            plan: Vec::new(),
            notes: Vec::new(),
            steps: Vec::new(),
            sources: Vec::new(),
            recent: Vec::new(),
            tool_calls: 0,
            work_ms: 0,
            provider: None,
            pending: None,
            approval: None,
            question: None,
            answer: None,
            report: None,
            error: None,
            retry_at: 0,
            retries: 0,
            current: None,
            posted: false,
            inbox: Vec::new(),
            wrap_up: false,
            specialist: None,
            parent: None,
            depth: 0,
            children: Vec::new(),
            routine: None,
            max_calls: 0,
            max_ms: 0,
            reported: false,
            finish_nudged: false,
            plan_nudged: false,
            bot: if pc { Some("atlas".into()) } else { None },
            source: json!({ "type": "user", "ref": null, "at": now }),
            cost: Cost::default(),
            dry_run: false,
            role: None,
            access: None,
            intended: Vec::new(),
            budget_stop: false,
            verify: Verify::default(),
            rest,
        }
    }

    /// Whether it has finished (done, failed or stopped).
    pub fn is_final(&self) -> bool {
        states::is_final(&self.state)
    }

    /// Moves to `to` if the rules allow it; returns whether it is there now.
    pub fn move_to(&mut self, to: &str, now: i64) -> bool {
        if self.state == to {
            return true;
        }
        if !states::can_move(&self.state, to) {
            return false;
        }
        self.state = to.into();
        self.updated_at = now;
        self.history.push((now, to.into()));
        if self.history.len() > states::MAX_HISTORY {
            self.history.remove(0);
        }
        true
    }

    /// Adds a line to what it did (the last 200 are kept).
    pub fn step(&mut self, s: impl Into<String>) {
        self.steps.push(s.into());
        if self.steps.len() > states::MAX_STEPS {
            self.steps.remove(0);
        }
    }

    /// Adds a note (the last 60 are kept).
    pub fn note(&mut self, s: impl Into<String>) {
        self.notes.push(s.into());
        while self.notes.len() > states::MAX_NOTES {
            self.notes.remove(0);
        }
    }

    /// Keeps the latest three tool results.
    pub fn add_recent(&mut self, s: impl Into<String>) {
        self.recent.push(s.into());
        while self.recent.len() > 3 {
            self.recent.remove(0);
        }
    }

    /// Adds a page it read to its sources (the last 40).
    pub fn add_source(&mut self, url: &str) {
        if !self.sources.iter().any(|s| s == url) {
            self.sources.push(url.into());
            if self.sources.len() > 40 {
                self.sources.remove(0);
            }
        }
    }

    /// A device-only flag kept in `rest` (`handover`, `browser`, `memo`).
    pub fn flag(&self, k: &str) -> bool {
        bool_of(self.rest.get(k))
    }

    /// Sets a device-only flag.
    pub fn set_flag(&mut self, k: &str, on: bool) {
        self.rest.insert(k.into(), json!(on));
    }

    /// The phone's "this would go better on the laptop" reason, once said.
    pub fn suggest_pc(&self) -> Option<String> {
        opt_str(self.rest.get("suggestPc"))
    }

    /// The text of each inbox message (strings on the phone, `{at, text}` on the PC).
    pub fn inbox_texts(&self) -> Vec<String> {
        self.inbox
            .iter()
            .map(|m| match m {
                Value::Object(o) => text::as_text(o.get("text")),
                other => text::as_text(Some(other)),
            })
            .collect()
    }

    /// The standing bot whose budget this job (as the root of its tree) spends: `bot`, else `specialist`, else atlas.
    pub fn own_bot_id(&self) -> String {
        self.bot
            .clone()
            .filter(|b| !b.is_empty())
            .or_else(|| self.specialist.clone().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "atlas".into())
    }

    /// Reads a saved mission. `None` when it has no id (both apps skip those).
    pub fn from_value(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        let id = opt_str(o.get("id")).filter(|s| !s.is_empty())?;
        let g = |k: &str| o.get(k);
        let mut rest = Map::new();
        for (k, val) in o {
            if !KNOWN.contains(&k.as_str()) || matches!(k.as_str(), "memo" | "suggestPc" | "handover") {
                rest.insert(k.clone(), val.clone());
            }
        }
        let created_at = int_of(g("createdAt"));
        let history = match g("history") {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|h| h.as_object().map(|h| (int_of(h.get("at")), text::as_text(h.get("state")))))
                .collect(),
            _ => Vec::new(),
        };
        let plan = match g("plan") {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|p| {
                    p.as_object().map(|p| PlanItem {
                        text: text::as_text(p.get("text")),
                        done: bool_of(p.get("done")),
                        depth: int_of(p.get("depth")),
                    })
                })
                .collect(),
            _ => Vec::new(),
        };
        let cost = g("cost").and_then(Value::as_object).map_or_else(Cost::default, |c| Cost {
            calls: int_of(c.get("calls")),
            tokens_in: int_of(c.get("tokensIn")),
            tokens_out: int_of(c.get("tokensOut")),
            ms: int_of(c.get("ms")),
            estimated: bool_of(c.get("estimated")),
        });
        let verify = g("verify").and_then(Value::as_object).map_or_else(Verify::default, |x| Verify {
            status: opt_str(x.get("status")).unwrap_or_else(|| "none".into()),
            rounds: int_of(x.get("rounds")),
            notes: strings(x.get("notes")),
        });
        let updated_at = match g("updatedAt") {
            Some(v) if !v.is_null() => int_of(Some(v)),
            _ => created_at,
        };
        Some(Job {
            id,
            goal: text::as_text(g("goal")),
            details: text::as_text(g("details")),
            created_at,
            device: text::as_text(g("device")),
            state: opt_str(g("state")).unwrap_or_else(|| states::QUEUED.into()),
            updated_at,
            history,
            plan,
            notes: strings(g("notes")),
            steps: strings(g("steps")),
            sources: strings(g("sources")),
            recent: strings(g("recent")),
            tool_calls: int_of(g("toolCalls")),
            work_ms: int_of(g("workMs")),
            provider: opt_str(g("provider")),
            pending: opt_str(g("pending")),
            approval: g("approval").and_then(Approval::from_value),
            question: opt_str(g("question")),
            answer: opt_str(g("answer")),
            report: opt_str(g("report")),
            error: opt_str(g("error")),
            retry_at: int_of(g("retryAt")),
            retries: int_of(g("retries")),
            current: opt_str(g("current")),
            posted: bool_of(g("posted")),
            inbox: match g("inbox") {
                Some(Value::Array(a)) => a.clone(),
                _ => Vec::new(),
            },
            wrap_up: bool_of(g("wrapUp")),
            specialist: opt_str(g("specialist")),
            parent: opt_str(g("parent")),
            depth: int_of(g("depth")),
            children: strings(g("children")),
            routine: opt_str(g("routine")),
            max_calls: int_of(g("maxCalls")),
            max_ms: int_of(g("maxMs")),
            reported: bool_of(g("reported")),
            finish_nudged: bool_of(g("finishNudged")),
            plan_nudged: bool_of(g("planNudged")),
            bot: opt_str(g("bot")),
            source: g("source").cloned().unwrap_or(Value::Null),
            cost,
            dry_run: bool_of(g("dryRun")),
            role: opt_str(g("role")),
            access: g("access").filter(|a| a.is_object()).cloned(),
            intended: strings(g("intended")),
            budget_stop: bool_of(g("budgetStop")),
            verify,
            rest,
        })
    }

    /// The mission as it is saved: every field both apps read, then the ones this version doesn't know.
    pub fn to_value(&self) -> Value {
        let mut o = Map::new();
        let mut put = |k: &str, v: Value| {
            o.insert(k.into(), v);
        };
        put("id", json!(self.id));
        put("goal", json!(self.goal));
        put("details", json!(self.details));
        put("createdAt", json!(self.created_at));
        put("device", json!(self.device));
        put("state", json!(self.state));
        put("updatedAt", json!(self.updated_at));
        put("updated_ms", json!(self.updated_at));
        put("history", Value::Array(self.history.iter().map(|(at, s)| json!({ "at": at, "state": s })).collect()));
        put(
            "plan",
            Value::Array(
                self.plan
                    .iter()
                    .map(|p| {
                        // a depth of 0 isn't written (both apps leave it out)
                        if p.depth > 0 {
                            json!({ "text": p.text, "done": p.done, "depth": p.depth })
                        } else {
                            json!({ "text": p.text, "done": p.done })
                        }
                    })
                    .collect(),
            ),
        );
        put("notes", json!(self.notes));
        put("steps", json!(self.steps));
        put("sources", json!(self.sources));
        put("recent", json!(self.recent));
        put("toolCalls", json!(self.tool_calls));
        put("workMs", json!(self.work_ms));
        put("provider", json!(self.provider));
        put("pending", json!(self.pending));
        put("approval", self.approval.as_ref().map_or(Value::Null, Approval::to_value));
        put("question", json!(self.question));
        put("answer", json!(self.answer));
        put("report", json!(self.report));
        put("error", json!(self.error));
        put("retryAt", json!(self.retry_at));
        put("retries", json!(self.retries));
        put("current", json!(self.current));
        put("posted", json!(self.posted));
        put("inbox", Value::Array(self.inbox.clone()));
        put("wrapUp", json!(self.wrap_up));
        put("specialist", json!(self.specialist));
        put("parent", json!(self.parent));
        put("depth", json!(self.depth));
        put("children", json!(self.children));
        put("routine", json!(self.routine));
        put("maxCalls", json!(self.max_calls));
        put("maxMs", json!(self.max_ms));
        put("reported", json!(self.reported));
        put("finishNudged", json!(self.finish_nudged));
        put("planNudged", json!(self.plan_nudged));
        put("v", json!(atlas_rules::bots::V));
        put("bot", json!(self.bot));
        put("source", self.source.clone());
        let mut cost = json!({
            "calls": self.cost.calls, "tokensIn": self.cost.tokens_in, "tokensOut": self.cost.tokens_out,
            // the phone writes its working time here (its `cost.ms` is `workMs`); the PC keeps its own count
            "ms": if self.cost.ms > 0 { self.cost.ms } else { self.work_ms },
        });
        if self.cost.estimated
            && let Some(c) = cost.as_object_mut()
        {
            c.insert("estimated".into(), json!(true));
        }
        put("cost", cost);
        put("dryRun", json!(self.dry_run));
        put("role", json!(self.role));
        put("access", self.access.clone().unwrap_or(Value::Null));
        put("intended", json!(self.intended));
        put("budgetStop", json!(self.budget_stop));
        put(
            "verify",
            json!({ "status": self.verify.status, "rounds": self.verify.rounds, "notes": self.verify.notes }),
        );
        for (k, v) in &self.rest {
            o.entry(k.clone()).or_insert_with(|| v.clone());
        }
        Value::Object(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_are_recorded_with_their_time() {
        let mut j = Job::new("a", "goal a", "", 1, "", false);
        assert!(j.move_to(states::RUNNING, 2));
        assert!(j.move_to(states::AWAITING_APPROVAL, 3));
        assert!(!j.move_to(states::COMPLETED, 4));
        assert!(j.move_to(states::QUEUED, 5));
        assert!(j.move_to(states::RUNNING, 6));
        assert!(j.move_to(states::COMPLETED, 7));
        assert!(!j.move_to(states::RUNNING, 8));
        let hist: Vec<&str> = j.history.iter().skip(1).map(|h| h.1.as_str()).collect();
        assert_eq!(
            hist,
            [states::RUNNING, states::AWAITING_APPROVAL, states::QUEUED, states::RUNNING, states::COMPLETED]
        );
        assert_eq!(j.updated_at, 7);
    }

    #[test]
    fn the_journal_round_trips_and_keeps_what_it_does_not_know() {
        let mut j = Job::new("a", "Compare prices", "", 10, "phone-1", false);
        j.move_to(states::RUNNING, 11);
        j.plan.push(PlanItem { text: "Shops".into(), done: true, depth: 0 });
        j.plan.push(PlanItem { text: "Jumia".into(), done: false, depth: 1 });
        j.note("Phone X costs 299");
        j.add_source("https://example.com");
        j.step("Searched");
        j.add_recent("result");
        j.tool_calls = 4;
        j.work_ms = 1234;
        j.provider = Some("Gemini".into());
        j.pending = Some("Tapping".into());
        let mut a = Approval::new("Tap “Send”", Some("tap".into()), Some(json!({"element": 3})));
        a.element_label = Some("Send".into());
        j.approval = Some(a);
        j.question = Some("Which colour?".into());
        j.bot = Some("sp-trader".into());
        j.role = Some("price checker".into());
        j.dry_run = true;
        j.budget_stop = true;
        j.access = Some(atlas_rules::bots::narrow_access(&Value::Null, &json!({"web": "write"})));
        j.source = json!({"type": "trigger", "ref": "t1", "at": 10});
        j.cost = Cost { calls: 7, tokens_in: 1200, tokens_out: 300, ms: 1234, estimated: false };
        j.intended.push("Send an email".into());
        j.verify = Verify { status: "failed".into(), rounds: 3, notes: vec!["Slot has no price".into()] };
        j.rest.insert("fromTheFuture".into(), json!({"x": 1}));
        let v = j.to_value();
        assert_eq!(v["v"], 2);
        assert_eq!(v["cost"]["calls"], 7);
        assert_eq!(v["updated_ms"], v["updatedAt"]);
        assert!(v["plan"][0].get("depth").is_none(), "a depth of 0 isn't written");
        assert_eq!(v["plan"][1]["depth"], 1);
        assert_eq!(v["approval"]["args"]["element"], 3);
        assert_eq!(v["fromTheFuture"]["x"], 1);
        assert_eq!(v["memo"], false);
        assert!(v.get("handover").is_none(), "the phone doesn't write the PC's fields");
        let back = Job::from_value(&serde_json::from_str(&v.to_string()).unwrap()).unwrap();
        assert_eq!(back, j);
        assert_eq!(back.to_value(), v);
        assert!(!v.to_string().to_lowercase().contains("\"key"), "nothing secret");
    }

    #[test]
    fn an_old_or_odd_job_loads_with_defaults() {
        let back = Job::from_value(&json!({"id": "old", "goal": "x", "state": "queued"})).unwrap();
        assert_eq!(back.bot, None);
        assert_eq!(back.role, None);
        assert_eq!(back.access, None);
        assert!(!back.dry_run && !back.budget_stop);
        assert_eq!(back.verify.status, "none");
        assert_eq!(back.cost.calls, 0);
        // wrong types don't lose the mission
        let odd =
            Job::from_value(&json!({"id": "o", "toolCalls": "7", "notes": [1, "a"], "plan": "nope", "createdAt": 5.7}))
                .unwrap();
        assert_eq!(odd.tool_calls, 7);
        assert_eq!(odd.notes, ["1", "a"]);
        assert!(odd.plan.is_empty());
        assert_eq!(odd.created_at, 5);
        assert_eq!(odd.updated_at, 5);
        assert!(Job::from_value(&json!({"goal": "no id"})).is_none());
        assert!(Job::from_value(&json!("text")).is_none());
    }

    #[test]
    fn the_pc_and_phone_inbox_shapes_both_read() {
        let j = Job::from_value(&json!({"id": "i", "inbox": ["phone words", {"at": 5, "text": "pc words"}]})).unwrap();
        assert_eq!(j.inbox_texts(), ["phone words", "pc words"]);
        let pc = Job::new("p", "g", "", 1, "pc-1", true);
        assert_eq!(pc.to_value()["handover"], false);
        assert_eq!(pc.to_value()["bot"], "atlas");
        assert!(pc.to_value().get("memo").is_none());
    }

    #[test]
    fn known_fields_are_listed_once() {
        let mut k = KNOWN.to_vec();
        k.sort_unstable();
        k.dedup();
        assert_eq!(k.len(), KNOWN.len());
    }
}
