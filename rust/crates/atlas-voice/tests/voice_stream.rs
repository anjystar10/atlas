//! Where a reply is cut to be spoken: the cases the phone and the PC answer too (`tools/voice-stream.json`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use atlas_voice::{chunks, pauses, sentences};
use serde_json::{Value, json};

#[test]
fn sentences_pieces_and_pauses_are_the_phones_and_the_pcs() {
    let all: Value = serde_json::from_str(include_str!("../../../../tools/voice-stream.json")).unwrap();
    let list = |name: &str| all[name].as_array().unwrap().clone();
    let text = |c: &Value, name: &str| c[name].as_str().unwrap().to_owned();
    let size = |c: &Value, name: &str| usize::try_from(c[name].as_u64().unwrap()).unwrap();
    for c in list("split") {
        assert_eq!(json!(sentences(&text(&c, "s"))), c["out"], "{c}");
    }
    for c in list("chunks") {
        let rest = size(&c, "rest");
        assert_eq!(json!(chunks(&text(&c, "t"), size(&c, "limit"), rest, rest)), c["out"], "{c}");
    }
    for c in list("pauses") {
        let s = text(&c, "s");
        let mut ends = pauses::strong(&s);
        ends.push(s.len());
        let begins = std::iter::once(0).chain(ends.iter().copied());
        let pieces: Vec<&str> = begins.zip(&ends).map(|(a, &b)| s[a..b].trim()).collect();
        assert_eq!(json!(pieces), c["pieces"], "{c}");
    }
    assert!(list("split").len() >= 4 && list("chunks").len() >= 2 && list("pauses").len() >= 15);
}
