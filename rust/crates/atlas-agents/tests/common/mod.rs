//! A fake app for the runtime's tests: a scripted model, recorded tools and notifications, an in-memory disk, and a
//! clock that moves 10 ms on every look (as the PC's own tests do, `logic.test.mjs` and `bots2.e2e.test.mjs`).
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::unnecessary_wraps)]

use atlas_agents::host::{
    Alert, BoxFuture, Clock, Device, Disk, Host, Look, MemDisk, ModelError, ModelSession, Pending, Provider, RunOpts,
    StatusFn, StepText, ToolCall, ToolOut, ToolResult, Turn,
};
use atlas_agents::{Config, Engine, Job};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// What the scripted model sees on each call.
pub struct Ctx {
    pub first: String,
    pub brief: String,
    pub n: usize,
    pub tools: Vec<String>,
}

pub type Script = dyn Fn(&Ctx) -> Result<Turn, ModelError> + Send + Sync;

pub struct TestClock(pub AtomicI64);
impl Clock for TestClock {
    fn now(&self) -> i64 {
        self.0.fetch_add(10, Ordering::SeqCst) + 10
    }
    fn offset_min(&self, _: i64) -> i64 {
        0
    }
}

#[derive(Default)]
pub struct Rec {
    pub ran: Vec<(String, String, bool)>,
    pub notes: Vec<(String, String)>,
    pub posts: Vec<String>,
    pub results: Vec<Vec<String>>,
    pub checker_tools: Vec<Vec<String>>,
    pub briefs: Vec<String>,
    pub tools_offered: Vec<Vec<String>>,
    pub batches: usize,
    pub logs: Vec<String>,
}

pub struct Fake {
    pub device: Device,
    pub script: Box<Script>,
    pub rec: Mutex<Rec>,
    pub providers: Vec<Provider>,
    pub bots: Mutex<Vec<Value>>,
    pub policy: Mutex<Value>,
    pub counts: Mutex<Value>,
    pub slots: usize,
    pub ids: AtomicUsize,
    pub in_flight: AtomicUsize,
    pub max_in_flight: AtomicUsize,
    pub countdown: Option<bool>,
    pub tools: Vec<&'static str>,
    pub extra: fn(&str) -> Option<String>,
    pub call_delay_ms: u64,
    /// Model calls answered (for the budget property).
    pub calls: AtomicUsize,
    pub hang: Mutex<Option<String>>,
    /// The app in front, as `look` reports it.
    pub front: Mutex<Option<String>>,
    /// Thinks with the real `atlas-brain` instead of the script.
    pub brain: Option<atlas_agents::brain::BrainModel>,
    /// What the app's own rule says about `send_email`, instead of `extra`.
    pub said: Mutex<Option<String>>,
    /// What the app shows with an approval (an email, whole).
    pub shows: Mutex<String>,
    /// The app can't answer for its bots and policy.
    pub silent: AtomicBool,
    /// What a bot's tool groups allow.
    pub legacy: fn(&str) -> bool,
    /// Runs once, in the middle of the next approval (where another answer could come in).
    pub on_counts: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

pub fn turn(calls: Vec<ToolCall>) -> Result<Turn, ModelError> {
    Ok(Turn { text: String::new(), calls, usage: None })
}
pub fn call(name: &str, args: Value) -> ToolCall {
    ToolCall::new(name, args)
}
pub fn done_plan(steps: &[&str]) -> ToolCall {
    call("update_plan", json!({ "plan": steps.iter().map(|s| format!("[x] {s}")).collect::<Vec<_>>().join("\n") }))
}

impl Fake {
    pub fn new(device: Device, script: impl Fn(&Ctx) -> Result<Turn, ModelError> + Send + Sync + 'static) -> Self {
        Fake {
            device,
            script: Box::new(script),
            rec: Mutex::new(Rec::default()),
            providers: vec![Provider { id: "gemini".into(), name: "Gemini".into() }],
            bots: Mutex::new(Vec::new()),
            policy: Mutex::new(json!({})),
            counts: Mutex::new(json!({})),
            slots: 4,
            ids: AtomicUsize::new(0),
            in_flight: AtomicUsize::new(0),
            max_in_flight: AtomicUsize::new(0),
            countdown: None,
            tools: vec!["web_search", "read_page", "run_command", "send_email", "change_setting", "deploy_bot"],
            extra: |name| (name == "send_email").then(|| "Send an email".to_owned()),
            call_delay_ms: 2,
            calls: AtomicUsize::new(0),
            hang: Mutex::new(None),
            front: Mutex::new(None),
            on_counts: Mutex::new(None),
            said: Mutex::new(None),
            shows: Mutex::new(String::new()),
            silent: AtomicBool::new(false),
            legacy: |_| true,
            brain: None,
        }
    }
}

struct Sess {
    host: Arc<FakeRef>,
    first: String,
    brief: String,
    tools: Vec<String>,
    n: usize,
}

/// Lets the session reach the fake without a cycle through the engine.
pub struct FakeRef(pub Arc<Fake>);

impl ModelSession for Sess {
    fn call(&mut self, _system: String, _status: StatusFn) -> BoxFuture<'_, Result<Turn, ModelError>> {
        let f = self.host.0.clone();
        let ctx = Ctx { first: self.first.clone(), brief: self.brief.clone(), n: self.n, tools: self.tools.clone() };
        self.n += 1;
        Box::pin(async move {
            let now = f.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            f.max_in_flight.fetch_max(now, Ordering::SeqCst);
            tokio::time::sleep(std::time::Duration::from_millis(f.call_delay_ms)).await;
            let hang = f.hang.lock().unwrap().clone();
            if hang.as_deref() == Some(ctx.first.as_str()) {
                // Atlas "closes" here: this call never answers
                std::future::pending::<()>().await;
            }
            let r = (f.script)(&ctx);
            f.in_flight.fetch_sub(1, Ordering::SeqCst);
            if r.is_ok() {
                f.calls.fetch_add(1, Ordering::SeqCst);
            }
            r
        })
    }
    fn results(&mut self, results: Vec<ToolResult>) {
        self.host.0.rec.lock().unwrap().results.push(results.into_iter().map(|r| r.out).collect());
    }
}

pub struct Host2(pub Arc<Fake>);

impl Host for Host2 {
    fn provider(&self) -> Option<Provider> {
        self.0
            .brain
            .as_ref()
            .map_or_else(|| self.0.providers.first().cloned(), atlas_agents::brain::BrainModel::provider)
    }
    fn open_session(&self, p: &Provider, brief: &str, tools: &[Value]) -> Result<Box<dyn ModelSession>, String> {
        if let Some(b) = &self.0.brain {
            return b.open_session(p, brief, tools);
        }
        let names: Vec<String> = tools.iter().map(|t| t["name"].as_str().unwrap_or("").to_owned()).collect();
        {
            let mut r = self.0.rec.lock().unwrap();
            if brief.starts_with("You are checking") {
                r.checker_tools.push(names.clone());
            }
            r.briefs.push(brief.to_owned());
            r.tools_offered.push(names.clone());
        }
        Ok(Box::new(Sess {
            host: Arc::new(FakeRef(self.0.clone())),
            first: brief.split('\n').next().unwrap_or("").to_owned(),
            brief: brief.to_owned(),
            tools: names,
            n: 0,
        }))
    }
    fn system_prompt(&self, _job: &Job) -> String {
        "sys".into()
    }
    fn tools(&self) -> Vec<Value> {
        self.0.tools.iter().map(|n| json!({ "name": n, "description": n })).collect()
    }
    fn run_tool(&self, call: ToolCall, opts: RunOpts) -> BoxFuture<'_, ToolOut> {
        let a = &call.args;
        let what = a["query"].as_str().or(a["url"].as_str()).or(a["to"].as_str()).unwrap_or("").to_owned();
        self.0.rec.lock().unwrap().ran.push((call.name.clone(), what, opts.approved));
        let out = ToolOut {
            out: format!("{} result", call.name),
            step: StepText::Text(format!("Did {}", call.name)),
            ..ToolOut::default()
        };
        Box::pin(async move {
            tokio::task::yield_now().await;
            out
        })
    }
    fn look(&self, _job: Job, call: ToolCall) -> BoxFuture<'_, Look> {
        let extra = (self.0.extra)(&call.name).map(|e| self.0.said.lock().unwrap().clone().unwrap_or(e));
        let front_app = self.0.front.lock().unwrap().clone();
        Box::pin(async move { Look { extra, front_app, ..Look::default() } })
    }
    fn approval_extra(&self, _job: Job, _call: ToolCall) -> BoxFuture<'_, String> {
        let s = self.0.shows.lock().unwrap().clone();
        Box::pin(async move { s })
    }
    fn notify(&self, title: &str, body: &str, _job: &Job, _alert: Alert) {
        self.0.rec.lock().unwrap().notes.push((title.into(), body.into()));
    }
    fn post(&self, markdown: &str) {
        self.0.rec.lock().unwrap().posts.push(markdown.into());
    }
    fn countdown(&self, _what: String) -> BoxFuture<'_, Option<bool>> {
        let c = self.0.countdown;
        Box::pin(async move { c })
    }
    fn batch(&self, _pending: Vec<Pending>) {
        self.0.rec.lock().unwrap().batches += 1;
    }
    fn slots(&self) -> usize {
        self.0.slots
    }
    fn device_id(&self) -> String {
        if self.0.device == Device::Pc { "pc-1".into() } else { "phone-1".into() }
    }
    fn new_id(&self) -> String {
        format!("j{}", self.0.ids.fetch_add(1, Ordering::SeqCst) + 1)
    }
    fn bots(&self) -> Option<Vec<Value>> {
        (!self.0.silent.load(Ordering::SeqCst)).then(|| self.0.bots.lock().unwrap().clone())
    }
    fn specialist_note(&self, _bot_id: &str, _text: &str, forget: bool) -> String {
        if forget { "Forgotten.".into() } else { "Noted for next time.".into() }
    }
    fn add_bot_log(&self, bot_id: &str, _at: i64, _mission: &str, text: &str) {
        self.0.rec.lock().unwrap().logs.push(format!("{bot_id}: {text}"));
    }
    fn legacy_allows(&self, _bot: &Value, tool: &str) -> bool {
        (self.0.legacy)(tool)
    }
    fn policy(&self) -> Option<Value> {
        (!self.0.silent.load(Ordering::SeqCst)).then(|| self.0.policy.lock().unwrap().clone())
    }
    fn update_policy(&self, change: &mut dyn FnMut(&mut Value)) {
        change(&mut self.0.policy.lock().unwrap());
    }
    fn approval_counts(&self) -> Value {
        self.0.counts.lock().unwrap().clone()
    }
    fn update_approval_counts(&self, change: &mut dyn FnMut(&mut Value)) {
        let hook = self.0.on_counts.lock().unwrap().take();
        if let Some(f) = hook {
            f();
        }
        change(&mut self.0.counts.lock().unwrap());
    }
}

pub struct World {
    pub fake: Arc<Fake>,
    pub engine: Engine,
    pub disk: Arc<MemDisk>,
    pub clock: Arc<TestClock>,
}

pub fn world(fake: Fake, disk: Arc<MemDisk>, checker: bool) -> World {
    let fake = Arc::new(fake);
    let clock = Arc::new(TestClock(AtomicI64::new(1_000)));
    let mut cfg = if fake.device == Device::Pc { Config::pc("atlas") } else { Config::phone("com.anjy.atlas") };
    cfg.checker = checker;
    let engine =
        Engine::new(Arc::new(Host2(fake.clone())), disk.clone(), clock.clone(), cfg, tokio::runtime::Handle::current());
    World { fake, engine, disk, clock }
}

/// Waits until nothing is running and nothing is queued (missions start each other: agents, parents waking).
pub async fn settle(w: &World) {
    for _ in 0..400 {
        w.engine.idle().await;
        tokio::time::sleep(std::time::Duration::from_millis(3)).await;
        let busy = w.engine.jobs().iter().any(|j| j.state == "queued" || j.state == "running");
        if !busy {
            w.engine.idle().await;
            return;
        }
    }
}

pub fn ran(w: &World) -> Vec<(String, bool)> {
    w.fake.rec.lock().unwrap().ran.iter().map(|r| (r.0.clone(), r.2)).collect()
}

pub fn saved(w: &World) -> Value {
    serde_json::from_str(&w.disk.read("bots.json").unwrap().unwrap()).unwrap()
}

/// The request a card drawn now would carry.
pub fn shown(w: &World, id: &str) -> Option<String> {
    w.engine.job(id).and_then(|j| j.approval).and_then(|a| atlas_agents::askid::token_of(&a))
}

/// A tap on the card showing the ask that waits now.
pub fn approve_shown(w: &World, id: &str, always: bool, scope: Option<&str>) {
    if let Some(t) = shown(w, id) {
        w.engine.approve_seen(id, Some(&t), true, always, scope);
    }
}
