//! The import's proof over the test rig's seed states (ROADMAP M1: "0 records are lost or changed by the import,
//! proven by fingerprints over every seed state in the test rig"):
//!
//! - every state `tools/seed_state.py` makes (each theme, with and without the alarm case) and the deep rig's odd data
//!   (`tools/deep/seed.py`: many scripts, markup, a 400-character title, an empty-ish one, Zalgo text, emoji ZWJ);
//! - imported read-only: the file's bytes are the same afterwards;
//! - every record's fingerprint (sync's own canonical JSON + SHA-1), per kind and in order, and the whole document,
//!   are the same after the round trip through SQLite, and so is the mirror the store writes;
//! - an edit after that writes one row, and the mirror then holds exactly the edited document.
//!
//! Also the measurements: bytes written per change (whole-file JSON today vs one row in WAL) and FTS5 search over
//! 10,000 records. The emulator measures the same on Android (`.github/workflows/rewrite-p2.yml`).

// test helpers stop loudly on a broken fixture, as the tests themselves do
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use atlas_core::store::{Attach, Mirror, Store, fingerprint};
use serde_json::{Value, json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("atlas-seeds-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const NOW: &str = "1797000000000";

/// Every seed state: (name, path of an atlas-state.json).
fn seeds() -> Vec<(String, PathBuf)> {
    let out = tmp("gen");
    let themes = ["dark", "midnight", "graphite", "forest", "indigo"];
    let mut all = Vec::new();
    for t in themes {
        for theme in [t.to_owned(), format!("{t}-alarm")] {
            let p = out.join(format!("{theme}.json"));
            let st = Command::new("python3")
                .env("PYTHONUTF8", "1") // the seeds hold every script; Windows' default code page can't write them
                .arg(repo().join("tools/seed_state.py"))
                .args([NOW, &theme])
                .arg(&p)
                .status()
                .expect("python3 runs tools/seed_state.py (the proof needs it)");
            assert!(st.success(), "seed_state.py {theme}");
            all.push((format!("seed_state {theme}"), p));
        }
    }
    let deep = out.join("deep");
    let st = Command::new("python3")
        .env("PYTHONUTF8", "1")
        .arg(repo().join("tools/deep/seed.py"))
        .arg(NOW)
        .arg(&deep)
        .status()
        .unwrap();
    assert!(st.success(), "deep/seed.py");
    all.push(("deep rig".to_owned(), deep.join("atlas-state.json")));
    all
}

fn fps(doc: &Value, field: &str) -> Vec<String> {
    doc[field].as_array().map(|a| a.iter().map(fingerprint).collect()).unwrap_or_default()
}

#[test]
fn every_seed_state_round_trips_with_nothing_lost_or_changed() {
    let seeds = seeds();
    assert_eq!(seeds.len(), 11);
    for (name, src) in seeds {
        let dir = tmp(&name.replace(' ', "-"));
        let path = dir.join("atlas-state.json");
        std::fs::copy(&src, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let original: Value = serde_json::from_slice(&bytes).unwrap();

        let store = Store::open(dir.join("atlas.db")).unwrap();
        store.set_mirror_delay(None);
        let r = store.attach_legacy(&path, 1).unwrap();
        assert_eq!(r.action, Attach::Imported, "{name}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{name}: the original is untouched");
        assert_eq!(r.fingerprint, fingerprint(&original), "{name}: whole-document fingerprint");

        let back = store.export_legacy_atlas_state().unwrap();
        for field in ["tasks", "log", "memories"] {
            let (want, got) = (fps(&original, field), fps(&back, field));
            assert!(!want.is_empty() || field != "tasks", "{name}: the seed has tasks");
            assert_eq!(got, want, "{name}: {field}: every record's fingerprint, in order");
        }
        assert_eq!(fingerprint(&back["settings"]), fingerprint(&original["settings"]), "{name}: settings");
        assert_eq!(back, original, "{name}: the parsed document");
        assert_eq!(
            back.as_object().unwrap().keys().collect::<Vec<_>>(),
            original.as_object().unwrap().keys().collect::<Vec<_>>(),
            "{name}: top-level field order"
        );

        // a second start finds its own copy; an edit is one row and the mirror then holds exactly the edit
        assert_eq!(store.attach_legacy(&path, 2).unwrap().action, Attach::Current, "{name}");
        let mut edited = original.clone();
        edited["tasks"][0]["title"] = json!("edited after the import ✓");
        let rep = store.save_legacy_state(&edited).unwrap();
        assert_eq!((rep.rows_written, rep.rows_deleted), (1, 0), "{name}");
        assert!(matches!(store.flush_mirror().unwrap(), Mirror::Written(_)), "{name}");
        let mirrored: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(mirrored, edited, "{name}: the mirror");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_deep_rig_chat_is_searchable_in_every_script() {
    let dir = tmp("chat");
    let st = Command::new("python3")
        .env("PYTHONUTF8", "1")
        .arg(repo().join("tools/deep/seed.py"))
        .arg(NOW)
        .arg(&dir)
        .status()
        .unwrap();
    assert!(st.success());
    let chat: Vec<Value> = serde_json::from_slice(&std::fs::read(dir.join("chat.json")).unwrap()).unwrap();
    let store = Store::open_in_memory().unwrap();
    for m in &chat {
        store.put_chat_message("main", m["id"].as_str().unwrap(), m, 0).unwrap();
    }
    let back = store.list_chat_messages("main", 1000).unwrap();
    assert_eq!(back, chat, "every message, in order");
    for q in
        ["Ünïcødé", "unic", "cafe", "漢字のリマインダー", "اتصل", "עברית", "हिन्दी", "family", "DROP TABLE", "<script>"]
    {
        assert!(!store.search(q, Some("chat"), 5).unwrap().is_empty(), "{q}");
    }
}

#[test]
fn measure_bytes_per_change_and_search_over_10k() {
    let dir = tmp("measure");
    let path = dir.join("atlas-state.json");
    // a realistic large state: 10,000 records across tasks, memories and the Log
    let mut tasks = Vec::new();
    let mut memories = Vec::new();
    let mut log = Vec::new();
    for i in 0..10_000 {
        match i % 3 {
            0 => tasks.push(json!({"id": format!("t{i}"), "title": format!("Task {i} for the week"), "notes": "routine",
                                   "status": "planned", "createdAt": i, "updatedAt": i})),
            1 => memories.push(json!({"id": format!("m{i}"), "text": format!("Remember fact number {i} about the project"),
                                      "createdAt": i})),
            _ => log.push(json!({"id": format!("l{i}"), "at": i, "type": "note", "title": format!("Log {i}"), "detail": "checked in"})),
        }
    }
    memories.push(json!({"id": "needle", "text": "the quantum bicycle needle", "createdAt": 1}));
    let doc = json!({"schema": 1, "deviceId": "d", "settings": {"name": "A"}, "tasks": tasks, "log": log, "memories": memories});
    let file_bytes = serde_json::to_vec(&doc).unwrap().len();
    std::fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let store = Store::open(dir.join("atlas.db")).unwrap();
    store.set_mirror_delay(None);
    store.attach_legacy(&path, 1).unwrap();

    // bytes per change: checkpoint the WAL, change one field of one task, see how much the WAL grew
    let wal = dir.join("atlas.db-wal");
    {
        let c = rusqlite_checkpoint(&dir.join("atlas.db"));
        assert!(c);
    }
    let before = std::fs::metadata(&wal).map_or(0, |m| m.len());
    let mut edited = doc.clone();
    edited["tasks"][5]["status"] = json!("done");
    let t0 = Instant::now();
    let rep = store.save_legacy_state(&edited).unwrap();
    let save_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(rep.rows_written, 1);
    let wal_bytes = std::fs::metadata(&wal).map_or(0, |m| m.len()) - before;

    // FTS over the 10,000 (+1): best of 5, as a cold first query includes loading the index pages
    let mut best = f64::MAX;
    for _ in 0..5 {
        let t = Instant::now();
        let hits = store.search("quantum bicycle", None, 10).unwrap();
        best = best.min(t.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "needle");
    }
    let t = Instant::now();
    let many = store.search("fact", Some("memory"), 20).unwrap();
    let common_ms = t.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(many.len(), 20);
    println!(
        "MEASURE: records=10001 legacy_file_bytes_per_change={file_bytes} wal_bytes_per_change={wal_bytes} \
         save_ms={save_ms:.1} fts_rare_best_ms={best:.2} fts_common_ms={common_ms:.2}"
    );
    println!("MEASURE: {}, folder_sync={:?}", cost_of_full(&dir), atlas_core::disk::sync_folder(&dir));
    // the ROADMAP's bar is 50 ms on the emulator; on a desktop debug build it is far below
    assert!(best < 50.0, "{best} ms");
    assert!(wal_bytes < file_bytes as u64 / 10, "one row, not the file: {wal_bytes} vs {file_bytes}");
}

/// What `synchronous = FULL` adds to a save (R19-R1): the same small commit, 200 times each way, alternating, with SQLite's
/// own setting as the only difference. Milliseconds per commit: median and 95th percentile.
fn cost_of_full(dir: &Path) -> String {
    let c = rusqlite::Connection::open(dir.join("cost.db")).unwrap();
    c.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE t (id INTEGER PRIMARY KEY, body TEXT NOT NULL);").unwrap();
    let body = "x".repeat(400);
    let mut ms = [Vec::new(), Vec::new()];
    for i in 0..400 {
        let which = i % 2;
        c.execute_batch(["PRAGMA synchronous = NORMAL;", "PRAGMA synchronous = FULL;"][which]).unwrap();
        let t = Instant::now();
        c.execute("INSERT INTO t(body) VALUES (?1)", [&body]).unwrap();
        ms[which].push(t.elapsed().as_secs_f64() * 1000.0);
    }
    for v in &mut ms {
        v.sort_by(f64::total_cmp);
    }
    format!(
        "commit_ms normal p50={:.2} p95={:.2}, full p50={:.2} p95={:.2}",
        ms[0][100], ms[0][190], ms[1][100], ms[1][190]
    )
}

/// A WAL checkpoint through a second connection (the store's own is busy only inside calls).
fn rusqlite_checkpoint(db: &Path) -> bool {
    let c = rusqlite::Connection::open(db).unwrap();
    c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").is_ok()
}
