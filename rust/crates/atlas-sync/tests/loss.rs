//! A device that lost something (its data, sync's place, both, or got an old backup back): what the cloud has comes back,
//! nothing is deleted that nobody deleted, and what he deleted stays deleted (R27-R7, SY-R1, SY-R2). The same cases as the
//! PC's `desktop/test/synclost.test.mjs` and the phone's `SyncLostTest`, and the reviewer's random mixes, on the Rust engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use atlas_core::Secret;
use atlas_sync::LinkKey;
use atlas_sync::cloud::{Cloud, CloudError, Pretend};
use atlas_sync::engine::{self, Applied, Change, Host, Outcome, Record, RunConfig, Snapshot};
use serde_json::{Map, Value, json};

const CODE: &str = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23";
/// How many of the newest chat messages are in the synced part.
const WINDOW: usize = 120;

fn now() -> i64 {
    i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap()
}

/// The next thing happens later: edit times are whole milliseconds.
fn tick() {
    std::thread::sleep(Duration::from_millis(2));
}

/// What a cut connection does to a call.
#[derive(Clone, Copy, PartialEq)]
enum Cut {
    /// It never arrives.
    Before,
    /// It arrives, and the answer is lost.
    After,
}

/// The pretend cloud behind a connection that can break: the `n`th call of a function fails.
struct Line {
    cloud: Pretend,
    cut: Mutex<Option<(&'static str, usize, Cut)>>,
}

impl Line {
    fn new() -> Line {
        Line { cloud: Pretend::new(), cut: Mutex::new(None) }
    }
    fn cut(&self, function: &'static str, nth: usize, how: Cut) {
        *self.cut.lock().unwrap() = Some((function, nth, how));
    }
    fn row(&self, k: &str) -> Option<Value> {
        self.cloud.with(|c| c.rows.values().find(|r| key_of(r) == k).cloned())
    }
    /// "deleted", the record's text, or nothing.
    fn has(&self, k: &str) -> Option<String> {
        let r = self.row(k)?;
        if r["deleted"] == json!(true) {
            return Some("deleted".into());
        }
        let plain = LinkKey::new(&Secret::from(CODE)).decrypt(r["payload"].as_str().unwrap()).unwrap();
        Some(serde_json::from_str::<Value>(&plain).unwrap()["text"].as_str().unwrap_or_default().to_owned())
    }
    fn deleted(&self) -> BTreeSet<String> {
        self.cloud.with(|c| c.rows.values().filter(|r| r["deleted"] == json!(true)).map(key_of).collect())
    }
}

fn key_of(r: &Value) -> String {
    format!("{}:{}", r["kind"].as_str().unwrap(), r["id"].as_str().unwrap())
}

impl Cloud for Line {
    fn rpc(&self, function: &str, body: &Value, wait: Duration) -> Result<String, CloudError> {
        let mut how = None;
        {
            let mut cut = self.cut.lock().unwrap();
            if let Some((f, n, h)) = cut.as_mut()
                && *f == function
            {
                *n -= 1;
                if *n == 0 {
                    how = Some(*h);
                    *cut = None;
                }
            }
        }
        if how == Some(Cut::Before) {
            return Err(CloudError::Unreachable);
        }
        let r = self.cloud.rpc(function, body, wait);
        if how == Some(Cut::After) { Err(CloudError::Unreachable) } else { r }
    }
}

type Recs = BTreeMap<String, Value>;

/// A device whose records and place are kept as the phone keeps them: a reset carries the deletions that wait along.
struct Device {
    name: &'static str,
    recs: RefCell<Recs>,
    place: RefCell<String>,
    gone: RefCell<HashMap<String, i64>>,
    /// The disk is full: nothing can be saved.
    full: Cell<bool>,
    /// Something is found lost while the records are read (a damaged file).
    breaks: Cell<bool>,
    resets: Cell<u32>,
    began: Cell<u32>,
    /// Nothing can be taken in just now: every record is parked.
    parks: Cell<bool>,
    /// What a record this device can't keep is called: it takes it in, and it isn't there afterwards.
    refuses: Cell<Option<&'static str>>,
    /// This device's clock minus the real one.
    clock: Cell<i64>,
    /// Atlas is killed at this step (a use of the disk) of the sync; 0: never.
    kill_at: Cell<usize>,
    steps: Cell<usize>,
}

impl Device {
    fn new(name: &'static str) -> Device {
        Device {
            name,
            recs: RefCell::default(),
            place: RefCell::default(),
            gone: RefCell::default(),
            full: Cell::new(false),
            breaks: Cell::new(false),
            resets: Cell::new(0),
            began: Cell::new(0),
            parks: Cell::new(false),
            refuses: Cell::new(None),
            clock: Cell::new(0),
            kill_at: Cell::new(0),
            steps: Cell::new(0),
        }
    }
    /// One use of the disk; nothing works any more from the step Atlas is killed at.
    fn step(&self) -> Result<(), String> {
        self.steps.set(self.steps.get() + 1);
        if self.kill_at.get() > 0 && self.steps.get() >= self.kill_at.get() { Err("killed".into()) } else { Ok(()) }
    }
    fn put(&self, k: &str, text: &str) {
        self.recs.borrow_mut().insert(
            k.to_owned(),
            json!({"id": k.split_once(':').unwrap().1, "text": text, "title": text, "updatedAt": self.wall_ms(), "deviceId": self.name}),
        );
    }
    fn text(&self, k: &str) -> Option<String> {
        self.recs.borrow().get(k).map(|v| v["text"].as_str().unwrap().to_owned())
    }
    fn keys(&self) -> BTreeSet<String> {
        self.recs.borrow().keys().cloned().collect()
    }
    /// He deletes it: noted at once for every kind, so a reset can't forget it (SY-R2).
    fn delete(&self, k: &str) {
        if self.recs.borrow_mut().remove(k).is_some() {
            self.gone.borrow_mut().insert(k.to_owned(), self.wall_ms());
        }
    }
    /// Sync's place is lost, with the deletions that waited in it carried over.
    fn reset(&self) {
        self.resets.set(self.resets.get() + 1);
        let st: Value = serde_json::from_str(&self.place.borrow()).unwrap_or_default();
        for (k, d) in st["dirty"].as_object().into_iter().flatten() {
            if d["del"] == json!(true) {
                self.gone
                    .borrow_mut()
                    .entry(k.clone())
                    .or_insert_with(|| d["at"].as_i64().unwrap() - st["skew"].as_i64().unwrap());
            }
        }
        self.place.borrow_mut().clear();
    }
    /// Everything here is lost; the id stays.
    fn lose(&self) {
        self.recs.borrow_mut().clear();
        self.reset();
    }
    fn restore(&self, backup: &Recs) {
        self.recs.borrow_mut().clone_from(backup);
        self.reset();
    }
    fn sync(&self, line: &Line) -> Outcome {
        tick();
        self.began.set(self.resets.get());
        let mut presence = Map::new();
        presence.insert("name".into(), json!(self.name));
        let registered = vec!["skill".to_owned(), "tradestop".to_owned(), "thread".to_owned()];
        engine::run_once(
            line,
            self,
            &RunConfig {
                code: Secret::from(CODE),
                me: self.name.to_owned(),
                presence,
                registered,
                implicit: vec!["skill".to_owned(), "thread".to_owned()],
                boot_base_ms: 1_000,
            },
        )
    }
    fn syncs(&self, line: &Line, n: usize) {
        for _ in 0..n {
            let r = self.sync(line);
            assert!(r.problem.is_none(), "{}: {r:?}", self.name);
        }
    }
}

impl Host for Device {
    fn records(&self) -> Result<Snapshot, String> {
        self.step()?;
        if self.breaks.take() {
            self.lose();
        }
        let recs = self.recs.borrow();
        let mut chat: Vec<_> = recs.iter().filter(|(k, _)| k.starts_with("chat:")).collect();
        chat.sort_by_key(|(_, v)| v["updatedAt"].as_i64());
        let old: HashSet<&String> = chat.iter().rev().skip(WINDOW).map(|(k, _)| *k).collect();
        let records = recs
            .iter()
            .filter(|(k, _)| !old.contains(k))
            .map(|(k, v)| {
                let (kind, id) = k.split_once(':').unwrap();
                Record { kind: kind.into(), id: id.into(), json: v.clone() }
            })
            .collect();
        Ok(Snapshot { records, skip: vec![] })
    }
    fn apply(&self, changes: Vec<Change>) -> Result<Applied, String> {
        if self.full.get() {
            return Err("the disk is full".into());
        }
        if self.parks.get() {
            let failed = changes.iter().map(|c| format!("{}:{}", c.kind, c.id)).collect();
            return Ok(Applied { failed, kept_mine: vec![] });
        }
        for c in changes {
            self.step()?;
            let k = format!("{}:{}", c.kind, c.id);
            if self.refuses.get() == Some(k.as_str()) {
                continue;
            }
            match c.json {
                Some(v) => self.recs.borrow_mut().insert(k, v),
                None => self.recs.borrow_mut().remove(&k),
            };
        }
        Ok(Applied::default())
    }
    fn gone(&self) -> HashMap<String, i64> {
        self.gone.borrow().clone()
    }
    fn drop_gone(&self, keys: Vec<String>) {
        for k in keys {
            self.gone.borrow_mut().remove(&k);
        }
    }
    fn wall_ms(&self) -> i64 {
        now() + self.clock.get()
    }
    fn older(&self) -> Result<HashSet<String>, String> {
        Ok(self.keys().into_iter().filter(|k| k.starts_with("chat:")).collect())
    }
    fn place(&self) -> String {
        self.place.borrow().clone()
    }
    fn save_place(&self, text: &str) -> Result<(), String> {
        if self.full.get() {
            return Err("the disk is full".into());
        }
        if self.began.get() != self.resets.get() {
            return Err("something was lost here meanwhile".into());
        }
        self.step()?;
        text.clone_into(&mut self.place.borrow_mut());
        self.step()
    }
}

/// A phone and a PC, with `keys` made on the phone and known to both.
fn both(keys: &[&str]) -> (Line, Device, Device) {
    let (line, phone, pc) = (Line::new(), Device::new("phone"), Device::new("pc"));
    for k in keys {
        phone.put(k, k);
    }
    phone.syncs(&line, 2);
    pc.syncs(&line, 1);
    (line, phone, pc)
}

fn set(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(|k| (*k).to_owned()).collect()
}

#[test]
fn what_was_lost_here_comes_back_and_nothing_is_deleted_anywhere() {
    let all = ["memory:m1", "task:t1", "log:l1", "chat:c1", "skill:s1"];
    let (line, phone, pc) = both(&all);
    pc.put("memory:p1", "from the PC");
    pc.syncs(&line, 1);
    phone.syncs(&line, 1);
    phone.lose();
    phone.syncs(&line, 4);
    pc.syncs(&line, 2);
    let want: BTreeSet<String> = set(&all).union(&set(&["memory:p1"])).cloned().collect();
    assert_eq!(phone.keys(), want);
    assert_eq!(pc.keys(), want);
    assert_eq!(line.deleted(), set(&[]));
}

#[test]
fn also_when_the_first_sync_after_it_stops_between_two_pages() {
    let (line, phone, _pc) = both(&[]);
    for i in 0..700 {
        phone.put(&format!("memory:m{i:03}"), "x");
    }
    phone.syncs(&line, 2);
    let backup = phone.recs.borrow().clone();
    tick();
    phone.put("memory:m699", "newer");
    phone.syncs(&line, 2);
    // everything lost, then an old backup back: in both cases the connection breaks at the second page
    for old in [Recs::new(), backup] {
        phone.restore(&old);
        line.cut("sync_pull", 2, Cut::Before);
        assert!(phone.sync(&line).problem.is_some());
        phone.syncs(&line, 3);
        assert_eq!(phone.keys().len(), 700);
        assert_eq!(phone.text("memory:m699").as_deref(), Some("newer"));
        assert_eq!(line.has("memory:m699").as_deref(), Some("newer"));
        assert_eq!(line.deleted(), set(&[]));
    }
}

#[test]
fn an_old_backup_loses_nothing_newer() {
    let (line, phone, pc) = both(&["memory:m1", "memory:m2"]);
    let backup = phone.recs.borrow().clone();
    tick();
    phone.put("memory:m1", "newer");
    phone.put("memory:m3", "after the backup");
    phone.syncs(&line, 2);
    pc.put("memory:p1", "from the PC");
    pc.syncs(&line, 1);
    phone.restore(&backup);
    phone.syncs(&line, 4);
    assert_eq!(phone.keys(), set(&["memory:m1", "memory:m2", "memory:m3", "memory:p1"]));
    assert_eq!(phone.text("memory:m1").as_deref(), Some("newer"));
    assert_eq!(line.has("memory:m1").as_deref(), Some("newer"));
    assert_eq!(line.deleted(), set(&[]));
}

#[test]
fn what_he_deleted_stays_deleted() {
    let (line, phone, pc) = both(&["memory:m1", "memory:m2", "skill:s1", "chat:c1"]);
    let backup = phone.recs.borrow().clone();
    phone.delete("memory:m1");
    phone.syncs(&line, 2);
    assert_eq!(line.has("memory:m1").as_deref(), Some("deleted"));
    // after a loss, and when an old backup still has it
    phone.lose();
    phone.syncs(&line, 3);
    assert_eq!(phone.keys(), set(&["memory:m2", "skill:s1", "chat:c1"]));
    phone.restore(&backup);
    phone.syncs(&line, 3);
    assert_eq!(phone.keys(), set(&["memory:m2", "skill:s1", "chat:c1"]));
    // sent, but the answer never came; deleted before the next sync
    phone.put("memory:m9", "x");
    line.cut("sync_push2", 1, Cut::After);
    assert!(phone.sync(&line).problem.is_some());
    assert_eq!(line.has("memory:m9").as_deref(), Some("x"));
    phone.recs.borrow_mut().remove("memory:m9"); // (as a kind whose deletions aren't noted one by one)
    phone.syncs(&line, 3);
    pc.syncs(&line, 2);
    assert_eq!(line.has("memory:m9").as_deref(), Some("deleted"));
    assert_eq!(pc.keys(), phone.keys());
}

/// SY-R2: deletions the cloud hasn't heard of outlive a reset, whether sync had noted them or not.
#[test]
fn a_waiting_deletion_survives_a_reset() {
    for tried in [false, true] {
        let (line, phone, pc) = both(&["memory:m1", "skill:s1", "chat:c1", "memory:m2"]);
        tick();
        for k in ["memory:m1", "skill:s1", "chat:c1"] {
            phone.delete(k);
        }
        if tried {
            line.cut("sync_pull", 1, Cut::Before); // it's noted in the place, and the connection breaks
            assert!(phone.sync(&line).problem.is_some());
        }
        phone.reset();
        phone.syncs(&line, 3);
        pc.syncs(&line, 2);
        assert_eq!(phone.keys(), set(&["memory:m2"]), "tried {tried}");
        assert_eq!(pc.keys(), set(&["memory:m2"]), "tried {tried}");
    }
}

#[test]
fn messages_too_old_for_the_synced_part_are_left_as_they_are() {
    let (line, phone, _pc) = both(&[]);
    phone.put("chat:c000", "cut");
    phone.syncs(&line, 1);
    for i in 0..200 {
        phone.put(&format!("chat:c{i:03}"), "whole");
        phone.recs.borrow_mut().get_mut(&format!("chat:c{i:03}")).unwrap()["updatedAt"] = json!(i + 1);
    }
    phone.reset();
    phone.syncs(&line, 3);
    assert_eq!(phone.text("chat:c000").as_deref(), Some("whole"));
    assert_eq!(phone.keys().len(), 200);
    assert_eq!(line.deleted(), set(&[]));
}

/// A kind whose absence means nothing (the trading stop) is never taken for lost or deleted.
#[test]
fn a_kind_that_says_nothing_by_its_absence_stays_out_of_it() {
    let (line, phone, _pc) = both(&["tradestop:phone"]);
    phone.lose();
    phone.syncs(&line, 3);
    assert_eq!(phone.keys(), set(&[]));
    assert_eq!(line.deleted(), set(&[]));
}

/// R13-R8 and SY-R1: when something is found lost halfway, or the records can't be saved, the sync stops there: no
/// place is saved and nothing is sent.
#[test]
fn a_loss_or_a_full_disk_halfway_stops_the_sync() {
    let (line, phone, pc) = both(&["memory:m1", "memory:m2"]);
    phone.breaks.set(true);
    assert!(phone.sync(&line).problem.is_some());
    phone.syncs(&line, 3);
    assert_eq!(phone.keys(), set(&["memory:m1", "memory:m2"]));
    assert_eq!(line.deleted(), set(&[]));
    pc.put("memory:p1", "x");
    pc.syncs(&line, 1);
    let before = phone.place();
    phone.full.set(true);
    assert!(phone.sync(&line).problem.is_some());
    assert_eq!(phone.place(), before);
    phone.full.set(false);
    phone.syncs(&line, 2);
    assert_eq!(phone.keys(), pc.keys());
}

/// SY-R1: Atlas killed at every use of the disk while a sync brings things in. Nothing is lost here or deleted elsewhere,
/// and what had come in isn't sent back as an edit made here: the PC's newer copy wins.
#[test]
fn killed_at_any_step_nothing_is_lost_deleted_or_sent_back() {
    for kill_at in 1.. {
        let (line, phone, pc) = both(&["memory:mine", "memory:bye"]);
        for i in 1..=5 {
            pc.put(&format!("memory:p{i}"), "one");
        }
        pc.put("skill:s1", "one");
        pc.syncs(&line, 1);
        tick();
        phone.delete("memory:bye");
        phone.steps.set(0);
        phone.kill_at.set(kill_at);
        let killed = phone.sync(&line).problem.is_some();
        phone.kill_at.set(0);
        tick();
        pc.put("memory:p1", "two");
        pc.syncs(&line, 1);
        phone.syncs(&line, 3);
        pc.syncs(&line, 1);
        let want = set(&["memory:mine", "memory:p1", "memory:p2", "memory:p3", "memory:p4", "memory:p5", "skill:s1"]);
        assert_eq!(phone.keys(), want, "step {kill_at}");
        assert_eq!(pc.keys(), want, "step {kill_at}");
        assert_eq!(line.deleted(), set(&["memory:bye"]), "step {kill_at}");
        assert_eq!(phone.text("memory:p1").as_deref(), Some("two"), "step {kill_at}");
        assert_eq!(pc.text("memory:p1").as_deref(), Some("two"), "step {kill_at}");
        if !killed {
            assert!(kill_at > 10, "too few steps: {kill_at}");
            break;
        }
    }
}

/// A record that couldn't be taken in is parked, and the cloud isn't asked for it again. Atlas killed at any step of the
/// sync that takes it in after all: it's never dropped.
#[test]
fn a_parked_record_is_kept_until_it_is_in() {
    for kill_at in 1.. {
        let (line, phone, pc) = both(&["memory:mine"]);
        pc.put("memory:p1", "one");
        pc.syncs(&line, 1);
        phone.parks.set(true);
        phone.syncs(&line, 1);
        phone.parks.set(false);
        // far behind the place, as after a while: the overlap doesn't bring it again
        let mut st: Value = serde_json::from_str(&phone.place()).unwrap();
        assert_eq!(st["parked"].as_object().unwrap().len(), 1);
        st["cursor"] = json!(line.cloud.with(|c| c.rev));
        st["recent"] = json!([]);
        *phone.place.borrow_mut() = st.to_string();
        phone.steps.set(0);
        phone.kill_at.set(kill_at);
        let killed = phone.sync(&line).problem.is_some();
        phone.kill_at.set(0);
        phone.syncs(&line, 2);
        assert_eq!(phone.keys(), set(&["memory:mine", "memory:p1"]), "step {kill_at}");
        let st: Value = serde_json::from_str(&phone.place()).unwrap();
        assert_eq!(st["parked"], json!({}), "step {kill_at}");
        if !killed {
            break;
        }
    }
}

/// SY-R5 and SY-R8: a PC that comes from 0.12.5 has its conversations noted with an empty `links`, and a page may still give
/// them with one. Neither is an edit: nothing is sent again, and one the phone deleted meanwhile stays deleted.
#[test]
fn a_bots_conversation_isnt_sent_again_because_of_its_links() {
    for given in [None, Some(Value::Null), Some(json!({"x1": {"bot": "sp1"}}))] {
        let (line, phone, pc) = both(&["thread:t1", "thread:t2"]);
        pc.syncs(&line, 1);
        let mut st: Value = serde_json::from_str(&pc.place()).unwrap();
        for (k, v) in pc.recs.borrow_mut().iter_mut() {
            let mut old = v.clone();
            old["links"] = Value::Null;
            st["sent"][k.as_str()] = json!(engine::fp(&old));
            if let Some(links) = &given {
                v["links"] = links.clone();
            }
        }
        *pc.place.borrow_mut() = st.to_string();
        tick();
        phone.delete("thread:t1");
        phone.syncs(&line, 1);
        let r = pc.sync(&line);
        assert_eq!((r.problem, r.got, r.put), (None, 1, 0), "{given:?}: the deletion comes in, nothing goes out");
        phone.syncs(&line, 1);
        assert_eq!(line.deleted(), set(&["thread:t1"]), "{given:?}");
        assert_eq!(pc.keys(), set(&["thread:t2"]), "{given:?}");
        assert_eq!(phone.keys(), set(&["thread:t2"]), "{given:?}");
    }
}

/// SY-R5 by itself (R19-S2): a conversation that has links on this device. It goes without them, and two quiet devices
/// send nothing.
#[test]
fn links_never_leave_the_device_and_nothing_is_sent_for_them() {
    let (line, phone, pc) = both(&[]);
    pc.put("thread:t1", "hello");
    pc.recs.borrow_mut().get_mut("thread:t1").unwrap()["links"] = json!({"x1": {"bot": "sp1"}});
    pc.syncs(&line, 2);
    phone.syncs(&line, 1);
    let sent = LinkKey::new(&Secret::from(CODE)).decrypt(line.row("thread:t1").unwrap()["payload"].as_str().unwrap());
    assert!(!sent.unwrap().contains("links"));
    assert!(phone.recs.borrow()["thread:t1"].get("links").is_none());
    // only what's here changes: an answer was linked
    for round in 0..3 {
        pc.recs.borrow_mut().get_mut("thread:t1").unwrap()["links"] = json!({"x1": {"bot": "sp1", "a": round}});
        for d in [&pc, &phone] {
            let r = d.sync(&line);
            assert_eq!((r.problem, r.got, r.put), (None, 0, 0), "round {round}, {}", d.name);
        }
    }
}

/// A record that was taken in but isn't here afterwards (this device can't keep it) wasn't deleted by him.
#[test]
fn a_record_that_didnt_stay_here_is_no_deletion() {
    let (line, phone, pc) = both(&["memory:m1"]);
    phone.refuses.set(Some("memory:p1"));
    pc.put("memory:p1", "too much for the phone");
    pc.syncs(&line, 1);
    phone.syncs(&line, 3);
    assert_eq!(phone.keys(), set(&["memory:m1"]));
    assert_eq!(line.deleted(), set(&[]));
    pc.syncs(&line, 2);
    assert_eq!(pc.keys(), set(&["memory:m1", "memory:p1"]));
}

/// SY-R3: a phone whose clock is an hour slow, or fast, and that lost sync's place: its own later edit still wins, and
/// what the PC deleted later stays deleted.
#[test]
fn a_wrong_clock_changes_nothing_after_a_loss() {
    for clock in [-3_600_000, 3_600_000] {
        let (line, phone, pc) = both(&[]);
        phone.clock.set(clock);
        phone.put("memory:m1", "old");
        phone.put("memory:m2", "x");
        phone.syncs(&line, 2);
        pc.syncs(&line, 1);
        let backup = phone.recs.borrow().clone();
        tick();
        phone.put("memory:m1", "newer");
        phone.reset();
        phone.syncs(&line, 2);
        assert_eq!(phone.text("memory:m1").as_deref(), Some("newer"), "clock {clock}");
        pc.syncs(&line, 1);
        assert_eq!(pc.text("memory:m1").as_deref(), Some("newer"), "clock {clock}");
        tick();
        pc.delete("memory:m2");
        pc.syncs(&line, 2);
        phone.restore(&backup);
        phone.syncs(&line, 3);
        assert_eq!(phone.text("memory:m2"), None, "clock {clock}: deleted on the PC, and back from the backup");
    }
}

/// Two devices at random: edits, deletions, losses of every sort, broken connections. The seed names a run that fails.
#[test]
fn random_mixes_never_delete_what_nobody_deleted() {
    for seed in 1..=60u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 8) % n
        };
        let line = Line::new();
        let devices = [Device::new("phone"), Device::new("pc")];
        let mut backups = [Recs::new(), Recs::new()];
        // when each was last edited, and last deleted by him
        let (mut made, mut deleted): (BTreeMap<String, i64>, BTreeMap<String, i64>) = Default::default();
        for step in 0..40 {
            tick();
            let i = usize::try_from(next(2)).unwrap();
            let d = &devices[i];
            let kind = ["memory", "task", "skill"][usize::try_from(next(3)).unwrap()];
            let k = format!("{kind}:{}", next(8));
            match next(20) {
                0..=6 => {
                    d.put(&k, &format!("{seed}-{step}"));
                    made.insert(k, now());
                }
                7..=9 => {
                    if d.recs.borrow().contains_key(&k) {
                        d.delete(&k);
                        deleted.insert(k, now());
                    }
                }
                10..=14 => {
                    let _ = d.sync(&line);
                }
                15 => {
                    let how = if next(2) == 0 { Cut::Before } else { Cut::After };
                    line.cut(["sync_pull", "sync_push2"][usize::try_from(next(2)).unwrap()], 1, how);
                    let _ = d.sync(&line);
                    *line.cut.lock().unwrap() = None;
                }
                16 => backups[i].clone_from(&d.recs.borrow()),
                // what can be lost must have been sent first: nothing can bring back what only this device ever had
                17 if d.sync(&line).problem.is_none() => d.lose(),
                18 => d.reset(),
                19 if d.sync(&line).problem.is_none() => d.restore(&backups[i]),
                _ => {}
            }
        }
        for _ in 0..4 {
            for d in &devices {
                d.syncs(&line, 1);
            }
        }
        assert_eq!(*devices[0].recs.borrow(), *devices[1].recs.borrow(), "seed {seed}: the devices differ");
        for k in line.deleted() {
            assert!(deleted.contains_key(&k), "seed {seed}: {k} was deleted, and nobody deleted it");
        }
        for (k, at) in &made {
            match deleted.get(k) {
                None => assert!(devices[0].keys().contains(k), "seed {seed}: {k} is lost"),
                Some(del) if del > at => assert!(!devices[0].keys().contains(k), "seed {seed}: {k} came back"),
                Some(_) => {}
            }
        }
    }
}
