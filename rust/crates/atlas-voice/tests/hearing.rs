//! How Atlas hears, on the cases the phone (`HearingTest.kt`) and the PC (`hearing.test.mjs`) answer too:
//! `tools/hearing-fixtures.json`.
#![allow(clippy::unwrap_used, clippy::cast_possible_truncation)]

use atlas_voice::{LaptopFail, Trust, drop_wake_leftover, fix_heard, heard_from, laptop_reply, trust_of};
use serde_json::Value;

fn cases(key: &str) -> Vec<Value> {
    let f: Value = serde_json::from_str(include_str!("../../../../tools/hearing-fixtures.json")).unwrap();
    let list = f[key].as_array().unwrap().clone();
    assert!(!list.is_empty(), "{key}");
    list
}

#[test]
fn real_words_are_not_rewritten() {
    for c in cases("fixHeard") {
        let ms = c["speechMs"].as_i64().unwrap_or(10_000) as i32;
        let trust = c["trust"].as_str().map(Trust::named);
        let got = fix_heard(c["text"].as_str(), ms, c["hint"].as_str().unwrap_or(""), trust);
        assert_eq!(got, c["out"].as_str().unwrap(), "{c}");
    }
    for c in cases("wakeLeftover") {
        assert_eq!(drop_wake_leftover(c["text"].as_str().unwrap()), c["out"].as_str().unwrap(), "{c}");
    }
    // the kinds the cases above have no line for
    for (text, out) in [
        ("hey at last.", "Hey Atlas"),
        ("Hey, at last", "Hey, at last"),
        ("OKAY AT LAS set it", "OKAY Atlas, set it"),
        ("hey atlas's what's up", "Hey Atlas, what's up"),
        ("hey alas whatever happens", "hey alas whatever happens"),
        ("yo outlast! send it", "Yo Atlas, send it"),
        ("hi atlassian is down", "hi atlassian is down"),
    ] {
        assert_eq!(fix_heard(Some(text), 10_000, "", None), out, "{text}");
    }
    for (text, out) in [
        ("hey atlas, less. what's up", "What's up"),
        ("Less.", "Less."),
        ("hey las call Ada", "Hey las call Ada"),
        ("hey, lis, call Ada", "Call Ada"),
    ] {
        assert_eq!(drop_wake_leftover(text), out, "{text}");
    }
}

#[test]
fn how_sure_it_was() {
    for c in cases("trust") {
        let h = heard_from(&c["answer"].to_string()).unwrap();
        assert_eq!(h.trust.as_str(), c["trust"], "{}", c["name"]);
        assert_eq!(h.unsure, c["unsure"].as_bool().unwrap(), "{}", c["name"]);
        assert_eq!(trust_of(&c["answer"]).as_str(), c["trust"], "{}", c["name"]);
    }
    assert_eq!(Trust::named("very sure indeed"), Trust::Unsure);
}

#[test]
fn the_laptop_never_makes_it_more_than_a_plain_yes() {
    for c in cases("laptopReply") {
        match laptop_reply(&c["reply"]) {
            Ok(h) => {
                assert_eq!(h.text, c["text"].as_str().unwrap(), "{c}");
                assert_eq!(h.language.as_deref(), c["language"].as_str(), "{c}");
                assert_eq!(h.trust.as_str(), c["trust"], "{c}");
                assert_eq!(h.unsure, h.trust == Trust::Unsure, "{c}");
            }
            Err(LaptopFail::Unsupported) => assert_eq!(c["fails"], "unsupported", "{c}"),
            Err(_) => assert_eq!(c["fails"], "error", "{c}"),
        }
    }
    let busy = serde_json::json!({ "error": "x", "busy": true });
    assert_eq!(laptop_reply(&busy), Err(LaptopFail::Busy));
}
