//! What the runtime needs from the app it runs in: the boundary between deciding (here) and doing (the app).
//!
//! ARCHITECTURE §3.5: "Kotlin gathers facts and executes platform actions; Rust decides." The runtime decides when a
//! mission runs, what it may use, whether an action needs the user, when a budget stops it, and what goes in the
//! journal. The app does what only it can: talk to the AI service through its key pool, run a tool (tap the screen,
//! open a page, send the approved email), show a notification, and keep the standing bots and the policy it syncs.
//!
//! This is the PC's `createBots(deps)` contract (`bots.js`), written as traits so the phone (through UniFFI callback
//! interfaces, `atlas-ffi`) and the native Windows app (`atlas-win`, directly) can both plug in. Every method takes and
//! returns owned data (ARCHITECTURE §1), so nothing the app holds is borrowed across a wait.
//!
//! The model comes through [`ModelSession`]: from `atlas-brain` with [`crate::brain::BrainModel`] (an app in Rust), or
//! from the app's own key pool (the phone, whose pool calls `atlas-brain` itself).

use crate::job::Job;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// A future the runtime can wait on from any thread.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Which app's behaviour to follow where the two 0.12 apps differ (docs/rewrite/phase-4.md lists every difference).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Device {
    /// The Android app (`Bots.kt`).
    Phone,
    /// The Windows app (`bots.js`).
    Pc,
}

impl Device {
    /// `phone` or `pc`, as the trigger rules name devices.
    pub fn as_str(self) -> &'static str {
        match self {
            Device::Phone => "phone",
            Device::Pc => "pc",
        }
    }
}

/// An AI service from the key pool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    /// Its id (`gemini`, `groq`, …).
    pub id: String,
    /// Its name for the user.
    pub name: String,
}

/// One tool call the model asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    /// The tool's name.
    pub name: String,
    /// Its arguments (an object).
    pub args: Value,
    /// The provider's id for the call, when it has one.
    pub id: Option<String>,
}

impl ToolCall {
    /// A call with these arguments.
    pub fn new(name: impl Into<String>, args: Value) -> Self {
        ToolCall { name: name.into(), args, id: None }
    }
}

/// Tokens the provider says a turn used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TokenUsage {
    /// Sent.
    pub input: i64,
    /// Received.
    pub output: i64,
}

/// One answer from the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    /// What it said in words.
    pub text: String,
    /// The tools it called.
    pub calls: Vec<ToolCall>,
    /// The provider's token counts, when it gives them.
    pub usage: Option<TokenUsage>,
}

/// Why a model call didn't answer.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelError {
    /// Every key of this service is used up: carry on with `to` (the key pool's switch).
    Switch {
        /// The next service.
        to: Provider,
        /// What to tell the user if there's nowhere left to go.
        message: String,
    },
    /// Busy, offline, 429 or 5xx: wait and try again later.
    Retryable(String),
    /// Anything else: the mission fails with this message.
    Fatal(String),
}

/// Called with the key pool's status while a call waits ("Waiting for Gemini…"); `None` means back to "Thinking".
pub type StatusFn = Arc<dyn Fn(Option<String>) + Send + Sync>;

/// A tool's result, handed back to the model.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolResult {
    /// The call it answers.
    pub call: ToolCall,
    /// What happened, as text.
    pub out: String,
    /// A picture it returned, if any (the app's own shape).
    pub image: Option<Value>,
}

/// One conversation with an AI service, opened fresh from the journal every few rounds.
pub trait ModelSession: Send {
    /// The next turn, with the key pool behind it. `system` is the system prompt.
    fn call(&mut self, system: String, status: StatusFn) -> BoxFuture<'_, Result<Turn, ModelError>>;
    /// The results of the last turn's tool calls, for the next one.
    fn results(&mut self, results: Vec<ToolResult>);
}

/// Which line a finished tool call writes in the mission's action log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StepText {
    /// The tool's label ("Searching for …").
    #[default]
    Label,
    /// Nothing (the PC's `step: null`).
    Silent,
    /// This text.
    Text(String),
}

/// What running a tool gave back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolOut {
    /// The result, as text for the model.
    pub out: String,
    /// The line for the action log.
    pub step: StepText,
    /// The page it ended on (browser tools), added to the sources.
    pub url: Option<String>,
    /// A picture for the model.
    pub image: Option<Value>,
    /// PC: the user needs to take over the browser (sign-in, CAPTCHA); the mission waits for Hand Back.
    pub handover: Option<String>,
    /// Phone: the bot's browser needs the user; the mission waits for their answer.
    pub wait_for_user: Option<String>,
}

impl ToolOut {
    /// A plain result.
    pub fn text(out: impl Into<String>) -> Self {
        ToolOut { out: out.into(), ..ToolOut::default() }
    }
}

/// How a tool is being run.
#[derive(Clone, Debug)]
pub struct RunOpts {
    /// The user approved this exact call.
    pub approved: bool,
    /// What they approved, in words (the PC's browser checks the page still says it).
    pub approved_what: Option<String>,
    /// The mission, as it is now.
    pub job: Job,
}

/// What the app's own rules say about a call before it runs: the device's facts, and any approval its own rules need
/// (connections, email, messages, calendar, the browser page, a LIVE order, the screen heads-up).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// Phone: what the element a `tap`/`long_press` points at says.
    pub label: Option<String>,
    /// Phone: the app on screen now (a bot never works Atlas's own screens).
    pub front_app: Option<String>,
    /// An error to give the model instead of running it (the app refused it).
    pub refuse: Option<String>,
    /// The app's own approval sentence for this tool (phone: its connections, email, messages and calendar rules; PC:
    /// connections and email), checked after the runtime's own rules.
    pub extra: Option<String>,
    /// A fuller ask the app's rules made (a browser page, a LIVE order, the screen heads-up).
    pub need: Option<Need>,
}

/// An action that needs the user's OK, as the app's rules describe it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Need {
    /// What would happen, in words.
    pub what: String,
    /// Money is involved: always asks.
    pub must_ask: bool,
    /// Everything the page or action says, for its kind (the strongest risk wins).
    pub risk_text: String,
    /// Its approval category, when the app already knows it.
    pub category: Option<String>,
    /// Its autonomy kind, when the app already knows it.
    pub kind: Option<String>,
    /// What the element said, to check again when the OK comes.
    pub element_label: Option<String>,
}

/// What a notification is about (the phone adds buttons for approvals and opens the bot's browser for those).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    /// Finished, failed, a question, a budget stop, a check needed.
    Plain,
    /// Needs the user's OK: Approve / Deny (and "Approve Whole Plan" / "Allow Today" where allowed).
    Approval,
    /// The bot's browser needs the user.
    Browser,
}

/// A waiting approval, for the "N things need your OK" card.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    /// The mission's id.
    pub r#ref: String,
    /// What it would do.
    pub what: String,
    /// Its kind.
    pub kind: String,
    /// Money: never in "Approve all".
    pub must_ask: bool,
    /// What the sentence leaves out: the whole command, text or email.
    pub detail: String,
    /// Which request this is ([`crate::askid::token_of`]): the button that shows it hands this back with a yes
    /// ([`crate::Engine::approve_seen`]). `None`: it can only be denied (asked by an older version).
    pub token: Option<String>,
    /// The whole request.
    pub approval: crate::job::Approval,
}

/// Everything the runtime asks of the app. Methods with a body are optional.
pub trait Host: Send + Sync + 'static {
    // ---- the model
    /// The AI service to think with now, from the key pool; `None` when there's none.
    fn provider(&self) -> Option<Provider>;
    /// A fresh conversation with `p`: `brief` is the opening message, `tools` the declarations offered.
    fn open_session(&self, p: &Provider, brief: &str, tools: &[Value]) -> Result<Box<dyn ModelSession>, String>;
    /// The bot's system prompt (the app's own words about its tools and its device).
    fn system_prompt(&self, job: &Job) -> String;

    // ---- tools
    /// The device's tools a bot may be offered (before access is applied): Atlas's tools, connections, capabilities,
    /// and the bot-only ones the app owns (its browser, files).
    fn tools(&self) -> Vec<Value>;
    /// Runs a tool. The runtime has already decided it may run (access, approvals, dry run, budget).
    fn run_tool(&self, call: ToolCall, opts: RunOpts) -> BoxFuture<'_, ToolOut>;
    /// A short label for a tool the runtime doesn't know ("Clicking “Add to cart”").
    fn label_for(&self, _call: &ToolCall) -> Option<String> {
        None
    }
    /// The app's facts and own rules for a call, before it runs.
    fn look(&self, _job: Job, _call: ToolCall) -> BoxFuture<'_, Look> {
        Box::pin(async { Look::default() })
    }
    /// What an approval should show where the call's arguments only name the thing (an email draft: who to, the subject,
    /// the text). Empty: the arguments themselves are shown. Asked again just before the action runs: if it isn't the
    /// same any more, nothing is done.
    fn approval_extra(&self, _job: Job, _call: ToolCall) -> BoxFuture<'_, String> {
        Box::pin(async { String::new() })
    }
    /// Phone: what the element a tap points at says now (an approved tap only happens if it still says the same).
    fn label_now(&self, _job: Job, _call: ToolCall) -> BoxFuture<'_, Option<String>> {
        Box::pin(async { None })
    }

    // ---- the user
    /// A notification.
    fn notify(&self, title: &str, body: &str, job: &Job, alert: Alert);
    /// Phone: takes a mission's notification away.
    fn cancel_alert(&self, _job: &Job) {}
    /// The report into the chat.
    fn post(&self, markdown: &str);
    /// "About to do this · Undo" for 10 seconds: `Some(true)` go, `Some(false)` the user tapped Undo, `None` it can't
    /// be shown (then the user is asked instead).
    fn countdown(&self, _what: String) -> BoxFuture<'_, Option<bool>> {
        Box::pin(async { None })
    }
    /// Everything waiting for an OK, as one card.
    fn batch(&self, _pending: Vec<Pending>) {}
    /// "You've said yes to this N times. Always allow it?"
    fn offer_always(&self, _kind: &str, _count: i64) {}
    /// A mission finished, was stopped or removed (close its browser).
    fn on_final(&self, _job: &Job) {}
    /// Text added to a finished report (the files it made, and where).
    fn report_footer(&self, _job: &Job) -> String {
        String::new()
    }
    /// Phone: the report as a spoken voice memo.
    fn voice_memo(&self, _job: &Job) {}

    // ---- the device
    /// How many missions may work at once right now (the device's memory, heat and battery).
    fn slots(&self) -> usize;
    /// This device's id (the journal says which device runs each mission).
    fn device_id(&self) -> String;
    /// A new unique id for a mission.
    fn new_id(&self) -> String;

    // ---- standing bots, skills and the policy (the app's synced store)
    /// The standing bots (`specialists`), as their records. `None`: the app can't say right now, which is never the same
    /// as "there are none" (a bot's limits are in its record): nothing runs or is spent until it can.
    fn bots(&self) -> Option<Vec<Value>>;
    /// The skills the user taught.
    fn skills(&self) -> Vec<Value> {
        Vec::new()
    }
    /// A skill as the bot reads it.
    fn skill_text(&self, skill: &Value) -> String {
        crate::text::field(skill, "text")
    }
    /// A standing bot remembers (or forgets) something; the answer for the model.
    fn specialist_note(&self, _bot_id: &str, _text: &str, _forget: bool) -> String {
        "Only specialist bots keep their own notes.".into()
    }
    /// A line in a standing bot's dated work log (PC).
    fn add_bot_log(&self, _bot_id: &str, _at: i64, _mission: &str, _text: &str) {}
    /// The v1 rule for bots without an access map (their tool groups).
    fn legacy_allows(&self, _bot: &Value, _tool: &str) -> bool {
        true
    }
    /// The approval policy (autonomy level, grants, per-category choices, known recipients, offered kinds).
    /// `None`: the app can't say right now; then everything that needs an OK asks.
    fn policy(&self) -> Option<Value>;
    /// Changes the policy: the app runs `change` on the policy as it is now and stores the result, all under its own
    /// lock, so a change the user makes at the same moment is never lost. `change` may run more than once (an app that
    /// compares and swaps); only its last run counts.
    fn update_policy(&self, change: &mut dyn FnMut(&mut Value));
    /// How many times the user approved each kind on this device.
    fn approval_counts(&self) -> Value {
        Value::Null
    }
    /// Changes those counts, in the same way.
    fn update_approval_counts(&self, change: &mut dyn FnMut(&mut Value)) {
        change(&mut Value::Null);
    }
    /// "Done without asking" (Me → Permissions shows the last few).
    fn note_done(&self, _what: &str, _kind: &str) {}
    /// Phone: who an email draft goes to and whether it's a reply (for "messaging someone new").
    fn draft_recipients(&self, _draft_id: &str) -> Option<(String, bool)> {
        None
    }
    /// PC: one line of the audit trail (`crew-actions.json`).
    fn action_log(&self, _entry: Value) {}
}

/// Where the runtime keeps its files: the journal (`bots.json`), today's use (`crew-usage.json`) and the trigger
/// watcher's state (`triggers-state.json`), the same files and shapes as the 0.12 apps.
pub trait Disk: Send + Sync + 'static {
    /// The file's text, or `None` when it doesn't exist. `Err`: it's there but couldn't be read now, which is never
    /// the same as "empty" (treating it so would overwrite it).
    fn read(&self, name: &str) -> Result<Option<String>, String>;
    /// Replaces the file, atomically (a crash leaves the old one or the new one, never half).
    fn write(&self, name: &str, text: &str) -> Result<(), String>;
}

/// The clock and the user's time zone (budgets reset at local midnight).
pub trait Clock: Send + Sync + 'static {
    /// Milliseconds since 1970.
    fn now(&self) -> i64;
    /// The local zone's offset from UTC at `ms`, in minutes.
    fn offset_min(&self, ms: i64) -> i64;
    /// The local zone, for schedules in wall-clock time ("every weekday at 8am"). Default: today's fixed offset.
    fn zone(&self) -> atlas_rules::when::Zone {
        let now = self.now();
        atlas_rules::when::Zone::fixed(i32::try_from(self.offset_min(now)).unwrap_or(0))
    }
}

/// The real clock, in the device's own time zone.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        jiff::Timestamp::now().as_millisecond()
    }

    fn offset_min(&self, ms: i64) -> i64 {
        let tz = jiff::tz::TimeZone::system();
        jiff::Timestamp::from_millisecond(ms).map_or(0, |t| i64::from(tz.to_offset(t).seconds()) / 60)
    }

    fn zone(&self) -> atlas_rules::when::Zone {
        // the device's named zone, so a schedule follows its clock changes; a device that reports none uses today's offset
        jiff::tz::TimeZone::system()
            .iana_name()
            .and_then(atlas_rules::when::Zone::named)
            .unwrap_or_else(|| atlas_rules::when::Zone::fixed(i32::try_from(self.offset_min(self.now())).unwrap_or(0)))
    }
}

/// Files in one folder, each written to a temporary file, flushed to disk and renamed over the old one.
#[derive(Clone, Debug)]
pub struct DirDisk {
    dir: std::path::PathBuf,
}

impl DirDisk {
    /// Files in `dir`.
    pub fn new(dir: impl Into<std::path::PathBuf>) -> Self {
        DirDisk { dir: dir.into() }
    }
}

impl Disk for DirDisk {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        match std::fs::read(self.dir.join(name)) {
            // damaged text is still read (and then kept aside by the caller), not taken for a missing file
            Ok(b) => Ok(Some(String::from_utf8_lossy(&b).into_owned())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("couldn't read {name}: {e}")),
        }
    }

    fn write(&self, name: &str, text: &str) -> Result<(), String> {
        use std::io::Write;
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("couldn't make the folder: {e}"))?;
        let path = self.dir.join(name);
        let tmp = self.dir.join(format!("{name}.rs-tmp"));
        let mut f = std::fs::File::create(&tmp).map_err(|e| format!("couldn't write {name}: {e}"))?;
        f.write_all(text.as_bytes()).map_err(|e| format!("couldn't write {name}: {e}"))?;
        f.sync_all().map_err(|e| format!("couldn't flush {name}: {e}"))?;
        drop(f);
        std::fs::rename(&tmp, &path).map_err(|e| format!("couldn't replace {name}: {e}"))
    }
}

/// Files kept in memory (tests, and a device whose storage failed: nothing is lost while it runs).
#[derive(Debug, Default)]
pub struct MemDisk {
    files: std::sync::Mutex<std::collections::HashMap<String, String>>,
    broken: std::sync::atomic::AtomicBool,
}

/// Keeps a file nobody could make sense of under another name, so the next save doesn't destroy the only copy.
pub(crate) fn keep_aside(disk: &dyn Disk, name: &str, text: &str, now: i64) -> Result<(), String> {
    let aside = format!("{}.unreadable-{now}.json", name.trim_end_matches(".json"));
    tracing::warn!("bots: {name} is unreadable; kept as {aside}");
    disk.write(&aside, text)
}

impl MemDisk {
    /// An empty one.
    pub fn new() -> Self {
        MemDisk::default()
    }

    /// Makes every read and write fail (a full or failing disk), or work again.
    pub fn set_broken(&self, broken: bool) {
        self.broken.store(broken, std::sync::atomic::Ordering::SeqCst);
    }

    fn check(&self) -> Result<(), String> {
        if self.broken.load(std::sync::atomic::Ordering::SeqCst) { Err("the disk failed".into()) } else { Ok(()) }
    }

    /// One with `name` already holding `text`.
    pub fn with(name: &str, text: &str) -> Self {
        let d = MemDisk::default();
        let _ = d.write(name, text);
        d
    }
}

impl Disk for MemDisk {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        self.check()?;
        Ok(self.files.lock().map_err(|_| "lock".to_owned())?.get(name).cloned())
    }

    fn write(&self, name: &str, text: &str) -> Result<(), String> {
        self.check()?;
        self.files.lock().map_err(|_| "lock".to_owned())?.insert(name.into(), text.into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_replaced_whole() {
        let dir = std::env::temp_dir().join(format!("atlas-agents-disk-{}", std::process::id()));
        let d = DirDisk::new(&dir);
        assert_eq!(d.read("bots.json"), Ok(None));
        d.write("bots.json", "[1]").unwrap();
        d.write("bots.json", "[2]").unwrap();
        assert_eq!(d.read("bots.json").unwrap().as_deref(), Some("[2]"));
        std::fs::create_dir(dir.join("folder.json")).unwrap();
        assert!(d.read("folder.json").is_err(), "unreadable isn't missing");
        assert!(!dir.join("bots.json.rs-tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
        let m = MemDisk::with("a", "b");
        assert_eq!(m.read("a").unwrap().as_deref(), Some("b"));
    }

    #[test]
    fn the_system_clock_reads_a_zone() {
        let c = SystemClock;
        assert!(c.now() > 1_700_000_000_000);
        assert!(c.offset_min(c.now()).abs() <= 14 * 60);
    }
}
