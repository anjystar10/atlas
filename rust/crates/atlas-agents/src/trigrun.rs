//! Bot triggers at run time: the watcher that starts a standing bot's mission when something happens (docs/BOTS_V2.md
//! §5).
//!
//! The rules (what counts as an event, de-duplication, rate limits, where a bot runs, the schedule's slot grid) are
//! [`atlas_rules::triggers`] and [`atlas_rules::schedule`]; this is the PC's `trigrun.js` and the phone's `TrigRun.kt`
//! around them: it gathers the inputs (the mailbox, a price, a folder listing) from the app, remembers what it has seen
//! (`triggers-state.json`, the apps' file and shape), and fires the mission through [`crate::crew::Crew`]. Only one
//! device starts each event: both claim it in the cloud first ([`Watch::claim`]).
//!
//! **No polling tick.** The PC's watcher woke every 15 seconds whether or not anything was due. Here each trigger has
//! its own next deadline: a schedule's next slot, or the moment its source is due a look again (email every 2 minutes,
//! a price every minute, a folder every 15 seconds, as before). [`TrigRun::run`] sleeps until the earliest of those, or
//! until the app says something changed (a bot edited, a file event from the OS); with no triggers switched on it
//! sleeps until told otherwise, at no cost. On the phone Android decides when Atlas may run: the routine alarm calls
//! [`TrigRun::tick`], and [`TrigRun::next_wake`] says when to set the next alarm. Notifications and app openings
//! arrive as they happen ([`TrigRun::notification`], [`TrigRun::app_opened`]).
//!
//! A trigger only starts the job: every risky step in it still asks the user.

use crate::crew::Crew;
use crate::host::{BoxFuture, Clock, Device, Disk};
use crate::job::Job;
use crate::text::{self, take};
use atlas_rules::triggers as rules;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

/// The file name the apps use.
pub const FILE: &str = "triggers-state.json";
/// The phone's routine alarm wakes at most this often for email and prices.
pub const WAKE_FLOOR_MS: i64 = 5 * 60_000;

/// How often each kind of trigger looks (ms); 0 = every pass (schedules keep their own clock). The phone has no file
/// triggers.
pub fn poll_ms(device: Device, ty: &str) -> Option<i64> {
    match (device, ty) {
        (_, "schedule") => Some(0),
        (_, "email") => Some(120_000),
        (_, "price") => Some(60_000),
        (Device::Pc, "file") => Some(15_000),
        _ => None,
    }
}

/// The app's inputs for triggers.
pub trait Watch: Send + Sync + 'static {
    /// The newest messages in a mail folder: `[{uid, id, from, subject, unread}]`; `Err` when email isn't connected.
    fn mail_list(&self, folder: String) -> BoxFuture<'_, Result<Vec<Value>, String>>;
    /// A `trade_quote` answer for a symbol ("… last 123.4 …"), as the trading tool says it.
    fn quote(&self, symbol: String, account: String) -> BoxFuture<'_, Result<String, String>>;
    /// A folder's files: `[{name, size, mtime, path}]`.
    fn list_files(&self, _source: String, _folder: String) -> BoxFuture<'_, Result<Vec<Value>, String>> {
        Box::pin(async { Err("Watching folders needs a newer Atlas.".to_owned()) })
    }
    /// Claims `key` in the cloud: `Some(true)` this device runs it, `Some(false)` the other one does, `None` no cloud
    /// (run it here).
    fn claim(&self, key: String) -> BoxFuture<'_, Option<bool>>;
}

/// The last traded price in a `trade_quote` answer ("… bid 1, ask 2, last 3 …"), or `None`.
pub fn last_price(out: &str) -> Option<f64> {
    let lower = out.to_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("last") {
        let at = from + i;
        from = at + 4;
        // a word boundary before "last", then spaces, then the number
        if at > 0 && lower[..at].chars().last().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let rest = &lower[at + 4..];
        let trimmed = rest.trim_start_matches(|c: char| c.is_whitespace());
        if trimmed.len() == rest.len() {
            continue;
        }
        let num: String =
            trimmed.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e')).collect();
        if let Ok(n) = num.parse::<f64>()
            && n.is_finite()
            && n > 0.0
        {
            return Some(n);
        }
    }
    None
}

/// A short fingerprint of a trigger's config: when the user changes it, its watcher starts from a fresh look.
/// (Changing the goal or the rate doesn't reset what was already seen.)
fn config_key(device: Device, t: &Value) -> String {
    let mut c = t.get("config").and_then(Value::as_object).cloned().unwrap_or_default();
    c.remove("goal");
    c.remove("perHour");
    let ty = text::field(t, "type");
    match device {
        Device::Pc => json!([ty, Value::Object(c)]).to_string(),
        Device::Phone => format!("{ty}|{}", Value::Object(c)),
    }
}

/// An instant as each app writes a slot's time: the PC with milliseconds (`toISOString`), the phone without when they
/// are zero (`Instant.toString`).
fn iso(device: Device, ms: i64) -> String {
    let z = atlas_rules::when::Zone::utc();
    let p = z.parts(ms);
    let base = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", p.y, p.mo, p.d, p.h, p.mi, p.s);
    match device {
        Device::Phone if p.ms == 0 => format!("{base}Z"),
        _ => format!("{base}.{:03}Z", p.ms),
    }
}

/// The trigger watcher.
pub struct TrigRun {
    device: Device,
    disk: Arc<dyn Disk>,
    clock: Arc<dyn Clock>,
    app_package: String,
    state: Mutex<Value>,
    last_poll: Mutex<HashMap<String, i64>>,
    errors: Mutex<HashMap<String, String>>,
    busy: tokio::sync::Mutex<()>,
    saved: Mutex<String>,
}

impl std::fmt::Debug for TrigRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrigRun").field("device", &self.device).finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn key_of(bot_id: &str, trig_id: &str) -> String {
    format!("{bot_id}|{trig_id}")
}

impl TrigRun {
    /// A watcher for `device`, keeping its state on `disk`. `app_package`: the phone's own package (its own
    /// notifications never fire a trigger).
    pub fn new(device: Device, disk: Arc<dyn Disk>, clock: Arc<dyn Clock>, app_package: &str) -> Self {
        // unreadable: every watcher starts from a fresh look, which never fires for what was already there
        let saved = disk.read(FILE).ok().flatten().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let part = |k: &str| {
            saved.as_ref().and_then(|s| s.get(k)).filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}))
        };
        let state = json!({ "v": 1, "trig": part("trig"), "dedupe": part("dedupe"), "rate": part("rate") });
        TrigRun {
            device,
            disk,
            clock,
            app_package: app_package.into(),
            state: Mutex::new(state),
            last_poll: Mutex::new(HashMap::new()),
            errors: Mutex::new(HashMap::new()),
            busy: tokio::sync::Mutex::new(()),
            saved: Mutex::new(String::new()),
        }
    }

    fn save(&self) {
        let text = lock(&self.state).to_string();
        let mut saved = lock(&self.saved);
        if *saved == text {
            return;
        }
        match self.disk.write(FILE, &text) {
            Ok(()) => *saved = text,
            Err(e) => tracing::warn!("triggers: couldn't save their state: {e}"),
        }
    }

    /// The triggers this device watches now: bot active, trigger on, its type known and watchable here, the bot's home
    /// here. `types`: only these kinds.
    pub fn watched(&self, bots: &[Value], types: Option<&[&str]>) -> Vec<(Value, Value)> {
        let now = self.clock.now();
        let zone = self.clock.zone();
        let dev = self.device.as_str();
        let mut out = Vec::new();
        for b in bots {
            if text::field(b, "state") == "paused" || rules::where_(b, dev) != "here" {
                continue;
            }
            let Some(Value::Array(ts)) = b.get("triggers") else { continue };
            for (i, raw) in ts.iter().enumerate() {
                if !raw.is_object() || raw.get("enabled") == Some(&Value::Bool(false)) {
                    continue;
                }
                let ty = text::field(raw, "type");
                if !rules::TYPES.iter().any(|t| t.0 == ty) || !rules::watchable(&ty, dev) {
                    continue;
                }
                if types.is_some_and(|ts| !ts.contains(&ty.as_str())) {
                    continue;
                }
                let idx = if self.device == Device::Phone { i } else { 0 };
                out.push((b.clone(), rules::clean_trigger(raw, idx, now, &zone)));
            }
        }
        out
    }

    fn polled(&self) -> Vec<&'static str> {
        ["schedule", "email", "price", "file"].into_iter().filter(|t| poll_ms(self.device, t).is_some()).collect()
    }

    /// One event through de-duplication, the rate limit and the cloud claim, then the mission starts.
    async fn deliver(&self, crew: &Crew, watch: &dyn Watch, b: &Value, t: &Value, ev: &Value, now: i64) -> Option<Job> {
        let bot_id = text::field(b, "id");
        let trig_id = text::field(t, "id");
        let k = key_of(&bot_id, &trig_id);
        let key = rules::event_key(&bot_id, &trig_id, ev);
        {
            let mut st = lock(&self.state);
            let (fresh, d) = rules::dedupe(st.get("dedupe").unwrap_or(&Value::Null), &key, now);
            st["dedupe"] = d;
            if !fresh {
                return None;
            }
            let per_hour = t
                .get("config")
                .and_then(|c| c.get("perHour"))
                .and_then(Value::as_f64)
                .filter(|x| *x != 0.0)
                .unwrap_or(12.0);
            let per_hour = if self.device == Device::Phone { per_hour.trunc() } else { per_hour };
            let (ok, r) = rules::rate_allow(st.get("rate").unwrap_or(&Value::Null), &k, per_hour, now);
            st["rate"] = r;
            if !ok {
                lock(&self.errors).insert(k, "Skipped an event: it fired too often (its hourly limit).".into());
                return None;
            }
        }
        // both devices may see the same email or price move: only one starts the mission
        let mine = watch.claim(format!("trig:{}", rules::claim_key(&bot_id, &trig_id, ev))).await;
        if mine == Some(false) {
            return None;
        }
        let mut event = ev.as_object().cloned().unwrap_or_default();
        event.insert("trigger".into(), json!(trig_id));
        let m = crew.fire_trigger(&bot_id, &Value::Object(event));
        if m.is_some() && self.device == Device::Phone {
            // saved straight away: if Android ends the wake before the pass is over, the next wake mustn't start it again
            self.save();
        }
        m
    }

    async fn check(&self, watch: &dyn Watch, t: &Value, k: &str, now: i64) -> Result<Vec<Value>, String> {
        let ck = config_key(self.device, t);
        let st_now: Value = {
            let mut st = lock(&self.state);
            if !st["trig"].is_object() {
                st["trig"] = json!({});
            }
            let fresh = st["trig"].get(k).is_none_or(|s| text::field(s, "ck") != ck);
            if fresh {
                st["trig"][k] = json!({ "ck": ck, "st": null });
            }
            st["trig"][k]["st"].clone()
        };
        let c = t.get("config").cloned().unwrap_or_else(|| json!({}));
        let (events, next) = match text::field(t, "type").as_str() {
            "schedule" => {
                let Some(s) = c.get("schedule").filter(|s| s.is_object()) else { return Ok(Vec::new()) };
                let (fire, next) = rules::schedule_due(&st_now, Some(s), now, &self.clock.zone());
                let events = fire
                    .map(|at| {
                        vec![json!({
                            "type": "schedule", "key": format!("slot:{at}"),
                            "title": format!("Scheduled run ({})", rules::summary(t)),
                            "data": { "due": iso(self.device, at) },
                        })]
                    })
                    .unwrap_or_default();
                (events, next)
            }
            "email" => {
                let folder = text::field(&c, "folder");
                let list = watch.mail_list(if folder.is_empty() { "INBOX".into() } else { folder }).await?;
                rules::email_events(&st_now, &list, &c)
            }
            "price" => {
                let sym = text::field(&c, "symbol");
                if sym.is_empty() {
                    return Ok(Vec::new());
                }
                let out = watch.quote(sym, text::field(&c, "account")).await?;
                let lower = out.to_lowercase();
                if lower.starts_with("error") || (self.device == Device::Phone && lower.starts_with("not done")) {
                    return Err(take(&out, 160).to_owned());
                }
                let Some(price) = last_price(&out) else { return Ok(Vec::new()) };
                rules::price_events(&st_now, &json!(price), now, &c)
            }
            "file" => {
                let listing = watch.list_files(text::field(&c, "source"), text::field(&c, "folder")).await?;
                rules::file_events(&st_now, &listing, now, &c)
            }
            _ => return Ok(Vec::new()),
        };
        {
            let mut st = lock(&self.state);
            if st["trig"][k].is_object() {
                st["trig"][k]["st"] = next;
            }
        }
        lock(&self.errors).remove(k);
        Ok(events)
    }

    /// One pass over the polled triggers (schedules, email, prices, files): each looks if its own interval has passed.
    /// Returns the missions it started.
    pub async fn tick(&self, crew: &Crew, watch: &dyn Watch) -> Vec<Job> {
        let Ok(_g) = self.busy.try_lock() else { return Vec::new() };
        let mut started = Vec::new();
        let now = self.clock.now();
        let mut live = HashSet::new();
        let polled = self.polled();
        // no answer isn't "no triggers": the watchers keep what they've seen, and look again next time
        let Some(bots) = crew.bots_now() else { return started };
        for (b, t) in self.watched(&bots, Some(&polled)) {
            let k = key_of(&text::field(&b, "id"), &text::field(&t, "id"));
            live.insert(k.clone());
            let every = poll_ms(self.device, &text::field(&t, "type")).unwrap_or(0);
            {
                let mut lp = lock(&self.last_poll);
                if every > 0 && lp.get(&k).is_some_and(|l| *l > 0 && now - l < every) {
                    continue;
                }
                lp.insert(k.clone(), now);
            }
            let events = match self.check(watch, &t, &k, now).await {
                Ok(e) => e,
                Err(e) => {
                    lock(&self.errors).insert(k, take(&e, 200).to_owned());
                    continue;
                }
            };
            for ev in &events {
                if let Some(m) = self.deliver(crew, watch, &b, &t, ev, now).await {
                    started.push(m);
                }
            }
        }
        {
            // forget watchers whose trigger is gone or off (switching it back on starts from a fresh look)
            let mut st = lock(&self.state);
            if let Some(trig) = st.get_mut("trig").and_then(Value::as_object_mut) {
                trig.retain(|k, _| live.contains(k));
            }
        }
        self.save();
        started
    }

    /// When the phone should next wake for triggers: the next schedule slot, or a few minutes when email or prices are
    /// watched. `None`: never (nothing to watch).
    pub fn next_wake(&self, bots: &[Value]) -> Option<i64> {
        let now = self.clock.now();
        let polled = self.polled();
        self.watched(bots, Some(&polled))
            .iter()
            .map(|(b, t)| {
                if text::field(t, "type") == "schedule" {
                    self.next_at(&text::field(b, "id"), &text::field(t, "id"))
                        .filter(|x| *x > 0)
                        .unwrap_or(now + 60_000)
                } else {
                    now + WAKE_FLOOR_MS
                }
            })
            .min()
    }

    /// When the next look is due on a device that drives itself (the PC): the earliest of each trigger's own
    /// deadline. `None`: nothing to watch.
    pub fn next_due(&self, bots: &[Value]) -> Option<i64> {
        let now = self.clock.now();
        let polled = self.polled();
        let lp = lock(&self.last_poll);
        self.watched(bots, Some(&polled))
            .iter()
            .filter_map(|(b, t)| {
                let k = key_of(&text::field(b, "id"), &text::field(t, "id"));
                let ty = text::field(t, "type");
                match lp.get(&k) {
                    None => Some(now),
                    Some(_) if ty == "schedule" => {
                        // looked at and still no slot (no schedule set): nothing to wait for until it's edited
                        self.next_at(&text::field(b, "id"), &text::field(t, "id"))
                    }
                    Some(last) => Some(last + poll_ms(self.device, &ty).unwrap_or(60_000)),
                }
            })
            .min()
    }

    /// Runs the watcher until `nudge` closes: a look whenever a trigger's deadline comes, or the app says something
    /// changed. Sleeps (no wake-ups at all) while nothing is watched.
    pub async fn run(self: Arc<Self>, crew: Crew, watch: Arc<dyn Watch>, mut nudge: tokio::sync::mpsc::Receiver<()>) {
        loop {
            self.tick(&crew, watch.as_ref()).await;
            let next = match crew.bots_now() {
                Some(bots) => self.next_due(&bots),
                None => Some(self.clock.now() + 60_000),
            };
            let now = self.clock.now();
            match next {
                Some(at) => {
                    // coalesce: a deadline a few ms away waits for the second, like every timer that needn't be exact
                    let ms = u64::try_from((at - now).clamp(1000, 24 * 3_600_000)).unwrap_or(1000);
                    tokio::select! {
                        () = tokio::time::sleep(std::time::Duration::from_millis(ms)) => {}
                        n = nudge.recv() => if n.is_none() { return },
                    }
                }
                None => {
                    if nudge.recv().await.is_none() {
                        return;
                    }
                }
            }
        }
    }

    /// When a schedule trigger fires next (for the bot's page).
    pub fn next_at(&self, bot_id: &str, trig_id: &str) -> Option<i64> {
        let st = lock(&self.state);
        st.get("trig")
            .and_then(|t| t.get(key_of(bot_id, trig_id)))
            .and_then(|s| s.get("st"))
            .and_then(|s| s.get("nextAt"))
            .and_then(Value::as_i64)
    }

    /// The latest problem watching a trigger ("Couldn't read your email: …").
    pub fn problem(&self, bot_id: &str, trig_id: &str) -> Option<String> {
        lock(&self.errors).get(&key_of(bot_id, trig_id)).cloned()
    }

    /// Phone: a notification came (from the notification listener).
    pub async fn notification(&self, crew: &Crew, watch: &dyn Watch, n: &Value) -> Vec<Job> {
        if text::field(n, "pkg") == self.app_package {
            return Vec::new();
        }
        let now = self.clock.now();
        let mut out = Vec::new();
        for (b, t) in self.watched(&crew.bots(), Some(&["notification"])) {
            let cfg = t.get("config").cloned().unwrap_or_else(|| json!({}));
            if rules::notification_matches(&cfg, n)
                && let Some(m) = self.deliver(crew, watch, &b, &t, &rules::notification_event(n, now), now).await
            {
                out.push(m);
            }
        }
        if !out.is_empty() || self.device == Device::Phone {
            self.save();
        }
        out
    }

    /// Phone: an app came to the front (from the accessibility service).
    pub async fn app_opened(&self, crew: &Crew, watch: &dyn Watch, o: &Value) -> Vec<Job> {
        if text::field(o, "pkg") == self.app_package {
            return Vec::new();
        }
        let now = self.clock.now();
        let mut out = Vec::new();
        for (b, t) in self.watched(&crew.bots(), Some(&["app"])) {
            let cfg = t.get("config").cloned().unwrap_or_else(|| json!({}));
            if rules::app_matches(&cfg, o)
                && let Some(m) = self.deliver(crew, watch, &b, &t, &rules::app_event(o, now), now).await
            {
                out.push(m);
            }
        }
        self.save();
        out
    }

    /// True when some bot has a trigger of this type on (the phone's services only pass events on then).
    pub fn wants(&self, bots: &[Value], ty: &str) -> bool {
        !self.watched(bots, Some(&[ty])).is_empty()
    }

    /// An event that came from elsewhere (the other device, a group chat): the same de-duplication and limits.
    pub async fn external(&self, crew: &Crew, watch: &dyn Watch, bot_id: &str, ty: &str, ev: &Value) -> Option<Job> {
        let bots = crew.bots();
        let b = bots.iter().find(|b| text::field(b, "id") == bot_id)?;
        if text::field(b, "state") == "paused" {
            return None;
        }
        let Some(Value::Array(ts)) = b.get("triggers") else { return None };
        let raw = ts.iter().find(|x| x.get("enabled") != Some(&Value::Bool(false)) && text::field(x, "type") == ty)?;
        let t = rules::clean_trigger(raw, 0, self.clock.now(), &self.clock.zone());
        let m = self.deliver(crew, watch, b, &t, ev, self.clock.now()).await;
        self.save();
        m
    }

    /// The state as saved (tests and the bot's page).
    pub fn state(&self) -> Value {
        lock(&self.state).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_price_in_a_quote() {
        assert_eq!(last_price("BTCUSDT bid 1, ask 2, last 3.5, volume 9"), Some(3.5));
        assert_eq!(last_price("Last 120"), Some(120.0));
        assert_eq!(last_price("lastly nothing"), None);
        assert_eq!(last_price("last -3"), None);
        assert_eq!(last_price("Error: no such symbol"), None);
        assert_eq!(last_price("bid 1 last 2e3"), Some(2000.0));
    }

    #[test]
    fn slot_times_are_written_as_each_app_writes_them() {
        assert_eq!(iso(Device::Pc, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(Device::Phone, 0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(Device::Phone, 1_500), "1970-01-01T00:00:01.500Z");
    }

    #[test]
    fn a_changed_config_starts_a_fresh_watch_but_a_goal_does_not() {
        let a = json!({"type": "email", "config": {"from": "bank", "goal": "x", "perHour": 3}});
        let b = json!({"type": "email", "config": {"from": "bank", "goal": "y", "perHour": 9}});
        let c = json!({"type": "email", "config": {"from": "shop"}});
        assert_eq!(config_key(Device::Pc, &a), config_key(Device::Pc, &b));
        assert_ne!(config_key(Device::Pc, &a), config_key(Device::Pc, &c));
        assert_eq!(config_key(Device::Pc, &a), r#"["email",{"from":"bank"}]"#);
        assert_eq!(config_key(Device::Phone, &a), r#"email|{"from":"bank"}"#);
        assert_eq!(poll_ms(Device::Phone, "file"), None);
    }
}
