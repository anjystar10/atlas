//! The rule for which request a yes answers, against the cases the PC's `approvalid.js` made and both apps are held to.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use atlas_agents::askid::{Answer, detail_of, fingerprint, fits, judge, sha256};
use serde_json::Value;

fn n(v: &Value) -> usize {
    usize::try_from(v.as_u64().unwrap()).unwrap()
}

#[test]
fn hashes_what_is_shown_and_what_each_answer_means_match_the_shared_fixtures() {
    let all: Value = serde_json::from_str(include_str!("../../../../tools/link-fixtures.json")).unwrap();
    let f = &all["approvals"];
    let cases = |k: &str| f[k].as_array().filter(|a| !a.is_empty()).expect(k).clone();
    let s = |c: &Value, k: &str| c[k].as_str().unwrap().to_owned();
    for c in cases("sha256") {
        assert_eq!(sha256(&s(&c, "text")), s(&c, "hex"));
    }
    for c in cases("fingerprints") {
        assert_eq!(fingerprint(&s(&c, "what"), &s(&c, "detail"), &s(&c, "action")), s(&c, "fp"), "{c}");
    }
    for c in cases("details") {
        let got = detail_of(c["tool"].as_str(), Some(&c["args"]), &s(&c, "what"), &s(&c, "extra"));
        assert_eq!(got, s(&c, "detail"), "{}", c["tool"]);
    }
    for c in cases("fits") {
        assert_eq!(fits(&"x".repeat(n(&c["what"])), &"y".repeat(n(&c["detail"]))), c["fits"], "{c}");
    }
    for c in cases("answers") {
        let waiting = c["waiting"].as_object().map(|w| {
            (w["req"].as_str().unwrap().to_owned(), w["fp"].as_str().unwrap().to_owned())
        });
        let want = match c["out"].as_str().unwrap() {
            "none" => Answer::None,
            "deny" => Answer::Deny,
            "unnamed" => Answer::Unnamed,
            "approve" => Answer::Approve,
            "changed" => Answer::Changed,
            other => panic!("a new answer the Rust rule doesn't know: {other}"),
        };
        assert_eq!(judge(waiting.as_ref(), &c["m"]), want, "{}", c["m"]);
    }
}
