//! The bots runtime: the journal of missions, the workers that run them, and everything the user can do to them.
//!
//! One [`Engine`] per app. It owns the journal (`bots.json`) and today's use (`crew-usage.json`), starts missions when
//! there's a free slot, and keeps them going until they finish or need the user. Ported from the PC's `createBots`
//! (`bots.js`) and the phone's `Bots` (`Bots.kt`), which run the same design; where they differ, [`Device`] picks
//! which one to follow (docs/rewrite/phase-4.md lists every difference).
//!
//! **How the state is shared.** Both originals keep all state on one thread (the phone's main thread, the PC's event
//! loop), so a mission's fields only ever change *between* waits. Here the state sits behind one lock that is never
//! held across a wait: a worker locks, reads or changes its mission, unlocks, then waits for the model or a tool. That
//! keeps the originals' guarantee (no change is ever half-made) while missions run on several threads.
//!
//! **No call into the app happens under the lock** (it may answer from its main thread, which may be waiting for us).
//!
//! **Nothing polls.** A worker waits on its model call or its tool; a mission waiting to retry has one timer set for
//! the earliest real deadline ([`Engine::pump`]); an idle engine has no task at all.
//!
//! **Crashes.** The journal is saved after every change, and before every action the mission is marked "doing this
//! now" and that mark is on disk before the action starts. After a restart, [`Engine::init`] puts running missions back
//! in the queue, except one whose action was half-way: that one waits for the user (`needs_review`), never replayed.

use crate::access;
use crate::askid;
use crate::autonomy;
use crate::host::{Alert, Clock, Device, Disk, Host, Pending, keep_aside};
use crate::job::Job;
use crate::states::{
    self, AWAITING_ANSWER, AWAITING_APPROVAL, CANCELLED, PAUSED, QUEUED, RUNNING, WAITING_HELPERS, WAITING_RETRY,
};
use crate::text::{self, take};
use crate::usage::{Spend, UsageBook};
use atlas_core::events::{Bus, Event, topic};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};

/// The journal's file name (both apps use it).
pub const JOURNAL: &str = "bots.json";

/// Event topics this crate adds to the shared ones (`area.what`, ARCHITECTURE §2 "events").
pub mod topics {
    /// An agent (a mission with a parent) moved on (`subject` = its id, `body.parent` = the parent's).
    pub const AGENT_UPDATED: &str = "agent.updated";
    /// A bot used today's budget (`subject` = the bot's id, `body.mission` = the mission's).
    pub const BUDGET_EXHAUSTED: &str = "budget.exhausted";
    /// Anything in the journal changed: screens showing missions re-read them.
    pub const BOTS_CHANGED: &str = "bots.changed";
}

/// How the engine behaves.
#[derive(Clone, Debug)]
pub struct Config {
    /// Which app's behaviour to follow.
    pub device: Device,
    /// Run the checker before a top-level report counts as done (both apps do; tests may turn it off).
    pub checker: bool,
    /// Atlas itself, as [`crate::host::Look::front_app`] names it (the phone: its package): a bot never works its screens.
    pub app_package: String,
}

impl Config {
    /// The phone's settings.
    pub fn phone(app_package: &str) -> Self {
        Config { device: Device::Phone, checker: true, app_package: app_package.into() }
    }

    /// The PC's settings. `own_window`: what the app's [`Host::look`] reports in `front_app` when Atlas's own window
    /// (any version of it) is in front, so a bot can never click or type there.
    pub fn pc(own_window: &str) -> Self {
        Config { device: Device::Pc, checker: true, app_package: own_window.into() }
    }
}

/// Where a new mission comes from and what it may do (`deploy`'s options in both apps).
#[derive(Clone, Debug, Default)]
pub struct DeployOpts {
    /// Its standing bot (`atlas` or none: the general one).
    pub bot: Option<String>,
    /// The routine that sent it.
    pub routine: Option<String>,
    /// The mission (or agent) that started it: it's an agent or helper.
    pub parent: Option<String>,
    /// An agent's share of tool steps.
    pub max_calls: i64,
    /// An agent's share of time.
    pub max_ms: i64,
    /// Where it came from: `{type, ref}`.
    pub source: Option<Value>,
    /// Plan and say what it would do; nothing risky happens.
    pub dry_run: bool,
    /// An ad-hoc agent's role.
    pub role: Option<String>,
    /// An agent's own capability map (never wider than its parent's).
    pub access: Option<Value>,
    /// Phone: also send the report as a voice memo.
    pub memo: bool,
}

/// One running worker: its token (a worker only touches its mission while the token is still the current one) and
/// the switch that cuts its model call short when the user pauses or stops it.
struct Worker {
    token: u64,
    cancel: watch::Sender<bool>,
}

/// The app couldn't say which bots there are. Never read as "no limits".
#[derive(Clone, Copy, Debug)]
pub(crate) struct NoAnswer;

pub(crate) struct State {
    pub(crate) jobs: Vec<Job>,
    workers: HashMap<String, Worker>,
    next_token: u64,
    loaded: bool,
    /// Missions [`Engine::load`] found half-way through an action: the user is told once.
    recovered: Vec<Job>,
    save_seq: u64,
    /// When the pump's timer is set for (ms), for the screens and tests.
    timer_at: Option<i64>,
}

pub(crate) struct Inner {
    pub(crate) host: Arc<dyn Host>,
    disk: Arc<dyn Disk>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) usage: UsageBook,
    pub(crate) cfg: Config,
    bus: Bus,
    st: Mutex<State>,
    saved_seq: Mutex<u64>,
    timer: Mutex<Option<tokio::task::AbortHandle>>,
    pub(crate) rt: Handle,
    idle: Notify,
}

/// The bots runtime. Cheap to clone; every clone is the same engine.
#[derive(Clone)]
pub struct Engine {
    pub(crate) inner: Arc<Inner>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine").field("device", &self.inner.cfg.device).finish_non_exhaustive()
    }
}

impl Engine {
    /// An engine for `host`, keeping its files on `disk`, with its own event bus. Workers run on `rt`.
    pub fn new(host: Arc<dyn Host>, disk: Arc<dyn Disk>, clock: Arc<dyn Clock>, cfg: Config, rt: Handle) -> Self {
        Self::with_bus(host, disk, clock, cfg, rt, Bus::new())
    }

    /// The same, publishing on `bus` (the app passes the process's bus, `atlas_core::events::bus()`).
    pub fn with_bus(
        host: Arc<dyn Host>,
        disk: Arc<dyn Disk>,
        clock: Arc<dyn Clock>,
        cfg: Config,
        rt: Handle,
        bus: Bus,
    ) -> Self {
        let usage = UsageBook::load(disk.clone(), clock.clone());
        Engine {
            inner: Arc::new(Inner {
                host,
                disk,
                clock,
                usage,
                cfg,
                bus,
                st: Mutex::new(State {
                    jobs: Vec::new(),
                    workers: HashMap::new(),
                    next_token: 0,
                    loaded: false,
                    recovered: Vec::new(),
                    save_seq: 0,
                    timer_at: None,
                }),
                saved_seq: Mutex::new(0),
                timer: Mutex::new(None),
                rt,
                idle: Notify::new(),
            }),
        }
    }

    /// The events this engine publishes (`mission.updated`, `agent.updated`, `approval.needed`, `budget.exhausted`,
    /// `bots.changed`).
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<Event> {
        self.inner.bus.subscribe()
    }

    /// Reads the journal (once) and puts interrupted missions where they belong; starts nothing. Nothing is ever
    /// written before this, so a mission sent too early can't replace a journal nobody has read yet.
    ///
    /// `Err`: the journal is there but can't be read (or a damaged one can't be kept aside). Then nothing runs and
    /// nothing is saved over it; missions sent meanwhile wait in memory, and the next call tries again.
    pub fn load(&self) -> Result<(), String> {
        let i = &self.inner;
        if i.lock().loaded {
            return Ok(());
        }
        let text = i.disk.read(JOURNAL)?;
        let pc = i.cfg.device == Device::Pc;
        let mut jobs = Vec::new();
        match text.as_deref().map(serde_json::from_str::<Value>) {
            Some(Ok(Value::Array(list))) => {
                for v in &list {
                    let Some(mut j) = Job::from_value(v) else { continue };
                    if !states::is_state(&j.state) {
                        // the PC skips a mission in a state it doesn't know; the phone marks it failed
                        if pc {
                            continue;
                        }
                        j.state = states::FAILED.into();
                    }
                    if pc {
                        // missions saved by an older Atlas don't have the v2 fields yet
                        defaults(&mut j);
                    }
                    jobs.push(j);
                }
            }
            Some(_) => {
                keep_aside(i.disk.as_ref(), JOURNAL, text.as_deref().unwrap_or_default(), i.now())?;
            }
            None => {}
        }
        let now = i.now();
        let mut alerts = Vec::new();
        for j in &mut jobs {
            let to = states::recover(&j.state, j.pending.is_some()).to_owned();
            if to != j.state {
                // straight from running: not a normal move, so set it directly and note it
                j.state.clone_from(&to);
                j.updated_at = now;
                j.history.push((now, to.clone()));
                j.current = None;
                if to == states::NEEDS_REVIEW {
                    alerts.push(j.clone());
                }
            }
        }
        {
            let mut st = i.lock();
            if st.loaded {
                return Ok(());
            }
            // missions sent before the journal was read stay, after the saved ones
            jobs.append(&mut st.jobs);
            st.jobs = jobs;
            st.recovered = alerts;
            st.loaded = true;
        }
        Ok(())
    }

    /// Loads the journal and picks up where things were left (see the module docs, "Crashes"). `Err`: see [`Self::load`].
    pub async fn init(&self) -> Result<(), String> {
        let i = &self.inner;
        self.load()?;
        let alerts = std::mem::take(&mut i.lock().recovered);
        for j in alerts {
            let doing = j.pending.clone().unwrap_or_default();
            let (title, body) = match i.cfg.device {
                Device::Phone => (
                    "Needs a check",
                    format!("Atlas was closed while the bot was doing: {doing}. It may or may not have happened."),
                ),
                Device::Pc => (
                    "Atlas Bot needs a check",
                    format!("Atlas was closed while the bot was doing: {doing}. It may or may not have happened."),
                ),
            };
            i.host.notify(title, &body, &j, Alert::Plain);
        }
        crate::work::number_requests(i).await;
        let _ = i.persist_now().await;
        Inner::pump(i);
        Ok(())
    }

    /// Sends a bot to do `goal`. Returns the new mission.
    pub fn deploy(&self, goal: &str, details: &str, opts: DeployOpts) -> Job {
        Inner::deploy(&self.inner, goal, details, opts)
    }

    /// Pauses a mission (it stops after the step it's on; a model call in flight is cut short).
    pub fn pause(&self, id: &str) {
        let i = &self.inner;
        let now = i.now();
        let moved = i.with_job(id, |j| {
            let ok = j.move_to(PAUSED, now);
            if ok {
                j.current = None;
            }
            ok
        });
        if moved == Some(true) {
            i.cancel_worker(id);
            i.persist();
            i.changed();
        }
    }

    /// Puts a paused mission back in the queue.
    pub fn resume(&self, id: &str) {
        let i = &self.inner;
        let now = i.now();
        let moved = i.with_job(id, |j| j.state == PAUSED && j.move_to(QUEUED, now));
        if moved == Some(true) {
            i.persist();
            i.changed();
            Inner::pump(i);
        }
    }

    /// Stops a mission and its whole agent tree.
    pub fn stop(&self, id: &str) {
        Inner::stop(&self.inner, id);
    }

    /// A message from the user to a bot while it works (or waits): it reads it at its next step.
    pub fn steer(&self, id: &str, text_in: &str) -> bool {
        let i = &self.inner;
        let t = take(text::trim(text_in), 1000).to_owned();
        let now = i.now();
        let phone = i.cfg.device == Device::Phone;
        let ok = i.with_job(id, |j| {
            if t.is_empty() || j.is_final() {
                return false;
            }
            j.inbox.push(if phone { json!(t) } else { json!({ "at": now, "text": t }) });
            j.step(format!("You said: {}", take(&t, 120)));
            j.updated_at = now;
            true
        });
        if ok == Some(true) {
            i.persist();
            i.changed();
            return true;
        }
        false
    }

    /// "Wrap up now": the bot stops after its current step and writes the report with what it has.
    pub fn wrap_up(&self, id: &str) {
        let i = &self.inner;
        let now = i.now();
        let ok = i.with_job(id, |j| {
            if j.is_final() {
                return false;
            }
            j.wrap_up = true;
            j.step("You asked it to wrap up");
            j.updated_at = now;
            if j.state == PAUSED || j.state == WAITING_HELPERS {
                j.move_to(QUEUED, now);
            }
            true
        });
        if ok == Some(true) {
            i.persist();
            i.changed();
            Inner::pump(i);
        }
    }

    /// The user's tap or own words on the request they saw. `shown` is its token as the card or notification that drew it
    /// was given it ([`crate::askid::token_of`]): a yes counts only for exactly that request, so a late answer can never
    /// approve a *later* one the user never saw (R9-R11), and a yes that names nothing approves nothing. A no always
    /// counts. Returns whether it counted. `always`: also allow this kind from now on. `scope`: `today`, `bot` (this
    /// standing bot), `mission`, or `plan` (every kind its plan names, for this mission). Money and the always-ask kinds
    /// are only ever allowed once (the rules refuse to make a grant for them).
    ///
    /// Never call this with the token of "whatever waits now": it has to come from what was on screen. Only the app's own
    /// UI handlers call this (a tap on the card or the notification), and the chat only when the user's own latest
    /// message says yes ([`atlas_rules::consent()`]): ROADMAP §2 rule 1.
    pub fn approve_seen(&self, id: &str, shown: Option<&str>, yes: bool, always: bool, scope: Option<&str>) -> bool {
        Inner::approve(&self.inner, id, shown, yes, always, scope)
    }

    /// No to whatever the mission waits on now. Safe without naming the request: it only ever does less.
    pub fn deny(&self, id: &str) -> bool {
        Inner::approve(&self.inner, id, None, false, false, None)
    }

    /// The user's answer given on the other device (`task_decide`: `{allow, req, fp}`), judged against what waits now
    /// ([`askid::judge`]) and acted on. `Unnamed` and `Changed` did nothing: show the other device what is asked now.
    pub fn decide_from_link(&self, id: &str, m: &Value) -> askid::Answer {
        let waiting = self
            .inner
            .snapshot_of(id)
            .filter(|j| j.state == AWAITING_APPROVAL)
            .and_then(|j| j.approval)
            .filter(|a| a.decision.is_none());
        let Some(a) = waiting else { return askid::Answer::None };
        // one that has no number of its own still waits: nothing can match it, but a no counts
        let r = askid::request_of(&a).unwrap_or_default();
        let answer = askid::judge(Some(&r), m);
        let counted = match answer {
            askid::Answer::Approve => self.approve_seen(id, Some(&format!("{}.{}", r.0, r.1)), true, false, None),
            askid::Answer::Deny => self.deny(id),
            _ => true,
        };
        // something else answered it in between
        if counted { answer } else { askid::Answer::Changed }
    }

    /// "Approve all" (the user's tap on the batch card): the waiting approvals whose tokens the card showed (`shown`), no
    /// others, and only those that may be bulk-approved; money and the high kinds still need their own tap. Returns the
    /// missions approved.
    pub fn approve_all(&self, shown: &[String]) -> Vec<String> {
        let i = &self.inner;
        let waiting = i.waiting_approvals();
        let list: Vec<atlas_rules::autonomy::Pending> = waiting
            .iter()
            .map(|p| atlas_rules::autonomy::Pending {
                r#ref: p.r#ref.clone(),
                kind: Some(p.kind.clone()),
                must_ask: p.must_ask,
                question: false,
            })
            .collect();
        let (bulk, _, _) = atlas_rules::autonomy::batch(&list);
        waiting
            .iter()
            .filter(|p| bulk.contains(&p.r#ref) && p.token.as_ref().is_some_and(|t| shown.contains(t)))
            .filter(|p| Inner::approve(i, &p.r#ref, p.token.as_deref(), true, false, None))
            .map(|p| p.r#ref.clone())
            .collect()
    }

    /// The user answered a mission's question (or its budget stop: "stop" makes it report; anything else gives it
    /// more for today).
    pub fn answer(&self, id: &str, text_in: &str) {
        Inner::answer(&self.inner, id, text_in);
    }

    /// PC: the user took the browser (Take Over, or the bot handed it over) and gives it back: the bot looks again.
    pub fn hand_back(&self, id: &str) {
        let i = &self.inner;
        let Some((state, handover)) = i.with_job(id, |j| (j.state.clone(), j.flag("handover"))) else { return };
        if state == AWAITING_ANSWER && handover {
            return self.answer(
                id,
                "Done: I finished it in the browser window and handed it back to you. Read the page again before going on.",
            );
        }
        if state == PAUSED {
            i.with_job(id, |j| {
                j.notes.push("The user took over the browser and handed it back. Read the page again (browser_read) before doing anything else: it may have changed.".into());
                j.step("You handed the browser back");
            });
            self.resume(id);
        }
    }

    /// After "needs a check": carry on (the bot is told the last action may or may not have happened).
    pub fn carry_on(&self, id: &str) {
        let i = &self.inner;
        let now = i.now();
        let ok = i.with_job(id, |j| {
            if j.state != states::NEEDS_REVIEW {
                return None;
            }
            if let Some(p) = j.pending.take() {
                j.notes.push(format!(
                    "Atlas was interrupted while you were doing: {p}. It may or may not have happened: check before doing it again."
                ));
            }
            j.move_to(QUEUED, now);
            Some(j.clone())
        });
        if let Some(Some(j)) = ok {
            i.host.cancel_alert(&j);
            i.persist();
            i.changed();
            Inner::pump(i);
        }
    }

    /// Removes a finished mission from the journal.
    pub fn remove(&self, id: &str) {
        let i = &self.inner;
        let gone = {
            let mut st = i.lock();
            st.jobs.iter().position(|j| j.id == id && j.is_final()).map(|p| st.jobs.remove(p))
        };
        if let Some(j) = gone {
            i.host.cancel_alert(&j);
            i.persist();
            i.changed();
            i.host.on_final(&j);
        }
    }

    /// More budget for a standing bot today ("give it 30 more minutes"); missions stopped by its budget carry on.
    pub fn give_more(&self, bot_id: &str, calls: i64, minutes: i64) {
        Inner::give_more(&self.inner, bot_id, calls, minutes);
    }

    /// Looks for missions that can start (and sets the timer for the next retry).
    pub fn pump(&self) {
        Inner::pump(&self.inner);
    }

    /// One mission, as it is now.
    pub fn job(&self, id: &str) -> Option<Job> {
        self.inner.lock().jobs.iter().find(|j| j.id == id).cloned()
    }

    /// Every mission and agent in the journal.
    pub fn jobs(&self) -> Vec<Job> {
        self.inner.lock().jobs.clone()
    }

    /// The missions the list shows: no agents (they show inside their mission), finished ones for a week, newest
    /// first.
    pub fn visible(&self) -> Vec<Job> {
        let now = self.inner.now();
        let mut v: Vec<Job> = self
            .inner
            .lock()
            .jobs
            .iter()
            .filter(|j| j.parent.is_none() && (!j.is_final() || now - j.updated_at < 7 * 86_400_000))
            .cloned()
            .collect();
        v.sort_by_key(|j| std::cmp::Reverse(j.created_at));
        v
    }

    /// A mission's agents and helpers.
    pub fn helpers(&self, id: &str) -> Vec<Job> {
        let st = self.inner.lock();
        let Some(j) = st.jobs.iter().find(|j| j.id == id) else { return Vec::new() };
        j.children.iter().filter_map(|c| st.jobs.iter().find(|k| &k.id == c).cloned()).collect()
    }

    /// A mission and its agent tree, for the job page and Atlas: `{job, agents: [{job, agents}]}`.
    pub fn tree(&self, id: &str) -> Option<Value> {
        fn walk(jobs: &[Job], j: &Job, d: usize) -> Value {
            let agents: Vec<Value> = if d > 6 {
                Vec::new()
            } else {
                j.children
                    .iter()
                    .filter_map(|c| jobs.iter().find(|k| &k.id == c))
                    .map(|k| walk(jobs, k, d + 1))
                    .collect()
            };
            json!({ "job": j.to_value(), "agents": agents })
        }
        let st = self.inner.lock();
        st.jobs.iter().find(|j| j.id == id).map(|j| walk(&st.jobs, j, 0))
    }

    /// "1 working · 1 needs you · 1 done".
    pub fn summary(&self) -> String {
        let now = self.inner.now();
        let st = self.inner.lock();
        let b: Vec<states::Brief<'_>> = st
            .jobs
            .iter()
            .map(|j| states::Brief { state: &j.state, has_parent: j.parent.is_some(), updated_at: j.updated_at })
            .collect();
        states::summary(&b, now)
    }

    /// True while any mission is working or about to (the phone keeps its background service up for these).
    pub fn active(&self) -> bool {
        self.inner.lock().jobs.iter().any(|j| matches!(j.state.as_str(), RUNNING | QUEUED | WAITING_RETRY))
    }

    /// Today's use and what's left for a standing bot: `{day, calls, ms, money, extraCalls, extraMs, ok, reason,
    /// callsLeft, msLeft}`.
    pub fn usage(&self, bot_id: &str) -> Value {
        let i = &self.inner;
        let u = i.usage.today(bot_id);
        let c = atlas_rules::bots::budget_check(&i.budget_of(bot_id).unwrap_or_else(|_| access::smallest()), &u);
        let mut o = u.as_object().cloned().unwrap_or_default();
        if let Value::Object(c) = c {
            o.extend(c);
        }
        Value::Object(o)
    }

    /// The standing bot whose budget a mission spends (the root of its agent tree's bot).
    pub fn bot_id_of(&self, id: &str) -> Option<String> {
        let st = self.inner.lock();
        st.jobs.iter().find(|j| j.id == id).map(|j| root_of(&st.jobs, j).own_bot_id())
    }

    /// When the pump's timer will next wake it (a retry, or on the phone an approval expiring), if set.
    pub fn next_wake(&self) -> Option<i64> {
        self.inner.lock().timer_at
    }

    /// Waits until no worker is running and the journal is on disk (tests and a tidy shutdown).
    pub async fn idle(&self) {
        loop {
            let notified = self.inner.idle.notified();
            if self.inner.lock().workers.is_empty() {
                break;
            }
            notified.await;
        }
        let _ = self.inner.persist_now().await;
    }
}

/// The v2 fields a mission from an older Atlas lacks (the PC's `missionDefaults`, on load).
fn defaults(j: &mut Job) {
    let v = atlas_rules::bots::mission_defaults(&j.to_value());
    if let Some(back) = Job::from_value(&v) {
        *j = back;
    }
}

/// The top of a mission's agent tree (whose standing bot and budget the agents share).
pub(crate) fn root_of<'a>(jobs: &'a [Job], j: &'a Job) -> &'a Job {
    let mut r = j;
    for _ in 0..50 {
        match r.parent.as_ref().and_then(|p| jobs.iter().find(|k| &k.id == p)) {
            Some(p) => r = p,
            None => break,
        }
    }
    r
}

/// Agents in a mission's whole tree.
pub(crate) fn tree_size(jobs: &[Job], j: &Job) -> usize {
    let r = root_of(jobs, j);
    let mut seen: Vec<String> = Vec::new();
    let mut todo: Vec<&Job> = vec![r];
    while let Some(x) = todo.pop() {
        for c in &x.children {
            if seen.contains(c) {
                continue;
            }
            if let Some(k) = jobs.iter().find(|k| &k.id == c) {
                seen.push(c.clone());
                todo.push(k);
            }
        }
    }
    seen.len()
}

impl Inner {
    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        // nothing panics while holding it (no I/O, no model calls under the lock); if something ever did, the jobs
        // are still whole, so carry on with them rather than lose the journal
        self.st.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn now(&self) -> i64 {
        self.clock.now()
    }

    /// Where the runtime's files are.
    pub(crate) fn disk(&self) -> &dyn Disk {
        self.disk.as_ref()
    }

    pub(crate) fn phone(&self) -> bool {
        self.cfg.device == Device::Phone
    }

    /// Runs `f` on mission `id`, if it's in the journal.
    pub(crate) fn with_job<R>(&self, id: &str, f: impl FnOnce(&mut Job) -> R) -> Option<R> {
        let mut st = self.lock();
        st.jobs.iter_mut().find(|j| j.id == id).map(f)
    }

    /// Runs `f` on mission `id` only while it's in `state`: a pause, a stop or another answer that came first wins.
    pub(crate) fn with_state<R>(&self, id: &str, state: &str, f: impl FnOnce(&mut Job) -> R) -> Option<R> {
        let mut st = self.lock();
        st.jobs.iter_mut().find(|j| j.id == id && j.state == state).map(f)
    }

    /// A copy of mission `id`.
    pub(crate) fn snapshot_of(&self, id: &str) -> Option<Job> {
        self.lock().jobs.iter().find(|j| j.id == id).cloned()
    }

    /// Whether worker `token` still owns mission `id` (it's running, and nobody stopped or restarted it).
    pub(crate) fn mine(&self, id: &str, token: u64) -> bool {
        let st = self.lock();
        st.workers.get(id).is_some_and(|w| w.token == token) && st.jobs.iter().any(|j| j.id == id && j.state == RUNNING)
    }

    /// The switch a worker's model call listens to.
    pub(crate) fn cancel_rx(&self, id: &str) -> Option<watch::Receiver<bool>> {
        self.lock().workers.get(id).map(|w| w.cancel.subscribe())
    }

    fn cancel_worker(&self, id: &str) {
        if let Some(w) = self.lock().workers.get(id) {
            let _ = w.cancel.send(true);
        }
    }

    /// The standing bot's record.
    pub(crate) fn bot_record(&self, bot_id: &str) -> Result<Option<Value>, NoAnswer> {
        Ok(self.host.bots().ok_or(NoAnswer)?.into_iter().find(|b| text::field(b, "id") == bot_id))
    }

    /// A standing bot by id or name (as the bots name each other).
    pub(crate) fn bot_by_name(&self, id_or_name: &str) -> Option<Value> {
        let want = text::trim(id_or_name).to_lowercase();
        if want.is_empty() {
            return None;
        }
        let bots = self.host.bots()?;
        bots.iter()
            .find(|b| text::field(b, "id") == id_or_name)
            .or_else(|| bots.iter().find(|b| text::field(b, "name").to_lowercase() == want))
            .cloned()
    }

    /// A bot's daily budget (null: the usual one). One that's damaged, or whose bot isn't there, is the smallest.
    pub(crate) fn budget_of(&self, bot_id: &str) -> Result<Value, NoAnswer> {
        Ok(match self.bot_record(bot_id)? {
            Some(b) => access::budget_in(&b).0,
            None if bot_id.is_empty() || bot_id == "atlas" => Value::Null,
            None => access::smallest(),
        })
    }

    // ---------------------------------------------------------------- events

    fn publish(&self, e: Event) {
        self.bus.publish(e);
    }

    /// Something changed: the screens showing missions refresh.
    pub(crate) fn changed(&self) {
        self.publish(Event::new(topics::BOTS_CHANGED, ""));
    }

    /// A mission (or agent) moved on.
    pub(crate) fn touch(&self, j: &Job) {
        match &j.parent {
            Some(p) => self.publish(Event::new(topics::AGENT_UPDATED, j.id.clone()).with_body(json!({ "parent": p }))),
            None => self.publish(Event::new(topic::MISSION_UPDATED, j.id.clone())),
        }
    }

    pub(crate) fn approval_needed(&self, j: &Job, what: &str) {
        self.publish(Event::new(topic::APPROVAL_NEEDED, j.id.clone()).with_body(json!({ "what": what })));
    }

    pub(crate) fn budget_exhausted(&self, bot_id: &str, j: &Job) {
        self.publish(Event::new(topics::BUDGET_EXHAUSTED, bot_id.to_owned()).with_body(json!({ "mission": j.id })));
    }

    // ---------------------------------------------------------------- saving

    /// The journal as it's saved: finished missions beyond the last 30 dropped (a finished helper stays while its
    /// mission still needs its report).
    fn snapshot(st: &mut State) -> String {
        let mut old: Vec<(i64, String)> = st
            .jobs
            .iter()
            .filter(|j| {
                j.is_final()
                    && !(j.parent.as_ref().is_some_and(|p| st.jobs.iter().any(|k| &k.id == p && !k.is_final())))
            })
            .map(|j| (j.updated_at, j.id.clone()))
            .collect();
        old.sort_by_key(|x| std::cmp::Reverse(x.0));
        let drop: Vec<String> = old.into_iter().skip(states::KEEP_FINISHED).map(|x| x.1).collect();
        if !drop.is_empty() {
            st.jobs.retain(|j| !drop.contains(&j.id));
        }
        Value::Array(st.jobs.iter().map(Job::to_value).collect()).to_string()
    }

    fn write(&self, seq: u64, text: &str) -> Result<(), String> {
        // saves may finish in any order: each carries a number, and an older one never overwrites a newer one
        let mut saved = self.saved_seq.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if seq <= *saved {
            return Ok(());
        }
        self.disk.write(JOURNAL, text).inspect_err(|e| tracing::warn!("bots: couldn't save the journal: {e}"))?;
        *saved = seq;
        Ok(())
    }

    /// `None` before the journal was read: there's nothing to save yet, and saving would lose what's on disk.
    fn prepare_save(&self) -> Option<(u64, String)> {
        let mut st = self.lock();
        if !st.loaded {
            return None;
        }
        st.save_seq += 1;
        Some((st.save_seq, Self::snapshot(&mut st)))
    }

    /// Saves in the background.
    pub(crate) fn persist(self: &Arc<Self>) {
        let Some((seq, text)) = self.prepare_save() else { return };
        let me = self.clone();
        self.rt.spawn_blocking(move || {
            let _ = me.write(seq, &text);
        });
    }

    /// Saves and waits until it's on disk (before an action runs, so a crash can't lose the "doing it now" mark).
    pub(crate) async fn persist_now(self: &Arc<Self>) -> Result<(), String> {
        let Some((seq, text)) = self.prepare_save() else { return Err("the journal isn't loaded".into()) };
        let me = self.clone();
        self.rt.spawn_blocking(move || me.write(seq, &text)).await.map_err(|_| "a save was interrupted".to_owned())?
    }

    // ---------------------------------------------------------------- the user's actions

    pub(crate) fn deploy(me: &Arc<Self>, goal: &str, details: &str, o: DeployOpts) -> Job {
        let now = me.now();
        let memo = atlas_rules::plain::memory(goal);
        let g = take(if memo.is_empty() { text::trim(goal) } else { &memo }, 300).to_owned();
        let pc = !me.phone();
        let mut j = Job::new(&me.host.new_id(), &g, take(text::trim(details), 4000), now, &me.host.device_id(), pc);
        let bot = o.bot.filter(|b| !b.is_empty());
        if let Some(b) = &bot
            && (me.phone() || b != "atlas")
        {
            j.specialist = Some(b.clone());
            j.bot = Some(b.clone());
        }
        j.routine.clone_from(&o.routine);
        j.max_calls = o.max_calls.max(0);
        j.max_ms = o.max_ms.max(0);
        if o.memo {
            j.set_flag("memo", true);
        }
        let mut st = me.lock();
        if let Some(p) = &o.parent {
            let parent = st.jobs.iter().find(|k| &k.id == p);
            j.parent = Some(p.clone());
            j.depth = parent.map_or(1, |k| k.depth + 1);
            if parent.is_some_and(|k| k.dry_run) {
                j.dry_run = true;
            }
        }
        j.role = o.role.as_deref().map(|r| take(r, 120).to_owned());
        j.access = o.access;
        if o.dry_run {
            j.dry_run = true;
        }
        let default_type = if o.routine.is_some() {
            "routine"
        } else if o.parent.is_some() {
            "delegation"
        } else {
            "user"
        };
        let default_ref = o.routine.clone().or_else(|| o.parent.clone());
        j.source = match (&o.source, me.cfg.device) {
            // the phone keeps the source it was given as it is
            (Some(s), Device::Phone) => s.clone(),
            (s, _) => {
                let ty = s.as_ref().map(|s| text::field(s, "type")).filter(|t| !t.is_empty());
                let r = s.as_ref().and_then(|s| s.get("ref")).filter(|r| text::truthy(Some(r))).cloned();
                json!({
                    "type": ty.unwrap_or_else(|| default_type.into()),
                    "ref": r.unwrap_or_else(|| default_ref.map_or(Value::Null, Value::String)),
                    "at": now,
                })
            }
        };
        st.jobs.push(j.clone());
        drop(st);
        me.persist();
        me.changed();
        me.touch(&j);
        Self::pump(me);
        j
    }

    pub(crate) fn stop(me: &Arc<Self>, id: &str) {
        let now = me.now();
        let done = {
            let mut st = me.lock();
            let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) else { return };
            if j.is_final() {
                return;
            }
            j.move_to(CANCELLED, now);
            j.current = None;
            if j.rest.contains_key("handover") {
                j.set_flag("handover", false);
            }
            let out = (j.clone(), j.children.clone());
            if let Some(w) = st.workers.remove(id) {
                let _ = w.cancel.send(true);
            }
            out
        };
        let (j, children) = done;
        me.host.cancel_alert(&j);
        // its helpers stop with it
        for c in &children {
            Self::stop(me, c);
        }
        me.persist();
        me.changed();
        me.touch(&j);
        me.host.on_final(&j);
        Self::pump(me);
        if me.phone() {
            // a stopped mission's OK leaves the "N things need your OK" card
            me.batch_notify();
        }
        me.idle.notify_waiters();
    }

    pub(crate) fn approve(
        me: &Arc<Self>,
        id: &str,
        shown: Option<&str>,
        yes: bool,
        always: bool,
        scope: Option<&str>,
    ) -> bool {
        let now = me.now();
        // checked and decided in one step, under the lock: of two answers arriving together only the first counts, and
        // neither can land on an ask it wasn't for. Everything an OK also changes comes after, from what was decided
        let decided = me.with_job(id, |j| {
            if j.state != AWAITING_APPROVAL {
                return None;
            }
            let a = j.approval.as_mut()?;
            // already answered; or a yes that doesn't say to what, or says something else than the request waiting now
            if a.decision.is_some() || (yes && (shown.is_none() || shown != askid::token_of(a).as_deref())) {
                return None;
            }
            // too old to act on (nobody answered for hours; a stale card or notification): the pump expires it. The
            // phone did this in 0.12; the PC only on its next look, so a late tap could still go through there
            if yes && atlas_rules::autonomy::expired(a.asked_at, now, "bot") {
                return None;
            }
            a.decision = Some(if yes { "approved" } else { "denied" }.into());
            // compared again just before it's done (work::take_decisions)
            a.ok = shown.filter(|_| yes).map(str::to_owned);
            let a = a.clone();
            j.move_to(QUEUED, now);
            Some((a, j.clone()))
        });
        let Some(Some((a, j))) = decided else {
            Self::pump(me);
            return false;
        };
        let bot_id = me.bot_id_of(&j);
        let root = me.root_snapshot(&j);
        if yes {
            let kind = a.kind.clone().unwrap_or_else(|| {
                autonomy::kind_for(
                    me.host.as_ref(),
                    a.tool.as_deref(),
                    a.args.as_ref(),
                    a.category.as_deref(),
                    &a.what,
                    a.must_ask,
                )
                .to_owned()
            });
            // remember who was messaged with the user's OK: they're no longer "new"
            match a.tool.as_deref() {
                Some("send_sms") => {
                    autonomy::remember_recipients(
                        me.host.as_ref(),
                        &a.args.as_ref().map(|x| text::field(x, "to")).unwrap_or_default(),
                        now,
                    );
                }
                Some("email_send") => {
                    let to = if me.phone() {
                        a.args
                            .as_ref()
                            .and_then(|x| me.host.draft_recipients(&text::field(x, "draft_id")))
                            .map(|(to, _)| to)
                            .unwrap_or_default()
                    } else {
                        a.args
                            .as_ref()
                            .map(|x| text::field(x, "to"))
                            .filter(|t| !t.is_empty())
                            .unwrap_or_else(|| text::as_text(a.rest.get("to")))
                    };
                    autonomy::remember_recipients(me.host.as_ref(), &to, now);
                }
                _ => {}
            }
            if !a.must_ask {
                let day = autonomy::today(now, me.clock.offset_min(now));
                let h = me.host.as_ref();
                let r = match (always, scope) {
                    (true, _) => autonomy::grant(h, &kind, "always", None, None, &day, now),
                    (false, Some("today")) => autonomy::grant(h, &kind, "today", None, None, &day, now),
                    (false, Some("bot")) => autonomy::grant(h, &kind, "bot", Some(&bot_id), None, &day, now),
                    (false, Some("mission")) => autonomy::grant(h, &kind, "mission", None, Some(&root.id), &day, now),
                    (false, Some("plan")) => {
                        let steps: Vec<String> = root.plan.iter().map(|p| p.text.clone()).collect();
                        let mut kinds = autonomy::plan_kinds(&steps);
                        if !kinds.contains(&kind) {
                            kinds.push(kind.clone());
                        }
                        for k in kinds {
                            // a kind the rules won't grant (a high one) just isn't granted
                            let _ = autonomy::grant(h, &k, "mission", None, Some(&root.id), &day, now);
                        }
                        Ok(())
                    }
                    _ => {
                        autonomy::approved(h, &kind, now);
                        Ok(())
                    }
                };
                if let Err(why) = r {
                    tracing::info!("bots: no standing permission made: {why}");
                }
            }
        }
        me.host.cancel_alert(&j);
        me.touch(&j);
        me.persist();
        me.changed();
        Self::pump(me);
        me.batch_notify();
        true
    }

    pub(crate) fn answer(me: &Arc<Self>, id: &str, text_in: &str) {
        let now = me.now();
        let Some(j) = me.snapshot_of(id) else { return };
        if j.state != AWAITING_ANSWER || text::trim(text_in).is_empty() {
            return;
        }
        if j.budget_stop {
            // "stop" (any no): it writes the report with what it has; anything else gives it a little more for today
            if atlas_rules::user_said(text_in) == Some(atlas_rules::Said::No) {
                let j = me.with_state(id, AWAITING_ANSWER, |j| {
                    j.budget_stop = false;
                    j.question = None;
                    j.wrap_up = true;
                    j.step("You told it to stop and report");
                    j.move_to(QUEUED, now);
                    j.clone()
                });
                if let Some(j) = j {
                    me.host.cancel_alert(&j);
                    me.persist();
                    me.changed();
                    me.touch(&j);
                }
                Self::pump(me);
                return;
            }
            let bot = me.bot_id_of(&j);
            Self::give_more(me, &bot, 100, 30);
            return;
        }
        let t = take(text::trim(text_in), 2000).to_owned();
        let j = me.with_state(id, AWAITING_ANSWER, |j| {
            j.answer = Some(t);
            if j.rest.contains_key("handover") {
                j.set_flag("handover", false);
            }
            j.move_to(QUEUED, now);
            j.clone()
        });
        if let Some(j) = j {
            me.host.cancel_alert(&j);
            me.persist();
            me.changed();
            me.touch(&j);
        }
        Self::pump(me);
    }

    pub(crate) fn give_more(me: &Arc<Self>, bot_id: &str, calls: i64, minutes: i64) {
        let now = me.now();
        me.usage
            .add(bot_id, Spend { extra_calls: calls.max(0), extra_ms: minutes.max(0) * 60_000, ..Spend::default() });
        let moved: Vec<Job> = {
            let mut st = me.lock();
            let ids: Vec<String> = st
                .jobs
                .iter()
                .filter(|j| j.budget_stop && j.state == AWAITING_ANSWER && root_of(&st.jobs, j).own_bot_id() == bot_id)
                .map(|j| j.id.clone())
                .collect();
            let mut out = Vec::new();
            for j in st.jobs.iter_mut().filter(|j| ids.contains(&j.id)) {
                j.budget_stop = false;
                j.question = None;
                j.answer = None;
                j.step("You gave it more budget for today");
                j.move_to(QUEUED, now);
                out.push(j.clone());
            }
            out
        };
        for j in &moved {
            me.host.cancel_alert(j);
            me.touch(j);
        }
        me.persist();
        me.changed();
        Self::pump(me);
    }

    /// The bot whose budget this mission spends.
    pub(crate) fn bot_id_of(&self, j: &Job) -> String {
        let st = self.lock();
        let j = st.jobs.iter().find(|k| k.id == j.id).unwrap_or(j);
        root_of(&st.jobs, j).own_bot_id()
    }

    /// A copy of the top of this mission's tree.
    pub(crate) fn root_snapshot(&self, j: &Job) -> Job {
        let st = self.lock();
        let j = st.jobs.iter().find(|k| k.id == j.id).unwrap_or(j);
        root_of(&st.jobs, j).clone()
    }

    // ---------------------------------------------------------------- approvals waiting

    pub(crate) fn waiting_approvals(&self) -> Vec<Pending> {
        self.lock()
            .jobs
            .iter()
            .filter(|x| x.state == AWAITING_APPROVAL && x.approval.as_ref().is_some_and(|a| a.decision.is_none()))
            .filter_map(|x| {
                x.approval.as_ref().map(|a| Pending {
                    r#ref: x.id.clone(),
                    what: a.what.clone(),
                    kind: a.kind.clone().unwrap_or_else(|| "other".into()),
                    must_ask: a.must_ask,
                    detail: a.detail.clone(),
                    token: askid::token_of(a),
                    approval: a.clone(),
                })
            })
            .collect()
    }

    pub(crate) fn batch_notify(&self) {
        self.host.batch(self.waiting_approvals());
    }

    /// Approvals nobody answered for too long: the bot is told no and carries on without it.
    fn expire_old_approvals(&self, now: i64) -> Vec<Job> {
        let hours = atlas_rules::autonomy::ask_ttl_ms("bot") / 3_600_000;
        let mut out = Vec::new();
        let mut st = self.lock();
        for x in &mut st.jobs {
            if x.state != AWAITING_APPROVAL {
                continue;
            }
            let Some(a) = x.approval.as_mut() else { continue };
            if a.decision.is_some() || !atlas_rules::autonomy::expired(a.asked_at, now, "bot") {
                continue;
            }
            a.decision = Some("denied".into());
            a.auto = false;
            let what = a.what.clone();
            x.notes.push(format!(
                "Nobody answered the request for: {what} for over {hours} hours, so it was NOT done. Finish without it, or ask again if it's essential."
            ));
            x.step(format!("Your OK expired (no answer): {}", take(&what, 100)));
            x.move_to(QUEUED, now);
            out.push(x.clone());
        }
        out
    }

    // ---------------------------------------------------------------- starting work

    /// A mission waiting on helpers carries on once they've all finished (their reports go into its notes).
    fn wake_parents(&self, now: i64) -> bool {
        if !self.lock().jobs.iter().any(|j| j.state == WAITING_HELPERS) {
            return false;
        }
        // asked before locking: the app may answer from its main thread, which may itself be waiting for this lock
        let bots = self.host.bots().unwrap_or_default();
        let mut st = self.lock();
        let ready: Vec<String> = st
            .jobs
            .iter()
            .filter(|p| p.state == WAITING_HELPERS)
            .filter(|p| p.children.iter().filter_map(|c| st.jobs.iter().find(|k| &k.id == c)).all(Job::is_final))
            .map(|p| p.id.clone())
            .collect();
        for id in &ready {
            Self::take_helper_reports(&mut st, id, &bots);
            if let Some(p) = st.jobs.iter_mut().find(|p| &p.id == id) {
                p.move_to(QUEUED, now);
            }
        }
        !ready.is_empty()
    }

    /// The finished helpers' reports go into the parent's notes (once each), and their steps count against it.
    pub(crate) fn take_helper_reports(st: &mut State, parent_id: &str, bots: &[Value]) {
        let Some(p) = st.jobs.iter().find(|p| p.id == parent_id) else { return };
        let kids: Vec<String> = p.children.clone();
        let mut lines = Vec::new();
        for k in st.jobs.iter_mut().filter(|k| kids.contains(&k.id) && k.is_final() && !k.reported) {
            k.reported = true;
            let who = match (&k.role, &k.specialist) {
                (Some(r), _) => format!("The {r} agent"),
                (None, Some(s)) => bots
                    .iter()
                    .find(|b| text::field(b, "id") == *s)
                    .map(|b| text::field(b, "name"))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "A helper".into()),
                _ => "A helper".into(),
            };
            let body = if k.state == states::COMPLETED {
                take(k.report.as_deref().unwrap_or(""), 4000).to_owned()
            } else {
                format!(
                    "It couldn't finish ({}).",
                    k.error.clone().unwrap_or_else(|| states::label(&k.state).to_owned())
                )
            };
            lines.push((
                format!("{who} reported on \"{}\":\n{body}", k.goal),
                k.tool_calls,
                format!("{who} reported back"),
            ));
        }
        if let Some(p) = st.jobs.iter_mut().find(|p| p.id == parent_id) {
            for (note, calls, step) in lines {
                p.note(note);
                // the helpers' work counts against the whole job's steps
                p.tool_calls += calls;
                p.step(step);
            }
        }
    }

    /// Missions waiting for their bot's record: the ones whose bot is back carry on at once, the others wait on, without
    /// starting a worker or writing anything.
    fn look_at_held(&self, now: i64) {
        let held = |j: &Job| {
            j.state == WAITING_RETRY && matches!(j.error.as_deref(), Some(access::NO_ANSWER | access::NO_RECORD))
        };
        let ids: Vec<String> = self.lock().jobs.iter().filter(|j| held(j)).map(|j| j.id.clone()).collect();
        for id in ids {
            let ready = self.bots_ready(&id).is_ok();
            self.with_state(&id, WAITING_RETRY, |j| {
                if ready {
                    j.error = None;
                    j.retry_at = 0;
                    j.retries = 0;
                } else if j.retry_at <= now {
                    j.retry_at = now + states::HOLD_MS;
                }
            });
        }
    }

    /// Starts what can start and sets the timer for the next deadline. Called after every change.
    pub(crate) fn pump(me: &Arc<Self>) {
        if !me.lock().loaded {
            return;
        }
        let now = me.now();
        me.look_at_held(now);
        if me.wake_parents(now) {
            me.persist();
        }
        let expired = me.expire_old_approvals(now);
        for j in &expired {
            me.host.cancel_alert(j);
        }
        if !expired.is_empty() && me.phone() {
            me.batch_notify();
        }
        // how many may work at once depends on the device right now (the phone: never more than two)
        let slots = me.host.slots();
        let cap = match me.cfg.device {
            Device::Phone => slots.clamp(1, states::MAX_RUNNING),
            Device::Pc => (if slots == 0 { states::MAX_RUNNING } else { slots }).clamp(1, states::MAX_PARALLEL),
        };
        let started: Vec<(String, u64)> = {
            let mut st = me.lock();
            let busy = st.workers.len();
            let pick: Vec<String> = {
                let waiting: Vec<states::Waiting<'_>> = st
                    .jobs
                    .iter()
                    .filter(|x| !st.workers.contains_key(&x.id) && x.state != RUNNING)
                    .map(|x| states::Waiting {
                        id: &x.id,
                        state: &x.state,
                        created_at: x.created_at,
                        retry_at: x.retry_at,
                    })
                    .collect();
                states::to_start(&waiting, now, cap.saturating_sub(busy)).into_iter().map(str::to_owned).collect()
            };
            let mut out = Vec::new();
            for id in pick {
                if st.workers.len() >= cap {
                    break;
                }
                let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) else { continue };
                if j.state == WAITING_RETRY {
                    j.move_to(QUEUED, now);
                }
                if !j.move_to(RUNNING, now) {
                    continue;
                }
                st.next_token += 1;
                let token = st.next_token;
                st.workers.insert(id.clone(), Worker { token, cancel: watch::channel(false).0 });
                out.push((id, token));
            }
            out
        };
        for (id, token) in started {
            Self::spawn_worker(me, id, token);
        }
        // one timer, for the earliest real deadline: a retry, or (phone) an approval that expires
        let next = {
            let st = me.lock();
            let retry = st.jobs.iter().filter(|x| x.state == WAITING_RETRY).map(|x| x.retry_at).min();
            let expiry = if me.phone() {
                let ttl = atlas_rules::autonomy::ask_ttl_ms("bot");
                st.jobs
                    .iter()
                    .filter(|x| x.state == AWAITING_APPROVAL)
                    .filter_map(|x| {
                        x.approval
                            .as_ref()
                            .filter(|a| a.decision.is_none() && a.asked_at > 0)
                            .map(|a| a.asked_at + ttl + 1000)
                    })
                    .min()
            } else {
                None
            };
            match (retry, expiry) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            }
        };
        me.set_timer(next, now);
        me.changed();
    }

    fn set_timer(self: &Arc<Self>, at: Option<i64>, now: i64) {
        let mut t = self.timer.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(h) = t.take() {
            h.abort();
        }
        let delay = at.map(|at| (at - now).clamp(1000, 3_600_000));
        self.lock().timer_at = delay.map(|d| now + d);
        if let Some(d) = delay {
            let me = self.clone();
            // u64::try_from can't fail: clamped to 1 s – 1 h above
            let ms = u64::try_from(d).unwrap_or(1000);
            *t = Some(
                self.rt
                    .spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                        Inner::pump(&me);
                    })
                    .abort_handle(),
            );
        }
    }

    fn spawn_worker(me: &Arc<Self>, id: String, token: u64) {
        let work = {
            let me = me.clone();
            let id = id.clone();
            me.rt.clone().spawn(async move { crate::work::work(&me, &id, token).await })
        };
        let me = me.clone();
        me.rt.clone().spawn(async move {
            let outcome = work.await;
            if let Err(e) = outcome
                && e.is_panic()
            {
                tracing::error!("bots: a mission's worker panicked");
                crate::work::fail(&me, &id, "Something went wrong: an internal error (the details are in the log).");
            }
            let now = me.now();
            let j = {
                let mut st = me.lock();
                if st.workers.get(&id).is_some_and(|w| w.token == token) {
                    st.workers.remove(&id);
                }
                st.jobs.iter_mut().find(|j| j.id == id).map(|j| {
                    if j.state == RUNNING {
                        j.move_to(QUEUED, now);
                    }
                    j.current = None;
                    j.clone()
                })
            };
            if let Some(j) = j
                && j.is_final()
                && me.phone()
            {
                me.host.on_final(&j);
            }
            me.persist();
            me.changed();
            Inner::pump(&me);
            me.idle.notify_waiters();
        });
    }

    pub(crate) fn notify(&self, j: &Job, title: &str, body: &str, alert: Alert) {
        self.host.notify(title, body, j, alert);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_counts_every_agent_once() {
        let mut a = Job::new("a", "g", "", 1, "", true);
        let mut b = Job::new("b", "g", "", 1, "", true);
        let mut c = Job::new("c", "g", "", 1, "", true);
        b.parent = Some("a".into());
        c.parent = Some("b".into());
        a.children = vec!["b".into(), "b".into()];
        b.children = vec!["c".into(), "missing".into()];
        let jobs = vec![a, b, c];
        assert_eq!(root_of(&jobs, &jobs[2]).id, "a");
        assert_eq!(tree_size(&jobs, &jobs[2]), 2);
    }
}
