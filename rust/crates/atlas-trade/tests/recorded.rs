//! `tools/trade-recorded.json` through the Rust clients: recorded Bybit V5 and ProjectX replies (errors, partial
//! fills, garbage, the bracket fallback) and what `Trading.kt`'s broker classes make of them. The same file drives
//! `TradeRecordedTest.kt` against the Kotlin classes, so the two agree with it and with each other.
//!
//! For each case: the replies become a tape; the client method runs on it; the answer (a value, a `TradeError` with
//! its words and whether it is "unsure", or a crash) must be the expected one, every reply must have been asked for,
//! and the orders the client would send must be exactly the recorded requests.

#![allow(missing_docs, clippy::too_many_lines, clippy::unwrap_used)]

use std::collections::BTreeMap;

use atlas_trade::bybit::Bybit;
use atlas_trade::jvm::Obj;
use atlas_trade::projectx::ProjectX;
use atlas_trade::tape::{Exchange, Tape, same_json};
use atlas_trade::wire::Stop;
use serde_json::{Value, json};

fn fixture() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tools/trade-recorded.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn tape(replies: &Value) -> Tape {
    Tape::new(
        replies
            .as_array()
            .unwrap()
            .iter()
            .map(|x| Exchange {
                op: x["op"].as_str().unwrap().into(),
                code: x["code"].as_u64().and_then(|c| u16::try_from(c).ok()),
                reply: x["body"].as_str().map(str::to_owned),
                io: x["io"].as_str().map(str::to_owned),
                host: "127.0.0.1".into(),
                ..Exchange::default()
            })
            .collect(),
    )
}

fn o(v: &Value) -> Obj {
    v.as_object().cloned().unwrap_or_default()
}

fn s<'a>(args: &'a Value, k: &str) -> &'a str {
    args[k].as_str().unwrap_or_default()
}

fn run(c: &Value, t: &mut Tape) -> Result<Value, Stop> {
    let args = &c["args"];
    let placed = |(id, notes): (String, Vec<String>)| json!({ "id": id, "notes": notes });
    if c["broker"] == "bybit" {
        let mut b = Bybit::new(BTreeMap::new());
        return match c["call"].as_str().unwrap() {
            "inst" => b.inst(t, s(args, "symbol")).map(Value::Object),
            "quote" => Bybit::quote(t, s(args, "symbol")).map(Value::Object),
            "account" => Bybit::account(t).map(Value::Object),
            "place" => Bybit::place(t, &o(&args["order"]), s(args, "tag")).map(placed),
            "cancel" => Bybit::cancel(t, s(args, "id"), s(args, "symbol")).map(|()| Value::Null),
            "closeOrder" => Bybit::close_order(t, s(args, "symbol")).map(|x| x.map_or(Value::Null, Value::Object)),
            other => panic!("no call {other}"),
        };
    }
    let mut p = ProjectX::new(c["account"].as_i64(), BTreeMap::new());
    match c["call"].as_str().unwrap() {
        "inst" => p.contract(t, s(args, "symbol")).map(Value::Object),
        "quote" => p.quote(t, s(args, "symbol"), 1_766_311_200_000).map(Value::Object),
        "account" => p.account(t).map(Value::Object),
        "place" => p.place(t, &o(&args["order"]), s(args, "tag")).map(placed),
        "cancel" => p.cancel(t, s(args, "id")).map(|()| Value::Null),
        "closeContract" => p.close_contract(t, s(args, "id")).map(|()| Value::Null),
        "closeOrder" => p.close_order(t, s(args, "symbol")).map(|x| x.map_or(Value::Null, Value::Object)),
        other => panic!("no call {other}"),
    }
}

#[test]
fn recorded_replies_read_as_trading_kt_reads_them() {
    let fx = fixture();
    let cases = fx["cases"].as_array().unwrap();
    assert!(cases.len() >= 50, "{}", cases.len());
    let mut failures = Vec::new();
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let mut t = tape(&c["replies"]);
        let got = run(c, &mut t);
        let want = &c["expect"];
        let ok = match (&got, want) {
            (Ok(v), w) if w.get("value").is_some() => same_json(v, &w["value"]),
            (Err(Stop::Trade { text, unsure, .. }), w) if w.get("error").is_some() => {
                w["error"] == json!(text) && w["unsure"] == json!(unsure)
            }
            (Err(Stop::Crash(_)), w) => w["crash"] == json!(true),
            _ => false,
        };
        if !ok {
            failures.push(format!("{name}: want {want}, got {got:?}"));
            continue;
        }
        let left = t.leftover();
        if !left.is_empty() {
            failures.push(format!("{name}: replies never asked for: {left:?}"));
        }
        if let Some(reqs) = c.get("requests") {
            let sent: Vec<Value> = t.orders.iter().map(|m| json!({ "op": m.op.name(), "body": m.body })).collect();
            if !same_json(&json!(sent), reqs) {
                failures.push(format!("{name}: orders\n  want {reqs}\n  got  {}", json!(sent)));
            }
        }
    }
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

#[test]
fn android_reads_a_null_message_as_the_word_null() {
    // Android's org.json: optString of a JSON null is "null" (the JVM's json.org says ""), so the phone shows
    // "Bybit said: null (code 10001)." Kept here rather than in the shared file, which the JVM test also reads.
    let mut t = Tape::new(vec![Exchange {
        op: "bybit.instruments".into(),
        code: Some(200),
        reply: Some(r#"{"retCode":10001,"retMsg":null,"result":{}}"#.into()),
        ..Exchange::default()
    }]);
    let got = Bybit::new(BTreeMap::new()).inst(&mut t, "BTCUSDT");
    assert_eq!(got, Err(Stop::trade("Bybit said: null (code 10001).")));
}
