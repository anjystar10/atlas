//! `tools/autonomy-fixtures.json` (made by desktop/test/make-autonomy-fixtures.mjs from autonomy.js) through the Rust
//! rule: every decision, kind, grant and line the PC and the phone agree on.

#![allow(
    missing_docs,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    clippy::type_complexity,
    clippy::uninlined_format_args
)]

mod common;
use atlas_rules::approvals::guess_category;
use atlas_rules::autonomy::{self as a, Ctx, Grant, Pending, Policy, Where};
use common::{Report, cases, fixture, s, strs};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn map(v: &Value) -> BTreeMap<String, String> {
    v.as_object()
        .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_owned())).collect())
        .unwrap_or_default()
}

fn grant(g: &Value) -> Grant {
    Grant {
        kind: g["kind"].as_str().unwrap_or("").into(),
        scope: g["scope"].as_str().unwrap_or("").into(),
        bot_id: s(&g["botId"]),
        mission_id: s(&g["missionId"]),
        day: s(&g["day"]),
        at: g["at"].as_i64().unwrap_or(0),
    }
}

fn grant_json(g: &Grant) -> Value {
    let mut o = json!({ "kind": g.kind, "scope": g.scope, "at": g.at });
    if let Some(d) = &g.day {
        o["day"] = json!(d);
    }
    if let Some(b) = &g.bot_id {
        o["botId"] = json!(b);
    }
    if let Some(m) = &g.mission_id {
        o["missionId"] = json!(m);
    }
    o
}

pub fn policy(p: &Value) -> Option<Policy> {
    p.as_object()?;
    Some(Policy {
        level: s(&p["level"]),
        bot_levels: map(&p["botLevels"]),
        grants: p["grants"].as_array().map(|a| a.iter().map(grant).collect()).unwrap_or_default(),
        modes: map(&p["modes"]),
        recipients: strs(&p["recipients"]),
        suggested: strs(&p["suggested"]),
    })
}

#[test]
fn autonomy_matches_every_case() {
    let fx = fixture("autonomy-fixtures.json");
    let mut r = Report::default();
    let policies: Vec<Option<Policy>> = cases(&fx, "policies").iter().map(policy).collect();

    for (id, tier) in fx["kinds"].as_object().unwrap() {
        r.eq(&format!("tier {id}"), tier, &json!(a::tier_of(id)));
    }
    r.check(a::kind_ids().count() == fx["kinds"].as_object().unwrap().len(), || "kind table size".into());
    r.eq("levels", &fx["levels"], &json!(a::LEVELS));

    for c in cases(&fx, "decide") {
        let w = &c["where"];
        let wh = Where {
            must_ask: w["mustAsk"].as_bool().unwrap_or(false),
            bot_id: s(&w["botId"]),
            mission_id: s(&w["missionId"]),
            day: s(&w["day"]),
            plan_kinds: w["planKinds"].as_array().map(|_| strs(&w["planKinds"])),
        };
        let p = policies[c["policy"].as_u64().unwrap() as usize].as_ref();
        let d = a::decide(p, c["kind"].as_str().unwrap(), &wh);
        r.eq(&format!("decide {c}"), &c["out"], &json!({ "act": d.act, "tier": d.tier, "kind": d.kind, "why": d.why }));
    }
    for c in cases(&fx, "kindFor") {
        let x = &c["ctx"];
        let ctx = Ctx {
            known: strs(&x["known"]),
            reply_thread: x["replyThread"].as_bool().unwrap_or(false),
            to: s(&x["to"]),
            live: x["live"].as_bool().unwrap_or(false),
            money: x["money"].as_bool().unwrap_or(false),
            what: x["what"].as_str().unwrap_or("").into(),
        };
        let got = a::kind_for(c["tool"].as_str(), &map(&c["args"]), c["category"].as_str(), &ctx);
        r.eq(&format!("kindFor {c}"), &c["out"], &json!(got));
    }
    for c in cases(&fx, "normRecipient") {
        r.eq(&format!("normRecipient {c}"), &c["out"], &json!(a::norm_recipient(c["in"].as_str().unwrap())));
    }
    for c in cases(&fx, "recipientsIn") {
        r.eq(&format!("recipientsIn {c}"), &c["out"], &json!(a::recipients_in(c["in"].as_str().unwrap())));
    }
    for c in cases(&fx, "effectiveLevel") {
        let p = policies[c["policy"].as_u64().unwrap() as usize].as_ref();
        let got: Vec<&str> = [Some("bot-t"), Some("bot-x"), None].iter().map(|b| a::effective_level(p, *b)).collect();
        r.eq(&format!("effectiveLevel {c}"), &c["out"], &json!(got));
    }
    {
        let pk = &fx["planKindsOf"];
        let guess = |t: &str| Some(guess_category(t).to_owned());
        r.eq("planKindsOf", &pk["out"], &json!(a::plan_kinds_of(&strs(&pk["steps"]), Some(&guess))));
    }
    for c in cases(&fx, "makeGrant") {
        let o = &c["o"];
        let got = match a::make_grant(
            c["kind"].as_str().unwrap(),
            c["scope"].as_str().unwrap(),
            o["botId"].as_str(),
            o["missionId"].as_str(),
            o["day"].as_str(),
            7,
        ) {
            Ok(g) => json!({ "grant": grant_json(&g) }),
            Err(e) => json!({ "error": e }),
        };
        r.eq(&format!("makeGrant {c}"), &c["out"], &got);
    }
    for c in cases(&fx, "addGrant") {
        let gs: Vec<Grant> = c["grants"].as_array().unwrap().iter().map(grant).collect();
        let got: Vec<Value> = a::add_grant(&gs, grant(&c["g"]), c["today"].as_str()).iter().map(grant_json).collect();
        r.eq(&format!("addGrant {c}"), &c["out"], &json!(got));
    }
    for c in cases(&fx, "afterApproval") {
        let kind = c["kind"].as_str().unwrap();
        let before = c["counts"][kind].as_i64().unwrap_or(0);
        let (count, offer) = a::after_approval(before, &strs(&c["suggested"]), kind);
        r.eq(&format!("afterApproval {c}"), &c["out"], &json!({ "count": count, "offer": offer }));
    }
    for c in cases(&fx, "batch") {
        let ps: Vec<Pending> = c["pending"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Pending {
                r#ref: p["ref"].as_str().unwrap_or("").into(),
                kind: s(&p["kind"]),
                must_ask: p["mustAsk"].as_bool().unwrap_or(false),
                question: p["question"].as_bool().unwrap_or(false),
            })
            .collect();
        let (bulk, single, title) = a::batch(&ps);
        r.eq(&format!("batch {c}"), &c["out"], &json!({ "bulk": bulk, "single": single, "title": title }));
    }
    for c in cases(&fx, "expired") {
        let got = a::expired(
            c["at"].as_f64().unwrap() as i64,
            c["now"].as_f64().unwrap() as i64,
            c["where"].as_str().unwrap(),
        );
        r.eq(&format!("expired {c}"), &c["out"], &json!(got));
    }
    for c in cases(&fx, "canChangeLevel") {
        let o = &c["o"];
        let got = match a::can_change_level(
            c["from"].as_str().unwrap(),
            c["to"].as_str().unwrap(),
            o["byTap"].as_bool().unwrap_or(false),
            o["consentYes"].as_bool().unwrap_or(false),
        ) {
            Ok(()) => json!({ "ok": true }),
            Err(why) => json!({ "ok": false, "why": why }),
        };
        r.eq(&format!("canChangeLevel {c}"), &c["out"], &got);
    }
    for c in cases(&fx, "briefLine") {
        let p = policies[c["policy"].as_u64().unwrap() as usize].as_ref();
        r.eq(&format!("briefLine {c}"), &c["out"], &json!(a::brief_line(p)));
    }
    r.done("autonomy");
}

#[test]
fn times_and_counts_out_of_range_do_not_wrap() {
    // autonomy.js: now - askedAt > ttl in doubles, so a nonsense askedAt is long expired; in i64 the subtraction
    // overflowed (a panic in debug, "not expired" in release, where the approval then stayed answerable)
    assert!(a::expired(i64::MIN, 1_700_000_000_000, "bot"));
    assert!(a::expired(i64::MIN + 1, 0, "chat"));
    assert!(!a::expired(1, i64::MIN, "bot"));
    assert_eq!(a::after_approval(i64::MAX, &[], "message_send"), (i64::MAX, true));
}
