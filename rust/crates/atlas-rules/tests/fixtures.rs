//! The oracle: every case in `tools/bots2-fixtures.json` that this crate implements, run through the Rust rule.
//! The same file drives `desktop/test/logic.test.mjs` (PC) and `CrewTest.kt` (phone), so passing here means the three
//! implementations agree on every recorded case.

use atlas_rules::{Said, consent, user_said};
use serde_json::Value;
use std::path::Path;

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn cases<'a>(fx: &'a Value, key: &str) -> &'a [Value] {
    fx[key].as_array().unwrap_or_else(|| panic!("fixture has no {key:?} list"))
}

/// Fails once, listing every case that differs, so a regression shows its whole extent.
fn report(rule: &str, total: usize, failures: &[String]) {
    assert!(total > 0, "{rule}: no cases found");
    assert!(failures.is_empty(), "{rule}: {} of {total} cases differ:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn consent_matches_every_case() {
    let fx = fixture("bots2-fixtures.json");
    let all = cases(&fx, "consent");
    let mut failures = Vec::new();
    for case in all {
        let text = case["text"].as_str().unwrap();
        let want = &case["out"];
        let got = consent(text);
        let same = want["yes"].as_bool() == Some(got.yes)
            && want["always"].as_bool() == Some(got.always)
            && want["why"].as_str() == Some(got.why);
        if !same {
            failures.push(format!("  {text:?}: want {want}, got {got:?}"));
        }
    }
    report("consent", all.len(), &failures);
}

#[test]
fn user_said_matches_every_case() {
    let fx = fixture("bots2-fixtures.json");
    let all = cases(&fx, "userSaid");
    let mut failures = Vec::new();
    for case in all {
        let text = case["text"].as_str().unwrap();
        let want = case["out"].as_str();
        let got = user_said(text).map(Said::as_str);
        if want != got {
            failures.push(format!("  {text:?}: want {want:?}, got {got:?}"));
        }
    }
    report("userSaid", all.len(), &failures);
}
