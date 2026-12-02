//! `tools/accuracy-fixtures.json` through the Rust rules: every "when" instant and refusal (Africa/Lagos, and the
//! New York and London clock changes), clock words, repeats, durations and the plain-text cases.

#![allow(
    missing_docs,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    clippy::type_complexity,
    clippy::uninlined_format_args
)]

mod common;
use atlas_rules::plain;
use atlas_rules::when::{self, Clock, Minutes, Zone};
use common::{Report, cases, fixture};
use serde_json::{Value, json};

#[test]
fn when_matches_every_case() {
    let fx = fixture("accuracy-fixtures.json");
    let mut r = Report::default();
    for c in cases(&fx, "when") {
        let z = Zone::named(c["tz"].as_str().unwrap()).expect("zone in the system tz database");
        let got = when::resolve(c["input"].as_str().unwrap(), c["now"].as_i64().unwrap(), &z, false);
        match (c["error"].as_str(), got) {
            (Some(e), Err(msg)) => {
                r.check(msg.to_lowercase().contains(&e.to_lowercase()), || format!("  {c}: refused with {msg:?}"));
            }
            (Some(_), Ok(x)) => r.check(false, || format!("  {c}: expected a refusal, got {x:?}")),
            (None, Ok(x)) => {
                r.check(json!(x.local) == c["local"] && json!(x.ms) == c["ms"], || format!("  {c}: got {x:?}"));
            }
            (None, Err(msg)) => r.check(false, || format!("  {c}: refused with {msg:?}")),
        }
    }
    // the read-back names the weekday, date and time that were stored
    let c = cases(&fx, "when").iter().find(|c| c["input"] == "tomorrow at 6pm").unwrap();
    let x = when::resolve("tomorrow at 6pm", c["now"].as_i64().unwrap(), &Zone::named("Africa/Lagos").unwrap(), false)
        .unwrap();
    r.check(x.long == "Fri 13 Nov 2026, 18:00" && x.relative == "tomorrow", || format!("  read-back {x:?}"));

    for c in cases(&fx, "clock") {
        let got = match when::parse_clock(c[0].as_str().unwrap()) {
            Some(Clock::At(h, m)) => json!([h, m]),
            Some(Clock::Bad) => json!("bad"),
            None => Value::Null,
        };
        r.eq(&format!("clock {c}"), &c[1], &got);
    }
    for c in cases(&fx, "repeat") {
        r.eq(&format!("repeat {c}"), &c[1], &json!(when::norm_repeat(c[0].as_str().unwrap())));
    }
    for c in cases(&fx, "minutes") {
        let input = match &c[0] {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            v => Some(v.to_string()),
        };
        let got = match when::norm_minutes(input.as_deref(), c[1].as_i64().unwrap(), c[2].as_i64().unwrap()) {
            Minutes::None => Value::Null,
            Minutes::Ok(n) => json!(n),
            Minutes::Bad => json!("NaN"),
        };
        r.eq(&format!("minutes {c}"), &c[3], &got);
    }
    for c in cases(&fx, "plain") {
        let input = c[0].as_str().unwrap();
        if !c[1].is_null() {
            r.eq(&format!("plainReply {input:?}"), &c[1], &json!(plain::reply(input)));
        }
        if !c[2].is_null() {
            r.eq(&format!("plainMemory {input:?}"), &c[2], &json!(plain::memory(input)));
        }
    }
    r.done("when + plain (accuracy-fixtures)");
}

#[test]
fn reminders_repeat_on_the_same_wall_clock_time() {
    let lagos = Zone::named("Africa/Lagos").unwrap();
    let ny = Zone::named("America/New_York").unwrap();
    // Thu 12 Nov 2026 18:20 Lagos
    let t = 1_794_504_000_000;
    assert_eq!(when::next_occurrence(t, "daily", &lagos), Some(t + 86_400_000));
    assert_eq!(when::next_occurrence(t, "weekly", &lagos), Some(t + 7 * 86_400_000));
    // Friday → Monday
    let fri = t + 86_400_000;
    assert_eq!(when::next_occurrence(fri, "weekdays", &lagos), Some(fri + 3 * 86_400_000));
    assert_eq!(when::next_occurrence(t, "none", &lagos), None);
    // New York, Sat 7 Mar 2026 09:00 EST: the next day is 09:00 EDT, 23 hours later
    let sat = ny.zoned_to_ms(2026, 3, 7, 9, 0);
    let sun = when::next_occurrence(sat, "daily", &ny).unwrap();
    assert_eq!(sun - sat, 23 * 3_600_000);
    assert_eq!(when::fmt_local(sun, &ny), "2026-03-08 09:00");
    // a missed series catches up to the first one after now
    assert_eq!(when::next_after(t, "daily", t + 3 * 86_400_000 + 1, &lagos), Some(t + 4 * 86_400_000));
}

#[test]
fn a_zone_the_core_doesnt_know_is_an_error_not_utc() {
    // The phone sends ZoneId.id. Java also takes ids this tz database has no entry for ("GMT+01:00", "+01:00",
    // "UTC+1"); answering those in UTC put "tomorrow at 9am" an hour late for a +1 user while calling it 09:00. An
    // error makes RustCore answer with the Kotlin rule in the phone's own zone.
    let call = |tz: &str| {
        atlas_rules::dispatch::call(
            "when.resolveAny",
            &serde_json::json!({ "text": "tomorrow at 9am", "now": 1_796_126_400_000_i64, "tz": tz, "allowPast": false }),
        )
    };
    assert_eq!(call("Africa/Lagos").map(|v| v["ms"].clone()), Ok(serde_json::json!(1_796_198_400_000_i64)));
    for tz in ["GMT+01:00", "+01:00", "UTC+1", "Africa/Lagoss"] {
        assert!(call(tz).is_err(), "{tz}: {:?}", call(tz));
    }
    // no zone at all: the rules that need none still answer
    assert!(
        atlas_rules::dispatch::call("trade.symbol", &serde_json::json!({ "sym": "BTCUSDT", "entry": "BTC" })).is_ok()
    );
}
