//! `tools/trade-fixtures.json` (made from desktop/traderules.js) through the Rust risk engine: every order check,
//! rounding, trading hours, allowed symbols, request signing and the stop switch across devices.

#![allow(
    missing_docs,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    clippy::type_complexity,
    clippy::uninlined_format_args
)]

mod common;
use atlas_rules::trade as t;
use common::{Report, cases, fixture};
use serde_json::{Value, json};

#[test]
fn trade_rules_match_every_case() {
    let fx = fixture("trade-fixtures.json");
    let mut r = Report::default();
    // the hand-written cases and the generated ones (desktop/test/make-scan3-fixtures.mjs)
    for c in cases(&fx, "cases").iter().chain(cases(&fx, "generated")) {
        let e = &c["expect"];
        let got = t::check(&c["order"], &c["inst"], &c["market"], &c["account"], &c["state"], &c["plan"]);
        let name = c["name"].as_str().unwrap();
        match got {
            Err(reasons) => {
                let codes: Vec<&str> = reasons.iter().map(|x| x.code).collect();
                r.eq(name, e, &json!({ "ok": false, "codes": codes }));
            }
            Ok(x) => {
                let mut want = e.clone();
                let mut got = json!({ "ok": true, "order": x.order, "needsApproval": x.needs_approval, "summary": x.summary,
                    "estUsd": x.est_usd, "worstCaseUsd": x.worst_case_usd });
                // the generated cases record what covered the order too
                if want.get("coveredByPlan").is_some() {
                    got["coveredByPlan"] = json!(x.covered_by_plan);
                    got["coveredByLimits"] = json!(x.covered_by_limits);
                }
                // the JS test compares these four; estUsd and worstCaseUsd are recorded too, compared to the cent
                for k in ["estUsd", "worstCaseUsd"] {
                    let (w, g) = (want[k].as_f64(), got[k].as_f64());
                    let close = match (w, g) {
                        (Some(a), Some(b)) => (a - b).abs() < 0.005,
                        (None, None) => true,
                        _ => false,
                    };
                    r.check(close, || format!("  {name}: {k} want {:?} got {:?}", w, g));
                    want[k] = Value::Null;
                    got[k] = Value::Null;
                }
                r.eq(name, &want, &got);
            }
        }
    }
    for c in cases(&fx, "protects") {
        r.eq(&format!("protects {c}"), &c["want"], &json!(t::protects_position(&c["order"], &c["positions"])));
    }
    for c in cases(&fx, "rounding") {
        r.eq(&format!("floorTo {c}"), &c["floor"], &json!(t::floor_to(&c["value"], &c["step"])));
        r.eq(&format!("roundTo {c}"), &c["round"], &json!(t::round_to(&c["value"], &c["step"])));
    }
    for c in cases(&fx, "hours") {
        r.eq(&format!("inHours {c}"), &c[3], &json!(t::in_hours(&c[0], c[1].as_f64().unwrap(), &c[2])));
    }
    for c in cases(&fx, "symbols") {
        r.eq(
            &format!("symbolAllowed {c}"),
            &c[2],
            &json!(t::symbol_allowed(c[0].as_str().unwrap(), c[1].as_str().unwrap())),
        );
    }
    let h = &fx["hmac"];
    r.eq(
        "hmac",
        &h["hex"],
        &json!(t::hmac_sha256_hex(h["key"].as_str().unwrap().as_bytes(), h["data"].as_str().unwrap().as_bytes())),
    );
    let b = &fx["bybitPayload"];
    let s = |k: &str| b[k].as_str().unwrap();
    r.eq("bybitPayload", &b["expect"], &json!(t::bybit_payload(s("ts"), s("key"), s("recv"), s("query"))));
    let ss = &fx["stopSync"];
    for c in cases(ss, "stopIdOf") {
        r.eq(&format!("stopIdOf {}", c["name"]), &c["out"], &json!(t::stop_id_of(&c["state"])));
    }
    for c in cases(ss, "record") {
        r.eq(&format!("stopRecord {}", c["name"]), &c["out"], &t::stop_record(&c["state"]).unwrap_or(Value::Null));
    }
    for c in cases(ss, "fromOther") {
        r.eq(&format!("stopFromOther {}", c["name"]), &c["out"], &json!(t::stop_from_other(&c["state"], &c["rec"])));
    }
    for c in cases(ss, "addStop") {
        r.eq(&format!("addStop {c}"), &c["out"], &json!(t::add_stop(&c["stops"], c["id"].as_str().unwrap())));
    }
    r.check(t::money(f64::NAN) == "an unknown amount" && t::money(1_234_567.891) == "$1,234,567.89", || {
        "  money".into()
    });
    r.done("trade");
}

/// The absurd numbers (R26): `tools/trade-number-fixtures.json`, made from desktop/traderules.js.
#[test]
fn absurd_numbers_match_every_case() {
    let fx = fixture("trade-number-fixtures.json");
    let mut r = Report::default();
    for c in cases(&fx, "numbers") {
        let x = t::number_of(Some(&c["v"]));
        let got = if x.is_nan() { Value::Null } else { json!(x) };
        r.eq(
            &format!("number {}", c["v"]),
            &json!([c["out"], c["usable"], c["sane"]]),
            &json!([got, t::usable(x), t::sane(x)]),
        );
    }
    for c in cases(&fx, "rounding") {
        r.eq(&format!("floorTo {c}"), &c["floor"], &json!(t::floor_to(&c["value"], &c["step"])));
        r.eq(&format!("roundTo {c}"), &c["round"], &json!(t::round_to(&c["value"], &c["step"])));
    }
    for c in cases(&fx, "guards") {
        let got = match t::guard_of(&c["order"], &c["positions"]) {
            t::Guard::No => "no",
            t::Guard::Yes => "yes",
            t::Guard::Unsure => "unsure",
        };
        r.eq(&format!("guards {c}"), &c["out"], &json!(got));
    }
    let or_error = |x: Result<Value, String>, k: &str| x.map_or_else(|e| json!({ "error": e }), |v| json!({ k: v }));
    for c in cases(&fx, "asked") {
        let mut want = c.clone();
        want.as_object_mut().unwrap().shift_remove("args");
        r.eq(&format!("asked {}", c["args"]), &want, &or_error(t::asked_order(&c["args"]), "order"));
    }
    for c in cases(&fx, "closes") {
        r.eq(&format!("close {}", c["args"]), &c["error"], &json!(t::unknown_args("trade_close", &c["args"])));
    }
    for c in cases(&fx, "plans") {
        let got = t::plan_of(&c["args"], &c["account"], 1000.0);
        if let Ok(p) = &got {
            r.eq(&format!("plan text {}", c["args"]), &c["text"], &json!(t::plan_text(p, "LIVE · Bybit", 1000.0)));
        }
        let want = if c["plan"].is_null() { json!({ "error": c["error"] }) } else { json!({ "plan": c["plan"] }) };
        r.eq(&format!("plan {}", c["args"]), &want, &or_error(got, "plan"));
    }
    for c in cases(&fx, "held") {
        r.eq(&format!("held {c}"), &c["out"], &t::held_match(&c["asked"], &c["held"]));
    }
    for c in cases(&fx, "days") {
        r.eq(&format!("day {c}"), &c["out"], &t::roll_day(&c["state"], "d", &c["equity"]));
    }
    for c in cases(&fx, "room") {
        let got = t::room(&c["open"], &c["going"], c["symbol"].as_str().unwrap(), c["most"].as_f64().unwrap());
        r.eq(&format!("room {c}"), &c["out"], &json!(got));
    }
    for c in cases(&fx, "sendable") {
        r.eq(&format!("sendable {}", c["o"]), &c["out"], &json!(t::sendable(&c["o"])));
    }
    for c in cases(&fx, "cases") {
        let (e, name) = (&c["expect"], c["name"].as_str().unwrap());
        match t::check(&c["order"], &c["inst"], &c["market"], &c["account"], &c["state"], &c["plan"]) {
            Err(reasons) => {
                let codes: Vec<&str> = reasons.iter().map(|x| x.code).collect();
                r.eq(name, e, &json!({ "ok": false, "codes": codes }));
            }
            Ok(x) => {
                let cents = |v: Option<f64>| v.filter(|v| v.is_finite());
                for (k, g) in [("estUsd", cents(Some(x.est_usd))), ("worstCaseUsd", cents(x.worst_case_usd))] {
                    let same = match (e[k].as_f64(), g) {
                        (Some(a), Some(b)) => (a - b).abs() < 0.0051,
                        (None, None) => true,
                        _ => false,
                    };
                    r.check(same, || format!("  {name}: {k} want {} got {g:?}", e[k]));
                }
                let mut want = e.clone();
                want["estUsd"] = Value::Null;
                want["worstCaseUsd"] = Value::Null;
                r.eq(name, &want, &json!({ "ok": true, "order": x.order, "needsApproval": x.needs_approval, "coveredByPlan": x.covered_by_plan,
                    "coveredByLimits": x.covered_by_limits, "estUsd": null, "worstCaseUsd": null, "summary": x.summary }));
            }
        }
    }
    r.done("absurd numbers");
}

/// The case a random test found (`every_money_path_fails_closed` in atlas-trade): an absurd holding was sized "Infinity".
#[test]
fn closing_an_absurd_holding_is_refused_and_says_it_is_still_open() {
    let (inst, market) =
        (json!({ "tickSize": "0.01", "qtyStep": "0.000001" }), json!({ "bid": 67000, "ask": 67001, "last": 67000 }));
    let (account, state) = (json!({ "id": "a", "name": "A", "mode": "paper" }), json!({ "openSymbols": ["BTCUSDT"] }));
    let close = |qty: Value| {
        t::check(
            &json!({ "symbol": "BTCUSDT", "side": "sell", "qty": qty, "closing": true }),
            &inst,
            &market,
            &account,
            &state,
            &Value::Null,
        )
    };
    let refused = close(json!(1e306)).unwrap_err();
    assert_eq!(refused[0].code, "bad_holding");
    assert!(refused[0].text.contains("still open") && refused[0].text.contains("your broker's own app"));
    assert_eq!(close(json!("0.002")).unwrap().order["qty"], json!("0.002000"), "a real one still closes");
}

#[test]
fn a_new_day_resets_the_count_and_the_starting_equity() {
    let s = json!({ "day": "2026-11-11", "dayStartEquity": 1000, "ordersToday": 2, "killed": true });
    let n = t::roll_day(&s, "2026-11-12", &json!(950));
    assert_eq!(n["dayStartEquity"], json!(950));
    assert_eq!(n["ordersToday"], json!(0));
    assert_eq!(n["killed"], json!(true), "a new day never lifts the stop switch");
    let same = t::roll_day(&json!({ "day": "2026-11-12", "dayStartEquity": null }), "2026-11-12", &json!(900));
    assert_eq!(same["dayStartEquity"], json!(900), "the first real reading of the day starts it");
    assert!((t::loss_today(&json!({ "dayStartEquity": 1000 }), Some(&json!(970))) - 30.0).abs() < 1e-9);
}

#[test]
fn a_size_or_price_with_two_signs_is_no_number() {
    // traderules.js: Number("--0.001") is NaN, so the order is refused ("size"); a second sign must not slip through
    let inst = json!({ "tickSize": "0.01", "qtyStep": "0.001", "minQty": "0.0001", "pointValue": 1 });
    let market = json!({ "ask": 30000, "bid": 30000, "last": 30000 });
    let account = json!({ "id": "a", "name": "P", "mode": "paper" });
    let state = json!({ "day": "d", "dayStartEquity": 1000, "equity": 1000, "ordersToday": 0, "openSymbols": [],
        "minuteOfDay": 600, "isoDay": 2 });
    for qty in ["--0.001", "+-0.001", "0x+1"] {
        let order = json!({ "symbol": "BTCUSDT", "side": "buy", "qty": qty, "type": "market" });
        let r = t::check(&order, &inst, &market, &account, &state, &Value::Null);
        let codes: Vec<&str> = r.as_ref().err().map(|v| v.iter().map(|x| x.code).collect()).unwrap_or_default();
        assert_eq!(codes, ["size"], "qty {qty:?}: {r:?}");
    }
    let order = json!({ "symbol": "BTCUSDT", "side": "buy", "qty": "0.001", "type": "limit", "limit": "--29000" });
    let r = t::check(&order, &inst, &market, &account, &state, &Value::Null);
    assert_eq!(r.err().map(|v| v[0].code), Some("price_needed"));
}
