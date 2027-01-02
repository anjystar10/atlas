//! What a reminder does (`remind.rs`): cases written by hand, and what must hold for any. That the phone's Kotlin and the PC's JavaScript
//! say the same is tested on their side, with random reminders: `RemindRulesTest.kt`, `remind.test.mjs`.

#![allow(missing_docs, clippy::unwrap_used)]

use atlas_rules::dispatch::call;
use proptest::prelude::*;
use serde_json::{Value, json};

const MIN: i64 = 60_000;
const DAY: i64 = 24 * 60 * MIN;
/// 2026-12-28 (a Monday), 08:00 in Lagos.
const MON: i64 = 1_798_441_200_000;

fn ask(rule: &str, mut args: Value, now: i64) -> Value {
    args["now"] = json!(now);
    args["device"] = json!("d1");
    args["tz"] = json!("Africa/Lagos");
    call(rule, &args).unwrap()
}
fn made(title: &str, start: Option<i64>, repeat: &str) -> Value {
    let args = json!({ "id": "t", "title": title, "startAt": start, "durationMin": 30, "priority": "normal", "recurrence": repeat });
    ask("remind.make", args, MON - 10 * MIN)["task"].clone()
}
fn kinds(v: &Value) -> Vec<&str> {
    v["log"].as_array().unwrap().iter().map(|l| l["type"].as_str().unwrap()).collect()
}

#[test]
fn one_is_made() {
    let t = made("  Gym ", Some(MON), "daily");
    assert_eq!((&t["title"], &t["status"], &t["recurrence"]), (&json!("Gym"), &json!("planned"), &json!("daily")));
    assert_eq!((&t["seriesAt"], &t["version"], &t["deviceId"]), (&json!(MON), &json!(1), &json!("d1")));
    // without a time it can't repeat, and an unknown repeat is none
    assert_eq!(made("Gym", None, "daily")["recurrence"], "none");
    assert_eq!(made("Gym", Some(MON), "hourly")["recurrence"], "none");
    assert_eq!(ask("remind.make", json!({ "id": "t", "title": " " }), MON)["error"], "Give the reminder a title.");
    for (given, kept) in [(json!(null), 30), (json!(0), 30), (json!(-3), 30), (json!(1), 5), (json!(9999), 720)] {
        let r = ask("remind.make", json!({ "id": "t", "title": "x", "durationMin": given }), MON);
        assert_eq!(r["task"]["durationMin"], kept);
    }
}

#[test]
fn a_change_touches_only_what_it_names() {
    let mut t = made("Gym", Some(MON), "daily");
    t["remindedAt"] = json!(MON);
    t["newer"] = json!({ "kept": true }); // a field an Atlas to come wrote
    let r = ask("remind.change", json!({ "task": t, "to": { "title": "Swim" } }), MON + MIN);
    assert_eq!(
        (&r["task"]["title"], &r["task"]["remindedAt"], &r["task"]["recurrence"]),
        (&json!("Swim"), &json!(MON), &json!("daily"))
    );
    assert_eq!(
        (&r["task"]["newer"]["kept"], &r["task"]["version"], kinds(&r)),
        (&json!(true), &json!(2), vec!["edited"])
    );
    // another time: it rings again, and the series goes by the new slot
    let r = ask("remind.change", json!({ "task": t, "to": { "startAt": MON + DAY } }), MON + MIN);
    assert_eq!((&r["task"]["remindedAt"], &r["task"]["seriesAt"]), (&Value::Null, &json!(MON + DAY)));
    // no time: it doesn't repeat any more
    let r = ask("remind.change", json!({ "task": t, "to": { "startAt": null } }), MON + MIN);
    assert_eq!((&r["task"]["recurrence"], &r["task"]["seriesAt"]), (&json!("none"), &Value::Null));
    assert_eq!(
        ask("remind.change", json!({ "task": t, "to": { "title": "" } }), MON)["error"],
        "Give the reminder a title."
    );
    assert_eq!(ask("remind.change", json!({ "to": { "title": "x" } }), MON)["error"], "Reminder not found.");
}

#[test]
fn his_answers() {
    let t = made("Gym", Some(MON), "weekdays");
    let r = ask("remind.answer", json!({ "task": t, "kind": "done" }), MON + MIN);
    assert_eq!((&r["task"]["status"], kinds(&r)), (&json!("done"), vec!["done", "created"]));
    assert_eq!((&r["next"]["id"], &r["next"]["seriesId"]), (&json!(format!("t@{}", MON + DAY)), &json!("t")));
    // put off: the slot stays, so the series never drifts
    let late =
        ask("remind.answer", json!({ "task": t, "kind": "delay", "startAt": MON + 90 * MIN }), MON + MIN)["task"]
            .clone();
    assert_eq!((&late["seriesAt"], &late["remindedAt"]), (&json!(MON), &Value::Null));
    assert_eq!(
        ask("remind.answer", json!({ "task": late, "kind": "skipped", "reason": " ill " }), MON + 2 * 60 * MIN)["next"]
            ["startAt"],
        MON + DAY
    );
    // Friday's next is Monday; three days off are counted
    let fri = made("Gym", Some(MON + 4 * DAY), "weekdays");
    assert_eq!(
        ask("remind.answer", json!({ "task": fri, "kind": "done" }), MON + 4 * DAY)["next"]["startAt"],
        MON + 7 * DAY
    );
    let r =
        ask("remind.answer", json!({ "task": made("Pill", Some(MON), "daily"), "kind": "done" }), MON + 3 * DAY + MIN);
    assert_eq!(r["next"]["startAt"], MON + 4 * DAY);
    assert_eq!(r["log"][2]["detail"], "3 past occurrences passed while Atlas was off");
    for (args, words) in [
        (json!({ "task": t, "kind": "delay" }), "Pick a new time."),
        (json!({ "task": t, "kind": "delay", "startAt": MON - DAY }), "The new time is in the past."),
        (json!({ "task": t, "kind": "maybe" }), "Unknown response."),
        (json!({ "kind": "done" }), "Reminder not found."),
    ] {
        assert_eq!(ask("remind.answer", args, MON)["error"], words);
    }
}

#[test]
fn the_next_one_is_made_once() {
    let t = made("Pill", Some(MON), "daily");
    let next = ask("remind.answer", json!({ "task": t, "kind": "done" }), MON)["next"].clone();
    for status in ["planned", "active", "done"] {
        let mut there = next.clone();
        there["status"] = json!(status);
        let r = ask("remind.answer", json!({ "task": t, "kind": "done", "others": [t, there] }), MON);
        assert_eq!(r["next"], Value::Null, "{status}");
    }
    // one of another series is none of its business
    let mut other = next;
    other["id"] = json!("x");
    other["seriesId"] = json!("x");
    assert!(ask("remind.answer", json!({ "task": t, "kind": "done", "others": [other] }), MON)["next"].is_object());
}

#[test]
fn what_is_due() {
    let mut a = made("Now", Some(MON), "daily");
    a["id"] = json!("a");
    let mut b = made("Long ago", Some(MON - 7 * 60 * MIN), "none");
    b["id"] = json!("b");
    let mut c = made("Later", Some(MON + 60 * MIN), "none");
    c["id"] = json!("c");
    let tasks = json!([a, b, c]);
    let r = ask("remind.due", json!({ "tasks": tasks, "off": "PC" }), MON - 20_000);
    assert_eq!((&r["ring"], &r["rung"]), (&json!(["a"]), &json!(["a", "b"])));
    assert_eq!((&r["made"][0]["startAt"], &r["next"]), (&json!(MON + DAY), &json!(MON + 60 * MIN)));
    assert_eq!(r["log"][1]["detail"], "missed: the PC was off at its time");
    // it rang, but that couldn't be saved: not twice, and its series goes on from then
    let r = ask(
        "remind.due",
        json!({ "tasks": tasks, "before": { format!("{MON}:a"): MON }, "off": "phone" }),
        MON + 2 * DAY,
    );
    assert_eq!(r["made"][0]["startAt"], MON + DAY);
    assert!(!r["ring"].as_array().unwrap().contains(&json!("a")));
    assert_eq!(ask("remind.due", json!({}), MON)["next"], Value::Null);
}

fn reminder() -> impl Strategy<Value = Value> {
    let repeat = prop::sample::select(vec!["none", "daily", "weekdays", "weekly"]);
    let status = prop::sample::select(vec!["planned", "planned", "active", "done", "skipped", "cancelled"]);
    (0..6_u8, -40..40_i64, repeat, status, any::<bool>()).prop_map(|(id, h, repeat, status, rung)| {
        let at = MON + h * 47 * MIN;
        let mut t = made("x", Some(at), repeat);
        t["id"] = json!(format!("t{id}"));
        t["status"] = json!(status);
        t["remindedAt"] = if rung { json!(at) } else { Value::Null };
        t
    })
}

proptest! {
    /// Nothing due is left behind, nothing rings that isn't due, and a second look rings nothing.
    #[test]
    fn a_look_finds_all_that_is_due_and_finds_it_once(tasks in prop::collection::vec(reminder(), 0..8)) {
        let mut ids = std::collections::HashSet::new();
        let mut tasks: Vec<Value> = tasks.into_iter().filter(|t| ids.insert(t["id"].to_string())).collect();
        let due = |t: &Value| t["status"] == "planned" && t["remindedAt"].is_null() && t["startAt"].as_i64().unwrap() <= MON + 30_000;
        let should = tasks.iter().filter(|t| due(t)).count();
        let r = ask("remind.due", json!({ "tasks": tasks, "off": "phone" }), MON);
        let rung = r["rung"].as_array().unwrap().clone();
        prop_assert!(rung.len() >= should);
        tasks.extend(r["made"].as_array().unwrap().iter().cloned());
        for t in &mut tasks {
            if rung.contains(&t["id"]) {
                prop_assert!(due(t));
                t["remindedAt"] = json!(MON);
            }
        }
        prop_assert!(!tasks.iter().any(due));
        prop_assert!(r["made"].as_array().unwrap().iter().all(|t| t["startAt"].as_i64().unwrap() > MON));
        let again = ask("remind.due", json!({ "tasks": tasks, "off": "phone" }), MON);
        prop_assert_eq!(&again["rung"], &json!([]));
        prop_assert_eq!(&again["next"], &r["next"]);
    }

    /// Whatever the record holds, an answer comes back: never a crash.
    #[test]
    fn odd_records_do_no_harm(title in ".{0,12}", start in any::<i64>(), version in any::<i32>(), kind in "done|skipped|delay|progress|x") {
        let t = json!({ "id": 7, "title": title, "startAt": start, "version": version, "recurrence": "daily", "durationMin": "x", "seriesAt": start });
        ask("remind.answer", json!({ "task": t, "kind": kind, "startAt": start, "others": [1, null, t] }), MON);
        ask("remind.due", json!({ "tasks": [t, 3, null] }), MON);
    }
}
