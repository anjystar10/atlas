//! Phase 4: the bots runtime (`atlas-agents`) for the phone.
//!
//! Kotlin creates one [`BotRuntime`] with its [`BotHost`]: the callback interface through which the runtime asks the
//! app for what only the app can do (the model through its key pool, running a tool, notifications, its synced store
//! of standing bots and the policy). Everything that decides (when a mission runs, budgets, access, approvals, dry
//! runs, the checker, recovery after a crash, triggers) runs in Rust.
//!
//! Records cross as JSON text in the apps' own shapes (a mission is exactly `BotJob.json()`), so the Kotlin screens
//! read what they read before, and a journal written here is read by the Kotlin runtime if the switch is turned back
//! (`RustBots.kt`). Thin by rule: conversions only.

use atlas_agents::crew::Crew;
use atlas_agents::host::{
    Alert, BoxFuture, DirDisk, Look, ModelError, ModelSession, Need, Pending, Provider, RunOpts, StatusFn, StepText,
    SystemClock, TokenUsage, ToolCall, ToolOut, ToolResult, Turn,
};
use atlas_agents::trigrun::{TrigRun, Watch};
use atlas_agents::{Config, DeployOpts, Engine, Host, Job};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// What went wrong starting the bots runtime.
#[derive(Debug, PartialEq, Eq, uniffi::Error)]
pub enum BotError {
    /// The runtime couldn't start (the reason, for the log; never a secret).
    Failed {
        /// Why.
        why: String,
    },
}

impl std::fmt::Display for BotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BotError::Failed { why } => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for BotError {}

/// The app's side of the bots runtime, implemented in Kotlin (`RustBots.kt`). JSON shapes are documented on each
/// method; every one is the shape the Kotlin code already uses.
#[uniffi::export(with_foreign)]
#[async_trait::async_trait]
pub trait BotHost: Send + Sync {
    /// The AI service to think with now: `{"id","name"}`, or `None`.
    fn provider(&self) -> Option<String>;
    /// Opens a conversation with `provider` (`{"id","name"}`); `tools` is a JSON array of declarations. Returns a
    /// handle, or `None` when it can't start.
    fn open_session(&self, provider: String, brief: String, tools: String) -> Option<u64>;
    /// The next turn of session `session` with the key pool behind it: `{"ok": {text, calls: [{name, args, id}],
    /// usage?: {input, output}}}`, `{"switch": {id, name, message}}`, `{"retry": message}` or `{"fatal": message}`.
    async fn session_call(&self, session: u64, system: String) -> String;
    /// The results of the last turn's calls: `[{call: {name, args, id}, out}]`.
    fn session_results(&self, session: u64, results: String);
    /// The session is no longer needed.
    fn session_close(&self, session: u64);
    /// The bot's system prompt for mission `job`.
    fn system_prompt(&self, job: String) -> String;
    /// The phone's tools a bot may be offered: a JSON array of declarations.
    fn tools(&self) -> String;
    /// Runs a tool: `call` `{name, args}`. Returns `{out, step?, url?, waitForUser?}`.
    async fn run_tool(&self, call: String, approved: bool, approved_what: Option<String>, job: String) -> String;
    /// A label for a tool the runtime doesn't know.
    fn label_for(&self, call: String) -> Option<String>;
    /// The phone's facts and own rules for a call: `{label?, frontApp?, refuse?, extra?, need?: {what, mustAsk,
    /// riskText, category?, kind?, elementLabel?}}`.
    async fn look(&self, job: String, call: String) -> String;
    /// What an approval shows where the arguments only name the thing (an email draft, whole; a step on a page with what was typed there);
    /// empty otherwise.
    async fn approval_extra(&self, job: String, call: String) -> String;
    /// What the element a tap (or a browser action) points at says now.
    async fn label_now(&self, job: String, call: String) -> Option<String>;
    /// A notification (`alert`: `plain`, `approval` or `browser`).
    fn notify(&self, title: String, body: String, job: String, alert: String);
    /// Takes a mission's notification away.
    fn cancel_alert(&self, job: String);
    /// The report into the chat.
    fn post(&self, markdown: String);
    /// The 10-second Undo: `Some(true)` go, `Some(false)` undone, `None` can't show it.
    async fn countdown(&self, what: String) -> Option<bool>;
    /// Everything waiting for an OK: `[{ref, what, kind, mustAsk, detail, token, approval}]`.
    fn batch(&self, pending: String);
    /// "Always allow this?"
    fn offer_always(&self, kind: String, count: i64);
    /// A mission finished, was stopped or removed.
    fn on_final(&self, job: String);
    /// Text added to a finished report.
    fn report_footer(&self, job: String) -> String;
    /// The report as a voice memo.
    fn voice_memo(&self, job: String);
    /// How many missions may work at once now.
    fn slots(&self) -> u32;
    /// This device's id.
    fn device_id(&self) -> String;
    /// A new mission id.
    fn new_id(&self) -> String;
    /// The standing bots: a JSON array; `None` when the app can't say right now (then nothing runs).
    fn bots(&self) -> Option<String>;
    /// The skills: a JSON array.
    fn skills(&self) -> String;
    /// A skill as the bot reads it.
    fn skill_text(&self, skill: String) -> String;
    /// A standing bot remembers or forgets something.
    fn specialist_note(&self, bot_id: String, text: String, forget: bool) -> String;
    /// The v1 tool-group rule for bots without an access map.
    fn legacy_allows(&self, bot: String, tool: String) -> bool;
    /// The bot policy (JSON); `None` when the app can't say right now (then everything asks).
    fn policy(&self) -> Option<String>;
    /// Stores `new` as the bot policy if it is still `old` (as [`BotHost::policy`] gave it), in one step under the app's
    /// own lock; `false` when it changed meanwhile (the runtime reads it again and re-applies its change).
    fn swap_policy(&self, old: String, new: String) -> bool;
    /// Approval counts per kind (JSON object).
    fn approval_counts(&self) -> String;
    /// The same for the counts.
    fn swap_approval_counts(&self, old: String, new: String) -> bool;
    /// "Done without asking".
    fn note_done(&self, what: String, kind: String);
    /// An email draft's recipients and whether it's a reply: `{"to", "reply"}`, or `None`.
    fn draft_recipients(&self, draft_id: String) -> Option<String>;
    /// An event from the runtime (`{topic, subject, body}`): the screens refresh.
    fn on_event(&self, event: String);
    /// Triggers: the newest messages of a mail folder (`[{uid, id, from, subject, unread}]`), or `{"error": …}`.
    async fn mail_list(&self, folder: String) -> String;
    /// Triggers: a `trade_quote` answer, or `{"error": …}` as text starting "Error".
    async fn quote(&self, symbol: String, account: String) -> String;
    /// Triggers: claim `key` in the cloud (`Some(true)` mine, `Some(false)` the other device's, `None` no cloud).
    async fn claim(&self, key: String) -> Option<bool>;
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn job_json(j: &Job) -> String {
    j.to_value().to_string()
}

fn call_json(c: &ToolCall) -> String {
    json!({ "name": c.name, "args": c.args, "id": c.id }).to_string()
}

fn calls_of(v: &Value) -> Vec<ToolCall> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|c| ToolCall {
                    name: c.get("name").and_then(Value::as_str).unwrap_or_default().to_owned(),
                    args: c.get("args").cloned().filter(Value::is_object).unwrap_or_else(|| json!({})),
                    id: c.get("id").and_then(Value::as_str).map(str::to_owned),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_owned)
}

/// A conversation through the app's key pool.
struct FfiSession {
    host: Arc<dyn BotHost>,
    status: Statuses,
    id: u64,
}

/// Who hears the key pool's status ("Waiting for Gemini…"), per open session.
type Statuses = Arc<Mutex<HashMap<u64, StatusFn>>>;

fn lock(m: &Statuses) -> std::sync::MutexGuard<'_, HashMap<u64, StatusFn>> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl ModelSession for FfiSession {
    fn call(&mut self, system: String, status: StatusFn) -> BoxFuture<'_, Result<Turn, ModelError>> {
        lock(&self.status).insert(self.id, status);
        Box::pin(async move {
            let v = parse(&self.host.session_call(self.id, system).await);
            if let Some(ok) = v.get("ok") {
                let usage = ok.get("usage").filter(|u| u.is_object()).map(|u| TokenUsage {
                    input: u.get("input").and_then(Value::as_i64).unwrap_or(0),
                    output: u.get("output").and_then(Value::as_i64).unwrap_or(0),
                });
                return Ok(Turn { text: s(ok, "text").unwrap_or_default(), calls: calls_of(&ok["calls"]), usage });
            }
            if let Some(sw) = v.get("switch") {
                return Err(ModelError::Switch {
                    to: Provider { id: s(sw, "id").unwrap_or_default(), name: s(sw, "name").unwrap_or_default() },
                    message: s(sw, "message").unwrap_or_default(),
                });
            }
            if let Some(m) = v.get("retry") {
                return Err(ModelError::Retryable(m.as_str().unwrap_or_default().to_owned()));
            }
            Err(ModelError::Fatal(v.get("fatal").and_then(Value::as_str).unwrap_or_default().to_owned()))
        })
    }

    fn results(&mut self, results: Vec<ToolResult>) {
        let list: Vec<Value> = results
            .iter()
            .map(|r| json!({ "call": { "name": r.call.name, "args": r.call.args, "id": r.call.id }, "out": r.out }))
            .collect();
        self.host.session_results(self.id, Value::Array(list).to_string());
    }
}

impl Drop for FfiSession {
    fn drop(&mut self) {
        lock(&self.status).remove(&self.id);
        self.host.session_close(self.id);
    }
}

/// Applies `change` to what `read` gives and stores it only if nobody changed it meanwhile, else starts over.
fn swap(read: impl Fn() -> Option<String>, store: impl Fn(String, String) -> bool, change: &mut dyn FnMut(&mut Value)) {
    for _ in 0..50 {
        let Some(old) = read() else { break };
        let mut v = parse(&old);
        change(&mut v);
        if store(old, v.to_string()) {
            return;
        }
    }
    tracing::warn!("bots: a policy change couldn't be stored");
}

/// [`BotHost`] as the runtime's [`Host`].
struct FfiHost(Arc<dyn BotHost>, Statuses);

impl Host for FfiHost {
    fn provider(&self) -> Option<Provider> {
        let v = parse(&self.0.provider()?);
        Some(Provider { id: s(&v, "id")?, name: s(&v, "name").unwrap_or_default() })
    }
    fn open_session(&self, p: &Provider, brief: &str, tools: &[Value]) -> Result<Box<dyn ModelSession>, String> {
        let pj = json!({ "id": p.id, "name": p.name }).to_string();
        let id = self
            .0
            .open_session(pj, brief.to_owned(), Value::Array(tools.to_vec()).to_string())
            .ok_or_else(String::new)?;
        Ok(Box::new(FfiSession { host: self.0.clone(), status: self.1.clone(), id }))
    }
    fn system_prompt(&self, job: &Job) -> String {
        self.0.system_prompt(job_json(job))
    }
    fn tools(&self) -> Vec<Value> {
        parse(&self.0.tools()).as_array().cloned().unwrap_or_default()
    }
    fn run_tool(&self, call: ToolCall, opts: RunOpts) -> BoxFuture<'_, ToolOut> {
        Box::pin(async move {
            let v =
                parse(&self.0.run_tool(call_json(&call), opts.approved, opts.approved_what, job_json(&opts.job)).await);
            ToolOut {
                out: s(&v, "out").unwrap_or_default(),
                step: match v.get("step") {
                    Some(Value::String(t)) => StepText::Text(t.clone()),
                    _ => StepText::Label,
                },
                url: s(&v, "url"),
                image: None,
                handover: None,
                wait_for_user: s(&v, "waitForUser"),
            }
        })
    }
    fn label_for(&self, call: &ToolCall) -> Option<String> {
        self.0.label_for(call_json(call))
    }
    fn look(&self, job: Job, call: ToolCall) -> BoxFuture<'_, Look> {
        Box::pin(async move {
            let v = parse(&self.0.look(job_json(&job), call_json(&call)).await);
            if !v.is_object() {
                // fails closed: an action nobody could check doesn't run
                return Look {
                    refuse: Some(
                        "Error: Atlas couldn't check this action, so it was NOT done. Try another way.".into(),
                    ),
                    ..Look::default()
                };
            }
            Look {
                label: s(&v, "label"),
                front_app: s(&v, "frontApp"),
                refuse: s(&v, "refuse"),
                extra: s(&v, "extra"),
                need: v.get("need").filter(|n| n.is_object()).map(|n| Need {
                    what: s(n, "what").unwrap_or_default(),
                    must_ask: n.get("mustAsk").and_then(Value::as_bool).unwrap_or(false),
                    risk_text: s(n, "riskText").unwrap_or_default(),
                    category: s(n, "category"),
                    kind: s(n, "kind"),
                    element_label: s(n, "elementLabel"),
                }),
            }
        })
    }
    fn approval_extra(&self, job: Job, call: ToolCall) -> BoxFuture<'_, String> {
        Box::pin(async move { self.0.approval_extra(job_json(&job), call_json(&call)).await })
    }
    fn label_now(&self, job: Job, call: ToolCall) -> BoxFuture<'_, Option<String>> {
        Box::pin(async move { self.0.label_now(job_json(&job), call_json(&call)).await })
    }
    fn notify(&self, title: &str, body: &str, job: &Job, alert: Alert) {
        let a = match alert {
            Alert::Plain => "plain",
            Alert::Approval => "approval",
            Alert::Browser => "browser",
        };
        self.0.notify(title.to_owned(), body.to_owned(), job_json(job), a.to_owned());
    }
    fn cancel_alert(&self, job: &Job) {
        self.0.cancel_alert(job_json(job));
    }
    fn post(&self, markdown: &str) {
        self.0.post(markdown.to_owned());
    }
    fn countdown(&self, what: String) -> BoxFuture<'_, Option<bool>> {
        Box::pin(async move { self.0.countdown(what).await })
    }
    fn batch(&self, pending: Vec<Pending>) {
        let list: Vec<Value> = pending
            .iter()
            .map(|p| {
                json!({ "ref": p.r#ref, "what": p.what, "kind": p.kind, "mustAsk": p.must_ask,
                "detail": p.detail, "token": p.token, "approval": p.approval.to_value() })
            })
            .collect();
        self.0.batch(Value::Array(list).to_string());
    }
    fn offer_always(&self, kind: &str, count: i64) {
        self.0.offer_always(kind.to_owned(), count);
    }
    fn on_final(&self, job: &Job) {
        self.0.on_final(job_json(job));
    }
    fn report_footer(&self, job: &Job) -> String {
        self.0.report_footer(job_json(job))
    }
    fn voice_memo(&self, job: &Job) {
        self.0.voice_memo(job_json(job));
    }
    fn slots(&self) -> usize {
        usize::try_from(self.0.slots()).unwrap_or(1)
    }
    fn device_id(&self) -> String {
        self.0.device_id()
    }
    fn new_id(&self) -> String {
        self.0.new_id()
    }
    fn bots(&self) -> Option<Vec<Value>> {
        parse(&self.0.bots()?).as_array().cloned()
    }
    fn skills(&self) -> Vec<Value> {
        parse(&self.0.skills()).as_array().cloned().unwrap_or_default()
    }
    fn skill_text(&self, skill: &Value) -> String {
        self.0.skill_text(skill.to_string())
    }
    fn specialist_note(&self, bot_id: &str, text: &str, forget: bool) -> String {
        self.0.specialist_note(bot_id.to_owned(), text.to_owned(), forget)
    }
    fn legacy_allows(&self, bot: &Value, tool: &str) -> bool {
        self.0.legacy_allows(bot.to_string(), tool.to_owned())
    }
    fn policy(&self) -> Option<Value> {
        Some(parse(&self.0.policy()?)).filter(Value::is_object)
    }
    fn update_policy(&self, change: &mut dyn FnMut(&mut Value)) {
        swap(|| self.0.policy(), |old, new| self.0.swap_policy(old, new), change);
    }
    fn approval_counts(&self) -> Value {
        parse(&self.0.approval_counts())
    }
    fn update_approval_counts(&self, change: &mut dyn FnMut(&mut Value)) {
        swap(|| Some(self.0.approval_counts()), |old, new| self.0.swap_approval_counts(old, new), change);
    }
    fn note_done(&self, what: &str, kind: &str) {
        self.0.note_done(what.to_owned(), kind.to_owned());
    }
    fn draft_recipients(&self, draft_id: &str) -> Option<(String, bool)> {
        let v = parse(&self.0.draft_recipients(draft_id.to_owned())?);
        Some((s(&v, "to")?, v.get("reply").and_then(Value::as_bool).unwrap_or(false)))
    }
}

/// [`BotHost`] as the trigger watcher's inputs.
struct FfiWatch(Arc<dyn BotHost>);

impl Watch for FfiWatch {
    fn mail_list(&self, folder: String) -> BoxFuture<'_, Result<Vec<Value>, String>> {
        Box::pin(async move {
            match parse(&self.0.mail_list(folder).await) {
                Value::Array(a) => Ok(a),
                v => Err(s(&v, "error").unwrap_or_else(|| "Couldn't read your email.".into())),
            }
        })
    }
    fn quote(&self, symbol: String, account: String) -> BoxFuture<'_, Result<String, String>> {
        Box::pin(async move { Ok(self.0.quote(symbol, account).await) })
    }
    fn claim(&self, key: String) -> BoxFuture<'_, Option<bool>> {
        Box::pin(async move { self.0.claim(key).await })
    }
}

/// The phone's bots runtime.
#[derive(uniffi::Object)]
pub struct BotRuntime {
    crew: Crew,
    triggers: Arc<TrigRun>,
    watch: Arc<FfiWatch>,
    statuses: Statuses,
}

fn failed(why: &str) -> BotError {
    BotError::Failed { why: why.to_owned() }
}

#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI hands over owned values
impl BotRuntime {
    /// The runtime for the app's files folder (`bots.json`, `crew-usage.json`, `triggers-state.json` live there, in
    /// the 0.12 shapes). `app_package`: Atlas's own package (a bot never works Atlas's own screens).
    #[uniffi::constructor]
    pub fn new(host: Arc<dyn BotHost>, files_dir: String, app_package: String) -> Result<Arc<Self>, BotError> {
        let rt = atlas_core::rt::runtime().map_err(|_| failed("the runtime couldn't start"))?;
        let disk = Arc::new(DirDisk::new(files_dir));
        let clock = Arc::new(SystemClock);
        let statuses = Statuses::default();
        let engine = Engine::new(
            Arc::new(FfiHost(host.clone(), statuses.clone())),
            disk.clone(),
            clock.clone(),
            Config::phone(&app_package),
            rt.handle().clone(),
        );
        // read at once, so the app's lists are full from the first screen; init() starts the work
        if let Err(e) = engine.load() {
            tracing::warn!("bots: {e}; init() tries again");
        }
        // the screens hear every change through one forwarding task, woken only by the engine's events
        let mut rx = engine.subscribe();
        let fwd = host.clone();
        rt.spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(e) => fwd.on_event(e.to_json()),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        fwd.on_event(json!({ "topic": "bots.changed", "subject": "", "body": null }).to_string());
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        let triggers = Arc::new(TrigRun::new(atlas_agents::Device::Phone, disk, clock, &app_package));
        Ok(Arc::new(BotRuntime {
            crew: Crew::new(engine, Some(triggers.clone())),
            triggers,
            watch: Arc::new(FfiWatch(host)),
            statuses,
        }))
    }

    /// The key pool's status while session `session` waits (`None`: back to "Thinking").
    pub fn session_status(&self, session: u64, status: Option<String>) {
        let f = lock(&self.statuses).get(&session).cloned();
        if let Some(f) = f {
            f(status);
        }
    }

    /// Picks up where the journal left things (a half-done action waits for the user).
    ///
    /// Fails when the journal is there but can't be read: nothing runs or is saved over it, and calling again retries.
    pub async fn init(&self) -> Result<(), BotError> {
        let e = self.crew.engine().clone();
        atlas_core::rt::run_to_completion(async move { Ok(e.init().await) })
            .await
            .map_err(|_| failed("an internal error"))?
            .map_err(|e| failed(&e))
    }

    /// Sends a bot: `opts` is `{bot?, routine?, parent?, maxCalls?, maxMs?, source?, dryRun?, role?, access?, memo?}`.
    /// Returns the mission (JSON).
    pub fn deploy(&self, goal: String, details: String, opts: String) -> String {
        let o = parse(&opts);
        let d = DeployOpts {
            bot: s(&o, "bot").or_else(|| s(&o, "specialist")),
            routine: s(&o, "routine"),
            parent: s(&o, "parent"),
            max_calls: o.get("maxCalls").and_then(Value::as_i64).unwrap_or(0),
            max_ms: o.get("maxMs").and_then(Value::as_i64).unwrap_or(0),
            source: o.get("source").filter(|x| x.is_object()).cloned(),
            dry_run: o.get("dryRun").and_then(Value::as_bool).unwrap_or(false),
            role: s(&o, "role"),
            access: o.get("access").filter(|x| x.is_object()).cloned(),
            memo: o.get("memo").and_then(Value::as_bool).unwrap_or(false),
        };
        job_json(&self.crew.engine().deploy(&goal, &details, d))
    }

    /// Pauses a mission.
    pub fn pause(&self, id: String) {
        self.crew.engine().pause(&id);
    }
    /// Resumes a paused mission.
    pub fn resume(&self, id: String) {
        self.crew.engine().resume(&id);
    }
    /// Stops a mission and its agents.
    pub fn stop(&self, id: String) {
        self.crew.engine().stop(&id);
    }
    /// The user's message to a working bot.
    pub fn steer(&self, id: String, text: String) -> bool {
        self.crew.engine().steer(&id, &text)
    }
    /// "Wrap up now".
    pub fn wrap_up(&self, id: String) {
        self.crew.engine().wrap_up(&id);
    }
    /// The user's tap (or own words) on the request they saw. `shown`: its token ([`bot_approval_token`]), as whatever
    /// showed it was given it. A yes without it, or with another request's, does nothing; a no always counts. Returns
    /// whether it counted. `scope`: `today`, `bot`, `mission`, `plan` or none.
    pub fn approve(&self, id: String, shown: Option<String>, yes: bool, always: bool, scope: Option<String>) -> bool {
        self.crew.engine().approve_seen(&id, shown.as_deref(), yes, always, scope.as_deref())
    }
    /// "Approve all": the requests whose tokens the card showed, and no others. Returns the missions approved.
    pub fn approve_all(&self, shown: Vec<String>) -> Vec<String> {
        self.crew.engine().approve_all(&shown)
    }
    /// The user's answer to a mission's question.
    pub fn answer(&self, id: String, text: String) {
        self.crew.engine().answer(&id, &text);
    }
    /// After "needs a check": carry on.
    pub fn carry_on(&self, id: String) {
        self.crew.engine().carry_on(&id);
    }
    /// Removes a finished mission.
    pub fn remove(&self, id: String) {
        self.crew.engine().remove(&id);
    }
    /// More budget for a bot today.
    pub fn give_more(&self, bot_id: String, calls: i64, minutes: i64) {
        self.crew.engine().give_more(&bot_id, calls, minutes);
    }
    /// Starts whatever can start (the app calls this when the device's slots change).
    pub fn pump(&self) {
        self.crew.engine().pump();
    }

    /// Every mission and agent (JSON array, `BotJob.json()` shapes).
    pub fn jobs(&self) -> String {
        Value::Array(self.crew.engine().jobs().iter().map(Job::to_value).collect()).to_string()
    }
    /// A mission's agent tree: `{job, agents: [...]}`.
    pub fn tree(&self, id: String) -> Option<String> {
        self.crew.tree(&id).map(|t| t.to_string())
    }
    /// "1 working · 1 needs you".
    pub fn summary(&self) -> String {
        self.crew.engine().summary()
    }
    /// Whether any mission is working or about to (the background service stays up for these).
    pub fn active(&self) -> bool {
        self.crew.engine().active()
    }
    /// Today's use and what's left for a bot (JSON).
    pub fn usage(&self, bot_id: String) -> String {
        self.crew.usage(&bot_id).to_string()
    }
    /// The bot whose budget a mission spends.
    pub fn bot_id_of(&self, id: String) -> Option<String> {
        self.crew.engine().bot_id_of(&id)
    }

    /// A trigger fired (`event`: `{trigger?, type?, title?, data?, goal?}`): the mission (JSON), or `None`.
    pub fn fire_trigger(&self, bot_id: String, event: String) -> Option<String> {
        self.crew.fire_trigger(&bot_id, &parse(&event)).map(|j| job_json(&j))
    }
    /// One pass over the polled triggers (the routine alarm calls this). Returns the missions started (JSON array).
    pub async fn trigger_tick(&self) -> String {
        let (t, crew, w) = (self.triggers.clone(), self.crew.clone(), self.watch.clone());
        let started = atlas_core::rt::run_to_completion(async move { Ok(t.tick(&crew, w.as_ref()).await) }).await;
        Value::Array(started.unwrap_or_default().iter().map(Job::to_value).collect()).to_string()
    }
    /// When the routine alarm should next wake for triggers (ms), or `None`.
    pub fn trigger_next_wake(&self) -> Option<i64> {
        self.triggers.next_wake(&self.crew.bots())
    }
    /// A phone notification (`{pkg, app, title, text}`).
    pub async fn trigger_notification(&self, n: String) -> u32 {
        let (t, crew, w) = (self.triggers.clone(), self.crew.clone(), self.watch.clone());
        let r =
            atlas_core::rt::run_to_completion(
                async move { Ok(t.notification(&crew, w.as_ref(), &parse(&n)).await.len()) },
            );
        u32::try_from(r.await.unwrap_or(0)).unwrap_or(0)
    }
    /// An app came to the front (`{pkg, app}`).
    pub async fn trigger_app_opened(&self, o: String) -> u32 {
        let (t, crew, w) = (self.triggers.clone(), self.crew.clone(), self.watch.clone());
        let r =
            atlas_core::rt::run_to_completion(
                async move { Ok(t.app_opened(&crew, w.as_ref(), &parse(&o)).await.len()) },
            );
        u32::try_from(r.await.unwrap_or(0)).unwrap_or(0)
    }
    /// Whether some bot watches this kind of event.
    pub fn trigger_wants(&self, kind: String) -> bool {
        self.triggers.wants(&self.crew.bots(), &kind)
    }
    /// When a schedule trigger fires next.
    pub fn next_trigger_at(&self, bot_id: String, trig_id: String) -> Option<i64> {
        self.crew.next_trigger_at(&bot_id, &trig_id)
    }
    /// The latest problem watching a trigger.
    pub fn trigger_problem(&self, bot_id: String, trig_id: String) -> Option<String> {
        self.crew.trigger_problem(&bot_id, &trig_id)
    }
}

/// Which request an approval (as the journal keeps it, JSON) is: `number.fingerprint`. `None`: unreadable, or without a
/// number.
#[uniffi::export]
pub fn bot_approval_token(approval: &str) -> Option<String> {
    atlas_agents::askid::token_of(&atlas_agents::job::Approval::from_value(&parse(approval))?)
}
