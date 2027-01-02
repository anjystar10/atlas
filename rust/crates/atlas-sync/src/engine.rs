//! # One sync, as the phone does it
//!
//! A line-by-line port of `Sync.runOnce` (Atlas 0.12's phone). The rules it applies are `atlas_rules::sync` (the same
//! cases the PC's `sync.js` and the phone's `SyncPlan.kt` pass, `tools/sync-fixtures.json`); this file is the order
//! they run in, the cloud calls, and the bookkeeping.
//!
//! One sync, in three steps:
//!
//! 1. **Note what changed here**, with the time it changed (in the cloud's time), before anything from the cloud is
//!    taken in: each record's fingerprint is compared with the one last sent (`stamp`).
//! 2. **Take in what the other device changed**, page by page from the last position, unless this device's own
//!    unsent edit of the same record is newer (`mine_wins`). Records of a kind this version doesn't know are
//!    *parked* (kept, and taken in once it does); so is a record a screen couldn't take in just now, or whose file can't be
//!    read: what comes after it, a reminder or a trading stop, never waits for it (V127-T4). A conversation with bots that
//!    was written in on both devices is put together by the host, and that goes up (V127-T1, V127-T10).
//! 3. **Send what changed here**, each with the time of its edit, in sends the cloud accepts; a send the cloud
//!    refuses because it already holds a newer edit is dropped (that edit comes in next time).
//!
//! What is the phone's, not the engine's (the [`Host`]): reading every record that syncs from the screens' own stores
//! (tasks, memories, the Log, the chat, bots…), applying the ones that came in, and the deletions Atlas recorded
//! itself (`sync-gone.json`). When to sync is decided in Kotlin too (JobScheduler, the network coming back, the app on
//! screen).
//!
//! The engine's own memory is `sync-state.json`, in exactly the format `Sync.kt` writes (version 3), so the Kotlin path
//! and this one can take over from each other at any sync: the switch back is never a data repair.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use atlas_core::Secret;
use atlas_rules::sync as rules;
use serde_json::{Map, Value, json};

use crate::cloud::{Cloud, CloudError};
use crate::crypto::{LinkKey, owner};

/// Kinds every Atlas of this version knows ("device" is each device saying it's there).
pub const BUILT_IN: [&str; 6] = ["task", "memory", "log", "profile", "chat", "device"];
/// How many records go in one pull.
const PAGE: usize = 500;
/// The most parked records kept (the oldest go).
const PARKED_MAX: usize = 3000;
/// What a too-long chat message is cut to, in UTF-16 units (as the phone's `take` and the PC's `slice`).
const CHAT_CUT: usize = 600_000;

/// One record that syncs: its kind, its id, and its JSON (an object).
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// "task", "memory", "log", "profile", "chat", "device", or a kind a screen registered ("job", "keys"…).
    pub kind: String,
    /// The record's id within its kind.
    pub id: String,
    /// The record itself.
    pub json: Value,
}

/// Everything that syncs right now, and the kinds that couldn't be read just now (left exactly as they are).
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// Every record in the synced window.
    pub records: Vec<Record>,
    /// Kinds that couldn't be read just now.
    pub skip: Vec<String>,
}

/// A record from the other device, to apply here: `None` deletes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Its kind.
    pub kind: String,
    /// Its id.
    pub id: String,
    /// The record, or `None` for a deletion.
    pub json: Option<Value>,
}

/// What happened when the changes were applied.
#[derive(Clone, Debug, Default)]
pub struct Applied {
    /// `kind:id` of records a screen couldn't take in just now (parked and tried again next time).
    pub failed: Vec<String>,
    /// `kind:id` of records where a screen kept its own, newer copy (it goes back up, so both devices end with it).
    pub kept_mine: Vec<String>,
}

/// The phone's side of a sync. Kotlin implements it (through the FFI); tests implement it in memory.
pub trait Host {
    /// Every record that syncs, read now (the device's presence record is added by the engine).
    fn records(&self) -> Result<Snapshot, String>;
    /// Applies records from the other device. An `Err` stops the sync (nothing is lost: the records are pulled again).
    fn apply(&self, changes: Vec<Change>) -> Result<Applied, String>;
    /// Deletions Atlas recorded itself: `kind:id` → when, by this device's clock.
    fn gone(&self) -> HashMap<String, i64>;
    /// Forgets recorded deletions that the cloud now has.
    fn drop_gone(&self, keys: Vec<String>);
    /// `kind:id` of every chat message and Log entry here, the ones too old for the synced part included: they aren't in
    /// [`Host::records`], but they aren't lost either. Asked at most once per sync.
    fn older(&self) -> Result<HashSet<String>, String>;
    /// Sync's place as last saved (`sync-state.json`'s text), or an empty string when there is none or it was reset. With
    /// no place, nothing missing here reads as deleted. Also empty when the records here now aren't the ones it was saved for
    /// (`rules::same_records`: an older database, a backup): the host marks both, since only it knows where they come from.
    fn place(&self) -> String;
    /// Saves sync's place, which says which records this device has. **First** everything [`Host::records`] gave and
    /// [`Host::apply`] took in must be on the disk, everywhere this device could start from next time (the phone's store
    /// *and* the file its old code reads): a record the place knows but the device lost reads as "the user deleted it",
    /// and is deleted on every device (R19-R1, SY-R1). An `Err` stops the sync, with nothing saved and nothing more
    /// sent: when the records can't be saved, or when something was lost here since the sync began. There is no default:
    /// a host that forgot this would lose data silently.
    fn save_place(&self, text: &str) -> Result<(), String>;
    /// This device's clock, in milliseconds since 1970 (the phone's `System.currentTimeMillis`).
    fn wall_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    }
}

/// What one sync needs to know that isn't a record.
pub struct RunConfig {
    /// The link code (normalized).
    pub code: Secret<String>,
    /// This device's id.
    pub me: String,
    /// This device's presence: `platform`, `name`, `app` (the engine adds `proto` and `said`).
    pub presence: Map<String, Value>,
    /// Kinds this Atlas can take in beyond [`BUILT_IN`] (the ones screens registered).
    pub registered: Vec<String>,
    /// Registered kinds whose absence here means they were deleted.
    pub implicit: Vec<String>,
    /// The phone's boot time by its wall clock (`currentTimeMillis - elapsedRealtime`): when it moves by more than 5 s,
    /// the clock was changed and the cloud's clock is asked afresh.
    pub boot_base_ms: i64,
}

/// How a sync went, for the phone's status and what it does next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// The one line the phone shows ("Synced (3 in, 1 out)", "Couldn't sync: offline", …).
    pub text: String,
    /// Records taken in.
    pub got: usize,
    /// Records sent.
    pub put: usize,
    /// The cloud refused an edit because it had a newer one: sync again soon to take it in.
    pub again: bool,
    /// Edits here the cloud doesn't have yet.
    pub pending: usize,
    /// Records too big for the cloud.
    pub too_big: usize,
    /// Records parked (a kind this version doesn't know yet, one that couldn't be taken in, or whose file can't be read).
    pub parked: usize,
    /// Every device as it last said (`id` → presence), this one included.
    pub devices: Map<String, Value>,
    /// The cloud's clock minus this device's.
    pub skew: i64,
    /// When this sync finished (0 when it failed).
    pub last_at: i64,
    /// The sync stopped because no connection could be made. The request it stopped at was never sent, and everything
    /// before it is in the state file, so another client can carry on from there without doing anything twice.
    pub could_not_connect: bool,
    /// What went wrong, in the phone's words (`SyncPlan.problem`), when it did.
    pub problem: Option<Problem>,
}

/// A sync problem in words (`SyncPlan.Problem`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// "offline", "paused", "refused", "outdated", "cloud", "other".
    pub kind: String,
    /// What the user reads.
    pub text: String,
    /// What the user can do, when there is something.
    pub fix: Option<String>,
}

impl From<rules::Problem> for Problem {
    fn from(p: rules::Problem) -> Self {
        Problem { kind: p.kind.to_owned(), text: p.text, fix: p.fix.map(str::to_owned) }
    }
}

/// Why a sync stopped before the end. Each becomes a [`Problem`] in the phone's words.
#[derive(Debug, thiserror::Error)]
enum Stop {
    #[error("cloud")]
    Cloud(CloudError),
    #[error("{0}")]
    Other(String),
}

impl From<CloudError> for Stop {
    fn from(e: CloudError) -> Self {
        Stop::Cloud(e)
    }
}

/// `kind:id`.
fn key(kind: &str, id: &str) -> String {
    format!("{kind}:{id}")
}

/// `optLong`: a number, or a numeric string, else `d`.
#[allow(clippy::cast_possible_truncation)] // a JSON double holding a time or a rev: truncation is optLong's
fn long_or(v: Option<&Value>, d: i64) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(d),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok().map_or(d, |f| f as i64),
        _ => d,
    }
}

fn long(v: Option<&Value>) -> i64 {
    long_or(v, 0)
}

fn bool_of(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

fn str_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn obj(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}

/// A record's fingerprint, the same whatever order its fields are in (SHA-1 of the canonical JSON).
pub fn fp(v: &Value) -> String {
    rules::fingerprint(&rules::canonical(v))
}

#[allow(clippy::cast_precision_loss)] // times in ms fit in f64's 53 bits until the year 287,000
fn f(x: i64) -> f64 {
    x as f64
}

/// `s` cut to at most `units` UTF-16 code units, never inside a character.
fn take_utf16(s: &str, units: usize) -> &str {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        n += c.len_utf16();
        if n > units {
            return &s[..i];
        }
    }
    s
}

/// The engine's memory: `sync-state.json` (version 3, as `Sync.kt` writes it).
struct State {
    first: bool,
    /// Catching up from nothing, until one pull has reached the end: also when it stops between two pages.
    fresh: bool,
    cursor: i64,
    recent: Vec<(i64, i64)>,
    seen: Map<String, Value>,
    parked: Map<String, Value>,
    sent: Map<String, Value>,
    dirty: Map<String, Value>,
    devices: Map<String, Value>,
    too_big: Map<String, Value>,
    device: String,
    skew: Option<i64>,
    base: Option<i64>,
    said: i64,
    last_at: i64,
    /// What the last sync was about to bring in (`kind:id` → fingerprint, null for a deletion) when it stopped before
    /// its place was saved. Those came from the cloud: they aren't edits made here.
    taking: Map<String, Value>,
}

impl State {
    fn read(text: &str) -> State {
        let st: Value = serde_json::from_str(text).unwrap_or(json!({}));
        let recent = st
            .get("recent")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|p| p.as_array().map(|p| (long(p.first()), long(p.get(1))))).collect())
            .unwrap_or_default();
        State {
            first: st.get("cursor").is_none(),
            fresh: st.get("cursor").is_none() || bool_of(st.get("fresh")),
            cursor: long(st.get("cursor")),
            recent,
            seen: obj(st.get("seen")),
            parked: obj(st.get("parked")),
            sent: obj(st.get("sent")),
            dirty: obj(st.get("dirty")),
            devices: obj(st.get("devices")),
            too_big: obj(st.get("tooBig")),
            device: str_of(st.get("device")),
            skew: st.get("skew").map(|v| long(Some(v))),
            base: st.get("base").map(|v| long(Some(v))),
            said: long(st.get("said")),
            last_at: long(st.get("lastAt")),
            taking: obj(st.get("taking")),
        }
    }

    /// `sync-state.json`'s text.
    fn text(&self, me: &str, skew: i64, base: i64, taking: Option<&Map<String, Value>>) -> String {
        let recent: Vec<Value> = self.recent.iter().map(|(t, r)| json!([t, r])).collect();
        let mut o = json!({
            "v": 3, "cursor": self.cursor, "recent": recent, "seen": self.seen, "parked": self.parked,
            "sent": self.sent, "dirty": self.dirty, "device": me, "skew": skew, "base": base, "said": self.said,
            "devices": self.devices, "tooBig": self.too_big, "fresh": self.fresh, "lastAt": self.last_at,
        });
        if let Some(t) = taking {
            o["taking"] = Value::Object(t.clone());
        }
        o.to_string()
    }
}

/// Writes `text` to `path` through a temporary file and a rename (`Sync.writeAtomic`), with an fsync before the
/// rename so a power cut can't leave an empty file behind the new name. The folder is synced before the rename too:
/// every file renamed into place earlier (the phone's old code saves its records that way) is on the disk under its
/// name before this one is.
pub fn write_atomic(path: &PathBuf, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    if let Some(dir) = path.parent() {
        atlas_core::disk::sync_folder(dir)?; // a file system that can't do it is no reason not to sync
    }
    std::fs::rename(&tmp, path)
}

/// One sync. Never panics on the cloud's or the host's data; a problem becomes [`Outcome::problem`].
pub fn run_once(cloud: &dyn Cloud, host: &dyn Host, cfg: &RunConfig) -> Outcome {
    let mut st = State::read(&host.place());
    let mut out = Outcome::default();
    match sync(cloud, host, cfg, &mut st, &mut out) {
        Ok(()) => out,
        Err(stop) => {
            out.could_not_connect = matches!(stop, Stop::Cloud(CloudError::CantConnect));
            let p: Problem = match &stop {
                Stop::Cloud(e) => rules::problem(e.status(), e.body()).into(),
                Stop::Other(why) => Problem { kind: "other".into(), text: format!("Couldn't sync: {why}"), fix: None },
            };
            tracing::warn!(target: "atlas::sync", problem = %p.kind, "sync failed");
            out.text = if p.kind == "offline" { "Couldn't sync: offline".to_owned() } else { p.text.clone() };
            out.problem = Some(p);
            out.last_at = 0;
            out
        }
    }
}

/// Saves sync's place, after the records it describes ([`Host::save_place`] sees to the order). The one way it's saved.
fn save_state(host: &dyn Host, cfg: &RunConfig, st: &State, skew: i64) -> Result<(), Stop> {
    host.save_place(&st.text(&cfg.me, skew, cfg.boot_base_ms, None)).map_err(Stop::Other)
}

/// Marks an edit as sent without an answer yet: the cloud may have it.
fn mark_up(d: Option<&mut Value>) {
    if let Some(d) = d.and_then(Value::as_object_mut)
        && !bool_of(d.get("del"))
    {
        d.insert("up".into(), json!(true));
    }
}

#[allow(clippy::cast_possible_truncation)] // times in ms, whole numbers held as f64 by the rules
#[allow(clippy::too_many_lines)] // one sync, in the order Sync.kt runs it: splitting it would hide that order
fn sync(cloud: &dyn Cloud, host: &dyn Host, cfg: &RunConfig, st: &mut State, out: &mut Outcome) -> Result<(), Stop> {
    let me = cfg.me.as_str();
    let key_ = LinkKey::new(&cfg.code);
    let owner_id = owner(&cfg.code);
    let known: HashSet<&str> = BUILT_IN.iter().copied().chain(cfg.registered.iter().map(String::as_str)).collect();

    // this device's data was started afresh since the last sync (its file couldn't be read and a new one was made):
    // what's missing here wasn't deleted, it was lost. Take everything back from the cloud.
    if rules::fresh_start(Some(&st.device), me) {
        tracing::warn!(target: "atlas::sync", "local data was re-created: restoring from the cloud");
        st.cursor = 0;
        st.sent = Map::new();
        st.dirty = Map::new();
        st.first = true;
        st.fresh = true;
        st.recent = Vec::new();
        st.seen = Map::new();
        st.parked = Map::new();
    }

    // how far this device's clock is from the cloud's: edit times are kept in cloud time. Learnt from each send, and
    // asked afresh when the clock was changed.
    let base = cfg.boot_base_ms;
    let mut skew = st.skew.unwrap_or(0);
    if st.skew.is_none() || (base - st.base.unwrap_or(base)).abs() > 5_000 {
        let t = cloud.rpc("sync_time", &json!({}), Duration::ZERO)?;
        let cloud_now: i64 =
            t.trim().parse().map_err(|_| Stop::Other("the cloud's clock answer wasn't a number".into()))?;
        skew = cloud_now - host.wall_ms();
    }
    out.skew = skew;

    // 1. note what changed here, with the time it changed, before anything from the cloud is taken in
    let now = host.wall_ms() + skew;
    if rules::presence_due(f(st.said), f(now)) {
        st.said = now;
    }
    let mut presence = cfg.presence.clone();
    presence.insert("proto".into(), json!(rules::PROTOCOL));
    presence.insert("said".into(), json!(st.said));
    let presence = Value::Object(presence);

    let snapshot = |host: &dyn Host| -> Result<(Vec<Record>, Vec<String>), Stop> {
        let mut s = host.records().map_err(Stop::Other)?;
        // a bots' conversation goes without its `links`, which are this device's own; an empty one would count as a
        // change, and send every conversation again as a new edit (SY-R5)
        for r in s.records.iter_mut().filter(|r| r.kind == "thread") {
            if let Some(o) = r.json.as_object_mut() {
                o.shift_remove("links");
            }
        }
        s.records.push(Record { kind: "device".into(), id: me.to_owned(), json: presence.clone() });
        Ok((s.records, s.skip))
    };
    let (recs, skip) = snapshot(host)?;
    let skip_set: HashSet<&str> = skip.iter().map(String::as_str).collect();
    let mut by_key: HashMap<String, &Record> = HashMap::new();
    for r in &recs {
        by_key.insert(key(&r.kind, &r.id), r); // a later duplicate wins, as associateBy
    }
    // a conversation noted by 0.12.5's PC is the same one, not an edit made now (SY-R8)
    for (k, r) in by_key.iter().filter(|(_, r)| r.kind == "thread") {
        if rules::noted_with_links(&str_of(st.sent.get(k)), &r.json) {
            st.sent.insert(k.clone(), json!(fp(&r.json)));
        }
    }
    // the last sync stopped between bringing these in and noting it
    for (k, came) in std::mem::take(&mut st.taking) {
        let here = by_key.get(&k).map(|r| fp(&r.json));
        match (came.as_str(), here) {
            (None, None) => {
                st.sent.shift_remove(&k);
                st.dirty.shift_remove(&k);
            }
            (Some(came), Some(here)) if came == here => {
                st.sent.insert(k.clone(), json!(here));
                st.dirty.shift_remove(&k);
            }
            _ => {}
        }
    }
    let gone = host.gone();
    // deletions were noted by this device's clock: in cloud time, like every other edit
    let gone_at: Vec<(String, f64)> = gone.iter().map(|(k, at)| (k.clone(), f(now.min(at + skew)))).collect();
    // a record's own time, by the cloud's clock when this device made the edit (SY-R3); never later than now
    let made_at = |j: &Value| -> f64 {
        let t = rules::own_time(j);
        if t <= 0.0 {
            return t;
        }
        let mine = j.get("deviceId").and_then(Value::as_str) == Some(me);
        f(now).min(if mine { t + f(skew) } else { t })
    };
    let local: Vec<(String, rules::Local)> =
        by_key.iter().map(|(k, r)| (k.clone(), rules::Local { fp: fp(&r.json), own_time: made_at(&r.json) })).collect();
    let kind_of = |k: &str| k.split(':').next().unwrap_or_default().to_owned();
    // kinds whose absence here means deleted, and registered kinds that don't work that way
    let deletes = |kind: &str| rules::IMPLICIT_DELETES.contains(&kind) || cfg.implicit.iter().any(|k| k == kind);
    let no_deletes = |kind: &str| cfg.registered.iter().any(|k| k == kind) && !deletes(kind);
    // sent, but no answer came: the cloud may have it, so if it's gone from here since, that is a deletion
    let tried: Vec<String> = st.dirty.iter().filter(|(_, d)| bool_of(d.get("up"))).map(|(k, _)| k.clone()).collect();
    for k in &tried {
        let kind = kind_of(k);
        if !by_key.contains_key(k) && !st.sent.contains_key(k) && !skip_set.contains(kind.as_str()) && deletes(&kind) {
            st.sent.insert(k.clone(), json!("?"));
        }
    }
    rules::stamp(&mut st.sent, &mut st.dirty, &local, &gone_at, f(now), st.first, &skip, &cfg.implicit);
    // a kind that couldn't be read until now, with records put by for it: what is here isn't an edit made now, and goes by
    // its own time
    for k in st.parked.keys() {
        if let Some(r) = by_key.get(k)
            && !st.sent.contains_key(k)
            && let Some(d) = st.dirty.get_mut(k).and_then(Value::as_object_mut)
            && !bool_of(d.get("del"))
        {
            d.insert("at".into(), json!(made_at(&r.json).max(1.0) as i64));
        }
    }
    for k in &tried {
        mark_up(st.dirty.get_mut(k));
    }
    let wiped: HashMap<&str, f64> = gone_at.iter().map(|(k, at)| (k.as_str(), *at)).collect();
    st.devices.insert(me.to_owned(), presence.clone());
    if !st.first {
        save_state(host, cfg, st, skew)?; // an edit made offline keeps the time it was noticed
    }

    // 2. take in what the other device changed, unless this device's own unsent edit is newer
    let mut got = 0usize;
    // conversations put together with the other device's: what goes up instead of what was here when this sync began
    let mut together: HashMap<String, Value> = HashMap::new();
    let older: std::cell::OnceCell<HashSet<String>> = std::cell::OnceCell::new();
    let is_older = |k: &str| -> Result<bool, Stop> {
        if older.get().is_none() {
            let _ = older.set(host.older().map_err(Stop::Other)?);
        }
        Ok(older.get().is_some_and(|o| o.contains(k)))
    };
    // Whether a record this device sent itself has to be taken in like anyone's (R27-R7). One that isn't here, with no
    // deletion waiting, was lost here, not deleted: noted as sent, the next sync would delete it everywhere. While
    // catching up from nothing, one that is here is compared by time too: a restored backup must not replace a newer copy.
    let takes_back = |st: &State, k: &str, del: bool, updated: i64, replay: bool| -> Result<bool, Stop> {
        let kind = kind_of(k);
        if no_deletes(&kind) {
            return Ok(false);
        }
        let windowed = rules::WINDOWED.contains(&kind.as_str());
        if let Some(d) = st.dirty.get(k) {
            // (a chat message or Log entry here is whole; the cloud's may be cut short)
            return Ok((st.fresh || replay)
                && !bool_of(d.get("del"))
                && !st.sent.contains_key(k)
                && !windowed
                && updated > long(d.get("at")));
        }
        if del || by_key.contains_key(k) {
            return Ok(false);
        }
        Ok(!windowed || !is_older(k)?)
    };
    let open = |r: &Value| -> Option<Value> {
        key_.decrypt(&str_of(r.get("payload")))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .filter(Value::is_object)
    };
    let skew_now = skew;
    let mut take_in = |rows: Vec<Value>,
                       replay: bool,
                       st: &mut State,
                       together: &mut HashMap<String, Value>|
     -> Result<(), Stop> {
        let mut changes: Vec<Change> = Vec::new();
        let mut row_of: HashMap<String, Value> = HashMap::new();
        let mut joined: HashSet<String> = HashSet::new();
        // said before they come in: if this device stops before its place is saved, the next sync knows they came from
        // the cloud, and doesn't send them back as edits made here (SY-R1)
        let mut taking: Map<String, Value> = Map::new();
        for r in &rows {
            let (kind, k) = (str_of(r.get("kind")), key(&str_of(r.get("kind")), &str_of(r.get("id"))));
            let seen = !replay && rules::already_taken(f(long_or(st.seen.get(&k), -1)), f(long(r.get("rev"))));
            let ours = str_of(r.get("device")) == me && !st.fresh && by_key.contains_key(&k);
            if !known.contains(kind.as_str()) || skip_set.contains(kind.as_str()) || kind == "device" || seen || ours {
                continue;
            }
            if bool_of(r.get("deleted")) {
                taking.insert(k, Value::Null);
            } else if let Some(v) = open(r) {
                taking.insert(k, json!(fp(&v)));
            }
        }
        if !taking.is_empty() {
            let text = st.text(me, skew_now, cfg.boot_base_ms, Some(&taking));
            host.save_place(&text).map_err(Stop::Other)?;
        }
        for r in rows {
            let (Some(kind), Some(id)) = (r.get("kind").and_then(Value::as_str), r.get("id").and_then(Value::as_str))
            else {
                return Err(Stop::Other("the cloud sent a row without a kind or an id".into()));
            };
            let (kind, id) = (kind.to_owned(), id.to_owned());
            let k = key(&kind, &id);
            let rev = long(r.get("rev"));
            if !replay && rules::already_taken(f(long_or(st.seen.get(&k), -1)), f(rev)) {
                continue;
            }
            if !known.contains(kind.as_str()) || skip_set.contains(kind.as_str()) {
                if skip_set.contains(kind.as_str()) && str_of(r.get("device")) == me && !st.fresh {
                    st.seen.insert(k, json!(rev)); // our own, coming back: nothing new
                    continue;
                }
                // a kind this version doesn't know (made by a newer Atlas), or one whose file can't be read just now: kept,
                // and taken in once it can be
                let keep = st.parked.get(&k).is_none_or(|old| long(old.get("rev")) <= rev);
                if keep {
                    st.parked.insert(k.clone(), r.clone());
                }
                st.seen.insert(k, json!(rev));
                continue;
            }
            st.parked.shift_remove(&k); // dealt with now (or a newer copy came: the parked one is old news)
            let del = bool_of(r.get("deleted"));
            let from = str_of(r.get("device"));
            let plain: Option<Value> = if del {
                None
            } else {
                let opened = open(&r);
                if opened.is_none() {
                    tracing::warn!(target: "atlas::sync", "a record couldn't be read (another code?)");
                    st.seen.insert(k, json!(rev));
                    continue;
                }
                opened
            };
            st.seen.insert(k.clone(), json!(rev));
            if kind == "device" {
                if id != me {
                    match &plain {
                        None => {
                            st.devices.shift_remove(&id);
                        }
                        Some(p) => {
                            st.devices.insert(id.clone(), p.clone());
                        }
                    }
                }
                if let Some(p) = &plain {
                    st.sent.insert(k, json!(fp(p)));
                }
                continue;
            }
            let d0 = st.dirty.get(&k).cloned();
            // the cloud already holds exactly what's here (a re-link, or our own record coming back)
            if let (Some(p), Some(d)) = (&plain, &d0)
                && !bool_of(d.get("del"))
                && str_of(d.get("fp")) == fp(p)
            {
                st.sent.insert(k.clone(), json!(str_of(d.get("fp"))));
                st.dirty.shift_remove(&k);
                continue;
            }
            let updated = long(r.get("updated_ms"));
            // deleted here on purpose, and the cloud hasn't heard yet
            if !del
                && d0.is_none()
                && !by_key.contains_key(&k)
                && let Some(at) = wiped.get(k.as_str())
                && rules::mine_wins(*at, me, f(updated), &from)
            {
                st.dirty.insert(k, json!({"at": *at as i64, "del": true}));
                continue;
            }
            // a conversation written in on both devices: neither replaces the other
            let joins = kind == "thread" && !del && d0.as_ref().is_some_and(|d| !bool_of(d.get("del")));
            if !joins && from == me && !takes_back(st, &k, del, updated, replay)? {
                // our own, coming back
                if d0.is_none() {
                    match &plain {
                        None => {
                            st.sent.shift_remove(&k);
                        }
                        Some(p) => {
                            st.sent.insert(k.clone(), json!(fp(p)));
                        }
                    }
                }
                continue;
            }
            if !joins
                && let Some(d) = st.dirty.get(&k)
                && rules::mine_wins(f(long(d.get("at"))), me, f(updated), &from)
            {
                continue; // ours is newer: it goes up below
            }
            st.dirty.shift_remove(&k);
            match &plain {
                None => {
                    st.sent.shift_remove(&k);
                }
                Some(p) => {
                    st.sent.insert(k.clone(), json!(fp(p)));
                }
            }
            if joins {
                joined.insert(k.clone());
            }
            row_of.insert(k, r);
            changes.push(Change { kind, id, json: plain });
        }
        if !changes.is_empty() {
            let n = changes.len();
            let applied = host.apply(changes.clone()).map_err(Stop::Other)?;
            let failed: HashSet<&str> = applied.failed.iter().map(String::as_str).collect();
            let kept: HashSet<&str> = applied.kept_mine.iter().map(String::as_str).collect();
            // a screen kept its own copy (newer by its edit time): send ours back rather than drift apart
            for k in &kept {
                st.sent.shift_remove(*k);
                if let Some(r) = by_key.get(*k) {
                    st.dirty.insert((*k).to_owned(), json!({"at": now, "fp": fp(&r.json)}));
                }
            }
            // a record of a known kind that couldn't be taken in just now: kept and tried again next time, not lost
            for k in &failed {
                if let Some(mut row) = row_of.remove(*k) {
                    if let Some(o) = row.as_object_mut() {
                        o.insert("retry".into(), json!(true));
                    }
                    st.parked.insert((*k).to_owned(), row);
                }
                st.sent.shift_remove(*k);
            }
            got += n - failed.len().min(n);
            // this device may write a record its own way (field order, defaults): that is not an edit to send back
            let (mine, _) = snapshot(host)?;
            let mine: HashMap<String, Record> = mine.into_iter().map(|r| (key(&r.kind, &r.id), r)).collect();
            for c in &changes {
                let k = key(&c.kind, &c.id);
                let Some(rec) = &c.json else { continue };
                if !mine.contains_key(&k) {
                    st.sent.shift_remove(&k); // it didn't stay here: that is no deletion
                }
                if failed.contains(k.as_str()) || kept.contains(k.as_str()) {
                    continue;
                }
                if let Some(m) = mine.get(&k) {
                    // the other device has no name set and this one has: that's news for it (it goes up)
                    if c.kind == "profile" && m.json.get("name").is_some() && rec.get("name").is_none() {
                        continue;
                    }
                    let here = fp(&m.json);
                    if joined.contains(&k) && here != fp(rec) {
                        st.sent.shift_remove(&k);
                        st.dirty.insert(k.clone(), json!({"at": now, "fp": here}));
                        together.insert(k, m.json.clone());
                        continue;
                    }
                    st.sent.insert(k, json!(here));
                }
            }
        }
        Ok(())
    };

    // parked records this Atlas can take in now (it learnt the kind, or a merge that failed may work now)
    let ready: Vec<String> = st
        .parked
        .keys()
        .filter(|k| {
            let kind = k.split(':').next().unwrap_or_default();
            known.contains(kind) && !skip_set.contains(kind)
        })
        .cloned()
        .collect();
    if !ready.is_empty() {
        let mut rows: Vec<Value> = ready.iter().filter_map(|k| st.parked.get(k).cloned()).collect();
        rows.sort_by_key(|r| long(r.get("rev")));
        take_in(rows, true, st, &mut together)?;
    }
    let mut pos = st.cursor;
    let mut top = st.cursor;
    loop {
        let text =
            cloud.rpc("sync_pull", &json!({"p_owner": owner_id, "p_since": pos, "p_limit": PAGE}), Duration::ZERO)?;
        let page: Vec<Value> = match serde_json::from_str::<Value>(&text) {
            Ok(Value::Array(a)) => a,
            _ => return Err(Stop::Other("the cloud's answer wasn't a list".into())),
        };
        if page.is_empty() {
            break;
        }
        let n = page.len();
        let page_top = page.iter().map(|r| long(r.get("rev"))).max().unwrap_or(pos);
        take_in(page, false, st, &mut together)?;
        pos = page_top;
        top = top.max(pos);
        save_state(host, cfg, st, skew)?;
        if n < PAGE {
            break;
        }
    }
    // where to pull from next time: a little behind the newest position, in case two sends were numbered out of order
    let wall = host.wall_ms();
    let mut recent: Vec<(f64, f64)> = st.recent.iter().map(|(t, r)| (f(*t), f(*r))).collect();
    recent.push((f(wall), f(top)));
    let (c, rest) = rules::advance(f(st.cursor), &recent, f(wall));
    #[allow(clippy::cast_possible_truncation)] // these were i64 before the rule took them as f64
    {
        st.cursor = c as i64;
        st.recent = rest.into_iter().map(|(t, r)| (t as i64, r as i64)).collect();
    }
    st.fresh = false;
    let cursor = st.cursor;
    st.seen.retain(|_, v| long(Some(v)) > cursor);
    // never keep more than a few thousand parked records (the oldest go)
    if st.parked.len() > PARKED_MAX {
        let mut by_rev: Vec<(i64, String)> = st.parked.iter().map(|(k, v)| (long(v.get("rev")), k.clone())).collect();
        by_rev.sort();
        let extra = st.parked.len() - PARKED_MAX;
        for (_, k) in by_rev.into_iter().take(extra) {
            st.parked.shift_remove(&k);
        }
    }

    // 3. send what changed here, each with the time of its edit, in sends the cloud accepts
    let mut items: Vec<(String, Value)> = Vec::new();
    let keys: Vec<String> = st.dirty.keys().cloned().collect();
    for k in keys {
        let Some(d) = st.dirty.get(&k).cloned() else { continue };
        let (kind, id) = k.split_once(':').unwrap_or((k.as_str(), ""));
        let (kind, id) = (kind.to_owned(), id.to_owned());
        if bool_of(d.get("del")) {
            items.push((
                k.clone(),
                json!({"kind": kind, "id": id, "updated_ms": long(d.get("at")), "deleted": true, "payload": "", "device": me}),
            ));
            continue;
        }
        let Some(json) = together.get(&k).or_else(|| by_key.get(&k).map(|r| &r.json)) else { continue };
        let mut payload = key_.encrypt(&json.to_string()).map_err(|e| Stop::Other(e.to_string()))?;
        if payload.len() > rules::MAX_RECORD && kind == "chat" {
            // a huge message: the other device gets it cut short (the whole of it stays here)
            let mut cut = json.clone();
            if let Some(o) = cut.as_object_mut() {
                let text = str_of(o.get("text"));
                o.insert(
                    "text".into(),
                    json!(format!("{}\n\n… (cut short: too long to sync)", take_utf16(&text, CHAT_CUT))),
                );
            }
            payload = key_.encrypt(&cut.to_string()).map_err(|e| Stop::Other(e.to_string()))?;
        }
        if payload.len() > rules::MAX_RECORD {
            // too big for the cloud: not sent (and not tried again until it changes); the phone says so
            tracing::warn!(target: "atlas::sync", kind = %kind, "a record is too big to sync");
            let fpv = json!(str_of(d.get("fp")));
            st.too_big.insert(k.clone(), fpv.clone());
            st.sent.insert(k.clone(), fpv);
            st.dirty.shift_remove(&k);
            continue;
        }
        st.too_big.shift_remove(&k);
        items.push((
            k.clone(),
            json!({"kind": kind, "id": id, "updated_ms": long(d.get("at")), "payload": payload, "device": me}),
        ));
    }
    let mut put = 0usize;
    let mut again = false;
    let sizes: Vec<usize> = items.iter().map(|(_, it)| str_of(it.get("payload")).len() + 200).collect();
    for batch in rules::batches(&sizes) {
        let arr: Vec<Value> = batch.iter().map(|&i| items[i].1.clone()).collect();
        let n = arr.len();
        for &i in &batch {
            mark_up(st.dirty.get_mut(&items[i].0));
        }
        save_state(host, cfg, st, skew)?;
        let text = cloud.rpc("sync_push2", &json!({"p_owner": owner_id, "p_items": arr}), Duration::ZERO)?;
        let res: Value =
            serde_json::from_str(&text).map_err(|_| Stop::Other("the cloud's answer to a send wasn't JSON".into()))?;
        let cloud_now = long(res.get("now"));
        if cloud_now > 0 {
            skew = cloud_now - host.wall_ms();
            out.skew = skew;
        }
        let rejected: HashSet<String> = res
            .get("rejected")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|r| key(&str_of(r.get("kind")), &str_of(r.get("id")))).collect())
            .unwrap_or_default();
        for &i in &batch {
            let k = &items[i].0;
            let Some(d) = st.dirty.get(k).cloned() else { continue };
            // the cloud already had a newer edit (made on the other device a moment ago): theirs comes in next
            if rejected.contains(k) {
                st.dirty.shift_remove(k);
                again = true;
                continue;
            }
            if bool_of(d.get("del")) {
                st.sent.shift_remove(k);
            } else {
                st.sent.insert(k.clone(), json!(str_of(d.get("fp"))));
            }
            st.dirty.shift_remove(k);
        }
        put += n;
        save_state(host, cfg, st, skew)?;
    }
    st.too_big.retain(|k, _| by_key.contains_key(k));
    st.last_at = host.wall_ms();
    save_state(host, cfg, st, skew)?;
    let done: Vec<String> = gone
        .keys()
        .filter(|k| !st.dirty.contains_key(*k) && !skip_set.contains(k.split(':').next().unwrap_or_default()))
        .cloned()
        .collect();
    host.drop_gone(done);

    out.got = got;
    out.put = put;
    out.again = again;
    out.pending = st.dirty.len();
    out.too_big = st.too_big.len();
    out.parked = st.parked.len();
    out.devices.clone_from(&st.devices);
    out.last_at = st.last_at;
    out.text = if got + put > 0 { format!("Synced ({got} in, {put} out)") } else { "Synced".to_owned() };
    Ok(())
}

/// Who holds a job now (`Sync.claim`): one device at a time, atomic in the cloud.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    /// The holder's device id; `None`: nobody.
    pub holder: Option<String>,
    /// Whether it's this device.
    pub mine: bool,
    /// Until when (cloud time).
    pub until_ms: i64,
}

/// Asks the cloud to hold `id` for this device for `lease_ms` (at most an hour; 0 lets it go).
pub fn claim(cloud: &dyn Cloud, code: &Secret<String>, me: &str, id: &str, lease_ms: i64) -> Result<Claim, CloudError> {
    let text = cloud.rpc(
        "sync_claim",
        &json!({"p_owner": owner(code), "p_id": id, "p_device": me, "p_lease_ms": lease_ms}),
        Duration::ZERO,
    )?;
    let r: Value = serde_json::from_str(&text).map_err(|_| CloudError::Status { status: 200, body: String::new() })?;
    let holder = r.get("holder").and_then(Value::as_str).filter(|h| !h.is_empty()).map(str::to_owned);
    Ok(Claim { holder, mine: bool_of(r.get("mine")), until_ms: long(r.get("until_ms")) })
}
