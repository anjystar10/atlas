//! `tools/bots2-fixtures.json` (made by desktop/test/make-bots2-fixtures.mjs from crew.js) through the Rust rules:
//! capabilities, access, the standing bot record, budgets, plans, missions and dry runs. (Consent and userSaid are
//! checked in `fixtures.rs`.)

#![allow(missing_docs, clippy::cast_possible_truncation, clippy::many_single_char_names)]

mod common;
use atlas_rules::bots as b;
use common::{Report, cases, fixture};
use serde_json::{Value, json};

#[test]
fn bots_v2_match_every_case() {
    let fx = fixture("bots2-fixtures.json");
    let mut r = Report::default();
    for c in cases(&fx, "capabilityOf") {
        let (cap, write) = b::capability_of(c["tool"].as_str().unwrap());
        r.eq(&format!("capabilityOf {c}"), &c["out"], &json!({ "cap": cap, "write": write }));
    }
    r.eq("defaultAccess", &fx["defaultAccess"], &b::default_access());
    let mut norm = Vec::new();
    for c in cases(&fx, "normalizeBot") {
        let got = b::normalize_bot(&c["in"], c["now"].as_i64().unwrap(), c["id"].as_str().unwrap());
        r.eq(&format!("normalizeBot {}", c["in"]), &c["out"], &got);
        norm.push(c["out"].clone());
    }
    let legacy = |_: &Value, _: &str| true;
    for c in cases(&fx, "allows") {
        let bot = c["botIndex"].as_u64().map_or(&Value::Null, |i| &norm[i as usize]);
        let tool = c["tool"].as_str().unwrap();
        let got = if c["access"].is_null() {
            b::allows(bot, tool, Some(&legacy), None)
        } else {
            b::allows(bot, tool, None, Some(&c["access"]))
        };
        r.eq(&format!("allows {c}"), &c["out"], &json!(got));
    }
    // access that can't be read, or isn't there (R13-R14)
    for c in cases(&fx, "accessOf") {
        let access = Some(&c["access"]).filter(|a| !a.is_null());
        let got = b::allows(&c["bot"], c["tool"].as_str().unwrap(), Some(&legacy), access);
        r.eq(&format!("accessOf {} {} {}", c["what"], c["tool"], c["access"]), &c["out"], &json!(got));
    }
    for c in cases(&fx, "startAccess") {
        r.eq(&format!("startAccess {c}"), &c["out"], &b::start_access(&c["bot"]));
    }
    let team = cases(&fx, "team");
    for c in cases(&fx, "mayUse") {
        let (chain, v1) = (c["chain"].as_array().unwrap(), c["v1"].as_bool().unwrap());
        let legacy = move |_: &Value, _: &str| v1;
        let name = format!("mayUse {} {} {v1}", c["name"], c["tool"]);
        r.eq(&name, &c["out"], &json!(b::may_use(chain, team, c["tool"].as_str().unwrap(), Some(&legacy))));
        r.eq(&name, &c["missing"], &json!(b::record_missing(chain, team)));
    }
    for c in cases(&fx, "narrowAccess") {
        r.eq(&format!("narrowAccess {c}"), &c["out"], &b::narrow_access(&c["parent"], &c["child"]));
    }
    for c in cases(&fx, "budgetCheck") {
        r.eq(&format!("budgetCheck {c}"), &c["out"], &b::budget_check(&c["budget"], &c["u"]));
    }
    for c in cases(&fx, "moneyAllowed") {
        r.eq(&format!("moneyAllowed {c}"), &c["out"], &json!(b::money_allowed(&c["budget"], &c["u"], &c["amount"])));
    }
    for c in cases(&fx, "agentSlice") {
        let (calls, ms) = b::agent_slice(c["callsLeft"].as_f64().unwrap(), c["msLeft"].as_f64().unwrap());
        r.eq(&format!("agentSlice {c}"), &c["out"], &json!({ "maxCalls": calls, "maxMs": ms }));
    }
    for c in cases(&fx, "usageToday") {
        r.eq(&format!("usageToday {c}"), &c["out"], &b::usage_today(&c["u"], c["day"].as_str().unwrap()));
    }
    for c in cases(&fx, "dayOf") {
        r.eq(
            &format!("dayOf {c}"),
            &c["out"],
            &json!(b::day_of(c["ms"].as_i64().unwrap(), c["offsetMin"].as_i64().unwrap())),
        );
    }
    for c in cases(&fx, "parsePlanTree") {
        r.eq(
            &format!("parsePlanTree {:?}", c["text"]),
            &c["out"],
            &json!(b::parse_plan_tree(c["text"].as_str().unwrap())),
        );
    }
    for c in cases(&fx, "dryRunSkips") {
        r.eq(
            &format!("dryRunSkips {c}"),
            &c["out"],
            &json!(b::dry_run_skips(c["tool"].as_str().unwrap(), c["needsApproval"].as_bool().unwrap())),
        );
    }
    for c in cases(&fx, "missionDefaults") {
        r.eq(&format!("missionDefaults {}", c["in"]), &c["out"], &b::mission_defaults(&c["in"]));
    }
    r.done("bots v2");
}

#[test]
fn plans_read_back_and_fold() {
    let plan = b::parse_plan_tree("1. [x] Search\n  [ ] Compare\nWrite");
    assert_eq!(b::plan_text(&plan), "1. [x] Search\n  2. [ ] Compare\n3. [ ] Write");
    assert_eq!(b::plan_progress(&plan), (1, 2));
    let long: Vec<Value> = (0..61).map(|i| json!({ "text": format!("s{i}"), "done": i < 59, "depth": 0 })).collect();
    let t = b::plan_text(&long);
    assert!(t.starts_with("(59 steps done, folded)\n60. [ ] s59"), "{t}");
}
