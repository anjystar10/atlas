//! CLI harness driving the real Rust phone core (`atlas_core::store::Store` + `atlas_sync::cloud::HttpCloud` +
//! `atlas_sync::engine::run_once`) against a local RPC stand-in URL for the two-device JS ↔ Rust interop test.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use atlas_core::Secret;
use atlas_core::store::Store;
use atlas_rules::sync as rules;
use atlas_sync::cloud::HttpCloud;
use atlas_sync::engine::{self, Applied, Change, Host, Record, RunConfig, Snapshot};
use serde_json::{Map, Value, json};

struct CliHost {
    store: Store,
    now_override: Option<i64>,
    place: PathBuf,
}

impl Host for CliHost {
    fn older(&self) -> Result<HashSet<String>, String> {
        let mut keys = HashSet::new();
        for (id, _) in self.store.list_records("log").map_err(|e| e.words())? {
            keys.insert(format!("log:{id}"));
        }
        Ok(keys)
    }

    fn place(&self) -> String {
        std::fs::read_to_string(&self.place).unwrap_or_default()
    }

    fn save_place(&self, text: &str) -> Result<(), String> {
        self.store.flush_mirror().map_err(|e| e.words())?;
        engine::write_atomic(&self.place, text).map_err(|e| e.to_string())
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
        for msg in self.store.list_chat_messages("main", 120).map_err(|e| e.words())? {
            if let Some(id) = msg.get("id").and_then(Value::as_str) {
                out.push(Record { kind: "chat".to_owned(), id: id.to_owned(), json: msg });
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
                "chat" => {
                    if let Some(v) = c.json {
                        let at = v.get("at").and_then(Value::as_i64).unwrap_or(0);
                        self.store.put_chat_message("main", &c.id, &v, at).map_err(|e| e.words())?;
                    }
                }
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

    fn wall_ms(&self) -> i64 {
        self.now_override.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        })
    }
}

fn next_arg(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next().ok_or_else(|| format!("missing value for {flag}"))
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut db_path: Option<PathBuf> = None;
    let mut state_path: Option<PathBuf> = None;
    let mut mirror_path: Option<PathBuf> = None;
    let mut url: Option<String> = None;
    let mut code: Option<String> = None;
    let mut device = "phone-rust".to_owned();
    let mut now_override: Option<i64> = None;
    let mut puts: Vec<(String, String, String)> = Vec::new();
    let mut dels: Vec<(String, String)> = Vec::new();
    let mut do_sync = false;
    let mut do_dump = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--db" => db_path = Some(PathBuf::from(next_arg(&mut args, "--db")?)),
            "--state" => state_path = Some(PathBuf::from(next_arg(&mut args, "--state")?)),
            "--mirror" => mirror_path = Some(PathBuf::from(next_arg(&mut args, "--mirror")?)),
            "--url" => url = Some(next_arg(&mut args, "--url")?),
            "--code" => code = Some(next_arg(&mut args, "--code")?),
            "--device" => device = next_arg(&mut args, "--device")?,
            "--now" => {
                let raw = next_arg(&mut args, "--now")?;
                now_override = Some(raw.parse::<i64>().map_err(|e| format!("bad --now: {e}"))?);
            }
            "--put" => {
                let kind = next_arg(&mut args, "--put kind")?;
                let id = next_arg(&mut args, "--put id")?;
                let body = next_arg(&mut args, "--put body")?;
                puts.push((kind, id, body));
            }
            "--del" => {
                let kind = next_arg(&mut args, "--del kind")?;
                let id = next_arg(&mut args, "--del id")?;
                dels.push((kind, id));
            }
            "--sync" => do_sync = true,
            "--dump" => do_dump = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    let db = db_path.ok_or("--db is required")?;
    let store = Store::open(&db).map_err(|e| e.words())?;
    store.set_legacy_field("deviceId", &json!(device)).map_err(|e| e.words())?;

    for (kind, id, raw) in puts {
        let val: Value = serde_json::from_str(&raw).map_err(|e| format!("invalid JSON for --put {kind}:{id}: {e}"))?;
        let at = val
            .get("updatedAt")
            .or_else(|| val.get("at"))
            .or_else(|| val.get("createdAt"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        store.put_record(&kind, &id, &val, at, &device).map_err(|e| e.words())?;
    }

    for (kind, id) in dels {
        store.delete_record(&kind, &id).map_err(|e| e.words())?;
    }

    let place = state_path.unwrap_or_else(|| db.with_file_name("sync-state.json"));
    let host = CliHost { store, now_override, place };
    let mut sync_json = Value::Null;

    if do_sync {
        let base_url = url.ok_or("--url is required for --sync")?;
        let raw_code = code.ok_or("--code is required for --sync")?;
        let norm = atlas_sync::normalize(&raw_code).ok_or("invalid sync code")?;
        let cloud = HttpCloud::new(&base_url, "local-test-key");
        let mut presence = Map::new();
        presence.insert("platform".into(), json!("android"));
        presence.insert("name".into(), json!("Rust Phone Test"));
        presence.insert("app".into(), json!("0.12.1-rust"));
        let cfg = RunConfig {
            code: Secret::from(norm),
            me: device,
            presence,
            registered: vec![],
            implicit: vec![],
            boot_base_ms: 1_000,
        };
        let out = engine::run_once(&cloud, &host, &cfg);
        sync_json = json!({
            "text": out.text,
            "got": out.got,
            "put": out.put,
            "again": out.again,
            "pending": out.pending,
            "problem": out.problem.map(|p| json!({"kind": p.kind, "text": p.text})),
            "devices": out.devices,
        });
    }

    if let Some(mp) = mirror_path {
        // the real path: attach the legacy file (it doesn't exist yet, so the store writes it) and flush
        host.store.set_mirror_delay(None);
        host.store.attach_legacy(&mp, now_override.unwrap_or(0)).map_err(|e| e.words())?;
        host.store.flush_mirror().map_err(|e| e.words())?;
    }

    if do_dump {
        let exported = host.store.export_legacy_atlas_state().map_err(|e| e.words())?;
        let out = json!({ "sync": sync_json, "state": exported });
        println!("{}", serde_json::to_string(&out).map_err(|e| e.to_string())?);
    } else if do_sync {
        println!("{}", serde_json::to_string(&json!({ "sync": sync_json })).map_err(|e| e.to_string())?);
    }

    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("phone_sync_cli error: {err}");
        std::process::exit(1);
    }
}
