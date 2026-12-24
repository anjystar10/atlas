//! Proves `atlas_core::store::Store` integrates cleanly with `atlas_sync::engine` and matches
//! `atlas_rules::sync` canonical fingerprints byte-for-byte.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use atlas_core::Secret;
use atlas_core::store::{self, Store};
use atlas_rules::sync as rules;
use atlas_sync::cloud::{Cloud, CloudError, Pretend};
use atlas_sync::engine::{self, Applied, Change, Host, Record, RunConfig, Snapshot};
use serde_json::{Map, Value, json};

const CODE: &str = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23";

fn tmp_dir(tag: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "atlas-store-sync-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct StoreHost {
    store: Store,
    device_id: String,
    state_path: PathBuf,
}

impl StoreHost {
    fn open(dir: &std::path::Path, device_id: &str) -> Self {
        let store = Store::open(dir.join("atlas.db")).unwrap();
        // as the phone's first save: always all four parts (a file without one of them is damaged)
        let new = json!({"schema": 1, "deviceId": device_id, "settings": {}, "tasks": [], "log": [], "memories": []});
        store.save_legacy_state(&new).unwrap();
        Self { store, device_id: device_id.to_owned(), state_path: dir.join("sync-state.json") }
    }

    fn cfg(&self) -> RunConfig {
        let mut presence = Map::new();
        presence.insert("platform".into(), json!("android"));
        presence.insert("name".into(), json!(self.device_id));
        presence.insert("app".into(), json!("0.12.1"));
        RunConfig {
            code: Secret::from(CODE),
            me: self.device_id.clone(),
            presence,
            registered: vec![],
            implicit: vec![],
            boot_base_ms: 1_000,
        }
    }

    fn view(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for kind in ["task", "memory", "log"] {
            for (id, val) in self.store.list_records(kind).unwrap() {
                map.insert(format!("{kind}:{id}"), store::fingerprint(&val));
            }
        }
        map
    }
}

impl Host for StoreHost {
    fn older(&self) -> Result<HashSet<String>, String> {
        let mut keys = HashSet::new();
        for (id, _) in self.store.list_records("log").map_err(|e| e.words())? {
            keys.insert(format!("log:{id}"));
        }
        Ok(keys)
    }

    fn place(&self) -> String {
        std::fs::read_to_string(&self.state_path).unwrap_or_default()
    }

    fn save_place(&self, text: &str) -> Result<(), String> {
        self.store.flush_mirror().map_err(|e| e.words())?;
        engine::write_atomic(&self.state_path, text).map_err(|e| e.to_string())
    }

    fn records(&self) -> Result<Snapshot, String> {
        let mut out = Vec::new();
        for kind in ["task", "memory", "log"] {
            for (id, json) in self.store.list_records(kind).map_err(|e| e.words())? {
                out.push(Record { kind: kind.to_owned(), id, json });
            }
        }
        if let Some(settings) = self.store.get_record("settings", "main").map_err(|e| e.words())? {
            let prof = rules::profile_of(&settings);
            if !rules::untouched_profile(&prof) {
                out.push(Record { kind: "profile".to_owned(), id: "me".to_owned(), json: prof });
            }
        }
        Ok(Snapshot { records: out, skip: vec![] })
    }

    fn apply(&self, changes: Vec<Change>) -> Result<Applied, String> {
        for c in changes {
            match c.kind.as_str() {
                "task" | "memory" | "log" => match c.json {
                    Some(v) => {
                        let at = v
                            .get("updatedAt")
                            .or_else(|| v.get("at"))
                            .or_else(|| v.get("createdAt"))
                            .and_then(Value::as_i64)
                            .unwrap_or(0);
                        self.store.put_record(&c.kind, &c.id, &v, at, "remote").map_err(|e| e.words())?;
                    }
                    None => {
                        self.store.delete_record(&c.kind, &c.id).map_err(|e| e.words())?;
                    }
                },
                "profile" => {
                    if let Some(v) = c.json {
                        let mut settings = self
                            .store
                            .get_record("settings", "main")
                            .map_err(|e| e.words())?
                            .unwrap_or_else(|| json!({}));
                        let fields = rules::profile_fields(&v);
                        if let (Some(dst), Some(src)) = (settings.as_object_mut(), fields.as_object()) {
                            for (k, val) in src {
                                dst.insert(k.clone(), val.clone());
                            }
                        }
                        self.store.put_record("settings", "main", &settings, 0, "remote").map_err(|e| e.words())?;
                    }
                }
                _ => {}
            }
        }
        Ok(Applied::default())
    }

    fn gone(&self) -> HashMap<String, i64> {
        self.store.kv_get("sync_gone").ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn drop_gone(&self, keys: Vec<String>) {
        if keys.is_empty() {
            return;
        }
        let mut map = self.gone();
        for k in keys {
            map.remove(&k);
        }
        if let Ok(s) = serde_json::to_string(&map) {
            let _ = self.store.kv_set("sync_gone", &s);
        }
    }
}

#[test]
fn store_fingerprint_matches_atlas_rules_fingerprint() {
    let samples = [
        json!({"b": 1, "a": "hello 🚀", "n": 0.0, "big": 1_000_000_000_000i64}),
        json!({"id": "t1", "title": "Read 20 pages", "notes": "line1\nline2\t\"quoted\"", "startAt": null, "ok": true}),
        json!({"arr": [1, 2.5, -0.0, {"z": false, "y": "x"}]}),
    ];
    for v in &samples {
        assert_eq!(store::fingerprint(v), rules::fingerprint(&rules::canonical(v)), "fp mismatch on {v}");
    }
}

#[test]
fn two_sqlite_store_devices_sync_and_mirror_cleanly() {
    let dir_a = tmp_dir("a");
    let dir_b = tmp_dir("b");
    let cloud = Pretend::new();
    let a = StoreHost::open(&dir_a, "phone-a");
    let b = StoreHost::open(&dir_b, "phone-b");

    a.store
        .put_record("memory", "m1", &json!({"id": "m1", "text": "Chess 1500", "createdAt": 1_000}), 1_000, "phone-a")
        .unwrap();
    b.store
        .put_record("task", "t1", &json!({"id": "t1", "title": "Gym", "updatedAt": 2_000}), 2_000, "phone-b")
        .unwrap();

    let r1 = engine::run_once(&cloud, &a, &a.cfg());
    assert!(r1.problem.is_none(), "{r1:?}");
    let r2 = engine::run_once(&cloud, &b, &b.cfg());
    assert!(r2.problem.is_none(), "{r2:?}");
    let r3 = engine::run_once(&cloud, &a, &a.cfg());
    assert!(r3.problem.is_none(), "{r3:?}");

    assert_eq!(a.view(), b.view());
    assert_eq!(a.view().len(), 2);

    // Mirror from both devices holds the exact same converged task/memory set.
    let ma = a.store.export_legacy_atlas_state().unwrap();
    let mb = b.store.export_legacy_atlas_state().unwrap();
    assert_eq!(store::fingerprint(&ma["tasks"]), store::fingerprint(&mb["tasks"]));
    assert_eq!(store::fingerprint(&ma["memories"]), store::fingerprint(&mb["memories"]));

    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

/// A device whose records can't be put on the disk just now (a full disk).
struct FullDisk(StoreHost);

impl Host for FullDisk {
    fn older(&self) -> Result<HashSet<String>, String> {
        self.0.older()
    }
    fn place(&self) -> String {
        self.0.place()
    }
    fn save_place(&self, _: &str) -> Result<(), String> {
        Err("the disk is full".into())
    }
    fn records(&self) -> Result<Snapshot, String> {
        self.0.records()
    }
    fn apply(&self, changes: Vec<Change>) -> Result<Applied, String> {
        self.0.apply(changes)
    }
    fn gone(&self) -> HashMap<String, i64> {
        self.0.gone()
    }
    fn drop_gone(&self, keys: Vec<String>) {
        self.0.drop_gone(keys);
    }
}

/// R19-R1 (the reviewer's reproduction). A power cut right after a sync takes back whatever only the database's log
/// (`-wal`) held. The sync state survives it, and says this device has the records it just took in. They must still be
/// somewhere the device reads at its next start, or the next sync takes them for deleted by the user and deletes them in
/// the cloud and on the other device. Checked for the store and for the file alone, which is what the phone's old code
/// starts from.
#[test]
fn records_lost_after_a_sync_are_never_taken_for_deleted() {
    for old_code in [false, true] {
        let (pc_dir, ph_dir, after) = (tmp_dir("pc"), tmp_dir("ph"), tmp_dir("after"));
        let cloud = Pretend::new();
        let pc = StoreHost::open(&pc_dir, "pc");
        let ph = StoreHost::open(&ph_dir, "phone");
        ph.store.set_mirror_delay(None); // the mirror's own two seconds never pass in this test
        ph.store.attach_legacy(&ph_dir.join("atlas-state.json"), 1).unwrap();
        let own = json!({"id": "own", "title": "mine", "updatedAt": 1500});
        ph.store.put_record("task", "own", &own, 1500, "phone").unwrap();
        ph.store.flush_mirror().unwrap();
        assert!(engine::run_once(&cloud, &ph, &ph.cfg()).problem.is_none());
        let checkpoint = rusqlite::Connection::open(ph_dir.join("atlas.db")).unwrap();
        checkpoint.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();

        for i in 0..5 {
            let id = format!("t{i}");
            pc.store.put_record("task", &id, &json!({"id": id, "title": "x", "updatedAt": 2000}), 2000, "pc").unwrap();
        }
        assert!(engine::run_once(&cloud, &pc, &pc.cfg()).problem.is_none());
        // the phone takes in the PC's five, and sends an edit of its own
        let edit = json!({"id": "own2", "title": "mine too", "updatedAt": 2500});
        ph.store.put_record("task", "own2", &edit, 2500, "phone").unwrap();
        let r = engine::run_once(&cloud, &ph, &ph.cfg());
        assert_eq!((r.got, r.problem), (5, None));

        // the power goes: the log's tail is gone, the files are there
        let kept: &[&str] = if old_code { &["atlas-state.json"] } else { &["atlas.db", "atlas-state.json"] };
        for f in kept.iter().chain(&["sync-state.json"]) {
            std::fs::copy(ph_dir.join(f), after.join(f)).unwrap();
        }
        let store = Store::open(after.join("atlas.db")).unwrap();
        let ph = StoreHost { store, device_id: "phone".into(), state_path: after.join("sync-state.json") };
        ph.store.attach_legacy(&after.join("atlas-state.json"), 2).unwrap();
        assert_eq!(ph.view().len(), 7, "old code: {old_code}: the phone still has everything");
        assert!(engine::run_once(&cloud, &ph, &ph.cfg()).problem.is_none());
        assert!(engine::run_once(&cloud, &pc, &pc.cfg()).problem.is_none());
        assert_eq!(pc.view().len(), 7, "old code: {old_code}: nothing was deleted on the PC");
    }
}

/// R19-R1: when the records can't be put on the disk, the state that would describe them isn't written either.
#[test]
fn the_sync_state_never_gets_ahead_of_records_that_couldnt_be_saved() {
    let cloud = Pretend::new();
    let pc = StoreHost::open(&tmp_dir("pc"), "pc");
    pc.store.put_record("task", "t", &json!({"id": "t", "title": "x", "updatedAt": 2000}), 2000, "pc").unwrap();
    assert!(engine::run_once(&cloud, &pc, &pc.cfg()).problem.is_none());
    let ph = FullDisk(StoreHost::open(&tmp_dir("ph"), "phone"));
    let r = engine::run_once(&cloud, &ph, &ph.0.cfg());
    assert!(r.problem.unwrap().text.contains("the disk is full"));
    assert!(!ph.0.state_path.exists(), "no state was written");
}

/// Counts the steps of a sync, and cuts the power at one of them: a picture of the phone's disk is taken there, and
/// nothing works from then on.
struct Power {
    steps: AtomicUsize,
    cut_at: usize,
    from: PathBuf,
    to: PathBuf,
}

impl Power {
    /// One step. An error once the power is off.
    fn step(&self) -> Result<(), String> {
        let n = self.steps.fetch_add(1, Ordering::SeqCst);
        if n == self.cut_at {
            for f in ["atlas.db", "atlas.db-wal", "atlas-state.json", "sync-state.json"] {
                if self.from.join(f).exists() {
                    std::fs::copy(self.from.join(f), self.to.join(f)).map_err(|e| e.to_string())?;
                }
            }
        }
        if n >= self.cut_at { Err("the power is off".into()) } else { Ok(()) }
    }
}

struct Phone<'a>(&'a StoreHost, &'a Power);

impl Host for Phone<'_> {
    fn older(&self) -> Result<HashSet<String>, String> {
        self.0.older()
    }
    fn place(&self) -> String {
        self.0.place()
    }
    fn save_place(&self, text: &str) -> Result<(), String> {
        self.1.step()?;
        self.0.store.flush_mirror().map_err(|e| e.words())?;
        self.1.step()?; // the records are saved, the place isn't yet
        engine::write_atomic(&self.0.state_path, text).map_err(|e| e.to_string())?;
        self.1.step()
    }
    fn records(&self) -> Result<Snapshot, String> {
        self.1.step()?;
        self.0.records()
    }
    fn apply(&self, changes: Vec<Change>) -> Result<Applied, String> {
        self.1.step()?;
        let done = self.0.apply(changes)?;
        self.1.step()?;
        Ok(done)
    }
    fn gone(&self) -> HashMap<String, i64> {
        self.0.gone()
    }
    fn drop_gone(&self, keys: Vec<String>) {
        if self.1.step().is_ok() {
            self.0.drop_gone(keys);
        }
    }
}

struct Wire<'a>(&'a Pretend, &'a Power);

impl Cloud for Wire<'_> {
    fn rpc(&self, function: &str, body: &Value, wait: Duration) -> Result<String, CloudError> {
        let off = |_| CloudError::Unreachable;
        self.1.step().map_err(off)?;
        let r = self.0.rpc(function, body, wait);
        self.1.step().map_err(off)?;
        r
    }
}

/// R19-R1: the power goes at every step of a sync in turn (before and after each request, each write, each change taken
/// in). Whatever step it is, and whichever engine starts next (the store, or the old code from the file alone), the next
/// sync deletes nothing on the PC, and both devices end with everything.
#[test]
fn a_power_cut_at_any_step_of_a_sync_deletes_nothing() {
    for old_code in [false, true] {
        let mut cut_at = 0;
        loop {
            let (pc_dir, ph_dir, after) = (tmp_dir("pc"), tmp_dir("ph"), tmp_dir("after"));
            let cloud = Pretend::new();
            let pc = StoreHost::open(&pc_dir, "pc");
            let ph = StoreHost::open(&ph_dir, "phone");
            ph.store.set_mirror_delay(None); // the slowest mirror there is: only what the sync itself forces is written
            ph.store.attach_legacy(&ph_dir.join("atlas-state.json"), 1).unwrap();
            let put = |h: &StoreHost, id: &str, at: i64| {
                h.store.put_record("task", id, &json!({"id": id, "title": "x", "updatedAt": at}), at, "").unwrap();
            };
            put(&ph, "own", 1500);
            ph.store.flush_mirror().unwrap();
            assert!(engine::run_once(&cloud, &ph, &ph.cfg()).problem.is_none());
            for id in ["a", "b", "c"] {
                put(&pc, id, 2000);
            }
            assert!(engine::run_once(&cloud, &pc, &pc.cfg()).problem.is_none());
            put(&ph, "own2", 2500); // his own edit, which the sync sends before the mirror's two seconds are over

            let power = Power { steps: AtomicUsize::new(0), cut_at, from: ph_dir.clone(), to: after.clone() };
            let _ = engine::run_once(&Wire(&cloud, &power), &Phone(&ph, &power), &ph.cfg());
            if power.steps.load(Ordering::SeqCst) <= cut_at {
                assert!(cut_at > 8, "the sync has more steps than that: {cut_at}");
                break; // the sync finished before this step: every one of them has been cut
            }

            if old_code {
                let _ = std::fs::remove_file(after.join("atlas.db"));
                let _ = std::fs::remove_file(after.join("atlas.db-wal"));
            }
            let store = Store::open(after.join("atlas.db")).unwrap();
            let ph = StoreHost { store, device_id: "phone".into(), state_path: after.join("sync-state.json") };
            ph.store.attach_legacy(&after.join("atlas-state.json"), 2).unwrap();
            let had_own2 = ph.view().contains_key("task:own2");
            for h in [&ph, &pc, &ph] {
                let r = engine::run_once(&cloud, h, &h.cfg());
                assert!(r.problem.is_none(), "old code {old_code}, cut at {cut_at}: {r:?}");
            }
            for id in ["own", "a", "b", "c"] {
                let k = format!("task:{id}");
                assert!(pc.view().contains_key(&k), "old code {old_code}, cut at {cut_at}: {id} is gone on the PC");
                assert!(ph.view().contains_key(&k), "old code {old_code}, cut at {cut_at}: {id} is gone on the phone");
            }
            // the edit that had reached neither the file nor the cloud is the one thing the old code can't know about
            if had_own2 || !old_code {
                assert!(pc.view().contains_key("task:own2"), "old code {old_code}, cut at {cut_at}: the edit is gone");
            }
            assert_eq!(pc.view(), ph.view(), "old code {old_code}, cut at {cut_at}");
            cut_at += 1;
        }
    }
}

/// R19-R2's other half: a file system that refuses to sync a folder doesn't stop syncing.
#[cfg(unix)]
#[test]
fn a_disk_that_cant_sync_folders_still_syncs() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tmp_dir("no-folder-sync");
    let ph = StoreHost::open(&dir, "phone");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o300)).unwrap();
    let r = engine::run_once(&Pretend::new(), &ph, &ph.cfg());
    assert!(r.problem.is_none(), "{r:?}");
    assert!(ph.state_path.exists());
}
