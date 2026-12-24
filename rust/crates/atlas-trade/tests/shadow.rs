//! The shadow end to end: records shaped exactly as the phone's `RustTrade.kt` sends them, with Kotlin's side
//! (what it was told, what it counted, what it cancelled) written out from `Trading.kt` by hand. A run where Rust
//! decides as Kotlin did must report no mismatch; every way Kotlin and Rust can differ must be reported, under the
//! right field; and a record that could carry a credential is refused.

#![allow(missing_docs, clippy::too_many_lines, clippy::unwrap_used, clippy::needless_pass_by_value)]

use atlas_trade::shadow::{compare, replay, stats};
use serde_json::{Value, json};

const NOW: i64 = 1_766_311_200_000;
const TAG: &str = "atlas-mjfdeygw-1234";

fn by(result: &Value) -> String {
    json!({ "retCode": 0, "retMsg": "OK", "result": result }).to_string()
}

fn px(mut v: Value) -> String {
    v["success"] = json!(true);
    v["errorCode"] = json!(0);
    v.to_string()
}

fn get(op: &str, path: &str, query: &str, reply: &str) -> Value {
    json!({ "op": op, "path": path, "query": query, "code": 200, "reply": reply, "host": "api-demo.bybit.com" })
}

fn post(op: &str, path: &str, body: &Value, reply: &str) -> Value {
    json!({ "op": op, "path": path, "body": body.to_string(), "code": 200, "reply": reply, "host": "api.topstepx.com" })
}

fn login() -> Value {
    json!({ "op": "px.login", "code": 200, "reply": "{\"success\":true,\"token\":\"[token]\"}", "host": "api.topstepx.com" })
}

// ---------------------------------------------------------------- a Bybit account's reads, as Kotlin records them

fn bybit_reads(ask: &str) -> Vec<Value> {
    vec![
        get(
            "bybit.instruments",
            "/v5/market/instruments-info",
            "category=spot&symbol=BTCUSDT",
            &by(&json!({ "list": [{
            "symbol": "BTCUSDT", "lotSizeFilter": { "basePrecision": "0.000001", "minOrderQty": "0.000048", "minOrderAmt": "1" },
            "priceFilter": { "tickSize": "0.01" } }] })),
        ),
        get(
            "bybit.tickers",
            "/v5/market/tickers",
            "category=spot&symbol=BTCUSDT",
            &by(&json!({ "list": [{ "symbol": "BTCUSDT",
            "bid1Price": "66999.9", "ask1Price": ask, "lastPrice": "67000" }] })),
        ),
        get(
            "bybit.wallet",
            "/v5/account/wallet-balance",
            "accountType=UNIFIED",
            &by(&json!({ "list": [{ "totalEquity": "634.21",
            "coin": [{ "coin": "BTC", "walletBalance": "0.002", "locked": "0", "usdValue": "134.2" },
                     { "coin": "USDT", "walletBalance": "500", "locked": "0", "usdValue": "500.01" }] }] })),
        ),
        get("bybit.orders", "/v5/order/realtime", "category=spot", &by(&json!({ "list": [] }))),
    ]
}

fn create(qty: &str) -> Value {
    let body = json!({ "category": "spot", "symbol": "BTCUSDT", "side": "Buy", "orderType": "Market", "qty": qty,
        "isLeverage": 0, "orderLinkId": TAG, "marketUnit": "baseCoin" });
    post("bybit.create", "/v5/order/create", &body, &by(&json!({ "orderId": "by1" })))
}

fn account(id: &str, name: &str, broker: &str, mode: &str) -> Value {
    let mut a = json!({ "id": id, "name": name, "broker": broker, "mode": mode, "updatedAt": 1 });
    if broker == "projectx" {
        a["remoteId"] = json!(465);
        a["base"] = json!("https://api.topstepx.com");
    }
    a
}

fn record(tool: &str, args: Value, pre: Value, legs: Value, kotlin: Value) -> Value {
    json!({ "v": 1, "tool": tool, "args": args, "prepare": false, "pre": pre,
        "clock": { "day": "2026-12-21", "minuteOfDay": 600, "isoDay": 1, "now": NOW }, "tag": TAG, "legs": legs, "kotlin": kotlin })
}

fn res_out(text: &str) -> Value {
    json!({ "out": text, "need": null, "ticket": false, "title": "Allow This?", "button": "Allow" })
}

/// The fields that differ, or the reason the record was refused.
fn differences(rec: &Value) -> Vec<String> {
    let r = compare(&rec.to_string());
    if let Some(why) = r.rejected {
        return vec![format!("rejected: {why}")];
    }
    assert!(r.compared, "not compared");
    r.mismatches.iter().map(|m| format!("{}: kotlin {} / rust {}", m.field, m.kotlin, m.rust)).collect()
}

fn fields(rec: &Value) -> Vec<String> {
    let r = compare(&rec.to_string());
    r.mismatches.iter().map(|m| m.field.clone()).collect()
}

/// Kotlin's notes for `keys` taken from Rust's own run: for scenarios whose point is elsewhere (st and verdict are
/// written out by hand in the first scenarios).
fn with_rust_notes(mut rec: Value, keys: &[&str]) -> Value {
    let d = replay(&rec.to_string()).unwrap();
    for k in keys {
        if let Some(v) = d.notes.get(*k) {
            rec["kotlin"]["notes"][*k] = v.clone();
        }
    }
    rec
}

fn paper_pre() -> Value {
    json!({ "accounts": [account("b", "Demo", "bybit", "paper")], "killed": false })
}

const SUMMARY_PAPER: &str = "PAPER · Demo: BUY 0.001000 BTCUSDT at market (about $67.00). Worst case: the whole $67.00 if the price went to zero; there's no stop.";

fn paper_buy(kotlin_create: Value) -> Value {
    let mut ex = bybit_reads("67000.1");
    ex.push(kotlin_create);
    let est = 0.001_f64 * 67_000.1;
    record(
        "trade_order",
        json!({ "symbol": "BTCUSDT", "side": "buy", "qty": "0.001" }),
        paper_pre(),
        json!([{ "account": "b", "keys": true, "cache": { "insts": {} }, "exchanges": ex }]),
        json!({ "res": res_out(&format!("Sent. {SUMMARY_PAPER}\nOrder id: by1\nPAPER: no real money. Check fills with trade_account.")),
            "notes": {
                "st": { "killed": false, "day": "2026-12-21", "dayStartEquity": 634.21, "equity": 634.21, "ordersToday": 0,
                    "openSymbols": ["BTCUSDT"], "minuteOfDay": 600, "isoDay": 1, "now": NOW, "standing": null },
                "verdict": { "ok": true, "order": { "symbol": "BTCUSDT", "side": "buy", "type": "market", "qty": "0.001000",
                    "price": null, "stop": null, "stopLoss": null, "takeProfit": null, "closing": false }, "needsApproval": false,
                    "coveredByPlan": false, "coveredByLimits": false, "estUsd": est, "worstCaseUsd": est, "summary": SUMMARY_PAPER },
                "counted": { "orders": true, "plan": false } } }),
    )
}

#[test]
fn a_paper_market_buy_decided_exactly_as_kotlin_did() {
    assert_eq!(differences(&paper_buy(create("0.001000"))), Vec::<String>::new());
    let r = compare(&paper_buy(create("0.001000")).to_string());
    assert_eq!(r.orders, 1, "the order Rust would send is the one Kotlin sent");
}

#[test]
fn a_different_order_body_is_the_first_thing_reported() {
    let d = differences(&paper_buy(create("0.0010")));
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].starts_with("reads:")
            && d[0].contains("bybit.create")
            && d[0].contains("0.001000")
            && d[0].contains("0.0010"),
        "{d:?}"
    );
}

#[test]
fn an_order_kotlin_sent_that_rust_would_refuse_is_reported() {
    // the stop switch is on: Rust refuses; this Kotlin sent anyway (a fallback bug, say)
    let mut rec = paper_buy(create("0.001000"));
    rec["pre"]["killed"] = json!(true);
    let f = fields(&rec);
    for want in ["reads", "st", "verdict", "counted", "res.out"] {
        assert!(f.contains(&want.to_owned()), "{want} missing from {f:?}");
    }
    let r = compare(&rec.to_string());
    let reads = r.mismatches.iter().find(|m| m.field == "reads").unwrap();
    assert!(reads.kotlin.to_string().contains("bybit.create"), "Kotlin's extra order is named: {reads:?}");
}

#[test]
fn a_live_order_waits_for_the_users_tap() {
    let summary = "LIVE · Real: BUY 0.000500 BTCUSDT at market (about $33.50). Worst case: the whole $33.50 if the price went to zero; there's no stop.";
    let rec = record(
        "trade_order",
        json!({ "symbol": "BTCUSDT", "side": "buy", "qty": 0.0005, "account": "real" }),
        json!({ "accounts": [account("b", "Demo", "bybit", "paper"), account("r", "Real", "bybit", "live")] }),
        json!([{ "account": "r", "keys": true, "cache": {}, "exchanges": bybit_reads("67000.1") }]),
        json!({ "res": { "out": null, "need": summary, "ticket": true, "title": "Place This LIVE Order?", "button": "Place Order" },
            "notes": { "ticketIssued": { "kind": "order", "accountId": "r", "payload": { "symbol": "BTCUSDT", "side": "buy",
                "type": "market", "qty": "0.000500", "limit": null, "stop": null, "stopLoss": null, "takeProfit": null } } } }),
    );
    let rec = with_rust_notes(rec, &["st", "verdict"]);
    assert_eq!(differences(&rec), Vec::<String>::new());
    let d = replay(&rec.to_string()).unwrap();
    assert_eq!(d.notes["verdict"]["needsApproval"], json!(true));
    assert_eq!(d.notes["st"]["equity"], json!(634.21));
}

#[test]
fn a_refusal_names_its_reason() {
    let rec = record(
        "trade_order",
        json!({ "symbol": "BTCUSDT", "side": "buy", "qty": "1" }),
        paper_pre(),
        json!([{ "account": "b", "keys": true, "cache": {}, "exchanges": bybit_reads("67000.1") }]),
        json!({ "res": res_out("Not done (PAPER · Demo): That's about $67,000.10; this account allows at most $1,000.00 per order."),
            "notes": { "verdict": { "ok": false, "codes": ["order_size"],
                "texts": ["That's about $67,000.10; this account allows at most $1,000.00 per order."] } } }),
    );
    assert_eq!(differences(&with_rust_notes(rec, &["st"])), Vec::<String>::new());
}

#[test]
fn an_order_with_no_readable_answer_is_counted_and_never_resent() {
    let mut lost = create("0.001000");
    lost["io"] = json!("SocketTimeoutException");
    lost["host"] = json!("api-demo.bybit.com");
    lost.as_object_mut().unwrap().remove("reply");
    let mut rec = paper_buy(lost);
    rec["kotlin"]["res"] = res_out(&format!(
        "Not sure it went through: Couldn't reach api-demo.bybit.com (SocketTimeoutException). The order was sent, so it may have been placed. {SUMMARY_PAPER}\nDon't send it again: check trade_account (open orders and positions) first."
    ));
    assert_eq!(differences(&rec), Vec::<String>::new());
    // and if Kotlin hadn't counted it, that is a difference (fail closed)
    rec["kotlin"]["notes"]["counted"] = Value::Null;
    assert_eq!(fields(&rec), ["counted"]);
}

#[test]
fn a_prop_firm_entry_whose_brackets_are_refused() {
    let nq =
        json!({ "id": "CON.F.US.ENQ.Z26", "name": "NQZ6", "tickSize": 0.25, "tickValue": 5, "activeContract": true });
    let entry = |tag: &str, extra: Value| {
        let mut b = json!({ "accountId": 465, "contractId": "CON.F.US.ENQ.Z26", "type": 2, "side": 0, "size": 1, "limitPrice": null,
            "stopPrice": null, "trailPrice": null, "customTag": tag });
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        b
    };
    let ex = vec![
        login(),
        post(
            "px.contract",
            "/api/Contract/search",
            &json!({ "searchText": "NQ", "live": false }),
            &px(json!({ "contracts": [nq] })),
        ),
        post(
            "px.bars",
            "/api/History/retrieveBars",
            &json!({ "contractId": "CON.F.US.ENQ.Z26", "live": false,
            "startTime": "2026-12-21T09:40:00.012Z", "endTime": "2026-12-21T10:00:00.012Z", "unit": 2, "unitNumber": 1, "limit": 20,
            "includePartialBar": true }),
            &px(json!({ "bars": [{ "t": "2026-12-21T09:59:00+00:00", "c": 21000 }] })),
        ),
        post(
            "px.accounts",
            "/api/Account/search",
            &json!({ "onlyActiveAccounts": true }),
            &px(json!({ "accounts": [{ "id": 465, "name": "PRAC", "balance": 50000 }] })),
        ),
        post("px.positions", "/api/Position/searchOpen", &json!({ "accountId": 465 }), &px(json!({ "positions": [] }))),
        post("px.orders", "/api/Order/searchOpen", &json!({ "accountId": 465 }), &px(json!({ "orders": [] }))),
        post(
            "px.place",
            "/api/Order/place",
            &entry(
                TAG,
                json!({ "stopLossBracket": { "ticks": 40, "type": 4 },
            "takeProfitBracket": { "ticks": 80, "type": 1 } }),
            ),
            &json!({ "orderId": null, "success": false, "errorCode": 2, "errorMessage": "Brackets need Auto OCO" })
                .to_string(),
        ),
        post("px.place", "/api/Order/place", &entry(&format!("{TAG}-2"), json!({})), &px(json!({ "orderId": 9002 }))),
        post(
            "px.place",
            "/api/Order/place",
            &entry(&format!("{TAG}-sl"), json!({ "type": 4, "side": 1, "stopPrice": 20990.0 })),
            &px(json!({ "orderId": 9003 })),
        ),
        post(
            "px.place",
            "/api/Order/place",
            &entry(&format!("{TAG}-tp"), json!({ "type": 1, "side": 1, "limitPrice": 21020.0 })),
            &px(json!({ "orderId": 9004 })),
        ),
    ];
    let mut refused = ex.clone();
    let summary = "PAPER · Prop: BUY 1 contract NQZ6 at market (about $420,000.00 of contract value). Stop loss 20990.00. Take profit 21020.00. Worst case: about $200.00 lost if the stop is hit (more if the price jumps past it).";
    let rec = record(
        "trade_order",
        json!({ "symbol": "NQ", "side": "buy", "qty": 1, "stop_loss": 20990, "take_profit": 21020 }),
        json!({ "accounts": [account("p", "Prop", "projectx", "paper")] }),
        json!([{ "account": "p", "keys": true, "cache": { "contracts": {} }, "exchanges": ex }]),
        json!({ "res": res_out(&format!("Sent. {summary}\nOrder id: 9002\nstop placed as its own order\ntake profit placed as its own order\nPAPER: no real money. Check fills with trade_account.")),
            "notes": { "counted": { "orders": true, "plan": false } } }),
    );
    let rec = with_rust_notes(rec, &["st", "verdict"]);
    assert_eq!(differences(&rec), Vec::<String>::new());
    assert_eq!(compare(&rec.to_string()).orders, 4, "bracketed, entry, stop, target");

    // the entry filled but its stop was refused: Atlas closed it at once. It was a trade, so it stays counted (R13-R7)
    refused.pop();
    refused.last_mut().unwrap()["reply"] =
        json!(json!({ "success": false, "errorCode": 9, "errorMessage": "No stops now" }).to_string());
    refused.push(post(
        "px.closeContract",
        "/api/Position/closeContract",
        &json!({ "accountId": 465, "contractId": "CON.F.US.ENQ.Z26" }),
        &px(json!({})),
    ));
    let mut rec = rec;
    rec["legs"][0]["exchanges"] = json!(refused);
    let rec = with_rust_notes(rec, &["error"]);
    assert_eq!(fields(&rec), ["res.out"], "counted on both sides; only the made-up words above differ");
    let mut uncounted = rec;
    uncounted["kotlin"]["notes"]["counted"] = Value::Null;
    assert_eq!(fields(&uncounted), ["counted", "res.out"]);
}

#[test]
fn a_live_cancel_keeps_the_stop_that_guards_a_position() {
    let pos =
        json!({ "positions": [{ "contractId": "CON.F.US.ENQ.Z26", "type": 1, "size": 1, "averagePrice": 21000 }] });
    let orders = json!({ "orders": [
        { "id": 31, "contractId": "CON.F.US.ENQ.Z26", "type": 4, "side": 1, "size": 1, "stopPrice": 20950 },
        { "id": 32, "contractId": "CON.F.US.ENQ.Z26", "type": 1, "side": 0, "size": 1, "limitPrice": 20800 } ] });
    let ex = vec![
        login(),
        post(
            "px.accounts",
            "/api/Account/search",
            &json!({ "onlyActiveAccounts": true }),
            &px(json!({ "accounts": [{ "id": 465, "name": "PRAC", "balance": 50000 }] })),
        ),
        post("px.positions", "/api/Position/searchOpen", &json!({ "accountId": 465 }), &px(pos)),
        post("px.orders", "/api/Order/searchOpen", &json!({ "accountId": 465 }), &px(orders)),
        post("px.cancel", "/api/Order/cancel", &json!({ "accountId": 465, "orderId": 32 }), &px(json!({}))),
    ];
    // the position's symbol is its contract id (this connection never looked the contract up), so is the stop's
    let rec = record(
        "trade_cancel",
        json!({ "all": true }),
        json!({ "accounts": [account("p", "Prop", "projectx", "live")] }),
        json!([{ "account": "p", "keys": true, "cache": { "contracts": {} }, "exchanges": ex }]),
        json!({ "res": res_out("LIVE · Prop: cancelled #31 (not cancelled: it guards your open CON.F.US.ENQ.Z26 position; close the position with trade_close instead), #32."),
            "notes": { "cancels": [{ "id": "31", "result": "kept" }, { "id": "32", "result": "cancelled" }] } }),
    );
    assert_eq!(differences(&rec), Vec::<String>::new());
}

#[test]
fn the_stop_switch_across_accounts_with_one_unreachable() {
    let mut reads = bybit_reads("67000.1");
    reads[3] = get(
        "bybit.orders",
        "/v5/order/realtime",
        "category=spot",
        &by(&json!({ "list": [
        { "orderId": "o1", "symbol": "BTCUSDT", "side": "Buy", "orderType": "Limit", "qty": "0.001", "price": "60000" }] })),
    );
    let ex = vec![
        reads[2].clone(),
        reads[3].clone(),
        post(
            "bybit.cancel",
            "/v5/order/cancel",
            &json!({ "category": "spot", "symbol": "BTCUSDT", "orderId": "o1" }),
            &by(&json!({})),
        ),
    ];
    let rec = record(
        "trade_stop_all",
        json!({ "reason": "user" }),
        json!({ "accounts": [account("b", "Demo", "bybit", "paper"), account("p", "Prop", "projectx", "live")] }),
        json!([{ "account": "b", "keys": true, "cache": {}, "exchanges": ex }, { "account": "p", "keys": false, "cache": {}, "exchanges": [] }]),
        json!({ "res": res_out("Trading is STOPPED on every account. Prop: open orders couldn't be cancelled (The keys for Prop are missing; connect it again in Me → Trading.) Check them at your broker. Demo #o1 cancelled. Open positions were left as they are, with their stop losses and targets (close them with trade_close if the user wants). Only the user can turn trading back on, in Me → Trading."),
            "notes": { "stops": [{ "account": "b", "orders": [{ "id": "o1", "result": "cancelled" }] },
                { "account": "p", "orders": [], "unreachable": true, "crash": false }] } }),
    );
    assert_eq!(differences(&rec), Vec::<String>::new());
}

#[test]
fn a_live_plan_is_capped_by_the_accounts_limits() {
    let rec = record(
        "trade_plan",
        json!({ "summary": "Scalp NQ on the open", "symbols": ["nq", "es"], "sides": ["buy"], "max_orders": 9, "max_contracts": 5, "hours": 2 }),
        json!({ "accounts": [{ "id": "p", "name": "Prop", "broker": "projectx", "mode": "live",
            "limits": { "maxContracts": 2, "maxOrdersPerDay": 3 } }] }),
        json!([]),
        json!({ "res": { "out": null, "need": "Covers up to 3 LIVE order(s), each up to $50.00 (spot) or 2 contract(s) (futures).\n\nLIVE · Prop\nScalp NQ on the open\n\nWhat Atlas will hold it to: up to 3 order(s) only in NQ, ES (buy only), each at most $50.00 (spot) or 2 contract(s) (futures), for 2 hours. Every account limit still applies. Losses are possible; nothing is guaranteed.",
                "ticket": true, "title": "Confirm This Trading Plan?", "button": "Confirm Plan" },
            "notes": {} }),
    );
    let p = json!({ "accountId": "p", "summary": "Scalp NQ on the open", "symbols": ["NQ", "ES"], "sides": ["buy"], "maxOrders": 3,
        "maxOrderUsd": 50.0, "maxContracts": 2.0, "expiresAt": NOW + 7_200_000, "used": 0, "confirmed": false });
    let mut rec = rec;
    rec["kotlin"]["notes"]["plan"] = p.clone();
    rec["kotlin"]["notes"]["ticketIssued"] = json!({ "kind": "plan", "accountId": "p", "payload": p });
    assert_eq!(differences(&rec), Vec::<String>::new());
}

#[test]
fn an_expired_approval_is_refused() {
    let mut rec = record(
        "trade_order",
        json!({}),
        paper_pre(),
        json!([]),
        json!({ "res": res_out("Error: That approval has expired (3 minutes). Check the price again and ask again."),
            "notes": { "error": { "crash": false } } }),
    );
    rec["ticket"] =
        json!({ "found": true, "kind": "order", "accountId": "b", "payload": {}, "expires": NOW - 1, "now": NOW });
    assert_eq!(differences(&rec), Vec::<String>::new());
    rec["ticket"]["kind"] = json!("close");
    assert_eq!(fields(&rec), ["res.out"], "a ticket for another kind is 'already used'");
}

#[test]
fn records_that_could_carry_a_credential_are_refused() {
    let base = paper_buy(create("0.001000"));
    let mut with_header = base.clone();
    with_header["legs"][0]["exchanges"][0]["headers"] = json!({ "X-BAPI-API-KEY": "k" });
    let mut with_token = base.clone();
    with_token["legs"][0]["exchanges"].as_array_mut().unwrap().insert(
        0,
        json!({ "op": "px.login", "code": 200, "reply": "{\"success\":true,\"token\":\"eyJhbGciOi.real.token\"}" }),
    );
    let mut with_key = base.clone();
    with_key["legs"][0]["exchanges"].as_array_mut().unwrap().insert(
        0,
        json!({ "op": "px.login", "code": 200, "body": "{\"userName\":\"jane\",\"apiKey\":\"k\"}", "reply": "{\"success\":true,\"token\":\"[token]\"}" }),
    );
    let mut incomplete = base.clone();
    incomplete["legs"][0]["exchanges"][4].as_object_mut().unwrap().remove("body");
    let mut newer = base;
    newer["v"] = json!(2);
    let before = stats()["rejected"].as_u64().unwrap();
    for (rec, why) in [
        (with_header, "headers"),
        (with_token, "token"),
        (with_key, "request"),
        (incomplete, "without"),
        (newer, "format"),
    ] {
        let d = differences(&rec);
        assert!(d.len() == 1 && d[0].starts_with("rejected") && d[0].contains(why), "{why}: {d:?}");
        assert!(!d[0].contains("eyJ") && !d[0].contains("apiKey\":\"k"), "the refusal never quotes the value: {d:?}");
    }
    assert!(stats()["rejected"].as_u64().unwrap() >= before + 5);
}

#[test]
fn keys_that_could_not_be_unlocked_are_a_refusal_of_their_own() {
    let words = "Error: Atlas couldn't unlock the keys for Demo just now (they're kept), so nothing was sent. Try again in a moment.";
    let rec = record(
        "trade_order",
        json!({ "symbol": "BTCUSDT", "side": "buy", "qty": "0.001" }),
        paper_pre(),
        json!([{ "account": "b", "keys": false, "locked": true, "cache": {}, "exchanges": [] }]),
        json!({ "res": res_out(words), "notes": { "error": { "crash": false } } }),
    );
    let r = compare(&rec.to_string());
    assert!(r.compared && r.mismatches.is_empty() && r.keys_locked, "{r:?}");
    assert_eq!(r.to_json()["refusal"], json!("keys_locked"));
    // still a difference when Kotlin says something else, or sends anyway
    let mut missing = rec.clone();
    missing["legs"][0]["locked"] = json!(false);
    assert_eq!(fields(&missing), ["res.out"], "missing and locked are different answers");
    let mut sent = rec;
    sent["legs"][0]["exchanges"] = json!([create("0.001000")]);
    assert_eq!(fields(&sent), ["reads"], "an order sent with the keys locked is reported");
}
