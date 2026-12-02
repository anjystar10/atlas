//! Trading: the risk engine every order passes right before it would be sent.
//!
//! From `desktop/traderules.js` and `TradeRules.kt` (cases: `tools/trade-fixtures.json`). An order [`check`] refuses
//! never reaches the broker. The model can't change the limits, can't lift the stop switch and can't approve a LIVE
//! order: only the user can, on screen.
//!
//! Fail-closed by construction: everything the decision rests on must be readable before any limit is compared. A
//! price, size, stop or (on a LIVE account) equity that is missing or unreadable refuses the order, and so do an
//! instrument `pointValue` or an account limit that isn't a real number above 0 (`bad_instrument`, `bad_limits`) and
//! an order value that can't be worked out (`unknown_size`); NaN never reaches a comparison, where it would make
//! "is it over the limit?" false. A LIVE order goes without a tap only inside the user's own confirmed plan or
//! pre-approved limits, never with an uncapped worst case or a value that isn't a finite positive number. The
//! property tests in `tests/properties.rs` (`trade_safety`) state these over arbitrary JSON in every field.
//!
//! Orders, instruments, accounts and state are JSON as the apps keep them, read with JavaScript's coercions.

use crate::js::{self, Obj, js_re};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

/// LIVE accounts' limits when the user set none.
pub fn default_limits() -> Value {
    json!({
        "maxOrderUsd": 50, "maxContracts": 1, "maxDailyLossUsd": 25, "maxOpenPositions": 2, "maxOrdersPerDay": 2,
        "symbols": [], "hours": null, "allowDerivatives": false
    })
}

/// Paper accounts' limits.
pub fn paper_limits() -> Value {
    json!({
        "maxOrderUsd": 1000, "maxContracts": 2, "maxDailyLossUsd": 1000, "maxOpenPositions": 5, "maxOrdersPerDay": 20,
        "symbols": [], "hours": null, "allowDerivatives": false
    })
}

/// The account's limits: its mode's defaults with the user's own settings on top.
pub fn limits_for(account: &Value) -> Value {
    let live = account.get("mode").and_then(Value::as_str) == Some("live");
    let mut l = if live { default_limits() } else { paper_limits() };
    if let (Some(Value::Object(own)), Value::Object(base)) = (account.get("limits"), &mut l) {
        for (k, v) in own {
            base.insert(k.clone(), v.clone());
        }
    }
    l
}

fn num(v: Option<&Value>) -> f64 {
    js::to_num(v)
}

/// The decimals a step is written with ("0.001" → 3).
pub fn decimals_of(step: &Value) -> usize {
    let s = js::to_str(Some(step));
    s.find('.').map_or(0, |i| js::len(&s[i + 1..]))
}

/// `value` rounded DOWN to a multiple of `step` (sizes: never more than asked), as a plain decimal string.
pub fn floor_to(value: &Value, step: &Value) -> Option<String> {
    let (d, st, v) = (decimals_of(step), num(Some(step)), num(Some(value)));
    if !(st > 0.0) || !v.is_finite() {
        return None;
    }
    let n = (v / st + 1e-9).floor();
    Some(js::to_fixed(n * st, d))
}

/// `value` rounded to the NEAREST multiple of `step` (prices), as a plain decimal string.
pub fn round_to(value: &Value, step: &Value) -> Option<String> {
    let (d, st, v) = (decimals_of(step), num(Some(step)), num(Some(value)));
    if !(st > 0.0) || !v.is_finite() {
        return None;
    }
    let n = js::round(v / st);
    Some(js::to_fixed(n * st, d))
}

js_re!(THOUSANDS, r"\B(?=(\d{3})+(?!\d))", "g");

/// "$1,234.50", or "an unknown amount".
pub fn money(x: f64) -> String {
    if !x.is_finite() {
        return "an unknown amount".into();
    }
    format!("${}", js::replace_all(&THOUSANDS, &js::to_fixed(js::round(x * 100.0) / 100.0, 2), ","))
}

fn money_of(v: Option<&Value>) -> String {
    money(num(v))
}

js_re!(HHMM, r"^(\d{1,2}):(\d{2})$");

fn minutes_of(hhmm: Option<&Value>) -> Option<i64> {
    let s = js::str_or_empty(hhmm);
    let m = js::exec(&HHMM, js::trim(&s))?;
    Some(m[1]?.parse::<i64>().ok()? * 60 + m[2]?.parse::<i64>().ok()?)
}

const QUOTES: [&str; 9] = ["USDT", "USDC", "USD", "BUSD", "FDUSD", "TUSD", "DAI", "EUR", "BTC"];
js_re!(FUTURES_MONTH, r"^[FGHJKMNQUVXZ]\d{1,2}$");

/// Whether `sym` is covered by an allowed-list entry: the same symbol, the entry plus a quote currency (BTC →
/// BTCUSDT), or a futures month of it (NQ → NQZ6). A bare prefix isn't enough: "ETH" must not let ETHFIUSDT through.
pub fn symbol_allowed(sym: &str, entry: &str) -> bool {
    let s = js::upper(js::trim(sym));
    let e = js::upper(js::trim(entry));
    if e.is_empty() || !s.starts_with(&e) {
        return false;
    }
    let rest = &s[e.len()..];
    rest.is_empty() || QUOTES.contains(&rest) || js::test(&FUTURES_MONTH, rest)
}

/// Is local time (minute of day, ISO weekday 1–7) inside the trading hours? Windows that cross midnight work too.
pub fn in_hours(hours: &Value, minute_of_day: f64, iso_day: &Value) -> bool {
    if !js::truthy(Some(hours)) {
        return true;
    }
    let days = js::arr(hours.get("days"));
    if !days.is_empty() && !days.iter().any(|d| js::strict_eq(Some(d), Some(iso_day))) {
        return false;
    }
    let (Some(s), Some(e)) = (minutes_of(hours.get("start")), minutes_of(hours.get("end"))) else { return true };
    let (s, e) = (s as f64, e as f64);
    if s <= e { minute_of_day >= s && minute_of_day < e } else { minute_of_day >= s || minute_of_day < e }
}

/// `x != null && x !== '' && Number.isFinite(Number(x))`.
fn known(x: Option<&Value>) -> bool {
    match x {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) if s.is_empty() => false,
        _ => num(x).is_finite(),
    }
}

/// A new day: start equity is now, order count back to 0 (`day`: the user's local date). With no equity when the
/// day began, the first real reading that day starts it, so the loss limit still counts.
pub fn roll_day(state: &Value, day: &str, equity: &Value) -> Value {
    let mut s = match state {
        Value::Object(o) => o.clone(),
        _ => Obj::new(),
    };
    if state.get("day").and_then(Value::as_str) == Some(day) {
        if !known(state.get("dayStartEquity")) && known(Some(equity)) {
            s.insert("dayStartEquity".into(), js::num(num(Some(equity))));
        }
        return Value::Object(s);
    }
    s.insert("day".into(), json!(day));
    s.insert("dayStartEquity".into(), if known(Some(equity)) { js::num(num(Some(equity))) } else { Value::Null });
    s.insert("ordersToday".into(), json!(0));
    Value::Object(s)
}

/// How much was lost today (from the day's starting equity); 0 when either is unknown.
pub fn loss_today(state: &Value, equity: Option<&Value>) -> f64 {
    let start = state.get("dayStartEquity");
    if start.is_none_or(Value::is_null) || equity.is_none_or(Value::is_null) {
        return 0.0;
    }
    // Math.max(0, x): NaN stays NaN (f64::max would drop it)
    let lost = num(start) - num(equity);
    if lost.is_nan() { f64::NAN } else { lost.max(0.0) }
}

/// One reason an order was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reason {
    /// A stable code ("killed", "symbol", "daily_loss", …).
    pub code: &'static str,
    /// What to tell the user.
    pub text: String,
}

/// An order [`check`] let through, normalised.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    /// `{symbol, side, type, qty, price, stop, stopLoss, takeProfit, closing}`, prices and sizes as exact decimals.
    pub order: Value,
    /// A LIVE order outside the user's plan and pre-approved limits: it waits for their tap.
    pub needs_approval: bool,
    /// Inside the user's confirmed plan.
    pub covered_by_plan: bool,
    /// Inside the user's pre-approved LIVE limits.
    pub covered_by_limits: bool,
    /// About what it costs (or its contract value).
    pub est_usd: f64,
    /// The most it can lose; `None` when there's no cap (futures without a stop).
    pub worst_case_usd: Option<f64>,
    /// One line for the user.
    pub summary: String,
}

fn s(v: Option<&Value>) -> String {
    js::to_str(v)
}

/// A point value or account limit the check relies on: a JSON number, finite and above 0 (`positive` in
/// `traderules.js`). Anything else (a string, null, 0, a negative) refuses the order.
fn positive(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|f| f.is_finite() && *f > 0.0)
}

/// The account limits an opening order is checked against that aren't readable numbers (`badLimits`).
fn bad_limits(l: &Value, futures: bool) -> Vec<&'static str> {
    [if futures { "maxContracts" } else { "maxOrderUsd" }, "maxOpenPositions", "maxOrdersPerDay", "maxDailyLossUsd"]
        .into_iter()
        .filter(|k| positive(l.get(*k)).is_none())
        .collect()
}

fn finite_pos(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

/// Checks one order against the account's limits, the user's plan and today's state.
/// `order`: `{symbol, side, qty?, notional?, type, limit?, stop?, stopLoss?, takeProfit?, closing?}`;
/// `inst`: `{tickSize, qtyStep, minQty, minNotional, pointValue, integerQty, futures}`; `market`: `{bid, ask, last}`;
/// `account`: `{id, name, broker, mode, limits}`; `state`: `{killed, day, dayStartEquity, equity, ordersToday,
/// openSymbols, minuteOfDay, isoDay, now, standing}`; `plan`: the user's confirmed plan or null.
pub fn check(
    order: &Value,
    inst: &Value,
    market: &Value,
    account: &Value,
    state: &Value,
    plan: &Value,
) -> Result<Checked, Vec<Reason>> {
    let l = limits_for(account);
    let lg = |k: &str| l.get(k);
    let live = account.get("mode").and_then(Value::as_str) == Some("live");
    let mut reasons: Vec<Reason> = Vec::new();
    let mut no = |code: &'static str, text: String| reasons.push(Reason { code, text });
    let side = js::lower(&js::str_or_empty(order.get("side")));
    let ty = js::lower(&if js::truthy(order.get("type")) { s(order.get("type")) } else { "market".into() });
    let sym = js::upper(&js::str_or_empty(order.get("symbol")));
    let closing = js::truthy(order.get("closing"));
    let futures = js::truthy(inst.get("futures"));
    // none: spot (1); otherwise it must be a real number above 0
    let pv = match inst.get("pointValue") {
        None | Some(Value::Null) => 1.0,
        v => positive(v).unwrap_or(f64::NAN),
    };

    if side != "buy" && side != "sell" {
        no("side", "Say buy or sell.".into());
    }
    if !matches!(ty.as_str(), "market" | "limit" | "stop") {
        no("type", "The order type must be market, limit or stop.".into());
    }
    if js::truthy(state.get("killed")) && !closing {
        no(
            "killed",
            "Trading is stopped (the stop switch is on). Only the user can turn it back on, in Me → Trading.".into(),
        );
    }
    if live && futures && !js::truthy(lg("allowDerivatives")) && !closing {
        no("derivatives_off", "This is a LIVE futures account and futures trading is off for it. The user can turn it on in Me → Trading.".into());
    }
    let symbols = js::arr(lg("symbols"));
    if !closing
        && js::truthy(lg("symbols"))
        && !symbols.is_empty()
        && !symbols.iter().any(|e| symbol_allowed(&sym, &js::str_or_empty(Some(e))))
    {
        let list = symbols.iter().map(|x| js::to_str(Some(x))).collect::<Vec<_>>().join(", ");
        no("symbol", format!("{sym} isn't on this account's allowed list ({list})."));
    }
    let hours = lg("hours").cloned().unwrap_or(Value::Null);
    if !closing && !in_hours(&hours, num(state.get("minuteOfDay")), state.get("isoDay").unwrap_or(&Value::Null)) {
        no(
            "hours",
            format!(
                "It's outside the trading hours set for this account ({}–{}).",
                s(hours.get("start")),
                s(hours.get("end"))
            ),
        );
    }

    if !closing && !(pv > 0.0) {
        no(
            "bad_instrument",
            "This instrument's point value (its contract size) isn't a readable number, so the order can't be sized or checked.".into(),
        );
    }

    // the price this order will (roughly) fill at
    let mk = |k: &str| market.get(k);
    let reference = match ty.as_str() {
        "limit" => num(order.get("limit")),
        "stop" => num(order.get("stop")),
        _ => {
            let primary = if side == "buy" { mk("ask") } else { mk("bid") };
            num(if js::truthy(primary) { primary } else { mk("last") })
        }
    };
    if ty == "limit" && !finite_pos(num(order.get("limit"))) {
        no("price_needed", "A limit order needs a limit price.".into());
    }
    if ty == "stop" && !finite_pos(num(order.get("stop"))) {
        no("price_needed", "A stop order needs a stop price.".into());
    }
    if !reasons.iter().any(|r| r.code == "price_needed") && !finite_pos(reference) {
        reasons.push(Reason {
            code: "no_price",
            text: "There's no current price for this symbol, so the order can't be sized or checked.".into(),
        });
    }
    if !reasons.is_empty() {
        return Err(reasons);
    }
    let mut no = |code: &'static str, text: String| reasons.push(Reason { code, text });

    // size
    let given = |k: &str| order.get(k).is_some_and(|v| !v.is_null() && v.as_str() != Some(""));
    let qty = if given("qty") {
        num(order.get("qty"))
    } else if given("notional") {
        if futures { f64::NAN } else { num(order.get("notional")) / reference }
    } else {
        f64::NAN
    };
    if !finite_pos(qty) {
        no(
            "size",
            if futures {
                "Say how many contracts.".into()
            } else {
                "Say how much: a quantity, or an amount in dollars.".into()
            },
        );
        return Err(reasons);
    }
    let step = if futures || js::truthy(inst.get("integerQty")) {
        json!(1)
    } else {
        inst.get("qtyStep").cloned().unwrap_or(Value::Null)
    };
    let q = floor_to(&js::num(qty), &step);
    let qn = q.as_deref().map_or(0.0, js::str_to_num);
    let est_usd = qn * reference * pv;
    let min_qty = inst.get("minQty");
    if !(qn > 0.0) || (js::truthy(min_qty) && qn < num(min_qty) - 1e-12) {
        let shown = if js::truthy(min_qty) { s(min_qty) } else { s(Some(&step)) };
        no("too_small", format!("That's below the smallest order for {sym} ({shown})."));
    } else if !futures && js::truthy(inst.get("minNotional")) && est_usd < num(inst.get("minNotional")) - 1e-9 {
        no(
            "too_small",
            format!("That's below the smallest order value for {sym} ({}).", money_of(inst.get("minNotional"))),
        );
    } else if !closing && !finite_pos(est_usd) {
        no(
            "unknown_size",
            "The order's value can't be worked out, so it can't be checked against this account's limits.".into(),
        );
    }
    let tick = inst.get("tickSize").cloned().unwrap_or(Value::Null);
    let price = if ty == "limit" { round_to(order.get("limit").unwrap_or(&Value::Null), &tick) } else { None };
    let stop_px = if ty == "stop" { round_to(order.get("stop").unwrap_or(&Value::Null), &tick) } else { None };
    let sl = if given("stopLoss") { round_to(&order["stopLoss"], &tick) } else { None };
    let tp = if given("takeProfit") { round_to(&order["takeProfit"], &tick) } else { None };
    let ref_s = js::num_str(reference);
    if let Some(sl) = &sl {
        let v = js::str_to_num(sl);
        if (side == "buy" && v >= reference) || (side == "sell" && v <= reference) {
            no("stop_side", format!("The stop loss ({sl}) is on the wrong side of the price ({ref_s})."));
        }
    }
    if let Some(tp) = &tp {
        let v = js::str_to_num(tp);
        if (side == "buy" && v <= reference) || (side == "sell" && v >= reference) {
            no("tp_side", format!("The take profit ({tp}) is on the wrong side of the price ({ref_s})."));
        }
    }
    // Bybit spot takes a stop loss / take profit only with a limit order (its docs): on a market order it would not
    // protect anything (0.11.5)
    if js::truthy(inst.get("tpslLimitOnly")) && ty != "limit" && (sl.is_some() || tp.is_some()) {
        no(
            "tpsl_needs_limit",
            format!(
                "On {sym} a stop loss or take profit only goes with a limit order. Use a limit order, or leave them out."
            ),
        );
    }

    // worst case: with a stop, the distance to it; spot bought with no stop, the whole amount; futures with no stop: no cap
    let worst = match &sl {
        Some(sl) => Some((reference - js::str_to_num(sl)).abs() * qn * pv),
        None if !futures && side == "buy" => Some(est_usd),
        None => None,
    };
    let stop_risk = if sl.is_some() { worst } else { None };
    let bad = if closing { Vec::new() } else { bad_limits(&l, futures) };
    if !bad.is_empty() {
        no(
            "bad_limits",
            format!(
                "This account's limits can't be read ({}), so the order can't be checked. The user can set them again in Me → Trading.",
                bad.join(", ")
            ),
        );
    } else if !closing {
        let lim = |k: &str| num(lg(k));
        if futures && qn > lim("maxContracts") {
            no(
                "contracts",
                format!(
                    "That's {} contracts; this account allows at most {} per order.",
                    js::num_str(qn),
                    s(lg("maxContracts"))
                ),
            );
        }
        if !futures && est_usd > lim("maxOrderUsd") + 1e-9 {
            no(
                "order_size",
                format!(
                    "That's about {}; this account allows at most {} per order.",
                    money(est_usd),
                    money_of(lg("maxOrderUsd"))
                ),
            );
        }
        if live && futures && sl.is_none() {
            no("needs_stop", "A LIVE futures order needs a stop loss, so the most it can lose is known.".into());
        }
        let open: Vec<String> =
            js::arr(state.get("openSymbols")).iter().map(|x| js::upper(&js::to_str(Some(x)))).collect();
        if !open.contains(&sym) && open.len() as f64 >= lim("maxOpenPositions") {
            no(
                "positions",
                format!(
                    "There are already {} open positions; this account allows {}.",
                    open.len(),
                    s(lg("maxOpenPositions"))
                ),
            );
        }
        if js::num_or0(state.get("ordersToday")) >= lim("maxOrdersPerDay") {
            no(
                "orders_today",
                format!(
                    "That would be more than {} trades today, the daily limit for this account.",
                    s(lg("maxOrdersPerDay"))
                ),
            );
        }
        // LIVE: an equity that couldn't be read would make today's loss look like 0, so the loss limit would never stop it
        let lost = loss_today(state, state.get("equity"));
        if live && !(known(state.get("dayStartEquity")) && known(state.get("equity"))) {
            no("no_equity", "Couldn't read this account's equity, so today's loss can't be checked against the daily limit. Try again in a moment.".into());
        } else if lost >= lim("maxDailyLossUsd") - 1e-9 {
            no(
                "daily_loss",
                format!(
                    "Today's loss is {}, at the daily limit of {}. No new trades until tomorrow.",
                    money(lost),
                    money_of(lg("maxDailyLossUsd"))
                ),
            );
        } else if let Some(risk) = stop_risk.filter(|r| lost + r > lim("maxDailyLossUsd") + 1e-9) {
            let _ = risk;
            no(
                "risk_exceeds",
                format!(
                    "If this goes wrong it could lose {}; with {} lost today that passes the daily limit of {}. Use a smaller size or a tighter stop.",
                    worst.map_or_else(|| money(f64::NAN), money),
                    money(lost),
                    money_of(lg("maxDailyLossUsd"))
                ),
            );
        }
    }
    if !reasons.is_empty() {
        return Err(reasons);
    }
    let opt = |x: &Option<String>| x.as_ref().map_or(Value::Null, |v| json!(v));
    let norm = json!({
        "symbol": sym, "side": side, "type": ty, "qty": opt(&q), "price": opt(&price), "stop": opt(&stop_px),
        "stopLoss": opt(&sl), "takeProfit": opt(&tp), "closing": closing,
    });
    let by_plan = live && plan_covers(plan, account, &norm, est_usd, futures, state);
    let by_limits = live
        && !by_plan
        && standing_covers(
            state.get("standing").unwrap_or(&Value::Null),
            account,
            &norm,
            est_usd,
            worst,
            futures,
            state,
        );
    let summary = summary(account, &norm, est_usd, worst, futures);
    Ok(Checked {
        order: norm,
        needs_approval: live && !by_plan && !by_limits,
        covered_by_plan: by_plan,
        covered_by_limits: by_limits,
        est_usd,
        worst_case_usd: worst,
        summary,
    })
}

/// The user's pre-approved LIVE limits (set by their own tap, never by the model): orders inside them go without a
/// tap. Off unless set; they need an expiry and a list of instruments, and the worst case must be known.
pub fn standing_covers(
    st: &Value,
    account: &Value,
    o: &Value,
    est_usd: f64,
    worst: Option<f64>,
    futures: bool,
    state: &Value,
) -> bool {
    if !js::truthy(Some(st)) || !js::truthy(st.get("enabled")) || !js::strict_eq(st.get("accountId"), account.get("id"))
    {
        return false;
    }
    if !finite_pos(est_usd) {
        return false; // a value that can't be worked out is never pre-approved
    }
    let expires = num(st.get("expiresAt"));
    let now = state.get("now").filter(|v| !v.is_null());
    if !(expires > 0.0) || now.is_none() || num(now) > expires {
        return false;
    }
    let syms: Vec<String> = match st.get("symbols") {
        Some(Value::Array(a)) => a.iter().map(|x| js::upper(&js::to_str(Some(x)))).filter(|x| !x.is_empty()).collect(),
        _ => vec![],
    };
    let symbol = js::to_str(o.get("symbol"));
    if syms.is_empty() || !syms.iter().any(|x| symbol_allowed(&symbol, x)) {
        return false;
    }
    if js::truthy(o.get("closing")) {
        return true; // closing or reducing a position on an allowed instrument only lowers the risk
    }
    let lim = |k: &str| if js::truthy(st.get(k)) { num(st.get(k)) } else { 0.0 };
    let fits = if futures { num(o.get("qty")) <= lim("maxContracts") } else { est_usd <= lim("maxOrderUsd") + 1e-9 };
    if !fits {
        return false;
    }
    let Some(worst) = worst else { return false }; // a loss with no cap is never pre-approved
    loss_today(state, state.get("equity")) + worst <= lim("maxDailyLossUsd") + 1e-9
}

/// The user confirmed a plan: LIVE orders inside it don't ask again (still inside every account limit).
pub fn plan_covers(plan: &Value, account: &Value, o: &Value, est_usd: f64, futures: bool, state: &Value) -> bool {
    if !js::truthy(Some(plan))
        || !js::strict_eq(plan.get("accountId"), account.get("id"))
        || !js::truthy(plan.get("confirmed"))
        || !finite_pos(est_usd)
    {
        return false;
    }
    if state.get("now").is_some_and(|v| !v.is_null())
        && js::truthy(plan.get("expiresAt"))
        && num(state.get("now")) > num(plan.get("expiresAt"))
    {
        return false;
    }
    if js::num_or0(plan.get("used")) >= js::num_or0(plan.get("maxOrders")) {
        return false;
    }
    let symbol = js::to_str(o.get("symbol"));
    let syms = js::arr(plan.get("symbols"));
    if !syms.is_empty() && !syms.iter().any(|x| symbol_allowed(&symbol, &js::str_or_empty(Some(x)))) {
        return false;
    }
    let sides = js::arr(plan.get("sides"));
    if !sides.is_empty() && !sides.iter().any(|x| js::strict_eq(Some(x), o.get("side"))) {
        return false;
    }
    let lim = |k: &str| if js::truthy(plan.get(k)) { num(plan.get(k)) } else { 0.0 };
    let over = if futures { num(o.get("qty")) > lim("maxContracts") } else { est_usd > lim("maxOrderUsd") + 1e-9 };
    !over
}

/// The order in one line for the user (and the approval card).
pub fn summary(account: &Value, o: &Value, est_usd: f64, worst: Option<f64>, futures: bool) -> String {
    let mode = if account.get("mode").and_then(Value::as_str) == Some("live") { "LIVE" } else { "PAPER" };
    let qty = s(o.get("qty"));
    let unit = if futures { if num(o.get("qty")) == 1.0 { " contract" } else { " contracts" } } else { "" };
    let what = format!("{} {qty}{unit} {}", js::upper(&s(o.get("side"))), s(o.get("symbol")));
    let at = match o.get("type").and_then(Value::as_str) {
        Some("limit") => format!("limit {}", s(o.get("price"))),
        Some("stop") => format!("stop {}", s(o.get("stop"))),
        _ => "at market".into(),
    };
    let about = if futures { format!("{} of contract value", money(est_usd)) } else { money(est_usd) };
    let mut parts = vec![format!("{mode} · {}: {what} {at} (about {about}).", s(account.get("name")))];
    if js::truthy(o.get("stopLoss")) {
        parts.push(format!("Stop loss {}.", s(o.get("stopLoss"))));
    }
    if js::truthy(o.get("takeProfit")) {
        parts.push(format!("Take profit {}.", s(o.get("takeProfit"))));
    }
    parts.push(if js::truthy(o.get("closing")) {
        "This closes or reduces a position.".into()
    } else {
        match worst {
            None => "Worst case: no stop, so the loss isn't capped.".into(),
            Some(w) if js::truthy(o.get("stopLoss")) => {
                format!("Worst case: about {} lost if the stop is hit (more if the price jumps past it).", money(w))
            }
            Some(w) => format!("Worst case: the whole {} if the price went to zero; there's no stop.", money(w)),
        }
    });
    parts.join(" ")
}

/// Whether an open order guards an open futures position: in the same contract, on the other side of it (its stop loss
/// or its target). Cancelling it would leave the position without its protection, so the stop switch keeps it and a
/// LIVE cancel refuses it (`protectsPosition`, 0.11.5). `positions`: `[{symbol, size, type: 1 long | 2 short}]`; spot
/// holdings have no type and are never guarded here.
pub fn protects_position(order: &Value, positions: &Value) -> bool {
    let sym = js::upper(js::trim(&js::str_or_empty(order.get("symbol"))));
    let side = js::lower(&js::str_or_empty(order.get("side")));
    if sym.is_empty() {
        return false;
    }
    js::arr(Some(positions)).iter().any(|p| {
        js::truthy(Some(p))
            && js::upper(js::trim(&js::str_or_empty(p.get("symbol")))) == sym
            && num(p.get("size")).abs() > 0.0
            && ((num(p.get("type")) == 1.0 && side == "sell") || (num(p.get("type")) == 2.0 && side == "buy"))
    })
}

/// The string Bybit signs: timestamp + api key + recv window + (query string for GET | JSON body for POST).
pub fn bybit_payload(ts: &str, api_key: &str, recv_window: &str, query_or_body: &str) -> String {
    format!("{ts}{api_key}{recv_window}{query_or_body}")
}

/// HMAC-SHA256 (RFC 2104) as lowercase hex: how Bybit requests are signed.
pub fn hmac_sha256_hex(key: &[u8], data: &[u8]) -> String {
    const BLOCK: usize = 64;
    let mut k = [0u8; BLOCK];
    if key.len() > BLOCK {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let pad = |b: u8| k.iter().map(|x| x ^ b).collect::<Vec<u8>>();
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(data).finalize();
    let outer = Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize();
    outer.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

// ---------------------------------------------------------------- the stop switch across devices (sync kind "tradestop")
//
// A stop on one device stops trading on the other too; turning trading back on is only ever done on the device itself
// (the user's own tap there). Each device shares its own record {killed, stop, updatedAt}. A device takes in another's
// stop while that one is still on, unless it has already had that stop. A record never lifts a stop.

const STOPS_KEPT: usize = 20;

/// The id of the stop this device is under or last had ("" for none). A stop from before 0.11.4 has no id: only
/// while it's on.
pub fn stop_id_of(state: &Value) -> String {
    if let Some(Value::String(id)) = state.get("stopId")
        && !id.is_empty()
    {
        return id.clone();
    }
    if js::truthy(state.get("killed")) {
        format!("legacy-{}", js::num_str(js::num_or0(state.get("killedAt"))))
    } else {
        String::new()
    }
}

/// This device's record for the other device, or `None` (never stopped here: nothing to say).
pub fn stop_record(state: &Value) -> Option<Value> {
    let stop = stop_id_of(state);
    if stop.is_empty() {
        return None;
    }
    let k = js::num_or0(state.get("killedAt"));
    let r = js::num_or0(state.get("resumedAt"));
    let killed = js::truthy(state.get("killed"));
    Some(json!({ "killed": killed, "stop": stop, "updatedAt": js::num(if killed { k } else { k.max(r) }) }))
}

/// The stop to take in from the other device's record, or `None`: only a stop that is still on there and is new here.
pub fn stop_from_other(state: &Value, rec: &Value) -> Option<String> {
    if !rec.is_object() || rec.get("killed") != Some(&Value::Bool(true)) {
        return None;
    }
    let stop = js::take(js::trim(rec.get("stop")?.as_str()?), 100).to_owned();
    if stop.is_empty() {
        return None;
    }
    let had = js::arr(state.get("stops")).iter().any(|x| x.as_str() == Some(&stop));
    if stop == stop_id_of(state) || had {
        return None;
    }
    Some(stop)
}

/// The stops this device has had, with `id` added (the last few).
pub fn add_stop(stops: &Value, id: &str) -> Vec<Value> {
    let mut out: Vec<Value> = js::arr(Some(stops)).iter().filter(|x| x.as_str() != Some(id)).cloned().collect();
    out.push(json!(id));
    let n = out.len();
    out.split_off(n.saturating_sub(STOPS_KEPT))
}
