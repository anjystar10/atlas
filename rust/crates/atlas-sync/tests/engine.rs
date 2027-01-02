//! The sync engine between two devices through the pretend cloud (same rules as the database functions): records
//! travel both ways, the newest edit wins after edits on both sides while disconnected (AT-08), deletions travel,
//! kinds a device doesn't know yet are parked and taken in later, a device whose data was re-created restores instead
//! of deleting, and `sync-state.json` stays in the format the phone's Kotlin path reads.

// test helpers stop loudly on a broken fixture, as the tests themselves do
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use atlas_core::Secret;
use atlas_sync::cloud::{Cloud, Pretend};
use atlas_sync::engine::{self, Applied, Change, Host, Outcome, Record, RunConfig, Snapshot};
use serde_json::{Map, Value, json};

const CODE: &str = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23";

/// A device in memory: its records, its recorded deletions, a clock it can move.
struct Device {
    name: &'static str,
    recs: RefCell<BTreeMap<(String, String), Value>>,
    gone: RefCell<HashMap<String, i64>>,
    clock_offset: Cell<i64>,
    registered: Vec<String>,
    dir: PathBuf,
    /// keys whose apply should fail once ("the screen was busy")
    fail_once: RefCell<Vec<String>>,
    /// kinds whose file can't be read now
    unread: RefCell<Vec<String>>,
}

impl Device {
    fn new(name: &'static str, registered: &[&str]) -> Device {
        let dir = std::env::temp_dir().join(format!("atlas-sync-engine-{}-{name}-{}", std::process::id(), rand_tag()));
        std::fs::create_dir_all(&dir).unwrap();
        Device {
            name,
            recs: RefCell::default(),
            gone: RefCell::default(),
            clock_offset: Cell::new(0),
            registered: registered.iter().map(|s| (*s).to_owned()).collect(),
            dir,
            fail_once: RefCell::default(),
            unread: RefCell::default(),
        }
    }

    fn put(&self, kind: &str, id: &str, v: Value) {
        self.recs.borrow_mut().insert((kind.into(), id.into()), v);
    }

    fn del(&self, kind: &str, id: &str) {
        self.recs.borrow_mut().remove(&(kind.into(), id.into()));
    }

    fn get(&self, kind: &str, id: &str) -> Option<Value> {
        self.recs.borrow().get(&(kind.into(), id.into())).cloned()
    }

    fn cfg(&self) -> RunConfig {
        let mut presence = Map::new();
        presence.insert("platform".into(), json!(if self.name == "phone" { "android" } else { "windows" }));
        presence.insert("name".into(), json!(self.name));
        presence.insert("app".into(), json!("0.12.1"));
        RunConfig {
            code: Secret::from(CODE),
            me: format!("{}-device", self.name),
            presence,
            registered: self.registered.clone(),
            implicit: vec![],
            boot_base_ms: 1_000,
        }
    }

    fn sync(&self, cloud: &dyn Cloud) -> Outcome {
        engine::run_once(cloud, self, &self.cfg())
    }

    fn state(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.dir.join("sync-state.json")).unwrap()).unwrap()
    }

    /// Every record but presence, as kind:id → fingerprint.
    fn view(&self) -> BTreeMap<String, String> {
        self.recs.borrow().iter().map(|((k, i), v)| (format!("{k}:{i}"), engine::fp(v))).collect()
    }
}

fn rand_tag() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

impl Host for Device {
    fn older(&self) -> Result<HashSet<String>, String> {
        Ok(HashSet::new()) // nothing here is ever too old
    }

    fn place(&self) -> String {
        std::fs::read_to_string(self.dir.join("sync-state.json")).unwrap_or_default()
    }

    fn save_place(&self, text: &str) -> Result<(), String> {
        engine::write_atomic(&self.dir.join("sync-state.json"), text).map_err(|e| e.to_string())
    }

    fn records(&self) -> Result<Snapshot, String> {
        let records: Vec<Record> = self
            .recs
            .borrow()
            .iter()
            .map(|((kind, id), json)| Record { kind: kind.clone(), id: id.clone(), json: json.clone() })
            .collect();
        let skip = self.unread.borrow().clone();
        let records = records.into_iter().filter(|r| !skip.contains(&r.kind)).collect();
        Ok(Snapshot { records, skip })
    }

    fn apply(&self, changes: Vec<Change>) -> Result<Applied, String> {
        let mut failed = Vec::new();
        for c in changes {
            let k = format!("{}:{}", c.kind, c.id);
            let mut f = self.fail_once.borrow_mut();
            if let Some(i) = f.iter().position(|x| *x == k) {
                f.remove(i);
                failed.push(k);
                continue;
            }
            match c.json {
                // as both apps do it: a conversation is put together by its messages
                Some(mut v) if c.kind == "thread" => {
                    let here = self.recs.borrow().get(&(c.kind.clone(), c.id.clone())).cloned();
                    let mut all = v["messages"].as_array().cloned().unwrap_or_default();
                    for m in here.iter().flat_map(|h| h["messages"].as_array().into_iter().flatten()) {
                        if all.iter().all(|x| x["id"] != m["id"]) {
                            all.push(m.clone());
                        }
                    }
                    all.sort_by_key(|m| m["at"].as_i64());
                    v["messages"] = json!(all);
                    self.put(&c.kind, &c.id, v);
                }
                Some(v) => self.put(&c.kind, &c.id, v),
                None => self.del(&c.kind, &c.id),
            }
        }
        Ok(Applied { failed, kept_mine: vec![] })
    }

    fn gone(&self) -> HashMap<String, i64> {
        self.gone.borrow().clone()
    }

    fn drop_gone(&self, keys: Vec<String>) {
        let mut g = self.gone.borrow_mut();
        for k in keys {
            g.remove(&k);
        }
    }

    fn wall_ms(&self) -> i64 {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        i64::try_from(now).unwrap() + self.clock_offset.get()
    }
}

fn now() -> i64 {
    i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap()
}

fn tick() {
    std::thread::sleep(std::time::Duration::from_millis(3));
}

#[test]
fn records_travel_both_ways_and_converge() {
    let cloud = Pretend::new();
    let (phone, pc) = (Device::new("phone", &[]), Device::new("pc", &[]));
    phone.put("memory", "m1", json!({"id": "m1", "text": "My chess goal is 1500", "createdAt": now() - 1000}));
    pc.put("task", "t1", json!({"id": "t1", "title": "Gym", "updatedAt": now()}));
    let a = phone.sync(&cloud);
    assert!(a.problem.is_none(), "{a:?}");
    assert_eq!(a.put, 2, "memory + presence");
    let b = pc.sync(&cloud);
    assert_eq!(b.got, 1, "{b:?}");
    let c = phone.sync(&cloud);
    assert_eq!(c.got, 1);
    assert_eq!(phone.view(), pc.view());
    assert!(c.devices.contains_key("pc-device"), "the phone learnt the PC's presence");
    // a quiet sync changes nothing and sends nothing
    let d = phone.sync(&cloud);
    assert_eq!((d.got, d.put, d.pending), (0, 0, 0), "{d:?}");
}

#[test]
fn edits_on_both_sides_while_disconnected_newest_wins_at08() {
    let cloud = Pretend::new();
    let (phone, pc) = (Device::new("phone", &[]), Device::new("pc", &[]));
    for i in 0..5 {
        phone.put(
            "memory",
            &format!("m{i}"),
            json!({"id": format!("m{i}"), "text": format!("memory {i}"), "createdAt": now()}),
        );
        pc.put(
            "task",
            &format!("t{i}"),
            json!({"id": format!("t{i}"), "title": format!("task {i}"), "updatedAt": now()}),
        );
    }
    for _ in 0..2 {
        phone.sync(&cloud);
        pc.sync(&cloud);
    }
    assert_eq!(phone.view(), pc.view());

    // both go offline; each side edits, the phone's edit of m1 later than the PC's; deletions on both sides
    cloud.with(|c| c.offline = true);
    pc.put("memory", "m1", json!({"id": "m1", "text": "edited on the PC", "createdAt": now()}));
    let off = pc.sync(&cloud);
    assert_eq!(off.problem.as_ref().map(|p| p.kind.as_str()), Some("offline"));
    assert_eq!(off.text, "Couldn't sync: offline");
    tick();
    phone.put("memory", "m1", json!({"id": "m1", "text": "edited on the phone, later", "createdAt": now()}));
    phone.del("task", "t2"); // tasks: absence means deleted
    pc.del("memory", "m3");
    pc.put("task", "t9", json!({"id": "t9", "title": "made offline on the PC", "updatedAt": now()}));
    phone.put("log", "l1", json!({"id": "l1", "at": now(), "type": "note", "title": "offline note"}));
    assert_eq!(phone.sync(&cloud).problem.unwrap().kind, "offline");

    // back online, in the "wrong" order: the PC (older edit) sends first
    cloud.with(|c| c.offline = false);
    for _ in 0..3 {
        pc.sync(&cloud);
        phone.sync(&cloud);
    }
    assert_eq!(phone.view(), pc.view(), "both devices end the same");
    assert_eq!(pc.get("memory", "m1").unwrap()["text"], "edited on the phone, later", "newest edit wins");
    assert!(pc.get("task", "t2").is_none() && phone.get("task", "t2").is_none(), "the phone's deletion travelled");
    assert!(phone.get("memory", "m3").is_none(), "the PC's deletion travelled");
    assert!(phone.get("task", "t9").is_some() && pc.get("log", "l1").is_some());
}

#[test]
fn unknown_kinds_are_parked_until_known_and_failed_applies_retry() {
    let cloud = Pretend::new();
    let pc = Device::new("pc", &["job"]);
    let old_phone = Device::new("phone", &[]);
    pc.put("job", "j1", json!({"id": "j1", "goal": "watch the price", "updatedAt": now()}));
    pc.sync(&cloud);
    let o = old_phone.sync(&cloud);
    assert_eq!(o.parked, 1, "a kind this version doesn't know is kept, not dropped: {o:?}");
    assert!(old_phone.get("job", "j1").is_none());
    // the phone updates and learns the kind: same state file, the parked record is taken in
    let new_phone = Device { registered: vec!["job".into()], ..old_phone };
    let o = new_phone.sync(&cloud);
    assert_eq!((o.got, o.parked), (1, 0), "{o:?}");
    assert_eq!(new_phone.get("job", "j1").unwrap()["goal"], "watch the price");

    // a screen that can't take a record in just now: parked with retry, taken in next time
    pc.put("memory", "m9", json!({"id": "m9", "text": "busy screen", "createdAt": now()}));
    pc.sync(&cloud);
    new_phone.fail_once.borrow_mut().push("memory:m9".into());
    let o = new_phone.sync(&cloud);
    assert_eq!(o.parked, 1, "{o:?}");
    assert!(new_phone.get("memory", "m9").is_none());
    let o = new_phone.sync(&cloud);
    assert_eq!(o.parked, 0);
    assert!(new_phone.get("memory", "m9").is_some());
}

#[test]
fn a_recreated_device_restores_instead_of_deleting() {
    let cloud = Pretend::new();
    let (phone, pc) = (Device::new("phone", &[]), Device::new("pc", &[]));
    pc.put("task", "t1", json!({"id": "t1", "title": "keep me", "updatedAt": now()}));
    pc.sync(&cloud);
    phone.sync(&cloud);
    assert!(phone.get("task", "t1").is_some());
    // the phone's data file was unreadable and made anew: a new device id, nothing here
    phone.recs.borrow_mut().clear();
    let fresh = Device { name: "phone2", ..phone };
    let st = fresh.dir.join("sync-state.json");
    assert!(st.exists());
    let o = fresh.sync(&cloud);
    assert!(o.problem.is_none());
    assert!(fresh.get("task", "t1").is_some(), "restored from the cloud");
    pc.sync(&cloud);
    assert!(pc.get("task", "t1").is_some(), "and not deleted on the PC");
}

/// The pretend cloud, with the PC sending a newer edit of a record in the moment between the phone's pull and its
/// send (the race the cloud's "rejected" answer exists for).
struct Racing<'a> {
    inner: &'a Pretend,
    inject: std::sync::Mutex<Option<Value>>,
}

impl Cloud for Racing<'_> {
    fn rpc(
        &self,
        function: &str,
        body: &Value,
        wait: std::time::Duration,
    ) -> Result<String, atlas_sync::cloud::CloudError> {
        if function == "sync_push2"
            && let Some(item) = self.inject.lock().unwrap().take()
        {
            tick();
            let mut item = item;
            item["updated_ms"] = json!(now());
            self.inner.rpc("sync_push2", &json!({"p_owner": body["p_owner"], "p_items": [item]}), wait)?;
        }
        self.inner.rpc(function, body, wait)
    }
}

#[test]
fn a_refused_edit_is_dropped_then_restamped_as_012_does() {
    let cloud = Pretend::new();
    let (phone, pc) = (Device::new("phone", &[]), Device::new("pc", &[]));
    phone.put("memory", "m1", json!({"id": "m1", "text": "v1", "createdAt": now()}));
    phone.sync(&cloud);
    pc.sync(&cloud);
    phone.put("memory", "m1", json!({"id": "m1", "text": "phone edit", "createdAt": now()}));
    let payload = atlas_sync::LinkKey::new(&Secret::from(CODE))
        .encrypt(&json!({"id": "m1", "text": "pc edit, newer", "createdAt": now()}).to_string())
        .unwrap();
    let racing = Racing {
        inner: &cloud,
        inject: std::sync::Mutex::new(Some(
            json!({"kind": "memory", "id": "m1", "payload": payload, "device": "pc-device"}),
        )),
    };
    let o = phone.sync(&racing);
    assert!(o.problem.is_none(), "{o:?}");
    assert!(o.again, "the cloud refused the older edit: sync again soon");
    assert_eq!(o.pending, 0, "the refused edit is dropped, not retried forever");
    // 0.12's behaviour, kept on purpose (both apps must agree): the next sync notices the phone's copy differs from
    // what was last sent and stamps it afresh, so it goes up again with a newer time and wins. Both devices still
    // converge. (Reported in docs/rewrite/phase-2.md: the code's comment says "theirs comes in next".)
    phone.sync(&cloud);
    pc.sync(&cloud);
    phone.sync(&cloud);
    assert_eq!(phone.view(), pc.view(), "both devices end the same");
    assert_eq!(pc.get("memory", "m1").unwrap()["text"], "phone edit");
}

#[test]
fn state_file_is_the_kotlin_format_and_kotlin_state_is_read() {
    let cloud = Pretend::new();
    let phone = Device::new("phone", &[]);
    phone.put("memory", "m1", json!({"id": "m1", "text": "x", "createdAt": now()}));
    phone.sync(&cloud);
    let st = phone.state();
    for k in [
        "v", "cursor", "recent", "seen", "parked", "sent", "dirty", "device", "skew", "base", "said", "devices",
        "tooBig", "lastAt",
    ] {
        assert!(st.get(k).is_some(), "sync-state.json has {k}: {st}");
    }
    assert_eq!(st["v"], 3);
    assert_eq!(st["device"], "phone-device");
    assert!(st["cursor"].is_i64() && st["skew"].is_i64(), "numbers are integers, as Kotlin writes them");
    assert!(st["sent"]["memory:m1"].is_string());

    // a state the Kotlin path wrote (an unsent edit, a parked record): the engine carries on from it
    let kotlin = json!({"v":3,"cursor":0,"recent":[],"seen":{},"parked":{},"sent":{},
        "dirty":{"memory:m2":{"at": now() - 5000, "fp":"0000"}},"device":"phone-device","skew":0,"base":1000,"said":0,
        "devices":{},"tooBig":{},"lastAt":0});
    std::fs::write(phone.dir.join("sync-state.json"), kotlin.to_string()).unwrap();
    phone.put("memory", "m2", json!({"id": "m2", "text": "edited while Kotlin synced", "createdAt": now()}));
    let o = phone.sync(&cloud);
    assert!(o.problem.is_none(), "{o:?}");
    let pc = Device::new("pc", &[]);
    pc.sync(&cloud);
    assert!(pc.get("memory", "m2").is_some());
}

#[test]
fn too_big_records_are_not_sent_and_huge_chat_is_cut() {
    let cloud = Pretend::new();
    let (phone, pc) = (Device::new("phone", &[]), Device::new("pc", &[]));
    phone.put("memory", "big", json!({"id": "big", "text": "y".repeat(1_200_000), "createdAt": now()}));
    phone.put("chat", "c1", json!({"id": "c1", "user": true, "text": "z".repeat(1_100_000), "at": now()}));
    let o = phone.sync(&cloud);
    assert_eq!(o.too_big, 1, "{o:?}");
    pc.sync(&cloud);
    assert!(pc.get("memory", "big").is_none());
    let c = pc.get("chat", "c1").unwrap();
    assert!(c["text"].as_str().unwrap().ends_with("… (cut short: too long to sync)"));
    assert_eq!(c["text"].as_str().unwrap().len(), 600_000 + "\n\n… (cut short: too long to sync)".len());
}

#[test]
fn recorded_deletions_of_chat_travel_and_are_forgotten_once_sent() {
    let cloud = Pretend::new();
    let (phone, pc) = (Device::new("phone", &[]), Device::new("pc", &[]));
    phone.put("chat", "c1", json!({"id": "c1", "user": true, "text": "hi", "at": now()}));
    phone.sync(&cloud);
    pc.sync(&cloud);
    assert!(pc.get("chat", "c1").is_some());
    // New Chat on the phone: the message goes, and Atlas records that it was deleted on purpose
    tick();
    phone.del("chat", "c1");
    phone.gone.borrow_mut().insert("chat:c1".into(), now());
    phone.sync(&cloud);
    assert!(phone.gone.borrow().is_empty(), "sent, so forgotten");
    pc.sync(&cloud);
    assert!(pc.get("chat", "c1").is_none());
}

#[test]
fn claims_are_one_device_at_a_time() {
    let cloud: Arc<dyn Cloud> = Arc::new(Pretend::new());
    let code = Secret::from(CODE);
    let a = engine::claim(cloud.as_ref(), &code, "phone-device", "job1", 60_000).unwrap();
    assert!(a.mine && a.holder.as_deref() == Some("phone-device"));
    let b = engine::claim(cloud.as_ref(), &code, "pc-device", "job1", 60_000).unwrap();
    assert!(!b.mine && b.holder.as_deref() == Some("phone-device"));
    engine::claim(cloud.as_ref(), &code, "phone-device", "job1", 0).unwrap();
    assert!(engine::claim(cloud.as_ref(), &code, "pc-device", "job1", 60_000).unwrap().mine);
}

/// A cloud this device's client can pull from but no longer connect to when it wants to send.
struct LosesConnectionAtPush<'a>(&'a Pretend, atlas_sync::cloud::CloudError);

impl Cloud for LosesConnectionAtPush<'_> {
    fn rpc(&self, f: &str, body: &Value, wait: std::time::Duration) -> Result<String, atlas_sync::cloud::CloudError> {
        if f == "sync_push2" { Err(self.1.clone()) } else { self.0.rpc(f, body, wait) }
    }
}

#[test]
fn another_client_carries_on_after_no_connection_and_nothing_goes_twice() {
    use atlas_sync::cloud::CloudError;
    let cloud = Pretend::new();
    let (phone, pc) = (Device::new("phone", &[]), Device::new("pc", &[]));
    pc.put("task", "t1", json!({"id": "t1", "title": "from the PC", "updatedAt": now()}));
    pc.sync(&cloud);
    phone.put("memory", "m1", json!({"id": "m1", "text": "from the phone", "createdAt": now()}));
    let o = phone.sync(&LosesConnectionAtPush(&cloud, CloudError::CantConnect));
    assert!(o.could_not_connect, "{o:?}");
    assert!(phone.get("task", "t1").is_some(), "what was pulled is in");
    // the other client, from the same state file: sends what's left once, takes in nothing again
    let o = phone.sync(&cloud);
    assert_eq!((o.got, o.put, o.could_not_connect), (0, 2, false), "{o:?}");
    let rev = cloud.with(|c| c.rev);
    assert_eq!(phone.sync(&cloud).put, 0);
    assert_eq!(cloud.with(|c| c.rev), rev, "nothing was sent twice");
    // no answer after sending isn't "couldn't connect": nobody else may try
    phone.put("memory", "m2", json!({"id": "m2", "text": "x", "createdAt": now()}));
    assert!(!phone.sync(&LosesConnectionAtPush(&cloud, CloudError::Unreachable)).could_not_connect);
}

fn thread(messages: &[(&str, i64)]) -> Value {
    let all: Vec<Value> =
        messages.iter().map(|(id, at)| json!({"id": id, "at": at, "from": "user", "text": id})).collect();
    json!({"id": "dm-a", "kind": "direct", "title": "A", "updatedAt": messages.last().unwrap().1, "messages": all})
}

fn said(d: &Device) -> Vec<String> {
    let t = d.recs.borrow()[&("thread".to_owned(), "dm-a".to_owned())].clone();
    t["messages"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_owned()).collect()
}

/// V127-T1: after damage a conversation made anew, and newer, never replaces the whole one, whoever had sent that.
/// V127-T10: nor do two devices that write in it at the same time lose each other's words, on either side.
#[test]
fn a_conversation_written_in_on_both_sides_is_put_together() {
    for by_phone in [true, false] {
        let cloud = Pretend::new();
        let (phone, pc) = (Device::new("phone", &["thread"]), Device::new("pc", &["thread"]));
        let (first, second) = if by_phone { (&phone, &pc) } else { (&pc, &phone) };
        first.put("thread", "dm-a", thread(&[("m1", 5), ("m2", 6)]));
        for d in [first, second] {
            assert!(d.sync(&cloud).problem.is_none());
        }
        assert_eq!(said(second), ["m1", "m2"]);
        // the phone lost its file, and he opened the conversation before the next sync
        tick();
        std::fs::remove_file(phone.dir.join("sync-state.json")).unwrap();
        phone.put("thread", "dm-a", thread(&[("m3", now())]));
        for d in [&phone, &pc, &phone] {
            assert!(d.sync(&cloud).problem.is_none());
        }
        assert_eq!(said(&phone), ["m1", "m2", "m3"], "sent by the phone: {by_phone}");
        assert_eq!(said(&pc), ["m1", "m2", "m3"], "sent by the phone: {by_phone}");
        // and both write before they sync again
        tick();
        let (a, b) = (now(), now() + 1);
        phone.put("thread", "dm-a", thread(&[("m1", 5), ("m2", 6), ("m3", 7), ("phone", a)]));
        pc.put("thread", "dm-a", thread(&[("m1", 5), ("m2", 6), ("m3", 7), ("pc", b)]));
        tick();
        for d in [&pc, &phone, &pc] {
            assert!(d.sync(&cloud).problem.is_none());
        }
        for d in [&phone, &pc] {
            assert_eq!(said(d), ["m1", "m2", "m3", "phone", "pc"], "{}", d.name);
            let o = d.sync(&cloud);
            assert_eq!((o.put, o.again), (0, false), "and it ends: {o:?}");
        }
    }
}

/// V127-T4: while one file can't be read, what comes after its records still arrives; its records do once it can be, and what
/// was here all the time doesn't win over them as if it had been written now.
#[test]
fn a_kind_that_cant_be_read_holds_up_nothing() {
    let cloud = Pretend::new();
    let kinds = ["specialist", "tradestop"];
    let (phone, pc) = (Device::new("phone", &kinds), Device::new("pc", &kinds));
    phone.put("specialist", "s1", json!({"id": "s1", "name": "old", "updatedAt": now() - 5000}));
    *phone.unread.borrow_mut() = vec!["specialist".into()];
    pc.put("specialist", "s1", json!({"id": "s1", "name": "new", "updatedAt": now()}));
    assert!(pc.sync(&cloud).problem.is_none());
    tick();
    pc.put("tradestop", "pc", json!({"id": "pc", "on": true, "updatedAt": now()}));
    pc.put("memory", "m1", json!({"id": "m1", "text": "after it", "createdAt": now()}));
    assert!(pc.sync(&cloud).problem.is_none());
    let o = phone.sync(&cloud);
    assert_eq!((o.got, o.parked), (2, 1), "{o:?}");
    assert!(phone.recs.borrow().contains_key(&("tradestop".into(), "pc".into())));
    tick();
    phone.unread.borrow_mut().clear();
    let o = phone.sync(&cloud);
    assert_eq!((o.got, o.parked), (1, 0), "{o:?}");
    assert!(pc.sync(&cloud).problem.is_none());
    for d in [&phone, &pc] {
        assert_eq!(d.recs.borrow()[&("specialist".to_owned(), "s1".to_owned())]["name"], "new", "{}", d.name);
    }
}
