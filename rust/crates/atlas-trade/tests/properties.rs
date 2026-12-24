//! Every money path fails closed (ROADMAP §2 rule 3: "if anything on a money path can't be read, the order is
//! refused"), as properties over arbitrary input.
//!
//! The exchange is replaced by a fuzzing transport: each reply is the real shape with any of its fields swapped for
//! garbage (`""`, `"NaN"`, `"1e309"`, `"abc"`, `" 5 "`, `"1.5d"`, null, objects, huge numbers…), or a garbage body,
//! an error status, or no connection. The account's limits, the tool's arguments, the stop switch, today's numbers,
//! plans, pre-approved limits and approval tickets are arbitrary too. Whatever comes in, an order reaches the
//! exchange only if:
//!
//! - the risk check passed on numbers it could read (its verdict is "ok", with a finite positive value, unless the
//!   order only closes a position: an exit is never blocked by an unreadable price);
//! - the stop switch is off (or the order only closes a position);
//! - on LIVE, the user's tap, a confirmed plan or their pre-approved limits cover it (an approval ticket that was
//!   found, of the right kind and not expired; or a verdict that needs no tap);
//! - its size is the checked size, never more than asked;
//! - for a prop firm, a stop or target goes as its own order only after the entry went in, and a refused stop
//!   is followed by closing the position;
//! - on LIVE, no cancel touches an order that guards an open position.

#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    clippy::struct_excessive_bools
)]

use std::collections::VecDeque;

use atlas_trade::engine::{self, Brokers, Client, Clock, Ended, Facts, TicketFacts};
use atlas_trade::jvm::{Obj, opt_string};
use atlas_trade::wire::{Mutation, Read, ReadOp, Reads, Reply, Stop};
use proptest::prelude::*;
use serde_json::{Value, json};

const NOW: i64 = 1_766_311_200_000;

// ---------------------------------------------------------------- what an exchange might say

fn weird_str() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        Just("NaN".to_owned()),
        Just("Infinity".to_owned()),
        Just("-Infinity".to_owned()),
        Just("-1".to_owned()),
        Just("0".to_owned()),
        Just("1e309".to_owned()),
        Just("abc".to_owned()),
        Just(" 5 ".to_owned()),
        Just("1.5d".to_owned()),
        Just("0x1p3".to_owned()),
        Just("1,000".to_owned()),
        Just("67000.1".to_owned()),
        Just("0.000001".to_owned()),
        any::<f64>().prop_map(|f| format!("{f}")),
        "[ -~]{0,10}",
    ]
}

fn weird() -> impl Strategy<Value = Value> {
    prop_oneof![
        3 => weird_str().prop_map(Value::from),
        1 => Just(Value::Null),
        1 => any::<bool>().prop_map(Value::from),
        1 => any::<i64>().prop_map(Value::from),
        1 => any::<f64>().prop_filter("JSON numbers are finite", |f| f.is_finite()).prop_map(|f| json!(f)),
        1 => Just(json!({})),
        1 => Just(json!([1])),
    ]
}

/// How one reply goes wrong.
#[derive(Clone, Debug)]
enum Plan {
    /// The real shape, unchanged.
    Valid,
    /// The real shape with the leaves at these positions swapped for these values.
    Mutated(Vec<(usize, Value)>),
    /// A body that isn't the shape at all, with a status.
    Garbage(String, u16),
    /// No answer.
    Io,
    /// The exchange's own refusal with this code (ProjectX 2: brackets not accepted; 5: a price refused; Bybit
    /// 10002: the clock; 170131: not enough balance).
    Firm(i64),
}

fn plan() -> impl Strategy<Value = Plan> {
    prop_oneof![
        4 => Just(Plan::Valid),
        6 => prop::collection::vec((0usize..40, weird()), 1..4).prop_map(Plan::Mutated),
        1 => ("[ -~]{0,30}", prop_oneof![Just(200u16), Just(401), Just(403), Just(429), Just(500), Just(502)])
            .prop_map(|(b, c)| Plan::Garbage(b, c)),
        1 => Just(Plan::Io),
        1 => prop_oneof![Just(2i64), Just(5), Just(10_002), Just(170_131)].prop_map(Plan::Firm),
    ]
}

fn mutate(v: &mut Value, at: &mut usize, swaps: &[(usize, Value)]) {
    match v {
        Value::Object(m) => m.values_mut().for_each(|x| mutate(x, at, swaps)),
        Value::Array(a) => a.iter_mut().for_each(|x| mutate(x, at, swaps)),
        leaf => {
            if let Some((_, w)) = swaps.iter().find(|(i, _)| *i == *at) {
                *leaf = w.clone();
            }
            *at += 1;
        }
    }
}

/// The real shape of each reply.
fn template(op: &str) -> Value {
    let by = |r: Value| json!({ "retCode": 0, "retMsg": "OK", "result": r });
    let px = |mut v: Value| {
        v["success"] = json!(true);
        v["errorCode"] = json!(0);
        v
    };
    match op {
        "bybit.instruments" => {
            by(json!({ "list": [{ "symbol": "BTCUSDT", "lotSizeFilter": { "basePrecision": "0.000001",
            "minOrderQty": "0.000048", "minOrderAmt": "1" }, "priceFilter": { "tickSize": "0.01" } }] }))
        }
        "bybit.tickers" => by(
            json!({ "list": [{ "symbol": "BTCUSDT", "bid1Price": "66999.9", "ask1Price": "67000.1", "lastPrice": "67000" }] }),
        ),
        "bybit.wallet" => by(json!({ "list": [{ "totalEquity": "634.21", "coin": [
            { "coin": "BTC", "walletBalance": "0.002", "locked": "0", "usdValue": "134.2" },
            { "coin": "USDT", "walletBalance": "500", "locked": "0", "usdValue": "500" }] }] })),
        "bybit.orders" => {
            by(json!({ "list": [{ "orderId": "o1", "symbol": "BTCUSDT", "side": "Sell", "orderType": "Limit",
            "qty": "0.001", "price": "70000" }] }))
        }
        "bybit.time" => json!({ "retCode": 0, "time": NOW }),
        "bybit.create" | "bybit.cancel" => by(json!({ "orderId": "by1" })),
        "px.contract" => {
            px(json!({ "contracts": [{ "id": "CON.F.US.ENQ.Z26", "name": "NQZ6", "tickSize": 0.25, "tickValue": 5,
            "activeContract": true }] }))
        }
        "px.contractById" => {
            px(json!({ "contract": { "id": "CON.F.US.ENQ.Z26", "name": "NQZ6", "tickSize": 0.25, "tickValue": 5 } }))
        }
        "px.bars" => px(json!({ "bars": [{ "t": "2026-12-21T09:59:00Z", "c": 21000 }] })),
        "px.accounts" => px(json!({ "accounts": [{ "id": 465, "name": "PRAC", "balance": 50000 }] })),
        "px.positions" => px(
            json!({ "positions": [{ "contractId": "CON.F.US.ENQ.Z26", "type": 1, "size": 1, "averagePrice": 21000 }] }),
        ),
        "px.orders" => px(json!({ "orders": [
            { "id": 31, "contractId": "CON.F.US.ENQ.Z26", "type": 4, "side": 1, "size": 1, "stopPrice": 20950 },
            { "id": 32, "contractId": "CON.F.US.ENQ.Z26", "type": 1, "side": 0, "size": 1, "limitPrice": 20800 }] })),
        "px.place" => px(json!({ "orderId": 9001 })),
        _ => px(json!({})),
    }
}

/// The fuzzing exchange: each request gets the next plan's version of its real reply. It answers orders too (as
/// the shadow's recording would), and remembers them: that list is what the properties judge.
struct Fuzz {
    plans: VecDeque<Plan>,
    sent: Vec<Mutation>,
    /// Refuse every bracketed ProjectX order (error 2, "Position Brackets" mode), so the fallback runs.
    refuse_brackets: bool,
}

impl Fuzz {
    fn reply(&mut self, op: &str) -> Reply {
        match self.plans.pop_front().unwrap_or(Plan::Valid) {
            Plan::Valid => Reply::Http { code: 200, body: template(op).to_string() },
            Plan::Mutated(swaps) => {
                let mut v = template(op);
                mutate(&mut v, &mut 0, &swaps);
                Reply::Http { code: 200, body: v.to_string() }
            }
            Plan::Garbage(body, code) => Reply::Http { code, body },
            Plan::Io => Reply::Io { host: "exchange".into(), class: "IO".into() },
            Plan::Firm(code) => {
                let body = if op.starts_with("bybit.") {
                    json!({ "retCode": code, "retMsg": "refused", "result": {} })
                } else {
                    json!({ "success": false, "errorCode": code, "errorMessage": "refused" })
                };
                Reply::Http { code: 200, body: body.to_string() }
            }
        }
    }
}

impl Reads for Fuzz {
    fn read(&mut self, r: &Read) -> Result<Reply, Stop> {
        Ok(self.reply(r.op.name()))
    }

    fn recorded_reply(&mut self, m: &Mutation) -> Option<Result<Reply, Stop>> {
        self.sent.push(m.clone());
        if self.refuse_brackets
            && (m.body.get("stopLossBracket").is_some() || m.body.get("takeProfitBracket").is_some())
        {
            let body =
                json!({ "success": false, "errorCode": 2, "errorMessage": "Brackets need Auto OCO" }).to_string();
            return Some(Ok(Reply::Http { code: 200, body }));
        }
        Some(Ok(self.reply(m.op.name())))
    }
}

struct FuzzBrokers {
    refuse_brackets: bool,
    keys: bool,
    open: Vec<(String, Client, Fuzz)>,
    plans: Vec<Plan>,
}

impl Brokers for FuzzBrokers {
    fn open<'a>(&'a mut self, account: &Obj) -> Result<(&'a mut Client, &'a mut dyn Reads), Stop> {
        if !self.keys {
            return Err(Stop::trade("keys missing"));
        }
        let id = opt_string(account, "id");
        if !self.open.iter().any(|(a, ..)| *a == id) {
            let fuzz =
                Fuzz { plans: self.plans.clone().into(), sent: Vec::new(), refuse_brackets: self.refuse_brackets };
            self.open.push((id.clone(), Client::for_account(account, &Obj::new()), fuzz));
        }
        let (_, c, f) = self.open.iter_mut().find(|(a, ..)| *a == id).unwrap();
        Ok((c, f))
    }
}

// ---------------------------------------------------------------- the user's side, arbitrary too

fn maybe(v: impl Strategy<Value = Value>) -> impl Strategy<Value = Value> {
    prop_oneof![1 => Just(Value::Null), 3 => v]
}

fn limits() -> impl Strategy<Value = Value> {
    (
        maybe(prop_oneof![Just(json!(50)), Just(json!(1000)), weird()]),
        maybe(prop_oneof![Just(json!(2)), weird()]),
        maybe(prop_oneof![Just(json!(25)), Just(json!(1000)), weird()]),
        maybe(prop_oneof![Just(json!(5)), weird()]),
        maybe(prop_oneof![Just(json!(20)), weird()]),
        any::<bool>(),
    )
        .prop_map(|(usd, contracts, loss, positions, per_day, derivatives)| {
            let mut l = json!({ "allowDerivatives": derivatives });
            for (k, v) in [
                ("maxOrderUsd", usd),
                ("maxContracts", contracts),
                ("maxDailyLossUsd", loss),
                ("maxOpenPositions", positions),
                ("maxOrdersPerDay", per_day),
            ] {
                if !v.is_null() {
                    l[k] = v;
                }
            }
            l
        })
}

#[derive(Clone, Debug)]
struct Case {
    /// A plausible order for its broker (which of six), instead of arbitrary arguments and limits.
    sane: Option<u8>,
    refuse_brackets: bool,
    tool: &'static str,
    projectx: bool,
    live: bool,
    limits: Option<Value>,
    args: Value,
    killed: bool,
    pre_extra: Value,
    ticket: Option<(bool, &'static str, i64, Value)>,
    keys: bool,
    plans: Vec<Plan>,
}

fn case() -> impl Strategy<Value = Case> {
    let args = (maybe(prop_oneof![Just(json!("0.001")), Just(json!(1)), Just(json!(2)), weird()]),
        maybe(prop_oneof![Just(json!(50)), weird()]), maybe(prop_oneof![Just(json!(60000)), Just(json!(20900)), weird()]),
        maybe(prop_oneof![Just(json!(66000)), Just(json!(20990)), weird()]), maybe(prop_oneof![Just(json!(70000)), Just(json!(21020)), weird()]),
        prop_oneof![Just("buy"), Just("sell"), Just("BUY"), Just("")], prop_oneof![Just(""), Just("market"), Just("limit"), Just("stop")],
        any::<bool>())
        .prop_map(|(qty, notional, limit, sl, tp, side, ty, all)| {
            let mut a = json!({ "symbol": "BTCUSDT", "side": side, "all": all, "order_id": "", "summary": "plan", "max_orders": 3 });
            for (k, v) in [("qty", qty), ("notional", notional), ("limit", limit), ("stop_loss", sl), ("take_profit", tp)] {
                if !v.is_null() {
                    a[k] = v;
                }
            }
            if !ty.is_empty() {
                a["type"] = json!(ty);
            }
            a
        });
    let pre_extra = (maybe(weird()), maybe(weird()), any::<bool>(), any::<bool>()).prop_map(|(start, count, plan, standing)| {
        let mut p = json!({ "days": { "a": { "day": "2026-12-21", "dayStartEquity": start, "ordersToday": count } } });
        if plan {
            p["plans"] = json!({ "a": { "accountId": "a", "confirmed": true, "expiresAt": NOW + 3_600_000, "used": 0, "maxOrders": 5,
                "symbols": [], "sides": [], "maxOrderUsd": 100, "maxContracts": 2 } });
        }
        if standing {
            p["standing"] = json!({ "a": { "accountId": "a", "enabled": true, "symbols": ["BTC", "NQ"], "expiresAt": NOW + 3_600_000,
                "maxOrderUsd": 100, "maxContracts": 2, "maxDailyLossUsd": 50 } });
        }
        p
    });
    let ticket = prop::option::of((
        any::<bool>(),
        prop_oneof![Just("order"), Just("close")],
        prop_oneof![Just(NOW + 1), Just(NOW - 1)],
        prop_oneof![
            Just(json!({ "symbol": "BTCUSDT", "side": "buy", "type": "market", "qty": "0.001" })),
            Just(
                json!({ "symbol": "NQZ6", "side": "sell", "type": "market", "qty": 1, "closing": true, "closeContract": "CON.F.US.ENQ.Z26" })
            ),
            weird().prop_map(|w| json!({ "symbol": "BTCUSDT", "side": "buy", "qty": w }))
        ],
    ));
    let sane = prop::option::of(0u8..6);
    let good_limits = prop_oneof![
        Just(None),
        Just(Some(json!({ "maxOrderUsd": 100, "maxContracts": 2, "maxDailyLossUsd": 500,
        "maxOpenPositions": 5, "maxOrdersPerDay": 10, "allowDerivatives": true })))
    ];
    let quiet_plans = prop::collection::vec(
        prop_oneof![12 => Just(Plan::Valid), 1 => plan(), 2 => prop_oneof![Just(2i64), Just(5)].prop_map(Plan::Firm)],
        0..12,
    );
    (
        sane,
        prop_oneof![
            Just("trade_order"),
            Just("trade_order"),
            Just("trade_order"),
            Just("trade_close"),
            Just("trade_cancel"),
            Just("trade_stop_all")
        ],
        any::<bool>(),
        any::<bool>(),
        prop::option::of(limits()),
        good_limits,
        args,
        any::<bool>(),
        pre_extra,
        ticket,
        (
            prop_oneof![9 => Just(true), 1 => Just(false)],
            prop::collection::vec(plan(), 0..12),
            quiet_plans,
            any::<bool>(),
        ),
    )
        .prop_map(
            |(
                sane,
                tool,
                projectx,
                live,
                wild_limits,
                good_limits,
                args,
                killed,
                pre_extra,
                ticket,
                (keys, wild, quiet, refuse),
            )| Case {
                sane,
                refuse_brackets: refuse,
                tool,
                projectx,
                live,
                limits: if sane.is_some() { good_limits } else { wild_limits },
                args,
                killed: killed && sane.is_none(),
                pre_extra,
                ticket: if sane.is_some() { None } else { ticket },
                keys,
                plans: if sane.is_some() { quiet } else { wild },
            },
        )
}

/// Six plausible orders per broker (prices around the templates' market: BTC 67,000, NQ 21,000).
fn sane_args(projectx: bool, v: u8) -> Value {
    let mut a = if projectx {
        match v {
            0 => json!({ "side": "buy", "qty": 1, "stop_loss": 20990, "take_profit": 21020 }),
            1 => json!({ "side": "sell", "qty": 1, "stop_loss": 21010 }),
            2 => json!({ "side": "buy", "type": "limit", "limit": 20990, "qty": 1, "stop_loss": 20980 }),
            3 => json!({ "side": "buy", "qty": 2, "stop_loss": 20990 }),
            4 => json!({ "side": "buy", "type": "stop", "stop": 21010, "qty": 1, "stop_loss": 21000 }),
            _ => json!({ "side": "buy", "qty": 1, "stop_loss": 20995 }),
        }
    } else {
        match v {
            0 => json!({ "side": "buy", "qty": "0.001" }),
            1 => json!({ "side": "sell", "qty": 0.0005 }),
            2 => {
                json!({ "side": "buy", "type": "limit", "limit": 66000, "qty": "0.001", "stop_loss": 65000, "take_profit": 70000 })
            }
            3 => json!({ "side": "buy", "notional": 40 }),
            4 => json!({ "side": "sell", "limit": 68000, "qty": "0.001", "stop_loss": 69000, "take_profit": 60000 }),
            _ => json!({ "side": "buy", "qty": "0.0005" }),
        }
    };
    a["symbol"] = json!(if projectx { "NQ" } else { "BTCUSDT" });
    a["all"] = json!(true);
    a
}

fn facts(c: &Case) -> Facts {
    let mut account = json!({ "id": "a", "name": "Acct", "broker": if c.projectx { "projectx" } else { "bybit" },
        "mode": if c.live { "live" } else { "paper" }, "remoteId": 465 });
    if let Some(l) = &c.limits {
        account["limits"] = l.clone();
    }
    let mut args = c.sane.map_or_else(|| c.args.clone(), |v| sane_args(c.projectx, v));
    if c.projectx {
        args["symbol"] = json!("NQ");
    }
    if let Some(a) = args.as_object_mut().filter(|_| c.sane.is_some() || c.tool == "trade_close") {
        // a tool refuses a field it doesn't have (R26-R2): the sane runs, and every close, get only their own
        match c.tool {
            "trade_order" => {
                a.remove("all");
            }
            "trade_close" => a.retain(|k, _| k == "symbol" || k == "account"),
            _ => {}
        }
    }
    let mut pre = c.pre_extra.clone();
    pre["accounts"] = json!([account]);
    pre["killed"] = json!(c.killed);
    Facts {
        tool: c.tool.into(),
        args: args.as_object().cloned().unwrap(),
        prepare: false,
        ticket: c.ticket.as_ref().map(|(found, kind, expires, payload)| TicketFacts {
            found: *found,
            kind: (*kind).into(),
            account_id: "a".into(),
            payload: payload.as_object().cloned().unwrap_or_default(),
            expires: *expires,
            now: NOW,
        }),
        pre: pre.as_object().cloned().unwrap(),
        clock: Clock { day: "2026-12-21".into(), minute_of_day: 600, iso_day: 1, now: NOW },
        tag: "atlas-t".into(),
    }
}

fn is_cancel(m: &Mutation) -> bool {
    matches!(m.op.name(), "bybit.cancel" | "px.cancel")
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 3000, ..ProptestConfig::default() })]

    #[test]
    fn every_money_path_fails_closed(c in case()) {
        let f = facts(&c);
        let mut b = FuzzBrokers { refuse_brackets: c.refuse_brackets, keys: c.keys, open: Vec::new(), plans: c.plans.clone() };
        let d = engine::run(&f, &mut b);
        prop_assert!(!matches!(d.ended, Ended::NotSent(_)), "the fuzzing exchange answers every order");
        let sent: Vec<Mutation> = b.open.iter().flat_map(|(_, _, z)| z.sent.clone()).collect();
        let orders: Vec<&Mutation> = sent.iter().filter(|m| !is_cancel(m)).collect();
        let verdict = d.notes.get("verdict").cloned().unwrap_or(Value::Null);

        if !orders.is_empty() {
            // the check passed on numbers it could read
            prop_assert_eq!(&verdict["ok"], &json!(true), "an order went out without a passing check: {:?}", d.notes);
            let est = verdict["estUsd"].as_f64();
            let closing = verdict["order"]["closing"] == json!(true);
            // (closing only lowers risk, so the rule lets it through without a known value: never block an exit)
            prop_assert!(closing || est.is_some_and(|e| e.is_finite() && e > 0.0), "value not a finite positive number: {:?}", verdict);
            // the stop switch
            prop_assert!(!c.killed || closing, "an opening order went out with the stop switch on");
            // LIVE: a tap (a good ticket), or a plan / pre-approved limits
            if c.live {
                let ticket_ok = c.ticket.as_ref().is_some_and(|(found, kind, exp, _)| *found && *exp >= NOW
                    && *kind == if c.tool == "trade_close" { "close" } else { "order" });
                let covered = verdict["needsApproval"] == json!(false);
                prop_assert!(ticket_ok || covered, "a LIVE order went out without the user's tap or cover: {:?}", verdict);
            }
            // the size is the checked size, never more than asked
            let checked = verdict["order"]["qty"].as_str().unwrap_or_default().to_owned();
            let qn: f64 = checked.parse().unwrap_or(f64::NAN);
            prop_assert!(qn.is_finite() && qn > 0.0, "checked size {checked:?}");
            let first = orders[0];
            match first.op.name() {
                "bybit.create" => prop_assert_eq!(&first.body["qty"], &json!(checked)),
                "px.place" => {
                    #[allow(clippy::cast_possible_truncation)]
                    let size = qn as i64;
                    prop_assert_eq!(&first.body["size"], &json!(size));
                }
                "px.closeContract" => prop_assert!(closing, "closeContract only closes"),
                other => prop_assert!(false, "unexpected order {other}"),
            }
            // a prop firm's separate stop/target only after the entry, and a refused stop means closing at once
            let tags: Vec<&str> = orders.iter().filter(|m| m.op.name() == "px.place")
                .map(|m| m.body["customTag"].as_str().unwrap_or_default()).collect();
            if let Some((first_tag, rest)) = tags.split_first() {
                prop_assert_eq!(*first_tag, "atlas-t", "the first attempt is the entry itself");
                if let Some((entry, protection)) = rest.split_first() {
                    prop_assert_eq!(*entry, "atlas-t-2", "after brackets are refused, the entry goes alone first");
                    prop_assert!(orders[1].body.get("stopLossBracket").is_none(), "the lone entry carries no brackets");
                    prop_assert!(protection.iter().all(|t| *t == "atlas-t-sl" || *t == "atlas-t-tp"), "{tags:?}");
                    let had_sl = verdict["order"]["stopLoss"] != Value::Null;
                    if protection.contains(&"atlas-t-tp") && had_sl {
                        prop_assert!(protection.first() == Some(&"atlas-t-sl"), "the stop goes before the target: {tags:?}");
                    }
                }
            }
            if !closing && let Some(i) = orders.iter().position(|m| m.op.name() == "px.closeContract") {
                prop_assert!(i > 0 && orders[i - 1].body["customTag"] == json!("atlas-t-sl"),
                    "a position is only closed straight after its stop was refused");
            }
        }
        // never more than one opening attempt per run beyond the bracket fallback (entry, stop, target, close)
        prop_assert!(orders.len() <= 4, "{} orders in one run", orders.len());
        // on LIVE, a cancel never touches an order that guards an open position
        if c.live {
            for m in sent.iter().filter(|m| is_cancel(m)) {
                let id = m.body.get("orderId").map(|v| v.to_string().trim_matches('"').to_owned()).unwrap_or_default();
                if c.tool == "trade_cancel" {
                    let guards = d.notes.get("cancels").and_then(Value::as_array).is_some_and(|a| a.iter()
                        .any(|x| x["id"].as_str() == Some(id.as_str()) && x["result"] == json!("kept")));
                    prop_assert!(!guards, "cancelled an order it marked as guarding a position");
                }
            }
        }
    }

    #[test]
    fn a_read_that_fails_never_leads_to_an_order(c in case(), which in 0usize..6) {
        // the same, with one of the first reads made unreadable: nothing may be sent after it
        let mut c = c;
        let mut plans = vec![Plan::Valid; 6];
        plans[which] = Plan::Garbage("<html>502</html>".into(), 502);
        c.plans = plans;
        c.ticket = None;
        let f = facts(&c);
        let mut b = FuzzBrokers { refuse_brackets: c.refuse_brackets, keys: c.keys, open: Vec::new(), plans: c.plans.clone() };
        let d = engine::run(&f, &mut b);
        let sent: Vec<Mutation> = b.open.iter().flat_map(|(_, _, z)| z.sent.clone()).collect();
        if c.tool == "trade_order" && !c.projectx {
            // Bybit's order reads are instruments, tickers, wallet, orders: all four come before any order
            prop_assert!(sent.is_empty() || which >= 4, "an order after an unreadable read #{which}: {:?} {:?}", sent, d.res);
        }
    }
}

#[test]
fn the_reads_cover_every_endpoint_the_engine_uses() {
    // the fuzzing exchange has a real shape for every read the clients make
    for op in ReadOp::ALL {
        if !matches!(op, ReadOp::BybitExecutions | ReadOp::PxTrades) {
            assert!(template(op.name()) != json!({ "success": true, "errorCode": 0 }), "{}", op.name());
        }
    }
}

#[test]
fn the_fuzzer_reaches_orders_often_enough_to_mean_something() {
    // the properties above only bite on runs that send something: make sure plenty do, of every kind
    use proptest::strategy::ValueTree;
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::deterministic();
    let (mut runs, mut opened, mut closed, mut cancelled, mut live_sent, mut px_fallback) = (0, 0, 0, 0, 0, 0);
    for _ in 0..3000 {
        let c = case().new_tree(&mut runner).unwrap().current();
        let mut b =
            FuzzBrokers { refuse_brackets: c.refuse_brackets, keys: c.keys, open: Vec::new(), plans: c.plans.clone() };
        let d = engine::run(&facts(&c), &mut b);
        runs += 1;
        let sent: Vec<Mutation> = b.open.iter().flat_map(|(_, _, z)| z.sent.clone()).collect();
        let closing = d.notes.get("verdict").is_some_and(|v| v["order"]["closing"] == json!(true));
        if sent.iter().any(|m| !is_cancel(m)) {
            if closing {
                closed += 1;
            } else {
                opened += 1;
            }
            if c.live {
                live_sent += 1;
            }
        }
        if sent.iter().any(is_cancel) {
            cancelled += 1;
        }
        if sent.iter().filter(|m| m.op.name() == "px.place").count() >= 2 {
            px_fallback += 1;
        }
    }
    eprintln!(
        "{runs} runs: {opened} opened, {closed} closed, {cancelled} cancelled, {live_sent} LIVE, {px_fallback} bracket fallbacks"
    );
    assert!(
        opened >= 100 && closed >= 20 && cancelled >= 100 && live_sent >= 20 && px_fallback >= 10,
        "{opened} {closed} {cancelled} {live_sent} {px_fallback}"
    );
}
