//! How an answer sounds: the cases the phone and the PC answer too (`tools/voice-stream.json`, `said`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;

#[test]
fn what_a_voice_makes_its_tune_from_gets_through() {
    let all: Value = serde_json::from_str(include_str!("../../../../tools/voice-stream.json")).unwrap();
    let cases = all["said"].as_array().unwrap();
    for c in cases {
        assert_eq!(atlas_rules::plain::spoken(c["t"].as_str().unwrap()), c["said"].as_str().unwrap(), "{c}");
    }
    assert!(cases.len() >= 10);
}
