//! Proves `atlas_core::store::Store` integrates cleanly with `atlas_sync::engine` and matches
//! `atlas_rules::sync` canonical fingerprints byte-for-byte.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use atlas_core::Secret;
use atlas_core::store::{self, Store};
use atlas_rules::sync as rules;
use atlas_sync::cloud::Pretend;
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
        store.kv_set("deviceId", device_id).unwrap();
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
            state_path: self.state_path.clone(),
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
                        self.store.delete_record(&c.kind, &c.id, 0).map_err(|e| e.words())?;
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
        assert_eq!(store::canonical_json(v), rules::canonical(v), "canonical mismatch on {v}");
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
