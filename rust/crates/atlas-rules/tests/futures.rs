//! Futures: which contracts are surely worth dollars, which one a short name means, and prices in 32nds (`tools/futures-fixtures.json`, LIVE-R7).

#![allow(missing_docs, clippy::unwrap_used, clippy::float_cmp)]

mod common;
use atlas_rules::dispatch::call;
use common::fixture;
use serde_json::{Value, json};

fn cases(k: &str) -> Vec<Value> {
    fixture("futures-fixtures.json")[k].as_array().unwrap().clone()
}

#[test]
fn only_contracts_whose_figures_all_fit() {
    let all = cases("contracts");
    assert!(all.len() > 200);
    for c in all {
        let x = json!({ "id": c["id"], "name": c["contract"], "tickSize": c["tickSize"], "tickValue": c["tickValue"] });
        assert_eq!(call("trade.contract", &x).unwrap(), c["out"], "{}", c["name"]);
    }
}

#[test]
fn a_short_name_means_that_very_contract_or_none() {
    for c in cases("pick") {
        let got = call("trade.pickContract", &json!({ "asked": c["asked"], "list": c["list"] })).unwrap();
        assert_eq!(got, c["out"], "{}", c["name"]);
    }
}

#[test]
fn treasuries_are_reckoned_in_32nds() {
    let account = json!({ "id": "a", "name": "Prop", "mode": "paper" });
    let state = json!({ "minuteOfDay": 600, "isoDay": 1, "now": 1 });
    for c in cases("treasuries") {
        let x = json!({ "order": c["order"], "inst": c["inst"], "market": c["market"], "account": account, "state": state, "plan": null });
        let (got, want, name) = (call("trade.check", &x).unwrap(), &c["out"], &c["name"]);
        assert_eq!(got["ok"], want["ok"], "{name}: {got}");
        if want["ok"] == true {
            assert_eq!((&got["estUsd"], &got["worstCaseUsd"]), (&want["estUsd"], &want["worstCaseUsd"]), "{name}");
            assert!(
                got["summary"].as_str().unwrap().ends_with(want["thirtySeconds"].as_str().unwrap()),
                "{name}: {}",
                got["summary"]
            );
        } else {
            assert_eq!(got["reasons"], json!([{ "code": want["code"], "text": want["text"] }]), "{name}");
        }
    }
}
