//! `tools/sync-fixtures.json` through the Rust sync plan: stamping (edits and tombstones), conflicts, the pull
//! position, batching, problems, the shared profile and the untouched-profile rule, record fingerprints, and
//! "Share My AI Keys".

#![allow(missing_docs, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

mod common;
use atlas_rules::sync::{self as s, Local};
use common::{Report, cases, fixture, strs};
use serde_json::{Map, Value, json};

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// The hand-written cases of `key` and the generated ones (`generated`, made by desktop/test/make-scan3-fixtures.mjs).
fn both<'a>(fx: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    cases(fx, key).iter().chain(cases(&fx["generated"], key))
}

#[test]
fn sync_plan_matches_every_case() {
    let fx = fixture("sync-fixtures.json");
    let mut r = Report::default();
    for c in both(&fx, "stamp") {
        let mut sent = obj(&c["sent"]);
        let mut dirty = obj(&c["dirty"]);
        let local: Vec<(String, Local)> = obj(&c["local"])
            .iter()
            .map(|(k, l)| {
                (k.clone(), Local { fp: l["fp"].as_str().unwrap().into(), own_time: l["ownTime"].as_f64().unwrap() })
            })
            .collect();
        let gone: Vec<(String, f64)> =
            obj(&c["gone"]).iter().map(|(k, at)| (k.clone(), at.as_f64().unwrap())).collect();
        s::stamp(
            &mut sent,
            &mut dirty,
            &local,
            &gone,
            c["now"].as_f64().unwrap(),
            c["first"].as_bool().unwrap(),
            &strs(&c["skip"]),
            &strs(&c["extraImplicit"]),
        );
        r.eq(&format!("stamp sent: {}", c["name"]), &c["expectSent"], &Value::Object(sent));
        r.eq(&format!("stamp dirty: {}", c["name"]), &c["expectDirty"], &Value::Object(dirty));
    }
    for c in cases(&fx, "threadNotes") {
        let thread: Value = serde_json::from_str(c["json"].as_str().unwrap()).unwrap();
        let name = c["name"].as_str().unwrap();
        r.eq(&format!("threadNotes fp: {name}"), &c["fp"], &json!(s::fingerprint(&s::canonical(&thread))));
        r.eq(
            &format!("threadNotes: {name}"),
            &c["same"],
            &json!(s::noted_with_links(c["sent"].as_str().unwrap(), &thread)),
        );
    }
    for c in both(&fx, "mineWins") {
        let got = s::mine_wins(
            c["myAt"].as_f64().unwrap(),
            c["me"].as_str().unwrap(),
            c["theirAt"].as_f64().unwrap(),
            c["theirDevice"].as_str().unwrap(),
        );
        r.eq(&format!("mineWins {c}"), &c["wins"], &json!(got));
    }
    for c in both(&fx, "advance") {
        let recent: Vec<(f64, f64)> =
            c["recent"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
        let (cur, keep) = s::advance(c["cursor"].as_f64().unwrap(), &recent, c["now"].as_f64().unwrap());
        r.eq(&format!("advance cursor: {}", c["name"]), &c["expectCursor"], &json!(cur));
        r.eq(
            &format!("advance recent: {}", c["name"]),
            &c["expectRecent"],
            &json!(keep.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>()),
        );
    }
    for c in both(&fx, "alreadyTaken") {
        r.eq(
            &format!("alreadyTaken {c}"),
            &c["want"],
            &json!(s::already_taken(c["seen"].as_f64().unwrap(), c["rev"].as_f64().unwrap())),
        );
    }
    for c in both(&fx, "batches") {
        let sizes: Vec<usize> = c["sizes"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap() as usize).collect();
        r.eq(&format!("batches {}", c["name"]), &c["expect"], &json!(s::batches(&sizes)));
    }
    for c in cases(&fx, "problem") {
        let p = s::problem(c["status"].as_i64().unwrap(), c["body"].as_str().unwrap());
        r.eq(
            &format!("problem {} {}", c["status"], c["body"]),
            &c["expect"],
            &json!({ "kind": p.kind, "text": p.text, "fix": p.fix }),
        );
    }
    for c in cases(&fx, "profileOf") {
        r.eq(&format!("profileOf {}", c["settings"]), &c["expect"], &s::profile_of(&c["settings"]));
    }
    for c in cases(&fx, "profileFields") {
        r.eq(&format!("profileFields {}", c["rec"]), &c["expect"], &s::profile_fields(&c["rec"]));
    }
    for c in both(&fx, "presenceDue") {
        r.eq(
            &format!("presenceDue {c}"),
            &c["want"],
            &json!(s::presence_due(c["last"].as_f64().unwrap(), c["now"].as_f64().unwrap())),
        );
    }
    for c in cases(&fx, "untouchedProfile") {
        r.eq(&format!("untouchedProfile {}", c["name"]), &c["want"], &json!(s::untouched_profile(&c["profile"])));
    }
    for c in cases(&fx, "canonical") {
        let canon = s::canonical_text(c["json"].as_str().unwrap());
        r.eq(&format!("canonical {}", c["json"]), &c["canonical"], &json!(canon));
        r.eq(&format!("sha1 {}", c["json"]), &c["sha1"], &json!(canon.map(|t| s::fingerprint(&t))));
        // the same answer from a parsed record, when it can be parsed (Rust strings can't hold a lone surrogate)
        if let Ok(v) = serde_json::from_str::<Value>(c["json"].as_str().unwrap()) {
            r.eq(&format!("canonical(value) {}", c["json"]), &c["canonical"], &json!(s::canonical(&v)));
        }
    }
    let ks = &fx["keyshare"];
    for c in cases(ks, "fingerprints") {
        r.eq(&format!("fingerprint {}", c[0]), &c[1], &json!(s::key_fingerprint(c[0].as_str().unwrap())));
    }
    for c in cases(ks, "merge") {
        r.eq(&format!("keys merge {}", c["name"]), &c["expect"], &s::keys_merge(&c["a"], &c["b"]));
    }
    for c in cases(ks, "present") {
        r.eq(&format!("keys present {}", c["name"]), &c["expect"], &json!(s::keys_present(&c["rec"])));
    }
    for c in cases(ks, "observe") {
        r.eq(
            &format!("keys observe {}", c["name"]),
            &c["expect"],
            &s::keys_observe(&c["rec"], &strs(&c["seen"]), &strs(&c["now"]), c["at"].as_f64().unwrap()),
        );
    }
    r.done("sync plan");
}

#[test]
fn deep_or_lenient_json_text_is_not_json() {
    // a synced record nested thousands deep must not overflow the stack (an abort no one can catch; JSON.parse takes
    // it): on a 1 MB thread, like the phone's, the parser gives up with None
    let deep = format!("{}1{}", "[".repeat(5000), "]".repeat(5000));
    let r = std::thread::Builder::new().stack_size(1 << 20).spawn(move || s::canonical_text(&deep)).unwrap().join();
    assert_eq!(r.ok(), Some(None));
    let ok = format!("{}1{}", "[".repeat(100), "]".repeat(100));
    assert!(s::canonical_text(&ok).is_some(), "ordinary nesting still reads");
    // numbers JSON.parse rejects
    for t in ["+5", "01", "1.", ".5", "-", "1e", "1e+", "-01", "[01]", "{\"a\":+1}"] {
        assert_eq!(s::canonical_text(t), None, "{t:?} is not JSON");
    }
    for t in ["0", "-0", "1.5", "1e5", "-2.5E-3", "[10,0.1]"] {
        assert!(s::canonical_text(t).is_some(), "{t:?} is JSON");
    }
}

/// KEPT-R1: sync's place is only used with the records it was saved for, or later ones.
#[test]
fn a_place_is_never_used_with_older_records() {
    use atlas_rules::sync::{next_mark, same_records};
    assert!(same_records(0, 0), "both from before the marks");
    assert!(same_records(5, 5) && same_records(5, 9));
    assert!(!same_records(5, 4), "an older database, or a backup");
    assert!(!same_records(5, 0) && !same_records(0, 5), "only one has a mark");
    for (place, records, now) in [(0, 0, 7), (9, 3, 7), (3, 9, 7), (9, 9, 9), (i64::MAX, 0, 1)] {
        let next = next_mark(place, records, now);
        assert!(next >= now && (next > place || place == i64::MAX) && next > records);
        assert!(same_records(next, next) && (place == 0 || same_records(place, next)));
    }
}
