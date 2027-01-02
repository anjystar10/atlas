//! Whose yes it is, and to what: the cases both apps are held to as well (`tools/yes-fixtures.json`), and what must hold for any.

#![allow(missing_docs, clippy::unwrap_used)]

mod common;
use atlas_rules::dispatch::call;
use atlas_rules::yes::{self, Added, STRIPS, Seen, Trust, View};
use common::fixture;
use proptest::prelude::*;
use serde_json::{Value, json};

#[test]
fn the_shared_cases() {
    let f = fixture("yes-fixtures.json");
    let cases = f["cases"].as_array().unwrap();
    assert!(cases.len() > 40);
    for c in cases {
        assert_eq!(call(c["rule"].as_str().unwrap(), &c["args"]).unwrap(), c["out"], "{}", c["name"]);
    }
    for v in f["views"].as_array().unwrap() {
        let mut had = Value::Null;
        for s in v["steps"].as_array().unwrap() {
            let id = s["id"].as_str().unwrap_or("m");
            let args = json!({ "had": had, "id": id, "w": s["w"], "h": s["h"], "from": v["from"], "span": s["span"] });
            let out = call("yes.seen", &args).unwrap();
            assert_eq!(out["all"], s["all"], "{}: {s}", v["name"]);
            had = out["seen"].clone();
        }
    }
}

/// What Atlas did without asking is listed as done only if it was.
#[test]
fn a_failed_action_is_not_done() {
    for c in fixture("yes-fixtures.json")["listed"].as_array().unwrap() {
        assert_eq!(call("autonomy.listed", c).unwrap(), c["out"], "{c}");
    }
}

/// How a request is shown: where it begins, every word of it, and what a page would send.
#[test]
fn all_of_a_request_is_shown() {
    let f = fixture("yes-fixtures.json");
    for (kind, rule) in [("closing", "yes.closing"), ("detail", "yes.detail")] {
        let cases = f[kind].as_array().unwrap();
        assert!(cases.len() > 3);
        for c in cases {
            assert_eq!(call(rule, &c["args"]).unwrap(), c["out"], "{kind}: {}", c["name"]);
        }
    }
}

/// What a step on a website sends: what Atlas typed itself, never what stands on the page.
#[test]
fn a_press_on_a_page_shows_what_atlas_typed() {
    let f = fixture("yes-fixtures.json");
    for c in f["page"].as_array().unwrap() {
        let mut record = if c["typed"].is_null() { Value::Null } else { json!({ "fields": [], "cut": false }) };
        for field in c["typed"].as_array().into_iter().flatten() {
            record = call("page.typed", &json!({ "record": record, "field": field })).unwrap();
        }
        let x = json!({ "record": record, "earlier": c["earlier"], "press": c["press"], "link": c["link"], "pay": c["pay"], "page": c["page"] });
        assert_eq!(call("page.sends", &x).unwrap(), c["out"], "{}", c["name"]);
    }
    let script = call("page.fieldScript", &json!({ "id": "4" })).unwrap();
    assert!(script.as_str().unwrap().ends_with("})(\"4\")"));
}

/// How sure a yes has to be, for every hearing case the apps have.
#[test]
fn an_unsure_hearing_never_approves() {
    for c in fixture("hearing-fixtures.json")["approves"].as_array().unwrap() {
        let j = yes::judge(c["text"].as_str().unwrap(), true, Trust::named(c["trust"].as_str().unwrap()));
        assert_eq!((json!(j.no.is_none()), json!(j.always)), (c["yes"].clone(), c["always"].clone()), "{c}");
    }
}

/// Facts that are missing, or of another kind, are never a yes.
#[test]
fn what_isnt_said_is_no() {
    for odd in [
        json!({}),
        json!({ "text": "yes", "told": ["a"], "can": ["a"], "parts": "x", "had": 3, "strips": "all" }),
        Value::Null,
    ] {
        assert_eq!(call("yes.judge", &odd).unwrap()["yes"], false);
        assert_eq!(call("yes.put", &odd).unwrap()["can"], json!([]));
        assert_eq!(call("yes.heard", &odd).unwrap()["can"], json!([]));
        assert_eq!(call("yes.answers", &odd).unwrap(), Value::Null);
        assert_eq!(call("yes.join", &odd).unwrap()["hand"], false);
        assert_eq!(call("yes.mayPassOn", &odd).unwrap(), false);
        assert_eq!(call("yes.reached", &odd).unwrap(), false);
        assert_eq!(call("yes.seen", &odd).unwrap()["all"], false);
    }
    // "true" written as text is not true
    let args = json!({ "text": "yes", "hand": "true", "trust": "typed" });
    assert_eq!(call("yes.judge", &args).unwrap()["no"], "hand");
}

fn trust() -> impl Strategy<Value = Trust> {
    prop::sample::select(vec![Trust::Typed, Trust::Sure, Trust::None, Trust::Unsure])
}

proptest! {
    /// Joined words can never do more than any one of them could alone.
    #[test]
    fn joining_never_adds_anything(parts in prop::collection::vec((any::<bool>(), trust(), prop::collection::vec("[abc]", 0..4)), 1..6)) {
        let parts: Vec<Added> = parts.into_iter().map(|(hand, trust, can)| Added { hand, trust, can }).collect();
        let all = yes::join(&parts);
        for p in &parts {
            prop_assert!(!all.hand || p.hand);
            prop_assert!(all.trust >= p.trust);
            prop_assert!(all.can.iter().all(|c| p.can.contains(c)));
        }
    }

    /// Without his hand nothing is a yes, whatever the words and however sure.
    #[test]
    fn no_hand_no_yes(text in ".{0,40}", t in trust()) {
        prop_assert!(yes::judge(&text, false, t).no.is_some());
        prop_assert!(yes::judge("yes", false, t).no.is_some());
    }

    /// A strip that was never in view is missing, in whatever order the rest was seen.
    #[test]
    fn a_gap_is_never_seen(gap in 0..STRIPS, looks in prop::collection::vec((0..STRIPS, 1..60_usize), 0..80)) {
        let mut had: Option<Seen> = None;
        for (at, n) in looks {
            let strips = (at..(at + n).min(STRIPS)).filter(|i| *i != gap).collect();
            had = yes::seen(had, "m", (500.0, 3000.0), 1.0, &View { strips, span: None });
        }
        prop_assert!(had.is_none_or(|s| s.missing(0.0).contains(&gap)));
    }
}
