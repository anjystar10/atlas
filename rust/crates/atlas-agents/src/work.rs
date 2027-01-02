//! One mission at work: from where the journal says it is, until it finishes or has to wait.
//!
//! The loop both apps run (`work` in `Bots.kt` and `bots.js`): open a fresh conversation from the journal, let the
//! model plan and call tools, run what it may run, ask the user for what needs an OK, and save after every step.
//! Every ten rounds the conversation starts afresh from the journal, so it stays small however long the job is.
//!
//! The checks happen in code, in this order, before anything runs: is it still this worker's mission (the user may
//! have paused or stopped it), is there budget for one more model call (reserved, so agents racing can't overshoot),
//! may this bot use this tool (its access map), is this a dry run, does the action need the user's OK (the runtime's
//! own rules, then the app's facts, then the autonomy rules). Nothing the model says can change any of them.

use crate::access::Access;
use crate::askid;
use crate::autonomy;
use crate::engine::{DeployOpts, Inner, root_of, tree_size};
use crate::guard;
use crate::host::{
    Alert, Device, Look, ModelError, Need, Provider, RunOpts, StatusFn, StepText, ToolCall, ToolOut, ToolResult, Turn,
};
use crate::job::{Approval, Job, PlanItem};
use crate::prompts;
use crate::states::{self, AWAITING_ANSWER, AWAITING_APPROVAL, QUEUED, RUNNING, WAITING_HELPERS, WAITING_RETRY};
use crate::text::{self, take};
use atlas_rules::approvals::{self, CallArgs};
use atlas_rules::bots;
use serde_json::{Value, json};
use std::sync::{Arc, Weak};

/// What a tool call in the loop led to.
enum Flow {
    /// A result for the model; the loop goes on.
    Result(String, Option<Value>),
    /// The mission is waiting or finished: this worker stops.
    Stop,
}

/// Time worked, charged to the mission and to its bot's day as it passes. Dropping it (however the worker ends)
/// charges the rest, so a check, a tool before a question or a hand-over is never free.
struct Ticker {
    me: Arc<Inner>,
    id: String,
    ticket: u64,
}

impl Ticker {
    fn new(me: &Arc<Inner>, id: &str) -> Self {
        Ticker { me: me.clone(), id: id.to_owned(), ticket: me.usage.begin(&me.bot_of_id(id)) }
    }

    fn tick(&self) {
        let d = self.me.usage.tick(self.ticket);
        self.me.with_job(&self.id, |j| {
            j.work_ms += d;
            j.cost.ms += d;
        });
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.tick();
        self.me.usage.end(self.ticket);
    }
}

/// How a model call ended.
enum Called {
    Answered(Result<Turn, ModelError>),
    /// The user paused or stopped the mission meanwhile.
    Stopped,
    /// The bot's time for today ran out meanwhile.
    TimeUp,
}

impl Inner {
    /// The bot whose budget mission `id` spends.
    pub(crate) fn bot_of_id(&self, id: &str) -> String {
        let st = self.lock();
        st.jobs.iter().find(|j| j.id == id).map_or_else(|| "atlas".into(), |j| root_of(&st.jobs, j).own_bot_id())
    }

    /// `None` when the bot may carry on today; else the budget check's answer.
    fn over_budget(&self, id: &str) -> Option<Value> {
        let bot = self.bot_of_id(id);
        let Ok(budget) = self.budget_of(&bot) else { return Some(json!({ "ok": false, "reason": "unknown" })) };
        let c = self.usage.check(&bot, &budget);
        (c.get("ok") != Some(&Value::Bool(true))).then_some(c)
    }

    /// What mission `j` may use now.
    fn access_for(&self, j: &Job) -> Access {
        // asked before locking: the app may answer from its main thread, which may itself be waiting for this lock
        let team = self.host.bots();
        let st = self.lock();
        Access::new(self.host.clone(), team, &st.jobs, j)
    }

    /// Whether this mission may use `tool` ([`Access::allows`]).
    fn may_use(&self, j: &Job, tool: &str) -> bool {
        self.access_for(j).allows(tool)
    }

    /// Whether this mission's bots are there with their limits. `Err`: why it waits.
    pub(crate) fn bots_ready(&self, id: &str) -> Result<(), &'static str> {
        self.snapshot_of(id).map_or(Ok(()), |j| self.access_for(&j).ready())
    }

    /// The tools this mission is offered: what its access allows; agents and helpers only at the allowed depth.
    fn tools_for(&self, j: &Job) -> Vec<Value> {
        let dev = self.cfg.device;
        let not = prompts::not_for_bots(dev);
        let name = |d: &Value| text::field(d, "name");
        let access = self.access_for(j);
        let mut seen: Vec<String> = Vec::new();
        let mut out: Vec<Value> = Vec::new();
        for d in self.host.tools().into_iter().chain(prompts::bot_tools(dev)) {
            let n = name(&d);
            if n.is_empty() || n == "finish" || not.contains(&n.as_str()) || seen.contains(&n) || !access.allows(&n) {
                continue;
            }
            seen.push(n);
            out.push(d);
        }
        let deep = j.depth < i64::try_from(bots::MAX_AGENT_DEPTH).unwrap_or(4);
        let has_team = self.host.bots().is_some_and(|b| !b.is_empty());
        let sp = j.specialist.as_ref().and_then(|s| self.bot_record(s).ok().flatten());
        match dev {
            Device::Phone => {
                out.push(prompts::use_skill());
                if deep {
                    out.push(prompts::spawn_agent(dev));
                    if has_team {
                        out.push(prompts::delegate(dev));
                    }
                    out.push(prompts::wait_for_helpers());
                }
                if sp.is_some() {
                    out.extend(prompts::bot_memory());
                }
            }
            Device::Pc => {
                if deep {
                    out.push(prompts::spawn_agent(dev));
                }
                out.push(prompts::use_skill());
                if deep && has_team {
                    out.push(prompts::delegate(dev));
                }
                if sp.is_some() {
                    out.extend(prompts::bot_memory());
                }
                if deep {
                    out.push(prompts::wait_for_helpers());
                }
            }
        }
        out.push(prompts::finish());
        out
    }

    /// Whether the device has a tool by this name (the model can't use one that wasn't offered by naming it).
    fn has_tool(&self, name: &str) -> bool {
        let not = prompts::not_for_bots(self.cfg.device);
        !not.contains(&name) && self.host.tools().iter().any(|d| text::field(d, "name") == name)
    }

    fn label(&self, c: &ToolCall) -> String {
        prompts::label(self.cfg.device, c).or_else(|| self.host.label_for(c)).unwrap_or_else(|| "Working".into())
    }

    /// One line of the PC's audit trail (`crew-actions.json`).
    fn act(&self, j: &Job, tool: &str, what: &str, outcome: &str) {
        if self.phone() {
            return;
        }
        let root = self.root_snapshot(j);
        crate::actions::append(
            self.disk(),
            json!({
                "at": self.now(), "bot": root.own_bot_id(), "mission": root.id, "job": j.id, "tool": tool,
                "what": take(what, 300), "calls": j.cost.calls, "dryRun": j.dry_run, "outcome": take(outcome, 200),
            }),
        );
    }
}

/// The worker. Runs until the mission finishes, has to wait, or stops being this worker's.
pub(crate) async fn work(me: &Arc<Inner>, id: &str, token: u64) {
    let dev = me.cfg.device;
    let Some(mut p) = me.host.provider() else {
        let why = match dev {
            Device::Phone => "Atlas Bot needs an AI service: add a key in Atlas → Me → Brain.",
            Device::Pc => "Atlas Bot needs an AI service: add a key in Me → Brain, or start a local model.",
        };
        return fail(me, id, why);
    };
    me.with_job(id, |j| j.provider = Some(p.name.clone()));
    let t = Ticker::new(me, id);
    // before anything else, an approved action included
    if let Err(why) = me.bots_ready(id) {
        return hold(me, id, why);
    }
    tell_damaged(me, id);
    take_decisions(me, id, token).await;
    if !me.mine(id, token) {
        return;
    }
    let mut tried = vec![p.id.clone()];
    let mut nudges = 0u32;
    let mut extra = String::new();
    while me.mine(id, token) {
        t.tick();
        inbox(me, id);
        let bot = me.bot_of_id(id);
        let (Ok(()), Ok(budget)) = (me.bots_ready(id), me.budget_of(&bot)) else {
            // looked at again from the start, which says why
            return;
        };
        let Some(j) = me.snapshot_of(id) else { return };
        let cap_calls = if j.max_calls > 0 { j.max_calls } else { i64::MAX };
        let cap_ms = if j.max_ms > 0 { j.max_ms } else { i64::MAX };
        if let Some(c) = me.over_budget(id) {
            if text::field(&c, "reason") == "unknown" {
                return;
            }
            if !j.wrap_up {
                return budget_stop(me, id, &c).await;
            }
            // wrapping up with the day used up: no model call (a budget is never passed, not even to write the
            // report), so the report is written from its notes
            return complete(me, id, &prompts::compiled(&j));
        }
        let wrapping = j.wrap_up || j.tool_calls >= cap_calls || j.work_ms >= cap_ms;
        let left = me.usage.check(&bot, &budget);
        let budget_line = prompts::budget_line(
            dev,
            &j,
            text::as_text(left.get("callsLeft")).parse::<f64>().map_or(0, |f| f as i64),
            text::as_text(left.get("msLeft")).parse::<f64>().map_or(0, |f| f as i64),
        );
        let suffix = if j.wrap_up {
            prompts::WRAP_UP
        } else if wrapping {
            prompts::SPENT
        } else {
            ""
        };
        let brief = format!("{}{extra}{suffix}", prompts::brief(dev, &j, &budget_line));
        extra.clear();
        let tools = if wrapping { vec![prompts::finish()] } else { me.tools_for(&j) };
        let mut sess = match me.host.open_session(&p, &brief, &tools) {
            Ok(s) => s,
            Err(e) => {
                let why = if e.is_empty() { format!("Couldn't start {}.", p.name) } else { e };
                return fail(me, id, &why);
            }
        };
        let mut rounds = 0;
        let mut fresh = false;
        while me.mine(id, token) && rounds < states::ROUNDS_PER_PART && !fresh {
            rounds += 1;
            me.with_job(id, |j| j.current = Some("Thinking".into()));
            me.changed();
            let Some(j) = me.snapshot_of(id) else { return };
            let system = me.host.system_prompt(&j);
            // the call is counted before it starts, so racing agents of one bot can never pass its day's calls
            let day = match me.usage.reserve_call(&bot, &budget) {
                Ok(day) => day,
                Err(c) => {
                    if j.wrap_up {
                        return complete(me, id, &prompts::compiled(&j));
                    }
                    return budget_stop(me, id, &c).await;
                }
            };
            let answer = call_model(me, id, token, sess.as_mut(), system, &budget).await;
            let turn = match answer {
                Called::Stopped => {
                    // the call didn't answer, so it doesn't count
                    me.usage.refund_call(&bot, &day);
                    return;
                }
                Called::TimeUp => {
                    me.usage.refund_call(&bot, &day);
                    if j.wrap_up {
                        return complete(me, id, &prompts::compiled(&j));
                    }
                    return budget_stop(me, id, &json!({ "reason": "time" })).await;
                }
                Called::Answered(Err(e)) => {
                    me.usage.refund_call(&bot, &day);
                    if !me.mine(id, token) {
                        return;
                    }
                    match e {
                        ModelError::Switch { to, message } => {
                            if tried.contains(&to.id) {
                                let why = if message.is_empty() {
                                    "All your keys are used up for now.".into()
                                } else {
                                    message
                                };
                                return wait_and_retry(me, id, &why);
                            }
                            tried.push(to.id.clone());
                            p = to;
                            me.with_job(id, |j| {
                                j.provider = Some(p.name.clone());
                                j.step(format!("Switched to {}", p.name));
                            });
                            me.persist();
                            // a fresh start on the new service, from the journal
                            fresh = true;
                            continue;
                        }
                        ModelError::Retryable(m) => {
                            let why = if m.is_empty() { "The AI service is busy.".into() } else { m };
                            return wait_and_retry(me, id, &why);
                        }
                        ModelError::Fatal(m) => {
                            let why = if m.is_empty() {
                                if dev == Device::Phone {
                                    format!("{} failed.", p.name)
                                } else {
                                    "The AI service failed.".into()
                                }
                            } else {
                                m
                            };
                            return fail(me, id, &why);
                        }
                    }
                }
                Called::Answered(Ok(turn)) => turn,
            };
            me.with_job(id, |j| j.retries = 0);
            count_call(me, id, &brief, &turn);
            t.tick();
            if !me.mine(id, token) {
                return;
            }
            if turn.calls.is_empty() {
                // it answered in words instead of calling finish: that's the report only after two reminders
                if !text::trim(&turn.text).is_empty() && states::text_ends_job(nudges, wrapping) {
                    return complete(me, id, &turn.text);
                }
                nudges += 1;
                extra = format!("\n\n{}", states::NUDGE);
                fresh = true;
                continue;
            }
            if wrapping && !turn.calls.iter().any(|c| c.name == "finish") {
                let j = me.snapshot_of(id).unwrap_or(j);
                return complete(me, id, &prompts::compiled(&j));
            }
            let mut results: Vec<ToolResult> = Vec::new();
            for c in &turn.calls {
                if !me.mine(id, token) {
                    break;
                }
                let flow = one_call(me, id, token, &p, c, &turn, wrapping, &mut fresh, &mut results, &mut *sess).await;
                match flow {
                    Flow::Result(out, image) => results.push(ToolResult { call: c.clone(), out, image }),
                    Flow::Stop => return,
                }
            }
            if !me.mine(id, token) {
                return;
            }
            if dev == Device::Phone
                && let Some(j) = me.snapshot_of(id)
                && j.tool_calls >= states::BIG_JOB_STEPS
                && j.suggest_pc().is_none()
            {
                suggest_laptop(me, id, "It's taking many steps.");
            }
            sess.results(results);
            me.persist();
            me.changed();
            let Some(j) = me.snapshot_of(id) else { return };
            if j.tool_calls >= cap_calls || j.work_ms >= cap_ms || j.wrap_up || me.over_budget(id).is_some() {
                break;
            }
            // the user said something: a fresh turn that includes it
            if !j.inbox.is_empty() {
                break;
            }
        }
    }
}

/// The model's next turn, cut short if the user pauses or stops the mission, or its bot's day runs out.
async fn call_model(
    me: &Arc<Inner>,
    id: &str,
    token: u64,
    sess: &mut dyn crate::host::ModelSession,
    system: String,
    budget: &Value,
) -> Called {
    let weak: Weak<Inner> = Arc::downgrade(me);
    let sid = id.to_owned();
    let status: StatusFn = Arc::new(move |st: Option<String>| {
        if let Some(me) = weak.upgrade()
            && me.mine(&sid, token)
        {
            me.with_job(&sid, |j| j.current = Some(st.unwrap_or_else(|| "Thinking".into())));
            me.changed();
        }
    });
    let Some(mut rx) = me.cancel_rx(id) else { return Called::Stopped };
    let mut call = sess.call(system, status);
    let bot = me.bot_of_id(id);
    loop {
        // listening before looking, so a change in between isn't missed
        let changed = me.usage.changed.notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        // the moment the day runs out, with this many workers using it up; worked out again when that changes
        let (left, workers) = me.usage.time_left(&bot, budget);
        if left <= 0 {
            return Called::TimeUp;
        }
        let ms = u64::try_from((left + workers - 1) / workers).unwrap_or(1);
        tokio::select! {
            r = &mut call => return Called::Answered(r),
            _ = rx.wait_for(|stop| *stop) => return Called::Stopped,
            () = tokio::time::sleep(std::time::Duration::from_millis(ms)) => {}
            () = &mut changed => {}
        }
    }
}

/// Cost: every model call, and its tokens (the provider's count, else estimated as characters / 4).
fn count_call(me: &Inner, id: &str, sent: &str, turn: &Turn) {
    let dev = me.cfg.device;
    me.with_job(id, |j| {
        j.cost.calls += 1;
        match (dev, turn.usage) {
            (Device::Pc, Some(u)) if u.input > 0 || u.output > 0 => {
                j.cost.tokens_in += u.input;
                j.cost.tokens_out += u.output;
            }
            (Device::Pc, _) => {
                let calls: Vec<Value> =
                    turn.calls.iter().map(|c| json!({ "name": c.name, "args": c.args, "id": c.id })).collect();
                let out = json!([turn.text, calls]).to_string();
                j.cost.tokens_in += i64::try_from(text::len16(sent).div_ceil(4)).unwrap_or(0);
                j.cost.tokens_out += i64::try_from(text::len16(&out).div_ceil(4)).unwrap_or(0);
                j.cost.estimated = true;
            }
            (Device::Phone, _) => {
                let args: usize = turn.calls.iter().map(|c| text::len16(&c.args.to_string())).sum();
                j.cost.tokens_in += i64::try_from(text::len16(sent) / 4).unwrap_or(0);
                j.cost.tokens_out += i64::try_from((text::len16(&turn.text) + args) / 4).unwrap_or(0);
            }
        }
    });
}

/// The user's messages since the last turn become standing instructions (kept in the notes for the whole job).
fn inbox(me: &Arc<Inner>, id: &str) {
    let any = me.with_job(id, |j| {
        if j.inbox.is_empty() {
            return false;
        }
        for m in j.inbox_texts() {
            j.notes.push(format!(
                "NEW INSTRUCTION FROM THE USER (follow it; it overrides earlier plans where they differ): {m}"
            ));
        }
        j.inbox.clear();
        while j.notes.len() > states::MAX_NOTES {
            j.notes.remove(0);
        }
        true
    });
    if any == Some(true) {
        me.persist();
    }
}

/// Handles one tool call of a turn.
#[allow(clippy::too_many_arguments)]
async fn one_call(
    me: &Arc<Inner>,
    id: &str,
    token: u64,
    p: &Provider,
    c: &ToolCall,
    turn: &Turn,
    wrapping: bool,
    fresh: &mut bool,
    results: &mut Vec<ToolResult>,
    sess: &mut dyn crate::host::ModelSession,
) -> Flow {
    let dev = me.cfg.device;
    let phone = dev == Device::Phone;
    let Some(j) = me.snapshot_of(id) else { return Flow::Stop };
    let a = &c.args;
    let (cap, writes) = bots::capability_of(&c.name);
    // the phone checks access first, for every tool: a tool that wasn't offered can't be used by naming it. The PC does the
    // same for the mission's own tools (its others below), so nothing is started for a bot whose record just went away
    if (phone || cap == "core") && !me.may_use(&j, &c.name) {
        return not_allowed(me, id, &c.name);
    }
    // a dry run on the phone only writes down anything that changes something outside the job's own folder
    if phone
        && j.dry_run
        && c.name != "request_approval"
        && cap != "core"
        && (bots::dry_run_skips(&c.name, false) || (writes && cap != "files" && c.name != "wait"))
    {
        let l = me.label(c);
        let w2 = if l == "Working" { c.name.clone() } else { l };
        me.with_job(id, |j| {
            j.intended.push(take(&w2, 300).to_owned());
            j.step(format!("Would do: {}", take(&w2, 120)));
        });
        return Flow::Result(
            format!(
                "DRY RUN: not done ({w2}). Write it down as what you would do, assume it would work, and carry on."
            ),
            None,
        );
    }
    let deep = j.depth < i64::try_from(bots::MAX_AGENT_DEPTH).unwrap_or(4);
    match c.name.as_str() {
        "finish" => return finish(me, id, token, p, c, turn, wrapping, results).await,
        "use_skill" => {
            let want = text::field(a, "name");
            let skills = me.host.skills();
            let found = skills.iter().find(|s| {
                text::field(s, "name").eq_ignore_ascii_case(text::trim(&want)) || text::field(s, "id") == want
            });
            if let Some(sk) = found {
                let name = text::field(sk, "name");
                me.with_job(id, |j| j.step(format!("Using the skill: {name}")));
                return Flow::Result(me.host.skill_text(sk), None);
            }
            let names: Vec<String> = skills.iter().map(|s| text::field(s, "name")).collect();
            let list = if names.is_empty() { "none yet".to_owned() } else { names.join(", ") };
            return Flow::Result(format!("There's no skill called \"{want}\". Skills: {list}."), None);
        }
        "spawn_agent" if phone || deep => return Flow::Result(spawn_agent(me, id, &j, a), None),
        "delegate" if phone || deep => return Flow::Result(delegate(me, id, &j, a), None),
        "wait_for_helpers" => {
            let busy = {
                let st = me.lock();
                j.children.iter().filter_map(|k| st.jobs.iter().find(|x| &x.id == k)).filter(|k| !k.is_final()).count()
            };
            if busy == 0 {
                {
                    let bots = me.host.bots().unwrap_or_default();
                    let mut st = me.lock();
                    Inner::take_helper_reports(&mut st, id, &bots);
                }
                // the reports are in the notes, which the model sees in a fresh round's brief
                if !j.children.is_empty() || !phone {
                    *fresh = true;
                }
                return Flow::Result(
                    if j.children.is_empty() {
                        "You haven't handed anything to a helper.".into()
                    } else {
                        "All your helpers have reported: their reports are in your notes now.".into()
                    },
                    None,
                );
            }
            if !phone {
                let mut all = results.clone();
                all.push(ToolResult { call: c.clone(), out: "Waiting for your helpers.".into(), image: None });
                sess.results(all);
            }
            let now = me.now();
            me.with_state(id, RUNNING, |j| {
                j.current = None;
                j.move_to(WAITING_HELPERS, now);
                j.step(format!("Waiting for {busy} helper{}", if busy == 1 { "" } else { "s" }));
            });
            let _ = me.persist_now().await;
            me.changed();
            return Flow::Stop;
        }
        "bot_remember" | "bot_forget" if phone || j.specialist.is_some() => {
            return Flow::Result(
                match &j.specialist {
                    None => "Only specialist bots keep their own notes.".into(),
                    Some(sp) => me.host.specialist_note(sp, &text::field(a, "text"), c.name == "bot_forget"),
                },
                None,
            );
        }
        "update_plan" => {
            let steps = bots::parse_plan_tree(&text::field(a, "plan"));
            if !steps.is_empty() {
                let plan: Vec<PlanItem> = steps
                    .iter()
                    .map(|s| {
                        let t = text::field(s, "text");
                        let m = atlas_rules::plain::memory(&t);
                        PlanItem {
                            text: if m.is_empty() { t } else { m },
                            done: s.get("done").and_then(Value::as_bool).unwrap_or(false),
                            depth: s.get("depth").and_then(Value::as_i64).unwrap_or(0),
                        }
                    })
                    .collect();
                me.with_job(id, |j| {
                    let first = j.plan.is_empty();
                    j.plan = plan;
                    j.step(if first { "Made a plan" } else { "Updated the plan" });
                });
            }
            return Flow::Result("Plan saved.".into(), None);
        }
        "note" => {
            let n = text::trim(&text::field(a, "text")).to_owned();
            if !n.is_empty() {
                me.with_job(id, |j| j.note(take(&n, 1500)));
            }
            return Flow::Result("Noted.".into(), None);
        }
        "ask_user" => {
            let q0 = atlas_rules::plain::reply(&text::field(a, "question"));
            let q =
                take(if q0.is_empty() { "Could you tell me more about what you want?" } else { &q0 }, 600).to_owned();
            let now = me.now();
            let j2 = me.with_state(id, RUNNING, |j| {
                j.question = Some(q.clone());
                j.current = None;
                j.move_to(AWAITING_ANSWER, now);
                j.step(format!("Asked you: {}", take(&q, 120)));
                j.clone()
            });
            let _ = me.persist_now().await;
            if let Some(j2) = j2 {
                let alert = if phone && prompts::about_browser(&q) { Alert::Browser } else { Alert::Plain };
                me.notify(&j2, "Atlas Bot has a question", &q, alert);
                me.touch(&j2);
            }
            me.changed();
            return Flow::Stop;
        }
        "suggest_laptop" if phone => {
            suggest_laptop(me, id, &text::field(a, "reason"));
            return Flow::Result("Told the user. Keep working on the phone as well as you can.".into(), None);
        }
        "request_approval" => {
            let r0 = atlas_rules::plain::reply(&text::field(a, "action"));
            if j.dry_run {
                let w2 = if phone {
                    take(if r0.is_empty() { "Go ahead with the next step" } else { &r0 }, 300).to_owned()
                } else {
                    take(if r0.is_empty() { "the next step" } else { &r0 }, 300).to_owned()
                };
                let shown = if phone { take(&w2, 120).to_owned() } else { w2.clone() };
                me.with_job(id, |j| {
                    j.intended.push(w2.clone());
                    j.step(format!("Would ask your OK for: {shown}"));
                });
                me.act(&j, "request_approval", &w2, "dry run: not asked");
                return Flow::Result(
                    "DRY RUN: not asked and not done. Write it down as what you would do, assume it would be approved, and carry on.".into(),
                    None,
                );
            }
            let what =
                take(if r0.is_empty() { "Go ahead with the next step" } else { &r0 }, if phone { 2000 } else { 300 })
                    .to_owned();
            ask_approval(me, id, Approval::new(what, None, None)).await;
            return Flow::Stop;
        }
        _ => {}
    }
    // ---- one of the device's tools
    let known = me.has_tool(&c.name);
    if !phone {
        if !known {
            return Flow::Result(format!("Error: there's no tool called {}.", c.name), None);
        }
        if !me.may_use(&j, &c.name) {
            return not_allowed(me, id, &c.name);
        }
    } else if !known {
        return Flow::Result(format!("Error: there's no tool called {}.", c.name), None);
    }
    let look = me.host.look(j.clone(), c.clone()).await;
    if !me.mine(id, token) {
        return Flow::Stop;
    }
    if let Some(r) = look.refuse {
        return Flow::Result(r, None);
    }
    // only the user answers Atlas: never Atlas's own screens, and its approve buttons wait for the user's own tap (on
    // the PC too, whenever its app says what's in front or what a click would press)
    if let Some(r) = guard::own_screen_refusal(&c.name, a, look.front_app.as_deref(), &me.cfg.app_package) {
        return Flow::Result(r.into(), None);
    }
    let need = need_for(phone, c, &look);
    if !phone && j.dry_run && bots::dry_run_skips(&c.name, need.is_some()) {
        let w2 = need.as_ref().map_or_else(|| me.label(c), |n| n.what.clone());
        me.with_job(id, |j| {
            j.intended.push(w2.clone());
            j.step(format!("Would do: {w2}"));
        });
        me.act(&j, &c.name, &w2, "dry run: not done");
        return Flow::Result(
            format!(
                "DRY RUN: not done ({w2}). Write it down as what you would do, assume it would work, and carry on."
            ),
            None,
        );
    }
    if let Some(n) = need {
        let mut ap = Approval::new(n.what, Some(c.name.clone()), Some(a.clone()));
        ap.element_label = n.element_label;
        ap.category = n.category;
        ap.kind = n.kind;
        ap.must_ask = n.must_ask;
        if !n.risk_text.is_empty() {
            ap.rest.insert("riskText".into(), json!(n.risk_text));
        }
        ask_approval(me, id, ap).await;
        return Flow::Stop;
    }
    // the day's time is checked before every action too, not only before model calls
    // (time only: with the day's last call spent, what that call asked for still happens)
    if cap != "core" && me.over_budget(id).is_some_and(|c| text::field(&c, "reason") != "calls") {
        return Flow::Result("Not done: today's budget for this bot is used up.".into(), None);
    }
    let r = match run_tool(me, id, c, false, None).await {
        Ok(r) => r,
        Err(why) => return Flow::Result(why, None),
    };
    if let Some(why) = r.handover {
        hand_over(me, id, &why).await;
        return Flow::Stop;
    }
    if let Some(why) = r.wait_for_user {
        wait_for_user(me, id, &why).await;
        return Flow::Stop;
    }
    Flow::Result(r.out, r.image)
}

/// Does this call need the user's OK first, going by its own rules and what the app said about it (`look`)?
fn need_for(phone: bool, c: &ToolCall, look: &Look) -> Option<Need> {
    let control = guard::approval_control(look.label.as_deref()).then(|| {
        let l = look.label.clone().unwrap_or_default();
        let verb = match c.name.as_str() {
            "tap" => "Tap",
            "click" => "Click",
            _ => "Press and hold",
        };
        Need {
            what: format!("{verb} “{}” (it would approve something; only you can)", take(&l, 60)),
            category: Some("account".into()),
            kind: Some("account".into()),
            element_label: look.label.clone(),
            ..Need::default()
        }
    });
    if control.is_some() {
        control
    } else if phone {
        if let Some(what) = guard::phone_approval(&c.name, &c.args, look.label.as_deref(), look.extra.as_deref()) {
            Some(Need { what, element_label: look.label.clone(), ..Need::default() })
        } else {
            look.need.clone().map(|mut n| {
                if n.element_label.is_none() {
                    n.element_label.clone_from(&look.label);
                }
                n
            })
        }
    } else {
        guard::pc_approval(&c.name, &c.args)
            .map(|what| Need { what, ..Need::default() })
            .or_else(|| look.extra.clone().map(|what| Need { what, ..Need::default() }))
            .or_else(|| look.need.clone())
    }
}

/// A request saved by an older Atlas has no number yet: it gets one, so it can still be answered (R16-R11). No yes is
/// held for it: whoever answers names the number it has from now on.
pub(crate) async fn number_requests(me: &Arc<Inner>) {
    let old: Vec<(String, Approval)> = me
        .lock()
        .jobs
        .iter()
        .filter_map(|j| Some((j.id.clone(), j.approval.clone()?)))
        .filter(|(_, a)| a.decision.is_none() && a.req.as_deref().unwrap_or_default().is_empty())
        .collect();
    for (id, a) in old {
        let (req, detail) = (me.host.new_id(), detail_for(me, &id, &a).await);
        me.with_job(&id, |j| {
            // only the very request read above, still unanswered
            if let Some(now) = j.approval.as_mut().filter(|now| **now == a) {
                now.req = Some(req);
                now.detail = detail;
            }
        });
        me.changed();
    }
}

/// What the sentence leaves out: the whole command, text or email ([`askid::detail_of`]).
async fn detail_for(me: &Arc<Inner>, id: &str, a: &Approval) -> String {
    let extra = match (&a.tool, me.snapshot_of(id)) {
        (Some(t), Some(job)) => {
            let call = ToolCall::new(t.clone(), a.args.clone().unwrap_or_else(|| json!({})));
            me.host.approval_extra(job, call).await
        }
        _ => String::new(),
    };
    askid::detail_of(a.tool.as_deref(), a.args.as_ref(), &a.what, &extra)
}

/// A tool its access doesn't include. For an order the user is told where to turn it on (R13-R14), unless nothing is known
/// about the bot at all.
fn not_allowed(me: &Arc<Inner>, id: &str, tool: &str) -> Flow {
    const TRADING_OFF: &str = "Trading is off for this bot. Turn it on in Bots.";
    let order = bots::capability_of(tool) == ("trading", true);
    if !order || me.bots_ready(id).is_err() {
        return Flow::Result(access_error(tool), None);
    }
    me.with_job(id, |j| j.step(TRADING_OFF));
    Flow::Result(format!("Error: {TRADING_OFF} Say exactly that in your report; don't look for another way."), None)
}

fn access_error(tool: &str) -> String {
    format!(
        "Error: this bot's access doesn't include {tool} ({}). Do it another way, or say in your report that the user would need to allow it.",
        bots::capability_of(tool).0
    )
}

/// `finish`: helpers still busy, plan steps left, then the checker (top-level missions), then done.
#[allow(clippy::too_many_arguments)]
async fn finish(
    me: &Arc<Inner>,
    id: &str,
    token: u64,
    p: &Provider,
    c: &ToolCall,
    turn: &Turn,
    wrapping: bool,
    results: &mut Vec<ToolResult>,
) -> Flow {
    let Some(j) = me.snapshot_of(id) else { return Flow::Stop };
    let busy: Vec<String> = {
        let st = me.lock();
        j.children
            .iter()
            .filter_map(|k| st.jobs.iter().find(|x| &x.id == k))
            .filter(|k| !k.is_final())
            .map(|k| k.id.clone())
            .collect()
    };
    if !busy.is_empty() && !j.finish_nudged && !wrapping {
        me.with_job(id, |j| j.finish_nudged = true);
        return Flow::Result(
            format!(
                "{} of your helpers are still working. Call wait_for_helpers to get their reports first (or call finish again to finish without them).",
                busy.len()
            ),
            None,
        );
    }
    let open = j.plan.iter().filter(|x| !x.done).count();
    if states::remind_open_steps(open, j.plan_nudged, wrapping) {
        me.with_job(id, |j| j.plan_nudged = true);
        return Flow::Result(states::open_steps_reminder(open), None);
    }
    for k in &busy {
        Inner::stop(me, k);
    }
    let given = text::field(&c.args, "report");
    let report = if !given.is_empty() {
        given
    } else if !turn.text.is_empty() {
        turn.text.clone()
    } else {
        prompts::compiled(&j)
    };
    // checking before claiming success (top-level missions; agents are checked as part of their mission's report)
    if me.cfg.checker && j.parent.is_none() && !wrapping {
        if j.dry_run {
            me.with_job(id, |j| j.verify.status = "skipped".into());
            complete(me, id, &report);
            return Flow::Stop;
        }
        let v = verify(me, id, token, p, &report).await;
        if !me.mine(id, token) {
            return Flow::Stop;
        }
        let Some((ok, problems)) = v else {
            me.with_job(id, |j| {
                j.verify.status = "skipped".into();
                j.step("Couldn't run the check this time");
            });
            complete(me, id, &report);
            return Flow::Stop;
        };
        if ok {
            me.with_job(id, |j| {
                j.verify.status = "passed".into();
                j.step("Checked: the report holds up");
            });
            complete(me, id, &report);
            return Flow::Stop;
        }
        let problems =
            if problems.is_empty() && me.phone() { "It does not do the whole job yet.".to_owned() } else { problems };
        let shown = if problems.is_empty() { "It does not do the whole job yet.".to_owned() } else { problems.clone() };
        let failed = me
            .with_job(id, |j| {
                j.verify.rounds += 1;
                j.verify.notes.push(shown);
                while j.verify.notes.len() > 5 {
                    j.verify.notes.remove(0);
                }
                if j.verify.rounds >= 3 {
                    j.verify.status = "failed".into();
                    j.step("Still not confirmed after 3 checks");
                    return true;
                }
                j.verify.status = "none".into();
                j.note(format!(
                    "THE CHECKER FOUND PROBLEMS with your report (fix them, verify by re-reading, then call finish again):\n{problems}"
                ));
                j.step("The check found problems: fixing them");
                false
            })
            .unwrap_or(true);
        if failed {
            complete(me, id, &report);
            return Flow::Stop;
        }
        me.persist();
        me.changed();
        if let Some(j) = me.snapshot_of(id) {
            me.touch(&j);
        }
        let _ = results;
        return Flow::Result(
            format!(
                "Not done yet: a check of your report found problems:\n{problems}\nFix each one (re-read pages or files to be sure), then call finish again."
            ),
            None,
        );
    }
    complete(me, id, &report);
    Flow::Stop
}

/// Parses "web, browser:read" into `{web: write, browser: read}`.
fn wanted_access(s: &str) -> Value {
    let mut want = serde_json::Map::new();
    for part in s.split(|c: char| c == ',' || c.is_whitespace()).filter(|x| !x.is_empty()) {
        let mut bits = part.split(':');
        let cap = bits.next().unwrap_or_default();
        let m = if bits.next() == Some("read") { "read" } else { "write" };
        want.insert(cap.into(), json!(m));
    }
    Value::Object(want)
}

/// `spawn_agent(role, task, access?)`: a short-lived worker for one part of the job, never wider access than its
/// parent's, with a share of the bot's remaining day.
fn spawn_agent(me: &Arc<Inner>, id: &str, j: &Job, a: &Value) -> String {
    let phone = me.phone();
    let role = take(text::trim(&text::field(a, "role")), 120).to_owned();
    let task = text::trim(&text::field(a, "task")).to_owned();
    let max_depth = i64::try_from(bots::MAX_AGENT_DEPTH).unwrap_or(4);
    if phone && j.depth >= max_depth {
        return "Agents can't start agents this deep: do it yourself.".into();
    }
    if role.is_empty() || task.is_empty() {
        return "Error: give the agent a role and a task.".into();
    }
    let (n_children, tree) = {
        let st = me.lock();
        let k = st.jobs.iter().find(|k| k.id == id).unwrap_or(j);
        (k.children.len(), tree_size(&st.jobs, k))
    };
    if n_children >= bots::MAX_AGENT_CHILDREN || tree >= bots::MAX_AGENT_TREE {
        return format!(
            "This job already has as many agents as Atlas allows ({} per bot, {} in all). Do the rest yourself or wait for one to finish.",
            bots::MAX_AGENT_CHILDREN,
            bots::MAX_AGENT_TREE
        );
    }
    // narrower access only: never wider than this bot's own
    let want = text::field(a, "access");
    let root = me.root_snapshot(j);
    let bot = me.bot_of_id(id);
    let sp = if phone { j.specialist.clone().or_else(|| root.bot.clone()) } else { root.specialist.clone() };
    let (Ok(record), Ok(budget)) = (sp.map_or(Ok(None), |s| me.bot_record(&s)), me.budget_of(&bot)) else {
        return "Error: Atlas couldn't read this bot's limits just now, so no agent was started. Try again in a moment.".into();
    };
    let mine: Option<Value> = j.access.clone().or_else(|| record.map(|b| bots::access_of(&b)).filter(Value::is_object));
    let access = if !text::trim(&want).is_empty() {
        Some(bots::narrow_access(mine.as_ref().unwrap_or(&Value::Null), &wanted_access(&want)))
    } else if phone {
        mine
    } else {
        j.access.clone()
    };
    let left = me.usage.check(&bot, &budget);
    let num = |k: &str| text::as_text(left.get(k)).parse::<f64>().unwrap_or(0.0);
    let (calls, ms) = bots::agent_slice(num("callsLeft"), num("msLeft"));
    let opts = DeployOpts {
        bot: j.specialist.clone(),
        parent: Some(id.to_owned()),
        role: Some(role.clone()),
        access,
        max_calls: (calls as i64).min(400),
        max_ms: (ms as i64).min(2 * 3_600_000),
        ..DeployOpts::default()
    };
    let k = Inner::deploy(me, text::first_line(&task), &task, opts);
    me.with_job(id, |j| {
        j.children.push(k.id.clone());
        j.step(format!("Started an agent ({role}): {}", take(&k.goal, 100)));
    });
    me.persist();
    let when = if phone { "the phone allows" } else { "the device allows" };
    format!(
        "The agent \"{role}\" is on it, in parallel when {when}. Keep working on other parts; call wait_for_helpers when you need its report."
    )
}

/// `delegate(specialist, task)`: hands part of the job to another standing bot (its own access and memory apply).
fn delegate(me: &Arc<Inner>, id: &str, j: &Job, a: &Value) -> String {
    let max_depth = i64::try_from(bots::MAX_AGENT_DEPTH).unwrap_or(4);
    if me.phone() && j.depth >= max_depth {
        return "Helpers can't hand work on any further: do it yourself.".into();
    }
    let want = text::field(a, "specialist");
    let Some(sp) = me.bot_by_name(&want) else {
        let team: Vec<String> = me.host.bots().unwrap_or_default().iter().map(|b| text::field(b, "name")).collect();
        return format!("There's no specialist bot called \"{want}\". The team: {}.", team.join(", "));
    };
    let task = text::trim(&text::field(a, "task")).to_owned();
    if task.is_empty() {
        return "Error: say what the helper should do.".into();
    }
    let (n_children, tree) = {
        let st = me.lock();
        let k = st.jobs.iter().find(|k| k.id == id).unwrap_or(j);
        (k.children.len(), tree_size(&st.jobs, k))
    };
    if n_children >= bots::MAX_AGENT_CHILDREN || tree >= bots::MAX_AGENT_TREE {
        return format!(
            "You already have {} helpers: that's the limit. Do the rest yourself.",
            bots::MAX_AGENT_CHILDREN
        );
    }
    let (calls, ms) = states::child_budget(j.max_calls, j.tool_calls, j.max_ms, j.work_ms);
    let sp_id = text::field(&sp, "id");
    let sp_name = text::field(&sp, "name");
    let k = Inner::deploy(
        me,
        text::first_line(&task),
        &task,
        DeployOpts {
            bot: Some(sp_id),
            parent: Some(id.to_owned()),
            max_calls: calls,
            max_ms: ms,
            ..DeployOpts::default()
        },
    );
    me.with_job(id, |j| {
        j.children.push(k.id.clone());
        j.step(format!("Handed to {sp_name}: {}", take(&k.goal, 100)));
    });
    me.persist();
    format!("{sp_name} is on it. Keep working on other parts; call wait_for_helpers when you need its report.")
}

/// Runs one of the device's tools for the mission, with the "doing it now" mark on disk around it.
/// `Err`: it was not done, and why.
async fn run_tool(
    me: &Arc<Inner>,
    id: &str,
    c: &ToolCall,
    approved: bool,
    approved_what: Option<&str>,
) -> Result<ToolOut, String> {
    let phone = me.phone();
    let what = me.label(c);
    let j = me.with_job(id, |j| {
        if !phone && c.name.starts_with("browser_") {
            // marked before it runs: a Stop while the first page is still opening must close the window too
            j.set_flag("browser", true);
        }
        j.current = Some(what.clone());
        j.pending = Some(what.clone());
        j.clone()
    });
    let Some(j) = j else { return Err("Error: the mission is gone.".into()) };
    if me.persist_now().await.is_err() && bots::capability_of(&c.name).1 {
        // without the mark on disk, a crash in the middle would look like "not started" and it could be done twice
        me.with_job(id, |j| {
            j.pending = None;
            j.step(format!("Not done, Atlas couldn't save its journal: {what}"));
        });
        return Err("Error: Atlas can't save its journal right now (is the storage full?), so this was NOT done. Nothing that changes things can be done until it can; say so in your report.".into());
    }
    me.changed();
    let r = me
        .host
        .run_tool(c.clone(), RunOpts { approved, approved_what: approved_what.map(str::to_owned), job: j.clone() })
        .await;
    let (cap, _) = bots::capability_of(&c.name);
    let limit = prompts::recent_limit(me.cfg.device, &c.name);
    let url = if c.name == "read_page" { text::field(&c.args, "url") } else { r.url.clone().unwrap_or_default() };
    let url = text::trim(&url).to_owned();
    let step = match &r.step {
        StepText::Silent if !phone => None,
        StepText::Text(s) if !s.is_empty() => Some(s.clone()),
        // the phone's trading steps say how an order went when it didn't
        _ if phone && cap == "trading" && (r.out.starts_with("Error") || r.out.starts_with("Not ")) => {
            Some(format!("{what}: {}", take(&r.out, 120)))
        }
        _ => Some(what.clone()),
    };
    me.with_job(id, |j| {
        j.pending = None;
        j.tool_calls += 1;
        if let Some(s) = step {
            j.step(s);
        }
        let local = url.starts_with("http://127.0.0.1")
            || url.starts_with("http://localhost")
            || url.starts_with("https://127.0.0.1")
            || url.starts_with("https://localhost");
        if url.starts_with("http") && (phone || !local) {
            j.add_source(&url);
        }
        j.add_recent(format!("{what}:\n{}", take(&r.out, limit)));
    });
    me.act(&j, &c.name, approved_what.unwrap_or(&what), text::first_line(&r.out));
    me.persist();
    Ok(r)
}

/// The user decided on an approval, or answered a question: act on it before the bot carries on.
async fn take_decisions(me: &Arc<Inner>, id: &str, token: u64) {
    let phone = me.phone();
    let a = me.with_job(id, |j| {
        if let (Some(q), Some(ans)) = (j.question.clone(), j.answer.clone()) {
            j.note(format!("You asked the user: {q}. They answered: {ans}"));
            j.step(format!("You answered: {}", take(&ans, 120)));
        }
        if j.answer.is_some() {
            j.question = None;
            j.answer = None;
        }
        let a = j.approval.clone()?;
        a.decision.as_ref()?;
        j.approval = None;
        Some(a)
    });
    let Some(Some(a)) = a else { return };
    let decision = a.decision.clone().unwrap_or_default();
    if decision == "undone" {
        me.with_job(id, |j| {
            j.note(format!(
                "The user tapped Undo on: {}. It was NOT done. Don't try it again; find another way or finish without it.",
                a.what
            ));
        });
        me.persist();
        return;
    }
    if decision == "denied" {
        me.with_job(id, |j| {
            j.note(if a.auto {
                format!("The user never allows this kind of action ({}). Don't do it; find another way or finish without it.", a.what)
            } else {
                format!("The user said NO to: {}. Don't do it; find another way or finish without it.", a.what)
            });
            if !a.auto {
                j.step(format!("You said no to: {}", a.what));
            }
        });
        me.persist();
        return;
    }
    // a yes is for now. It can have waited: while his bots' settings can't be read nothing runs (014-R12). One that doesn't
    // say when it was asked has no time left either
    if a.asked_at <= 0 || atlas_rules::autonomy::expired(a.asked_at, me.now(), "bot") {
        let hours = atlas_rules::autonomy::ask_ttl_ms("bot") / 3_600_000;
        me.with_job(id, |j| {
            j.note(format!(
                "The user approved: {}, but that was over {hours} hours ago, before it could be done, so it was NOT done. Ask again if it's still needed.",
                a.what
            ));
            j.step(format!("Your OK ran out before it could be done: {}", a.what));
        });
        me.persist();
        return;
    }
    if !a.auto {
        me.with_job(id, |j| j.step(format!("You approved: {}", a.what)));
    }
    // still exactly the request the user saw (what it says, everything shown with it, the tool and its arguments)
    if a.ok.is_none() || a.ok != askid::token_of(&a) {
        changed_since(me, id, &a);
        return;
    }
    let (Some(tool), Some(args)) = (a.tool.clone(), a.args.clone().or_else(|| (!phone).then(|| json!({})))) else {
        me.with_job(id, |j| j.note(format!("The user approved: {}. Go ahead with exactly that.", a.what)));
        me.persist();
        return;
    };
    if !me.snapshot_of(id).is_some_and(|j| me.may_use(&j, &tool)) {
        // his yes was for this action, not for a bot whose limits changed, or can't be read, since then
        me.with_job(id, |j| {
            j.note(format!("The user approved: {}, but it was NOT done: this bot may not use {tool} now.", a.what));
            j.step(format!("Not done, this bot may not do it now: {}", a.what));
        });
        me.persist();
        return;
    }
    let call = ToolCall::new(tool.clone(), args);
    if phone && let Some(was) = &a.element_label {
        // the screen (or page) must still show what the user approved
        let snap = me.snapshot_of(id);
        let now = match snap {
            Some(j) => me.host.label_now(j, call.clone()).await,
            None => None,
        };
        if now.as_deref() != Some(was.as_str()) {
            let place = if tool.starts_with("browser_") { "page changed" } else { "screen changed" };
            let again = if tool.starts_with("browser_") { "Read the page again" } else { "Read the screen again" };
            me.with_job(id, |j| {
                j.note(format!(
                    "The user approved: {}, but the {place} before it could be done, so it was NOT done. {again}; ask again if it's still needed.",
                    a.what
                ));
            });
            me.persist();
            return;
        }
    }
    if !me.mine(id, token) {
        return;
    }
    // ask the app's rules again: what they'd say now must be what was approved (a LIVE order is held to its ticket
    // instead, by the app). This is also the last look before the screen is touched: tapping Approve on a card is
    // exactly when Atlas itself is in front
    if !tool.starts_with("trade_") {
        let Some(j) = me.snapshot_of(id) else { return };
        let look = me.host.look(j, call.clone()).await;
        let own = guard::own_screen_refusal(&tool, &call.args, look.front_app.as_deref(), &me.cfg.app_package);
        if let Some(why) = look.refuse.clone().or(own.map(str::to_owned)) {
            me.with_job(id, |j| j.note(format!("The user approved: {}, but it was NOT done. {why}", a.what)));
            me.persist();
            return;
        }
        // the phone's "use your screen" heads-up names the app in front, which answering it can change (the notification
        // shade, Atlas); what a tap would press was compared above, and the arguments are in the token
        let heads_up = phone && a.category.as_deref() == Some("screen");
        let same = heads_up || need_for(phone, &call, &look).is_some_and(|n| n.what == a.what);
        if !same || detail_for(me, id, &a).await != a.detail {
            changed_since(me, id, &a);
            return;
        }
        if !me.mine(id, token) {
            return;
        }
    }
    let r = match run_tool(me, id, &call, true, Some(&a.what)).await {
        Ok(r) => r,
        Err(why) => {
            me.with_job(id, |j| j.note(format!("The user approved: {}, but it was NOT done. {why}", a.what)));
            me.persist();
            return;
        }
    };
    // listed as done without asking only now that it is
    if a.auto {
        // the phone's trading tools have no line of their own: what comes back says how it went
        let own = match &r.step {
            StepText::Text(s) => Some(s.as_str()),
            _ if phone && bots::capability_of(&tool).0 == "trading" => Some(tool.as_str()),
            _ => None,
        };
        if let Some(what) = atlas_rules::autonomy::listed(&a.what, Some(&r.out), own) {
            me.host.note_done(&what, a.kind.as_deref().unwrap_or("other"));
        }
    }
    let first = take(text::first_line(&r.out), 300).to_owned();
    me.with_job(id, |j| {
        if phone && bots::capability_of(&tool).0 == "trading" {
            j.note(format!("Approved: {}. Result: {first}", take(&a.what, 200)));
        } else {
            j.note(format!("Approved and done: {}. Result: {first}", a.what));
        }
    });
    me.persist();
    if let Some(why) = r.handover {
        hand_over(me, id, &why).await;
    } else if let Some(why) = r.wait_for_user {
        wait_for_user(me, id, &why).await;
    }
}

/// An approved action that isn't what the user saw any more: not done, and the bot is told.
fn changed_since(me: &Arc<Inner>, id: &str, a: &Approval) {
    me.with_job(id, |j| {
        j.note(format!(
            "The user approved: {}, but it isn't what it was when they saw it, so it was NOT done. Look again; ask again if it's still needed.",
            a.what
        ));
        j.step(format!("Not done, it changed after your OK: {}", a.what));
    });
    me.persist();
}

/// The autonomy decision for an action that needs an OK: go, go with 10 seconds to Undo, ask, or never.
async fn ask_approval(me: &Arc<Inner>, id: &str, mut a: Approval) {
    let Some(j) = me.snapshot_of(id) else { return };
    let host = me.host.clone();
    let phone = me.phone();
    a.req = Some(host.new_id());
    a.detail = detail_for(me, id, &a).await;
    let args = a.args.clone().unwrap_or(Value::Null);
    let call_args = CallArgs {
        label: Some(text::field(&args, "label")).filter(|s| !s.is_empty()),
        text: Some(text::field(&args, "text")).filter(|s| !s.is_empty()),
        method: Some(text::field(&args, "method")).filter(|s| !s.is_empty()),
        path: Some(text::field(&args, "path")).filter(|s| !s.is_empty()),
        command: Some(text::field(&args, "command")).filter(|s| !s.is_empty()),
    };
    if a.category.is_none() {
        let risk = text::as_text(a.rest.get("riskText"));
        // its kind: the strongest risk in everything it says (the page around it too, when the app looked)
        a.category = Some(if !phone && !risk.is_empty() {
            approvals::strongest_category(&format!("{risk} {}", a.what), a.tool.as_deref(), &call_args).to_owned()
        } else {
            approvals::category_of(a.tool.as_deref(), &call_args, &a.what).to_owned()
        });
    }
    // money (a payment page, or a buy/pay/order action) is the purchase kind and always waits for a tap
    let kind = a.kind.clone().unwrap_or_else(|| {
        autonomy::kind_for(
            host.as_ref(),
            a.tool.as_deref(),
            a.args.as_ref(),
            a.category.as_deref(),
            &a.what,
            a.must_ask,
        )
        .to_owned()
    });
    a.kind = Some(kind.clone());
    let now = me.now();
    let day = autonomy::today(now, me.clock.offset_min(now));
    let bot = me.bot_id_of(&j);
    let root = me.root_snapshot(&j);
    let d = autonomy::decide(host.as_ref(), &kind, a.must_ask, &bot, &root.id, &day);
    let mut act = d.act.to_owned();
    if act == "undo" {
        me.with_job(id, |j| j.current = Some(format!("About to: {} (10 seconds to Undo)", take(&a.what, 100))));
        let _ = me.persist_now().await;
        me.changed();
        act = match host.countdown(a.what.clone()).await {
            Some(true) => "go".into(),
            Some(false) => "undone".into(),
            None => "ask".into(),
        };
        // paused or stopped during the countdown: nothing is done (on Resume it looks again and asks again)
        if me.snapshot_of(id).is_none_or(|j| j.state != states::RUNNING) {
            me.with_job(id, |j| j.current = None);
            me.persist();
            me.changed();
            return;
        }
    }
    if act != "ask" {
        a.decision = Some(
            match act.as_str() {
                "go" => "approved",
                "deny" => "denied",
                _ => "undone",
            }
            .into(),
        );
        a.auto = act != "undone";
        a.ok = askid::token_of(&a);
        a.asked_at = me.now();
        let step = match act.as_str() {
            "go" => format!("Going ahead on its own ({}): {}", d.why, a.what),
            "deny" => {
                let what_kind = if phone {
                    atlas_rules::autonomy::kind_label(&kind).to_lowercase()
                } else {
                    approvals::category_label(a.category.as_deref().unwrap_or("other")).to_lowercase()
                };
                format!("Not done: you never allow {what_kind}: {}", a.what)
            }
            _ => format!("You tapped Undo: {}", a.what),
        };
        let now = me.now();
        me.with_state(id, RUNNING, |j| {
            j.approval = Some(a.clone());
            j.current = None;
            j.step(step);
            // straight back in the queue: the decision is acted on at the start of its next turn, like a tapped one
            j.move_to(AWAITING_APPROVAL, now);
            j.move_to(QUEUED, now);
        });
        let _ = me.persist_now().await;
        me.changed();
        return;
    }
    a.asked_at = me.now();
    let now = a.asked_at;
    let what = a.what.clone();
    let j2 = me.with_state(id, RUNNING, |j| {
        j.approval = Some(a);
        j.current = None;
        j.move_to(AWAITING_APPROVAL, now);
        j.step(format!("Waiting for your OK: {what}"));
        j.clone()
    });
    let _ = me.persist_now().await;
    if let Some(j2) = j2 {
        me.notify(&j2, "Atlas Bot needs your OK", &what, Alert::Approval);
        me.approval_needed(&j2, &what);
        me.touch(&j2);
    }
    me.changed();
    me.batch_notify();
}

/// Today's budget is used up: the mission waits for the user ("give it more" or "stop").
async fn budget_stop(me: &Arc<Inner>, id: &str, c: &Value) {
    let bot = me.bot_of_id(id);
    let name = me
        .bot_record(&bot)
        .ok()
        .flatten()
        .map(|b| text::field(&b, "name"))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Atlas Bot".into());
    let why = if text::field(c, "reason") == "calls" { "AI calls" } else { "working time" };
    let now = me.now();
    let j = me.with_state(id, RUNNING, |j| {
        j.budget_stop = true;
        j.current = None;
        j.question = Some(format!(
            "{name} used today's budget ({why}). Give it more for today, or stop and report what it has?"
        ));
        j.move_to(AWAITING_ANSWER, now);
        j.step("Stopped: today's budget is used up");
        j.clone()
    });
    let _ = me.persist_now().await;
    if let Some(j) = j {
        me.notify(&j, &format!("{name} used today's budget"), &j.goal, Alert::Plain);
        me.budget_exhausted(&bot, &j);
        me.touch(&j);
    }
    me.changed();
}

/// PC: the user needs to take over the bot's browser; the mission waits for Hand Back.
async fn hand_over(me: &Arc<Inner>, id: &str, why: &str) {
    let q0 = atlas_rules::plain::reply(why);
    let q = take(if q0.is_empty() { why } else { &q0 }, 600).to_owned();
    let now = me.now();
    let j = me.with_state(id, RUNNING, |j| {
        j.question = Some(q.clone());
        j.set_flag("handover", true);
        j.current = None;
        j.move_to(AWAITING_ANSWER, now);
        j.clone()
    });
    let _ = me.persist_now().await;
    if let Some(j) = j {
        me.notify(&j, "Atlas Bot needs you in the browser", &q, Alert::Browser);
    }
    me.changed();
}

/// Phone: the bot needs the user in its browser (a sign-in, a human check); the alert opens the browser.
async fn wait_for_user(me: &Arc<Inner>, id: &str, what: &str) {
    let now = me.now();
    let j = me.with_state(id, RUNNING, |j| {
        j.question = Some(take(what, 600).to_owned());
        j.current = None;
        j.move_to(AWAITING_ANSWER, now);
        j.step(take(what, 120));
        j.clone()
    });
    let _ = me.persist_now().await;
    if let Some(j) = j {
        me.notify(&j, "Atlas Bot needs you in its browser", what, Alert::Browser);
    }
    me.changed();
}

/// Phone: a heavy job; tell the user (once) that the laptop would do it better. The bot carries on meanwhile.
fn suggest_laptop(me: &Arc<Inner>, id: &str, reason: &str) {
    let r0 = atlas_rules::plain::reply(reason);
    let r = take(if r0.is_empty() { "It's a big job." } else { &r0 }, 200).to_owned();
    let j = me.with_job(id, |j| {
        if j.suggest_pc().is_some() {
            return None;
        }
        j.rest.insert("suggestPc".into(), json!(r));
        j.step(states::LAPTOP_HINT);
        Some(j.clone())
    });
    if let Some(Some(j)) = j {
        me.notify(&j, &format!("Atlas Bot: {}", j.goal), &format!("{} ({r})", states::LAPTOP_HINT), Alert::Plain);
        me.persist();
        me.changed();
    }
}

/// The checker: a fresh, read-only look at the report before it counts as done (docs/BOTS_V2.md §9). `Some((ok,
/// problems))`, or `None` when the check couldn't run. Its calls count against the budget like any other.
async fn verify(me: &Arc<Inner>, id: &str, token: u64, p: &Provider, report: &str) -> Option<(bool, String)> {
    let dev = me.cfg.device;
    let j = me.with_job(id, |j| {
        j.verify.status = "checking".into();
        j.current = Some("Checking its work".into());
        j.clone()
    })?;
    let _ = me.persist_now().await;
    me.changed();
    me.touch(&j);
    let read_only = |name: &str| {
        let (cap, w) = bots::capability_of(name);
        cap != "core" && !w
    };
    let mut tools: Vec<Value> = me.tools_for(&j).into_iter().filter(|t| read_only(&text::field(t, "name"))).collect();
    tools.push(prompts::verdict());
    let brief = prompts::checker_brief(dev, &j, report);
    let mut sess = me.host.open_session(p, &brief, &tools).ok()?;
    let bot = me.bot_of_id(id);
    let budget = me.budget_of(&bot).ok()?;
    for _ in 0..8 {
        if me.over_budget(id).is_some() || !me.mine(id, token) {
            return None;
        }
        let day = me.usage.reserve_call(&bot, &budget).ok()?;
        let Called::Answered(Ok(turn)) =
            call_model(me, id, token, sess.as_mut(), prompts::CHECKER_PROMPT.to_owned(), &budget).await
        else {
            me.usage.refund_call(&bot, &day);
            return None;
        };
        count_call(me, id, if dev == Device::Phone { &brief } else { report }, &turn);
        if let Some(v) = turn.calls.iter().find(|c| c.name == "verdict") {
            let ok = matches!(v.args.get("ok"), Some(Value::Bool(true))) || text::field(&v.args, "ok") == "true";
            let problems = take(text::trim(&text::field(&v.args, "problems")), 2000).to_owned();
            return Some((ok, problems));
        }
        if turn.calls.is_empty() {
            return None;
        }
        let mut results = Vec::new();
        for c in &turn.calls {
            let j = me.snapshot_of(id)?;
            let allowed =
                read_only(&c.name) && me.may_use(&j, &c.name) && (dev == Device::Phone || me.has_tool(&c.name));
            if !allowed {
                results.push(ToolResult {
                    call: c.clone(),
                    out: "The checker may only read (re-read pages and files, search).".into(),
                    image: None,
                });
                continue;
            }
            let r = run_tool(me, id, c, false, None).await.unwrap_or_else(ToolOut::text);
            results.push(ToolResult { call: c.clone(), out: r.out, image: r.image });
        }
        sess.results(results);
    }
    None
}

/// Done: the report (with the dry run's list and the checker's doubts), posted to the chat unless it's an agent's.
pub(crate) fn complete(me: &Arc<Inner>, id: &str, report: &str) {
    let now = me.now();
    let Some(j) = me.snapshot_of(id) else { return };
    let plain = atlas_rules::plain::reply(report);
    let mut body = if plain.is_empty() { prompts::compiled(&j) } else { plain };
    if j.dry_run && !j.intended.is_empty() {
        body.push_str("\n\n## What it would do (dry run: none of this was done)\n");
        body.push_str(&j.intended.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n"));
    }
    if j.verify.status == "failed" {
        body.push_str("\n\n> **Not confirmed.** Atlas checked this report and could not confirm everything in it:\n");
        let last = j.verify.notes.last().cloned().unwrap_or_default();
        body.push_str(&last.split('\n').map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n"));
    }
    let footer = me.host.report_footer(&j);
    // a stop or a pause that came first wins: then nothing is reported as finished
    let j = me.with_state(id, RUNNING, |j| {
        j.report = Some(format!("{body}{footer}"));
        for p in &mut j.plan {
            p.done = true;
        }
        j.current = None;
        j.error = None;
        j.move_to(states::COMPLETED, now);
        j.clone()
    });
    let Some(j) = j else { return };
    // a helper's report goes back to the bot that sent it, not into the chat
    if j.parent.is_some() {
        me.persist();
        me.changed();
        if !me.phone() {
            me.host.on_final(&j);
        }
        me.touch(&j);
        let me2 = me.clone();
        me.rt.spawn(async move { Inner::pump(&me2) });
        return;
    }
    if !j.posted {
        me.with_job(id, |x| x.posted = true);
        me.host.post(&format!("**Atlas Bot finished:** {}\n\n{}", j.goal, j.report.clone().unwrap_or_default()));
    }
    if me.phone() && j.flag("memo") {
        me.host.voice_memo(&j);
    }
    me.notify(&j, "Atlas Bot is done", &j.goal, Alert::Plain);
    if !me.phone() {
        let v = &j.verify.status;
        let tag = if v == "passed" {
            " (checked)"
        } else if v == "failed" {
            " (not fully confirmed)"
        } else {
            ""
        };
        bot_log(me, &j, &format!("{}{}{tag}", if j.dry_run { "Dry run: " } else { "" }, j.goal));
    }
    me.persist();
    me.changed();
    if !me.phone() {
        me.host.on_final(&j);
    }
    me.touch(&j);
}

/// A line in a standing bot's dated work log (PC; missions of the general Atlas Bot and agents have none).
fn bot_log(me: &Inner, j: &Job, text_in: &str) {
    if j.parent.is_some() {
        return;
    }
    if let Some(b) = j.bot.as_deref().filter(|b| *b != "atlas" && !b.is_empty()) {
        me.host.add_bot_log(b, me.now(), &j.id, text_in);
    }
}

/// It couldn't finish.
pub(crate) fn fail(me: &Arc<Inner>, id: &str, why: &str) {
    let now = me.now();
    let r = me.with_state(id, RUNNING, |j| {
        j.error = Some(why.to_owned());
        j.current = None;
        let moved = j.move_to(states::FAILED, now);
        (moved, j.clone())
    });
    if let Some((moved, j)) = r {
        if moved {
            match me.cfg.device {
                Device::Phone => me.notify(&j, "Couldn't finish", why, Alert::Plain),
                Device::Pc => {
                    me.notify(&j, "Atlas Bot couldn't finish", why, Alert::Plain);
                    me.host.on_final(&j);
                    bot_log(me, &j, &format!("Couldn't finish: {} ({})", j.goal, take(why, 120)));
                }
            }
        }
        me.touch(&j);
    }
    me.persist();
}

/// Its bot's record isn't there: it waits, without a tool or an AI call, until it is ([`Inner::look_at_held`]). It never fails
/// because of that, however long it takes (014-R3); the user is told once, and can stop it.
fn hold(me: &Arc<Inner>, id: &str, why: &str) {
    let now = me.now();
    let r = me.with_state(id, RUNNING, |j| {
        let first = j.error.as_deref() != Some(why);
        if first {
            j.error = Some(why.to_owned());
            j.step(format!("Waiting: {why}"));
        }
        j.retry_at = now + states::HOLD_MS;
        j.current = None;
        j.move_to(WAITING_RETRY, now);
        first.then(|| j.clone())
    });
    if let Some(Some(j)) = r {
        me.notify(&j, "A bot is waiting", why, Alert::Plain);
        me.touch(&j);
    }
    me.persist();
    me.changed();
}

/// Its bot's record is there but doesn't say what it may do or spend: the user is told, once per mission.
fn tell_damaged(me: &Arc<Inner>, id: &str) {
    const TOLD: &str = "toldDamaged";
    let Some(j) = me.snapshot_of(id) else { return };
    // an agent's mission has said it already
    let Some(why) = me.access_for(&j).damaged().filter(|_| j.parent.is_none() && !j.flag(TOLD)) else { return };
    let j = me.with_job(id, |j| {
        j.set_flag(TOLD, true);
        j.step(why.clone());
        j.clone()
    });
    if let Some(j) = j {
        me.notify(&j, "A bot needs you", &why, Alert::Plain);
    }
    me.persist();
}

/// The AI service was busy: wait 1, 2, 4, 8, 16 minutes, then give up after five tries.
fn wait_and_retry(me: &Arc<Inner>, id: &str, why: &str) {
    let n = me.with_state(id, RUNNING, |j| {
        j.retries += 1;
        j.retries
    });
    let Some(n) = n else { return };
    if n > states::MAX_RETRIES {
        return fail(me, id, &format!("{why} I tried {} times; it still didn't work.", states::MAX_RETRIES));
    }
    let wait = states::retry_delay(n);
    let now = me.now();
    me.with_state(id, RUNNING, |j| {
        j.retry_at = now + wait;
        j.error = Some(why.to_owned());
        j.current = None;
        j.move_to(WAITING_RETRY, now);
        j.step(format!("Waiting {} min to try again: {}", wait / 60_000, take(why, 100)));
    });
    me.persist();
    me.changed();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrower_access_is_read_from_words() {
        assert_eq!(wanted_access("web, browser:read"), json!({"web": "write", "browser": "read"}));
        assert_eq!(wanted_access(""), json!({}));
        let _ = AWAITING_APPROVAL;
    }
}
