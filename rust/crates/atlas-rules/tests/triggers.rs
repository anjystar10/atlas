//! `tools/trigger-fixtures.json` (made by desktop/test/make-trigger-fixtures.mjs from trigrules.js) through the Rust
//! rules, step by step where the rules keep state.

#![allow(
    missing_docs,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    clippy::type_complexity,
    clippy::uninlined_format_args
)]

mod common;
use atlas_rules::triggers as t;
use atlas_rules::when::Zone;
use common::{Report, cases, fixture};
use serde_json::{Value, json};

#[test]
fn triggers_match_every_case() {
    let fx = fixture("trigger-fixtures.json");
    let utc = Zone::utc();
    let mut r = Report::default();
    for c in cases(&fx, "clean") {
        let got = t::clean_trigger(&c["input"], c["i"].as_u64().unwrap() as usize, fx["t0"].as_i64().unwrap(), &utc);
        r.eq(&format!("clean {}", c["input"]), &c["out"], &got);
        r.eq(&format!("summary {}", c["input"]), &c["summary"], &json!(t::summary(&got)));
    }
    for c in cases(&fx, "goal") {
        let (bot, tr, ev) = (&c["bot"], &c["trigger"], &c["event"]);
        let bot_id = bot["id"].as_str().unwrap();
        let trig_id = tr["id"].as_str().unwrap_or("");
        r.eq(&format!("goal {c}"), &c["out"], &json!(t::goal_for(bot, tr, ev)));
        r.eq(&format!("eventKey {c}"), &c["key"], &json!(t::event_key(bot_id, trig_id, ev)));
        r.eq(&format!("claimKey {c}"), &c["claim"], &json!(t::claim_key(bot_id, trig_id, ev)));
    }
    for c in cases(&fx, "where") {
        let bot = if c["home"].is_null() { json!({}) } else { json!({ "home": c["home"] }) };
        r.eq(&format!("where {c}"), &c["out"], &json!(t::where_(&bot, c["device"].as_str().unwrap())));
    }
    for c in cases(&fx, "awake") {
        r.eq(&format!("awake {c}"), &c["out"], &json!(t::awake_label(&c["bot"])));
    }
    for c in cases(&fx, "watchable") {
        r.eq(
            &format!("watchable {c}"),
            &c["out"],
            &json!(t::watchable(c["type"].as_str().unwrap(), c["device"].as_str().unwrap())),
        );
    }
    let mut s = json!({});
    for c in cases(&fx, "dedupe") {
        let (fresh, next) = t::dedupe(&s, c["key"].as_str().unwrap(), c["at"].as_i64().unwrap());
        s = next;
        r.eq(&format!("dedupe {c}"), &c["fresh"], &json!(fresh));
    }
    let mut s = json!({});
    for c in cases(&fx, "rate") {
        let (ok, next) = t::rate_allow(&s, "b|t", c["perHour"].as_f64().unwrap(), c["at"].as_i64().unwrap());
        s = next;
        r.eq(&format!("rate {c}"), &c["ok"], &json!(ok));
    }
    let mut s = json!({});
    for c in cases(&fx, "schedule") {
        let (fire, next) = t::schedule_due(&s, Some(&fx["scheduleSpec"]), c["at"].as_i64().unwrap(), &utc);
        s = next;
        r.eq(&format!("schedule fire {c}"), &c["fire"], &json!(fire));
        r.eq(&format!("schedule nextAt {c}"), &c["nextAt"], &s["nextAt"]);
    }
    let stepped = |r: &mut Report, name: &str, f: &dyn Fn(&Value, &Value, &Value) -> (Vec<Value>, Value)| {
        let block = &fx[name];
        let mut s = json!({});
        for step in block["steps"].as_array().unwrap() {
            let (events, next) = f(&s, step, &block["cfg"]);
            s = next;
            r.eq(&format!("{name} events {step}"), &step["events"], &json!(events));
            r.eq(&format!("{name} state {step}"), &step["state"], &s);
        }
    };
    stepped(&mut r, "email", &|s, step, cfg| t::email_events(s, step["messages"].as_array().unwrap(), cfg));
    {
        let b = &fx["emailFolderChange"];
        let (events, state) = t::email_events(&b["before"], b["messages"].as_array().unwrap(), &b["cfg"]);
        r.eq("emailFolderChange events", &b["events"], &json!(events));
        r.eq("emailFolderChange state", &b["state"], &state);
    }
    stepped(&mut r, "price", &|s, step, cfg| t::price_events(s, &step["price"], step["at"].as_i64().unwrap(), cfg));
    stepped(&mut r, "priceStartAbove", &|s, step, cfg| {
        t::price_events(s, &step["price"], step["at"].as_i64().unwrap(), cfg)
    });
    for c in cases(&fx, "notification") {
        r.eq(&format!("notification {c}"), &c["out"], &json!(t::notification_matches(&c["cfg"], &c["n"])));
        r.eq(
            &format!("notificationEvent {c}"),
            &c["event"],
            &t::notification_event(&c["n"], c["at"].as_i64().unwrap()),
        );
    }
    for c in cases(&fx, "app") {
        r.eq(&format!("app {c}"), &c["out"], &json!(t::app_matches(&c["cfg"], &c["o"])));
        r.eq(&format!("appEvent {c}"), &c["event"], &t::app_event(&c["o"], c["at"].as_i64().unwrap()));
    }
    for c in cases(&fx, "glob") {
        r.eq(
            &format!("glob {c}"),
            &c["out"],
            &json!(t::glob_match(c["pattern"].as_str().unwrap(), c["name"].as_str().unwrap())),
        );
    }
    {
        let b = &fx["file"];
        let mut s = Value::Null;
        for step in b["steps"].as_array().unwrap() {
            let (events, next) =
                t::file_events(&s, step["listing"].as_array().unwrap(), step["at"].as_i64().unwrap(), &b["cfg"]);
            s = next;
            r.eq(&format!("file events {step}"), &step["events"], &json!(events));
            if !step["state"].is_null() {
                r.eq(&format!("file state {step}"), &step["state"], &s);
            }
        }
    }
    r.done("triggers");
}

#[test]
fn next_run_survives_out_of_range_times() {
    // botx.js nextRun, TZ=UTC, after = 2026-12-01 12:00Z. Since 802a964 every app clamps a stored schedule's parts
    // (hour 0-23, minute 0-59, day 1-31), so a schedule beyond any calendar ("99999999:00", day -1e10) runs at the
    // nearest real time; it must not panic (jiff's .hours()/.days() panic past their range)
    let after = 1_796_126_400_000;
    let z = Zone::utc();
    let run = |s: Value| atlas_rules::schedule::next_run(Some(&s), after, &z);
    for (s, want) in [
        (json!({ "kind": "daily", "time": "9:00" }), 1_796_202_000_000_i64),
        (json!({ "kind": "daily", "time": "1000:00" }), 1_796_166_000_000),
        (json!({ "kind": "daily", "time": "-5:30" }), 1_796_171_400_000),
        (json!({ "kind": "monthly", "day": -3, "time": "09:00" }), 1_798_794_000_000),
        (json!({ "kind": "monthly", "day": -1e10, "time": "09:00" }), 1_798_794_000_000),
        (json!({ "kind": "daily", "time": "99999999:00" }), 1_796_166_000_000),
        (json!({ "kind": "daily", "time": "10:99999999999" }), 1_796_205_600_000),
        (json!({ "kind": "daily", "time": "-99999999:00" }), 1_796_169_600_000),
    ] {
        assert_eq!(run(s.clone()), want, "{s}");
    }
}

#[test]
fn any_glob_is_just_a_match_or_not() {
    // a pattern a hand-edited config could carry: thousands of wildcards against a long name, never a panic or a hang
    let pattern = "*?".repeat(2000);
    let name = "x".repeat(20_000);
    let t0 = std::time::Instant::now();
    assert!(t::glob_match(&pattern, &name));
    assert!(!t::glob_match(&format!("{pattern}y"), &name));
    assert!(t0.elapsed().as_secs_f64() < 5.0, "{:?}", t0.elapsed());
    assert!(
        t::glob_match("a*b", "a-b") && !t::glob_match("a*b", "a\nb"),
        "* stops at a line break, as JavaScript's . does"
    );
    assert!(t::glob_match("??", "😀") && !t::glob_match("?", "😀"), "? is one UTF-16 unit");
    assert!(t::glob_match("[x].txt", "[x].txt") && t::glob_match("(x).txt", "(X).TXT"));
}

fn glob_match_dp_oracle(pattern: &str, name: &str) -> bool {
    let p0 = if pattern.is_empty() { "*" } else { pattern }.to_lowercase();
    let p = p0.trim();
    let p: Vec<u16> = if p.is_empty() { "*" } else { p }.encode_utf16().collect();
    let n: Vec<u16> = name.to_lowercase().encode_utf16().collect();
    let line_end = |u: u16| matches!(u, 0x0A | 0x0D | 0x2028 | 0x2029);
    let mut row = vec![false; n.len() + 1];
    row[0] = true;
    for &pc in &p {
        let mut next = vec![false; n.len() + 1];
        match pc {
            0x2A => {
                for j in 0..=n.len() {
                    next[j] = row[j] || (j > 0 && next[j - 1] && !line_end(n[j - 1]));
                }
            }
            0x3F => {
                for j in 1..=n.len() {
                    next[j] = row[j - 1] && !line_end(n[j - 1]);
                }
            }
            c => {
                for j in 1..=n.len() {
                    next[j] = row[j - 1] && n[j - 1] == c;
                }
            }
        }
        row = next;
        if !row.contains(&true) {
            return false;
        }
    }
    row[n.len()]
}

#[test]
fn glob_match_matches_dp_oracle_on_edge_cases_and_random_inputs() {
    let edges = [
        ("", ""),
        ("", "a"),
        ("", "a\nb"),
        ("   ", "anything"),
        ("   ", "a\nb"),
        ("*", ""),
        ("*", "abc"),
        ("*", "a\nb"),
        ("***", "abc"),
        ("?", ""),
        ("?", "a"),
        ("?", "\n"),
        ("?", "😀"),
        ("??", "😀"),
        ("a*b", "ab"),
        ("a*b", "a\nb"),
        ("a\nb", "a\nb"),
        ("a\nb", "a\rb"),
        ("a*\n*b", "axx\nyyb"),
        ("a*\n*b", "axx\ryyb"),
        ("a*\n", "axxx\n"),
        ("a*\n", "axxx"),
        ("a\u{2028}*", "a\u{2028}xyz"),
        ("a*\u{2029}b", "a123\u{2029}b"),
        ("a*\u{2029}b", "a123\u{2028}b"),
        ("?a?b?", "xaybz"),
        ("*a?b*", "xxazbyy"),
        ("*??a??*", "12a34"),
        ("*??a??*", "1a23"),
        ("*.PDF", "Report.pdf"),
        ("STRASSE*", "strasse-1"),
        ("*😀*", "hi 😀 bye"),
        ("*?*?", "x"),
        ("*?*?", "xy"),
    ];
    for (pat, name) in edges {
        assert_eq!(t::glob_match(pat, name), glob_match_dp_oracle(pat, name), "edge pat={pat:?} name={name:?}");
    }

    // Adversarial single-star literal and `?`-anchor patterns must finish quickly with exact answers.
    let long_a = "a".repeat(20_000);
    let adv_pat = format!("*{}b", "a".repeat(5_000));
    let t0 = std::time::Instant::now();
    assert!(!t::glob_match(&adv_pat, &long_a));
    assert!(t::glob_match(&adv_pat, &format!("{long_a}b")));
    let adv_q_pat = format!("*{}b*", "a?".repeat(200));
    assert!(!t::glob_match(&adv_q_pat, &long_a));
    assert!(t::glob_match(&adv_q_pat, &format!("{}b", "ax".repeat(200))));
    let adv_anchor = format!("*{}?{}*", "a".repeat(24), "a".repeat(24));
    assert!(t::glob_match(&adv_anchor, &format!("zzz{}x{}yyy", "a".repeat(24), "a".repeat(24))));
    assert!(!t::glob_match(&adv_anchor, &format!("zzz{}yyy", "a".repeat(48))));
    assert!(t0.elapsed().as_secs_f64() < 2.0, "adversarial took {:?}", t0.elapsed());

    // Deterministic equivalence fuzz across 20,000 random (pattern, name) pairs.
    let alphabet: &[char] = &['a', 'A', 'b', '*', '?', '\n', '\r', '\u{2028}', '\u{2029}', '😀', ' ', '.'];
    let mut seed: u64 = 0x5EED_CAFE_1234_5678;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut matches = 0usize;
    for case in 0..20_000 {
        let p_len = (next_u64() % 12) as usize;
        let n_len = (next_u64() % 16) as usize;
        let pat: String = (0..p_len).map(|_| alphabet[(next_u64() as usize) % alphabet.len()]).collect();
        let name: String = (0..n_len).map(|_| alphabet[(next_u64() as usize) % alphabet.len()]).collect();
        // Skip cases whose pattern has non-ASCII whitespace or `js::lower`/`js::trim` differences outside ASCII.
        let want = glob_match_dp_oracle(&pat, &name);
        let got = t::glob_match(&pat, &name);
        if got {
            matches += 1;
        }
        assert_eq!(got, want, "case={case} pat={pat:?} name={name:?}");
    }
    assert!(matches > 0, "random suite should hit both true and false cases");
}
