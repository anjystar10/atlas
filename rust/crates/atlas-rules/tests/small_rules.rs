//! The smaller shared rules through Rust: UI shape (rows), attachments (`tools/attach-fixtures.json`), Device Link
//! inputs (`tools/link-fixtures.json`), updates (`tools/updates-fixtures.json`) and what's around
//! (`tools/around-fixtures.json`), plus the cases the JS and Kotlin tests write inline.

#![allow(
    missing_docs,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::unnecessary_wraps
)]

mod common;
use atlas_rules::uishape::{self, Row, Segment};
use atlas_rules::{around, attach, link, updates};
use common::{Report, cases, fixture, strs};
use serde_json::{Value, json};

fn row(key: &str, value: &str, tone: &'static str) -> Option<Row> {
    Some(Row { key: key.into(), value: value.into(), tone })
}

#[test]
fn uishape_rows_follow_both_apps_tests() {
    assert_eq!(uishape::row("Now: Code Atlas"), row("Now", "Code Atlas", "now"));
    assert_eq!(uishape::row("23:30 stretch"), row("23:30", "stretch", "time"));
    assert_eq!(uishape::row("- **Blocked:** Fix bike"), row("Blocked", "Fix bike", "alert"));
    assert_eq!(uishape::row("• 8.05 – Gym").unwrap().key, "8:05");
    assert_eq!(uishape::row("Done today: 1").unwrap().tone, "done");
    for l in [
        "Here's your day:",
        "Added stretch for today at 23:30 and an alarm will ring then.",
        "https://example.com/page",
        "This sentence has far too many words before its colon: really",
        "",
    ] {
        assert_eq!(uishape::row(l), None, "{l}");
    }
    let segs = uishape::split(
        "One thing needs you, the rest is on track.\nNeeds your answer: Read 20 pages\nNow: Code Atlas\n23:23 Gym\n23:30 stretch\nBlocked: Fix bike\nDone today: 1",
        3,
    );
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0], Segment::Text("One thing needs you, the rest is on track.".into()));
    let Segment::Rows(rows) = &segs[1] else { panic!("rows") };
    assert_eq!(
        rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(),
        ["Needs your answer", "Now", "23:23", "23:30", "Blocked", "Done today"]
    );
    let two = "Sure.\nNow: Code Atlas\nNext: Gym\nThat's it.";
    assert_eq!(uishape::split(two, 3), vec![Segment::Text(two.into())]);
    let code = "```\na: 1\nb: 2\nc: 3\n```";
    assert_eq!(uishape::split(code, 3), vec![Segment::Text(code.into())]);
    let tail = uishape::split("Lead\nA: 1\nB: 2\nC: 3\n\nWant me to move anything?", 3);
    assert_eq!(tail.len(), 3);
    assert_eq!(tail[2], Segment::Text("Want me to move anything?".into()));
}

#[test]
fn attachments_match_every_case() {
    let fx = fixture("attach-fixtures.json");
    let mut r = Report::default();
    for c in cases(&fx, "kinds") {
        r.eq(&format!("kind {c}"), &c[2], &json!(attach::kind(c[0].as_str().unwrap(), c[1].as_str().unwrap())));
    }
    for c in cases(&fx, "routes") {
        let got = attach::route(
            c[0].as_str().unwrap(),
            c[1].as_f64().unwrap(),
            c[2].as_str().unwrap(),
            c[3].as_f64().unwrap(),
        );
        r.eq(&format!("route {c}"), &c[4], &json!(got));
        let service = if c[2] == "gemini" { "Gemini" } else { "Claude" };
        let note = attach::note(c[0].as_str().unwrap(), got, service);
        r.check((got == "native" || got == "text") == note.is_empty(), || format!("  note for {got}: {note:?}"));
    }
    r.done("attach");
    let text = (0..500).map(|i| format!("line {i} {}", "x".repeat(i % 37))).collect::<Vec<_>>().join("\n");
    let units: Vec<u16> = text.encode_utf16().collect();
    let starts = attach::chunk_starts(&text, 1000);
    assert_eq!(starts[0], 0);
    for w in starts.windows(2) {
        assert!(w[1] > w[0] && w[1] - w[0] <= 1000);
        assert_eq!(units[w[1] - 1], u16::from(b'\n'));
    }
    assert!(units.len() - starts[starts.len() - 1] <= 1000);
    assert_eq!(attach::chunk_starts("short", 1000), vec![0]);
    let mut b = vec![0u8, 1, 2];
    b.extend(b"Hello world");
    b.extend([0, 255]);
    b.extend(b"abc");
    b.push(7);
    b.extend(b"Version 2.1");
    assert_eq!(attach::strings(&b, 5, 4000), "Hello world Version 2.1");
    assert_eq!(attach::size_text(1536.0), "1 KB");
    assert_eq!(attach::size_text(3.5 * attach::MB as f64), "3.5 MB");
}

#[test]
fn link_inputs_match_every_case() {
    let fx = fixture("link-fixtures.json");
    let mut r = Report::default();
    for c in cases(&fx, "inputs") {
        let got =
            link::input_plan(&c["input"], c["w"].as_i64().unwrap(), c["h"].as_i64().unwrap()).unwrap_or(Value::Null);
        r.eq(&format!("inputPlan {c}"), &c["plan"], &got);
    }
    let me = fx["message"]["to"].as_str().unwrap();
    r.check(link::accept(&fx["message"], me), || "  accept the fixture message".into());
    r.check(!link::accept(&fx["message"], "someone-else"), || "  refuse a message for another device".into());
    r.check(!link::accept(&json!({ "v": 2, "k": "task", "id": "x" }), me), || "  refuse another version".into());
    r.check(link::accept(&json!({ "v": 1, "k": "task", "id": "x", "to": "*" }), me), || "  accept a broadcast".into());
    r.check(
        link::to_fraction(5.0, 5.0, 0.0, 10.0).is_none()
            && link::to_fraction(5.0, 2.5, 10.0, 10.0) == Some((0.5, 0.25)),
        || "  toFraction".into(),
    );
    r.check(link::pieces("abcdefg", 3) == vec!["abc", "def", "g"] && link::pieces("", 3) == vec![""], || {
        "  pieces".into()
    });
    r.done("link");
}

#[test]
fn updates_match_every_case() {
    let fx = fixture("updates-fixtures.json");
    let cl_src: Value = fixture("updates-changelog-fixture.json");
    let cl = updates::parse_changelog(&Value::String(cl_src.to_string()));
    let mut r = Report::default();
    for c in cases(&fx, "compare") {
        r.eq(
            &format!("compare {c}"),
            &c["r"],
            &json!(updates::compare_versions(c["a"].as_str().unwrap(), c["b"].as_str().unwrap())),
        );
    }
    for c in cases(&fx, "launch") {
        let (kind, from) =
            updates::launch_state(c["last"].as_str(), c["current"].as_str().unwrap(), c["hadData"].as_bool().unwrap());
        r.eq(&format!("launch {c}"), &c["out"], &json!({ "kind": kind, "from": from }));
    }
    for c in cases(&fx, "messages") {
        let got = updates::updated_message(
            &cl,
            c["from"].as_str(),
            c["to"].as_str().unwrap(),
            c["where"].as_str().unwrap_or(""),
        );
        r.eq(&format!("message {} → {}", c["from"], c["to"]), &c["out"], &json!(got));
    }
    for c in cases(&fx, "newer") {
        r.eq(&format!("newer {c}"), &c["r"], &json!(updates::is_newer(&c["latest"], &c["installed"])));
    }
    for c in cases(&fx, "latest") {
        r.eq(&format!("latest {}", c["in"]), &c["out"], &updates::parse_latest(&c["in"]).unwrap_or(Value::Null));
    }
    for c in cases(&fx, "brief") {
        let got = updates::brief_lines(&cl, &c["s"], 0.0);
        r.check(got.join("\n").chars().count() <= updates::BRIEF_MAX + 2, || "  brief too long".into());
        r.eq(&format!("brief {}", c["s"]), &c["out"], &json!(got));
    }
    r.done("updates");
}

#[test]
fn around_matches_every_case() {
    let fx = fixture("around-fixtures.json");
    let mut r = Report::default();
    for c in cases(&fx, "cases") {
        r.eq(&format!("nowLine {}", c["name"]), &c["nowLine"], &json!(around::now_line(&c["facts"])));
        let alerts: Vec<Value> =
            around::alerts(&c["facts"], &c["ctx"]).iter().map(|a| json!({ "key": a.key, "text": a.text })).collect();
        r.eq(&format!("alerts {}", c["name"]), &c["alerts"], &json!(alerts));
    }
    for c in cases(&fx, "markNew") {
        let list: Vec<around::Alert> = c["list"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| around::Alert { key: a["key"].as_str().unwrap().into(), text: a["text"].as_str().unwrap().into() })
            .collect();
        let (lines, seen) = around::mark_new(&list, &strs(&c["seen"]));
        r.eq(&format!("markNew {c}"), &c["out"], &json!({ "lines": lines, "seen": seen }));
    }
    r.done("around");
    // the brief section stays under its limit, says the battery and the trading bot, and is NEW only once
    let f = json!({ "time": "Wednesday 18 November 2026, 02:30", "zone": "Africa/Lagos", "battery": 4, "charging": false, "network": "none",
        "dnd": true, "audio": "bluetooth", "foreground": "A very long application name that goes on and on and on", "notifications": 42,
        "storageFreeGb": 0.2, "thermal": "very hot", "cpu": 99, "ram": 97, "gpu": 95 });
    let c = json!({ "botsRunning": 3, "tradingRunning": true });
    let (lines, seen) = around::section(&f, &c, &[]);
    assert!(lines.join("\n").chars().count() <= around::SECTION_MAX);
    assert!(lines[0].starts_with("Now: "));
    assert!(lines.iter().any(|l| l.contains("Battery at 4%") && l.contains("trading bot") && l.contains("NEW")));
    assert_eq!(seen, ["battery-low", "offline", "storage", "thermal", "load"]);
    assert!(!around::section(&f, &c, &seen).0.iter().any(|l| l.contains("NEW")), "told once");
    assert_eq!(
        around::detail(
            &json!({ "battery": 50, "charging": true, "notifications": 2, "notifApps": ["WhatsApp", "Gmail"], "nextAlarm": "07:00" })
        ),
        "Battery: 50%, charging\nNotifications: 2 (WhatsApp, Gmail)\nNext alarm: 07:00"
    );
    assert_eq!(around::detail(&json!({})), "Nothing known about the surroundings right now.");
}

#[test]
fn awareness_picks_and_caps_like_both_apps() {
    let refs: Vec<String> = ["bot:4f2a9c11-aaaa", "laptop:77aa0011", "chat3"].iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(around::pick(&refs[..1], None), Some(0));
    assert_eq!(around::pick(&refs[..1], Some("")), Some(0));
    assert_eq!(around::pick(&refs[..2], None), None, "with several waiting, a plain yes is unclear");
    assert_eq!(around::pick(&refs, Some("laptop:77aa0011")), Some(1));
    assert_eq!(around::pick(&refs, Some("chat3")), Some(2));
    assert_eq!(around::pick(&refs, Some("bot:4f2a9c11")), Some(0));
    assert_eq!(around::pick(&refs, Some("bot:4f")), None, "too short a prefix doesn't guess");
    assert_eq!(around::pick(&refs[..2], Some("nope:zzzz9999")), None);
    let long = (1..=400).map(|i| format!("- line {i} with some words in it")).collect::<Vec<_>>().join("\n");
    let c = around::cap(&long, 500);
    assert!(c.chars().count() <= 502 && c.ends_with("\n…"));
    assert!(c.trim_end_matches("\n…").lines().all(|l| l.starts_with("- line ")));
    assert_eq!(around::cap("short", 500), "short");
}

#[test]
fn chunk_starts_is_linear_and_unchanged() {
    // attachrules.js / AttachRules.kt verbatim: lastIndexOf('\n', next - 1) from each cut
    fn reference(text: &str, size: usize) -> Vec<usize> {
        let u: Vec<u16> = text.encode_utf16().collect();
        let (mut out, mut at) = (vec![0], 0);
        while size > 0 && at + size < u.len() {
            let mut next = at + size;
            if let Some(nl) = u[..next].iter().rposition(|&c| c == 10)
                && nl + size / 8 > at + size
            {
                next = nl + 1;
            }
            out.push(next);
            at = next;
        }
        out
    }
    let mut seed = 7u64;
    for _ in 0..400 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let n = (seed >> 33) as usize % 3000;
        let text: String =
            (0..n).map(|i| ["a", "\n", "é", "😀", " "][((seed >> (i % 50)) as usize + i * 7) % 5]).collect();
        for size in [1, 2, 7, 8, 9, 16, 100, 1000] {
            assert_eq!(attach::chunk_starts(&text, size), reference(&text, size), "size {size}: {text:?}");
        }
    }
    // text with no line breaks (minified JSON, base64): each cut looked back to the start, O(n²/size)
    let flat = "x".repeat(2_000_000);
    let t = std::time::Instant::now();
    assert_eq!(attach::chunk_starts(&flat, 100).len(), 20_000);
    assert!(t.elapsed() < std::time::Duration::from_secs(2), "{:?}", t.elapsed());
}
