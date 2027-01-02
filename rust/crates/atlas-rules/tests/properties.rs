//! Properties of the consent rule that must hold for every message, not only the recorded ones. These are the hard
//! rule ("only the user's own words grant approval") stated as code; proptest searches for a counterexample.

use atlas_rules::consent::{WHY_NO_YES, WHY_SAYS_NO, consent};
use proptest::prelude::*;

/// Text that looks like chat: yes/no words, Nigerian English, punctuation, quotes, emoji, newlines, other scripts.
fn chatty() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just("yes"),
        Just("ok"),
        Just("no"),
        Just("not"),
        Just("don't"),
        Just("wait"),
        Just("sure"),
        Just("oya"),
        Just("send am"),
        Just("no wahala"),
        Just("always"),
        Just("k"),
        Just("sharp"),
        Just("please do"),
        Just("but"),
        Just(", "),
        Just(". "),
        Just("? "),
        Just("…"),
        Just(" - "),
        Just("\""),
        Just("“"),
        Just("”"),
        Just("`"),
        Just("```"),
        Just("\n"),
        Just("> "),
        Just("👍"),
        Just("👍🏾"),
        Just("❌"),
        Just("✅"),
        Just(" "),
        Just("Ẹ káàbọ̀"),
        Just("İ"),
        Just("Σ"),
        Just("\u{FEFF}"),
        Just("\u{A0}"),
    ];
    prop::collection::vec(piece, 0..24).prop_map(|v| v.concat())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, ..ProptestConfig::default() })]

    #[test]
    fn never_panics_and_stays_consistent(s in any::<String>()) {
        let c = consent(&s);
        prop_assert!(!c.always || c.yes, "always without yes");
        prop_assert_eq!(c.why.is_empty(), c.yes);
        prop_assert!(c.yes || c.why == WHY_SAYS_NO || c.why == WHY_NO_YES);
    }

    #[test]
    fn chat_like_text_stays_consistent(s in chatty()) {
        let c = consent(&s);
        prop_assert!(!c.always || c.yes);
        prop_assert_eq!(c.why.is_empty(), c.yes);
    }

    #[test]
    fn a_message_that_opens_with_a_refusal_is_never_a_yes(s in chatty(), opener in prop_oneof![
        Just("no, "), Just("No. "), Just("don't "), Just("wait "), Just("stop "), Just("never "), Just("👎 "), Just("❌"),
        Just("not now "), Just("hold on, "), Just("…nope "),
    ]) {
        let text = format!("{opener}{s}");
        prop_assert!(!consent(&text).yes, "{:?} read as a yes", text);
    }

    #[test]
    fn nothing_after_the_first_line_counts(s in chatty()) {
        let text = format!("what's this\n{s}");
        prop_assert!(!consent(&text).yes, "{:?} read as a yes", text);
    }

    #[test]
    fn quoted_words_never_count(s in "[^\"\n]{0,60}") {
        let text = format!("what does this mean: \"{s}\"");
        prop_assert!(!consent(&text).yes, "{:?} read as a yes", text);
    }
}

// ------------------------------------------------------------------------------------------------ autonomy (safety)

mod autonomy_safety {
    use atlas_rules::autonomy::{self as a, Grant, Policy, Where};
    use proptest::prelude::*;
    use std::collections::BTreeMap;

    fn kind() -> impl Strategy<Value = String> {
        prop_oneof![prop::sample::select(a::kind_ids().collect::<Vec<_>>()).prop_map(str::to_owned), "[a-z_]{0,12}"]
    }
    fn level() -> impl Strategy<Value = Option<String>> {
        prop::option::of(prop_oneof![
            Just("careful".to_owned()),
            Just("balanced".to_owned()),
            Just("autopilot".to_owned()),
            "[a-z]{0,8}"
        ])
    }
    fn grant() -> impl Strategy<Value = Grant> {
        (
            kind(),
            prop::sample::select(vec!["always", "today", "bot", "mission", "forever"]),
            prop::option::of("b[0-9]"),
            prop::option::of("m[0-9]"),
            prop::option::of("d[0-9]"),
        )
            .prop_map(|(kind, scope, bot_id, mission_id, day)| Grant {
                kind,
                scope: scope.into(),
                bot_id,
                mission_id,
                day,
                at: 1,
            })
    }
    fn policy() -> impl Strategy<Value = Option<Policy>> {
        let modes = prop::collection::btree_map(
            prop::sample::select(vec![
                "message", "publish", "purchase", "delete", "account", "terms", "command", "screen", "other",
            ])
            .prop_map(str::to_owned),
            prop::sample::select(vec!["ask", "allow", "deny", "weird"]).prop_map(str::to_owned),
            0..6,
        );
        let bot_levels = prop::collection::btree_map(
            "b[0-9]",
            prop_oneof![Just("careful".to_owned()), Just("autopilot".to_owned()), "[a-z]{0,5}"],
            0..3,
        );
        prop::option::of((level(), bot_levels, prop::collection::vec(grant(), 0..8), modes).prop_map(
            |(level, bot_levels, grants, modes)| Policy { level, bot_levels, grants, modes, ..Policy::default() },
        ))
    }
    fn where_() -> impl Strategy<Value = Where> {
        (
            any::<bool>(),
            prop::option::of("b[0-9]"),
            prop::option::of("m[0-9]"),
            prop::option::of("d[0-9]"),
            prop::option::of(prop::collection::vec(kind(), 0..5)),
        )
            .prop_map(|(must_ask, bot_id, mission_id, day, plan_kinds)| Where {
                must_ask,
                bot_id,
                mission_id,
                day,
                plan_kinds,
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 3000, ..ProptestConfig::default() })]

        /// The high tier and money always ask (or are denied): no level, grant, mode or plan lets them just happen.
        #[test]
        fn high_tier_and_money_never_just_happen(p in policy(), k in kind(), w in where_()) {
            let d = a::decide(p.as_ref(), &k, &w);
            if w.must_ask || a::tier_of(d.kind) == "high" {
                prop_assert!(d.act == "ask" || d.act == "deny", "{k} {w:?} → {d:?}");
            }
            prop_assert!(["go", "undo", "ask", "deny"].contains(&d.act));
        }

        /// "Never" wins for anything that isn't free.
        #[test]
        fn never_means_never(p in policy(), k in kind(), w in where_()) {
            let d = a::decide(p.as_ref(), &k, &w);
            let denied = a::kind_category(d.kind).and_then(|c| p.as_ref()?.modes.get(c)).is_some_and(|m| m == "deny");
            if denied && d.tier != "free" {
                prop_assert_eq!(d.act, "deny");
            }
        }

        /// High and free kinds can't be granted in advance, and an unknown kind never can.
        #[test]
        fn only_low_and_medium_kinds_are_granted(k in kind(), scope in "[a-z]{0,8}") {
            if let Ok(g) = a::make_grant(&k, &scope, Some("b1"), Some("m1"), Some("d1"), 1) {
                prop_assert!(matches!(a::tier_of(&g.kind), "low" | "medium") && a::is_kind(&g.kind));
            }
        }

        /// Atlas only gets bolder from the user's own tap or own words.
        #[test]
        fn bolder_needs_the_user(from in prop::sample::select(a::LEVELS.to_vec()), to in prop::sample::select(a::LEVELS.to_vec())) {
            let rank = |l: &str| a::LEVELS.iter().position(|x| *x == l).unwrap();
            if rank(to) > rank(from) {
                prop_assert!(a::can_change_level(from, to, false, false).is_err());
                prop_assert!(a::can_change_level(from, to, true, false).is_ok());
            }
        }

        /// A bot never works at a bolder level than the global one.
        #[test]
        fn bots_are_never_bolder(p in policy(), b in prop::option::of("b[0-9]")) {
            let rank = |l: &str| a::LEVELS.iter().position(|x| *x == l).unwrap();
            prop_assert!(rank(a::effective_level(p.as_ref(), b.as_deref())) <= rank(a::level_of(p.as_ref())));
        }
    }

    #[test]
    fn grants_never_cover_another_kind() {
        let g = Grant { kind: "publish".into(), scope: "always".into(), ..Grant::default() };
        assert!(!a::grant_covers(&g, "message_send", None, None, None));
        let _ = BTreeMap::<String, String>::new();
    }
}

// ------------------------------------------------------------------------------------------------ trade (fail-closed)

mod trade_safety {
    use atlas_rules::trade as t;
    use proptest::prelude::*;
    use serde_json::{Value, json};

    /// A loose JSON number the way apps and the model send them: a number, a numeric string, junk, null or nothing.
    fn loose() -> impl Strategy<Value = Option<Value>> {
        prop_oneof![
            3 => (-5.0f64..200_000.0).prop_map(|x| Some(json!(x))),
            1 => prop::sample::select(vec!["", "abc", "--5", "0x10", "1e3", " 42 ", "NaN", "Infinity", "-0"]).prop_map(|s| Some(json!(s))),
            1 => Just(Some(Value::Null)),
            1 => Just(None),
        ]
    }
    fn put(o: &mut Value, k: &str, v: Option<Value>) {
        if let Some(v) = v {
            o[k] = v;
        }
    }

    prop_compose! {
        fn case()(side in prop::sample::select(vec!["buy", "sell", "", "BUY", "hold"]), ty in prop::sample::select(vec!["market", "limit", "stop", "", "twap"]),
                  qty in loose(), notional in loose(), limit in loose(), stop in loose(), sl in loose(), tp in loose(), closing in any::<bool>(),
                  futures in any::<bool>(), live in any::<bool>(), killed in any::<bool>(), bid in loose(), ask in loose(), last in loose(),
                  start in loose(), equity in loose(), orders in loose(), now in loose(), plan_on in any::<bool>(), standing_on in any::<bool>(),
                  minute in 0.0f64..1440.0)
                 -> (Value, Value, Value, Value, Value, Value) {
            let mut order = json!({ "symbol": "BTCUSDT", "side": side, "type": ty, "closing": closing });
            put(&mut order, "qty", qty); put(&mut order, "notional", notional); put(&mut order, "limit", limit);
            put(&mut order, "stop", stop); put(&mut order, "stopLoss", sl); put(&mut order, "takeProfit", tp);
            let inst = json!({ "tickSize": "0.01", "qtyStep": "0.001", "minQty": "0.001", "minNotional": "1", "pointValue": 1, "futures": futures, "base": "BTC", "quote": "USDT" });
            let mut market = json!({});
            put(&mut market, "bid", bid); put(&mut market, "ask", ask); put(&mut market, "last", last);
            let account = json!({ "id": "a1", "name": "Acct", "mode": if live { "live" } else { "paper" },
                "limits": { "maxOrderUsd": 100, "maxDailyLossUsd": 30, "allowDerivatives": true, "symbols": ["BTC"] } });
            let mut state = json!({ "killed": killed, "day": "2026-11-12", "openSymbols": [], "minuteOfDay": minute, "isoDay": 4 });
            put(&mut state, "dayStartEquity", start); put(&mut state, "equity", equity); put(&mut state, "ordersToday", orders); put(&mut state, "now", now);
            if standing_on {
                state["standing"] = json!({ "accountId": "a1", "enabled": true, "maxOrderUsd": 40, "maxContracts": 1, "maxDailyLossUsd": 20,
                    "symbols": ["BTC"], "expiresAt": 9e15 });
            }
            let plan = if plan_on { json!({ "accountId": "a1", "confirmed": true, "maxOrders": 3, "used": 0, "maxOrderUsd": 60, "maxContracts": 1 }) } else { Value::Null };
            (order, inst, market, account, state, plan)
        }
    }

    /// The values a point value or a limit might hold, sane or not: numbers (0, negative, huge), numbers as text, junk.
    fn wild() -> impl Strategy<Value = Option<Value>> {
        prop_oneof![
            4 => (-10.0f64..2_000.0).prop_map(|x| Some(json!(x))),
            2 => prop::sample::select(vec![1.0, 2.0, 20.0, 50.0, 100.0]).prop_map(|x| Some(json!(x))),
            1 => prop::sample::select(vec![0.0, -1.0, 1e300, 1e-300]).prop_map(|x| Some(json!(x))),
            1 => prop::sample::select(vec!["", "50", "abc", "NaN", "Infinity", " 42 ", "-1", "0x10"]).prop_map(|s| Some(json!(s))),
            1 => prop::sample::select(vec![Value::Null, json!(true), json!(false), json!([]), json!({})]).prop_map(Some),
            2 => Just(None),
        ]
    }
    /// A field that is usually real and sometimes absurd.
    fn odd(good: Value) -> impl Strategy<Value = Value> {
        let absurd = vec![
            json!(1e306),
            json!(-1e306),
            json!(1e300),
            json!(5e-324),
            json!(1e-300),
            json!(0),
            json!(-1),
            json!("1e309"),
            json!("NaN"),
            json!("Infinity"),
            json!("0x10"),
            json!("1,000"),
            json!(""),
            json!("abc"),
            json!(true),
            Value::Null,
            json!([5]),
            json!(1e16),
            json!(9e14),
        ];
        prop_oneof![6 => Just(good), 1 => prop::sample::select(absurd)]
    }
    prop_compose! {
        fn absurd_case()(side in prop::sample::select(vec!["buy", "sell"]), ty in prop::sample::select(vec!["market", "market", "limit", "stop"]), closing in any::<bool>(), live in any::<bool>(),
                         qty in odd(json!(0.001)), limit in odd(json!(67000)), stop in odd(json!(67000)), sl in prop::option::of(odd(json!(66000))), tp in prop::option::of(odd(json!(68000))),
                         inst in (odd(json!("0.01")), odd(json!("0.000001")), odd(json!("0.000048")), odd(json!("1")), odd(json!(1))), market in (odd(json!(66999)), odd(json!(67001)), odd(json!(67000))),
                         limits in (odd(json!(1000)), odd(json!(1000)), odd(json!(5)), odd(json!(20))), money in (odd(json!(50000)), odd(json!(49990)), odd(json!(1))),
                         plan in (odd(json!(100)), odd(json!(5)), odd(json!(0)), odd(json!(5000))))
                        -> (Value, Value, Value, Value, Value, Value) {
            let mut order = json!({ "symbol": "BTCUSDT", "side": side, "type": ty, "closing": closing, "qty": qty });
            if ty == "limit" { order["limit"] = limit; }
            if ty == "stop" { order["stop"] = stop; }
            put(&mut order, "stopLoss", sl); put(&mut order, "takeProfit", tp);
            (order, json!({ "tickSize": inst.0, "qtyStep": inst.1, "minQty": inst.2, "minNotional": inst.3, "pointValue": inst.4, "base": "BTC", "quote": "USDT" }), json!({ "bid": market.0, "ask": market.1, "last": market.2 }),
                json!({ "id": "a", "name": "Acct", "mode": if live { "live" } else { "paper" }, "limits": { "maxOrderUsd": limits.0, "maxDailyLossUsd": limits.1, "maxOpenPositions": limits.2, "maxOrdersPerDay": limits.3 } }),
                json!({ "dayStartEquity": money.0, "equity": money.1, "ordersToday": money.2, "openSymbols": [], "minuteOfDay": 600, "isoDay": 1, "now": 1000,
                    "standing": { "accountId": "a", "enabled": true, "symbols": ["BTC"], "maxOrderUsd": plan.0, "maxContracts": 2, "maxDailyLossUsd": plan.0, "expiresAt": plan.3 } }),
                json!({ "accountId": "a", "confirmed": true, "maxOrderUsd": plan.0, "maxContracts": 2, "maxOrders": plan.1, "used": plan.2, "expiresAt": plan.3 }))
        }
    }
    /// A real number above 0 (what the rule requires of a point value or a limit).
    fn positive(v: &Value) -> bool {
        v.as_f64().is_some_and(|f| f.is_finite() && f > 0.0)
    }

    prop_compose! {
        fn wild_case()(base in case(), pv in wild(), max_usd in wild(), max_contracts in wild(), max_loss in wild(), max_open in wild(),
                       per_day in wild(), plan_usd in wild(), standing_usd in wild(), open in 0usize..4, huge in prop::sample::select(vec![false, false, false, true]))
                      -> (Value, Value, Value, Value, Value, Value) {
            let (order, mut inst, mut market, mut account, mut state, mut plan) = base;
            match (pv, inst.as_object_mut()) { (Some(v), _) => inst["pointValue"] = v, (None, Some(o)) => { o.remove("pointValue"); } (None, None) => {} }
            for (k, v) in [("maxOrderUsd", max_usd), ("maxContracts", max_contracts), ("maxDailyLossUsd", max_loss), ("maxOpenPositions", max_open), ("maxOrdersPerDay", per_day)] {
                if let Some(v) = v { account["limits"][k] = v; }
            }
            if huge {
                market = json!({ "bid": 1e300, "ask": 1e300, "last": 1e300 });
            }
            state["openSymbols"] = json!(["ETHUSDT", "SOLUSDT", "XRPUSDT"][..open]);
            if let (Some(v), false) = (plan_usd, plan.is_null()) { plan["maxOrderUsd"] = v; }
            if let (Some(v), Some(s)) = (standing_usd, state.get_mut("standing")) { s["maxOrderUsd"] = v; }
            (order, inst, market, account, state, plan)
        }
    }

    /// traderules.js `known`: a number, or a plain decimal as text, no bigger than money can be (R26).
    fn known(v: &Value) -> bool {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b));
        let x = match v {
            Value::String(s) if digits(s.trim_matches(' ')) => s.trim_matches(' ').parse().unwrap_or(f64::NAN),
            _ => v.as_f64().unwrap_or(f64::NAN),
        };
        x.abs() <= 1e15
    }

    #[test]
    fn the_oracle_reads_equity_as_the_rule_does() {
        for v in [
            json!("0x10"),
            json!(" 42 "),
            json!("1e3"),
            json!(""),
            json!("--5"),
            json!("NaN"),
            json!("Infinity"),
            json!("1e309"),
            json!(1e306),
            json!(-20),
            Value::Null,
        ] {
            assert_eq!(known(&v), t::sane(t::number_of(Some(&v))), "{v}");
        }
        assert!(known(&json!(" 42 ")) && !known(&json!("0x10")));
    }

    /// Always the same cases: a red run means the rule changed, never bad luck.
    fn fixed(cases: u32) -> ProptestConfig {
        ProptestConfig {
            cases,
            rng_seed: proptest::test_runner::RngSeed::Fixed(20_261_224),
            ..ProptestConfig::default()
        }
    }

    proptest! {
        #![proptest_config(fixed(4000))]

        #[test]
        fn the_risk_engine_fails_closed((order, inst, market, account, state, plan) in case()) {
            let r = t::check(&order, &inst, &market, &account, &state, &plan);
            let live = account["mode"] == "live";
            let closing = order["closing"] == true;
            if let Ok(x) = &r {
                // the stop switch stops everything but closing
                prop_assert!(state["killed"] != true || closing, "placed while stopped: {order} {x:?}");
                // a placed order has a real size and a real reference price behind it (a closing order is the one that may
                // go without a price that can be read: its value is then unknown, never absurd)
                prop_assert!(t::usable(x.est_usd) || (closing && x.est_usd.is_nan()), "est {} for {order} {market}", x.est_usd);
                // LIVE without a tap only inside the user's plan or pre-approved limits
                if live && !x.needs_approval {
                    prop_assert!(x.covered_by_plan || x.covered_by_limits);
                }
                if live && !closing {
                    // the daily loss can always be checked on a LIVE account
                    prop_assert!(known(&state["dayStartEquity"]) && known(&state["equity"]), "LIVE without equity: {state}");
                    // spot orders stay inside the account's per-order limit; pre-approved ones inside theirs, with a capped worst case
                    if inst["futures"] == false {
                        prop_assert!(x.est_usd <= 100.0 + 1e-6, "LIVE spot over the limit: {}", x.est_usd);
                    }
                    if x.covered_by_limits {
                        prop_assert!(x.worst_case_usd.is_some(), "a loss with no cap was pre-approved");
                    }
                    if inst["futures"] == true {
                        prop_assert!(x.order["stopLoss"].is_string(), "LIVE futures without a stop");
                    }
                }
            }
        }

        /// LIVE-R1: whatever the broker says an instrument is priced in, an order opens only when that is a dollar
        /// currency and the pair's own name says the same; anything else may only be closed, and that always asks.
        #[test]
        fn what_isnt_priced_in_dollars_never_opens((order, mut inst, market, account, state, plan) in case(),
                base in prop::sample::select(vec![json!("BTC"), json!("ETH"), json!(""), json!(null), json!(5)]),
                quote in prop::sample::select(vec![json!("USDT"), json!("USD"), json!("BTC"), json!("EUR"), json!("JPY"), json!("usdt"), json!(""), json!(null), json!(["USDT"])])) {
            inst["base"] = base.clone();
            inst["quote"] = quote.clone();
            let dollars = if inst["futures"] == true { quote == "USDT" || quote == "USD" } else { base == "BTC" && quote == "USDT" };
            match t::check(&order, &inst, &market, &account, &state, &plan) {
                Ok(x) => prop_assert!(dollars || (order["closing"] == true && x.needs_approval && x.est_usd.is_nan()), "{order} {inst}"),
                Err(why) => prop_assert!(!dollars || why.iter().all(|r| r.code != "currency"), "{order} {inst}"),
            }
        }

        /// The module doc's promise, over arbitrary JSON in every field the decision rests on: an opening order that
        /// passes had a readable point value and readable limits behind it, a finite positive value, and stays inside
        /// every limit as numbers; nothing whose value can't be worked out is ever covered by a plan or pre-approved
        /// limits; and a LIVE order without a tap is always one of those.
        #[test]
        fn fail_closed_by_construction((order, inst, market, account, state, plan) in wild_case()) {
            let r = t::check(&order, &inst, &market, &account, &state, &plan);
            let live = account["mode"] == "live";
            let closing = order["closing"] == true;
            let futures = inst["futures"] == true;
            let Ok(x) = &r else { return Ok(()) };
            if x.covered_by_plan || x.covered_by_limits {
                prop_assert!(x.est_usd.is_finite() && x.est_usd > 0.0, "covered with est {}: {order} {inst}", x.est_usd);
            }
            if live && !x.needs_approval {
                prop_assert!(x.covered_by_plan || x.covered_by_limits);
            }
            if closing {
                return Ok(());
            }
            let pv = &inst["pointValue"];
            prop_assert!(pv.is_null() || positive(pv), "placed with point value {pv}");
            prop_assert!(x.est_usd.is_finite() && x.est_usd > 0.0, "placed with est {}: {order} {inst} {market}", x.est_usd);
            let l = t::limits_for(&account);
            let lim = |k: &str| { let v = &l[k]; prop_assert!(positive(v), "placed with {k} = {v}"); Ok(v.as_f64().unwrap()) };
            let open_max = lim("maxOpenPositions")?;
            let per_day = lim("maxOrdersPerDay")?;
            let daily_loss = lim("maxDailyLossUsd")?;
            if futures {
                let qty: f64 = x.order["qty"].as_str().unwrap().parse().unwrap();
                prop_assert!(qty <= lim("maxContracts")?, "{qty} contracts over the limit");
            } else {
                prop_assert!(x.est_usd <= lim("maxOrderUsd")? + 1e-6, "{} over the per-order limit", x.est_usd);
            }
            let open = state["openSymbols"].as_array().expect("a list");
            let count = f64::from(u8::try_from(open.len()).expect("a few"));
            prop_assert!(open.iter().any(|s| s == "BTCUSDT") || count < open_max);
            if let Some(n) = state["ordersToday"].as_f64() {
                prop_assert!(n < per_day, "{n} orders today, limit {per_day}");
            }
            if live {
                let lost = (state["dayStartEquity"].as_f64().unwrap_or(f64::NAN) - state["equity"].as_f64().unwrap_or(f64::NAN)).max(0.0);
                prop_assert!(!known(&state["dayStartEquity"]) || state["dayStartEquity"].as_f64().is_none() || lost < daily_loss, "lost {lost} of {daily_loss}");
            }
        }

        /// Absurd numbers in any field (R26): an order that passes is real all through, and closing a real position at
        /// market passes whatever else can't be read. The seed is fixed, so CI can't turn red by chance.
        #[test]
        fn absurd_numbers_never_size_or_price_an_order(c in absurd_case()) {
            let (order, inst, market, account, state, plan) = &c;
            let r = t::check(order, inst, market, account, state, plan);
            let closing = order["closing"] == true;
            let asked = |k: &str| !order[k].is_null() && order[k] != "";
            if closing && order["type"] == "market" && !asked("stopLoss") && !asked("takeProfit") {
                let (qty, step) = (t::number_of(Some(&order["qty"])), t::number_of(Some(&inst["qtyStep"])));
                if t::usable(qty) && t::usable(step) && qty >= step && qty / step < 1e13 {
                    let more = |k: &str, than: f64| t::usable(t::number_of(Some(&inst[k]))) && t::number_of(Some(&inst[k])) > than;
                    prop_assert!(r.is_ok() || more("minNotional", 60.0) || more("minQty", qty), "a real position couldn't be closed: {c:?} {r:?}");
                }
            }
            let Ok(x) = &r else { return Ok(()) };
            let real = |v: &Value| v.as_str().is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit() || b == b'.') && s.parse().is_ok_and(t::usable));
            prop_assert!(real(&x.order["qty"]), "{x:?}");
            for (k, must) in [("price", order["type"] == "limit"), ("stop", order["type"] == "stop"), ("stopLoss", asked("stopLoss")), ("takeProfit", asked("takeProfit"))] {
                prop_assert!(if must { real(&x.order[k]) } else { x.order[k].is_null() }, "{k}: {c:?} {x:?}");
            }
            prop_assert!(!x.summary.contains("NaN") && !x.summary.contains("inf") && !x.summary.contains("e+"), "{}", x.summary);
            prop_assert!(t::usable(x.est_usd) || (closing && !x.covered_by_plan && !x.covered_by_limits), "{x:?}");
        }

        #[test]
        fn a_record_never_lifts_a_stop(killed in any::<bool>(), stop in "[a-z-]{0,10}", rec_killed in any::<bool>(), rec_stop in "[a-z-]{0,10}") {
            let state = json!({ "killed": killed, "stopId": stop, "stops": [stop] });
            let rec = json!({ "killed": rec_killed, "stop": rec_stop });
            if let Some(s) = t::stop_from_other(&state, &rec) {
                prop_assert!(rec_killed && !s.is_empty() && s != stop);
            }
        }
    }
}
