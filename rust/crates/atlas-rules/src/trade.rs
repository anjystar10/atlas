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
//! Orders, instruments, accounts and state are JSON as the apps keep them. Every number in them that sizes, prices,
//! counts or limits an order is read by [`number_of`], and must be sensible too ([`usable`]): "1e309", "0x10", "1,000"
//! or 10^306 coins refuse the order. Closing a real position goes through whatever else can't be read (R26).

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

js_re!(NUMBER, r"^ *[+-]?([0-9]+(\.[0-9]*)?|\.[0-9]+)([eE][+-]?[0-9]+)? *$");

/// A JSON number, or a plain decimal as text ("0.5", "-3", "1e-8"). Anything else is NaN: "1,000", "0x10", "1e309",
/// "NaN", true, a list. (`numberOf` in `traderules.js`; cases: `tools/trade-number-fixtures.json`.)
pub fn number_of(v: Option<&Value>) -> f64 {
    let x = match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) if js::test(&NUMBER, s) => js::str_to_num(s),
        _ => f64::NAN,
    };
    if x.is_finite() { x } else { f64::NAN }
}

/// Something is there: not missing, null or "".
fn given(v: Option<&Value>) -> bool {
    v.is_some_and(|v| !v.is_null() && v.as_str() != Some(""))
}

/// Above this a price, a size or an amount of money can't be real (and cents are no longer exact); nor below the least.
const NUMBER_MAX: f64 = 1e15;
const NUMBER_MIN: f64 = 1e-12;

/// An amount that may be 0 or a debt, but not absurd (NaN: false).
pub fn sane(x: f64) -> bool {
    x.abs() <= NUMBER_MAX
}

/// A price, size, step, point value or limit (NaN: false).
pub fn usable(x: f64) -> bool {
    (NUMBER_MIN..=NUMBER_MAX).contains(&x)
}

/// A limit inside a plan or pre-approval: NaN (which nothing is ever inside) unless it's a real one.
fn limit_of(v: Option<&Value>) -> f64 {
    let x = number_of(v);
    if usable(x) { x } else { f64::NAN }
}

/// The most steps a size or price may be: up to here (steps × step) is exact to its last decimal, on every device.
const STEPS_MAX: f64 = 1e13;

js_re!(STEP, r"^ *\+?[0-9]*\.?([0-9]*)(?:[eE]([+-]?[0-9]+))? *$");

/// The decimals a step is written with ("0.001" → 3, "5e-7" → 7).
pub fn decimals_of(step: &Value) -> usize {
    let s = js::to_str(Some(step));
    let Some(m) = js::exec(&STEP, &s) else { return 0 };
    let exp = m[2].map_or(0.0, js::str_to_num);
    // (an exponent past any real step: more decimals than round_to allows)
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let d = (js::len(m[1].unwrap_or("")) as f64 - exp).clamp(0.0, 1e6) as usize;
    d
}

/// `value` rounded DOWN to a multiple of `step` (sizes: never more than asked), as a plain decimal string.
pub fn floor_to(value: &Value, step: &Value) -> Option<String> {
    let (d, st, v) = (decimals_of(step), number_of(Some(step)), number_of(Some(value)));
    if !usable(st) || !sane(v) || d > 100 {
        return None;
    }
    let n = (v / st + 1e-9).floor();
    if n.abs() > STEPS_MAX {
        return None;
    }
    Some(js::to_fixed(n * st, d))
}

/// `value` rounded to the NEAREST multiple of `step` (prices), as a plain decimal string.
pub fn round_to(value: &Value, step: &Value) -> Option<String> {
    let (d, st, v) = (decimals_of(step), number_of(Some(step)), number_of(Some(value)));
    if !usable(st) || !sane(v) || d > 100 {
        return None;
    }
    let n = js::round(v / st);
    if n.abs() > STEPS_MAX {
        return None;
    }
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

/// An amount of money that was read and can be right.
fn known(x: Option<&Value>) -> bool {
    sane(number_of(x))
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
            s.insert("dayStartEquity".into(), js::num(number_of(Some(equity))));
        }
        return Value::Object(s);
    }
    s.insert("day".into(), json!(day));
    s.insert("dayStartEquity".into(), if known(Some(equity)) { js::num(number_of(Some(equity))) } else { Value::Null });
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
    let lost = number_of(start) - number_of(equity);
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
    v.and_then(Value::as_f64).filter(|f| usable(*f))
}

/// The account limits an opening order is checked against that aren't readable numbers (`badLimits`).
fn bad_limits(l: &Value, futures: bool) -> Vec<&'static str> {
    [if futures { "maxContracts" } else { "maxOrderUsd" }, "maxOpenPositions", "maxOrdersPerDay", "maxDailyLossUsd"]
        .into_iter()
        .filter(|k| positive(l.get(*k)).is_none())
        .collect()
}

/// What he sees when a position can't be closed from here, and what he can do: he must never be left thinking it's closed.
const CLOSE_YOURSELF: &str = "Nothing was sent, so the position is still open. Try again in a moment; if it stays like this, close it in your broker's own app.";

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
    let mut reference = match ty.as_str() {
        "limit" => number_of(order.get("limit")),
        "stop" => number_of(order.get("stop")),
        _ => {
            // none (or 0): the last price; one that can't be read is never replaced
            let first = if side == "buy" { mk("ask") } else { mk("bid") };
            number_of(if given(first) && number_of(first) != 0.0 { first } else { mk("last") })
        }
    };
    if ty == "limit" && !usable(reference) {
        no("price_needed", "A limit order needs a limit price.".into());
    }
    if ty == "stop" && !usable(reference) {
        no("price_needed", "A stop order needs a stop price.".into());
    }
    // (closing at market needs no price: it goes through without a value shown, and a LIVE one still asks)
    let said = reasons.iter().any(|r| r.code == "price_needed");
    let needs_none = closing && ty == "market";
    if !(said || needs_none || usable(reference)) {
        reasons.push(Reason {
            code: "no_price",
            text: "There's no current price for this symbol, so the order can't be sized or checked.".into(),
        });
    }
    if !reasons.is_empty() {
        return Err(reasons);
    }
    if !usable(reference) {
        reference = f64::NAN; // (closing at market: its value is shown as unknown)
    }
    let mut no = |code: &'static str, text: String| {
        // one unreadable price step can be behind several prices: said once
        if code != "bad_instrument" || !reasons.iter().any(|r| r.code == code) {
            reasons.push(Reason { code, text });
        }
    };

    // size
    let qty = if given(order.get("qty")) {
        number_of(order.get("qty"))
    } else if given(order.get("notional")) && !futures {
        number_of(order.get("notional")) / reference
    } else {
        f64::NAN
    };
    if closing && (0.0..NUMBER_MIN).contains(&qty) {
        no(
            "nothing_free",
            format!(
                "There's nothing of {sym} free to close: it may all be held by your open orders. Cancel those first, then close it."
            ),
        );
        return Err(reasons);
    }
    if closing && !usable(qty) {
        no(
            "bad_holding",
            format!("The size of your {sym} position can't be read, or can't be right. {CLOSE_YOURSELF}"),
        );
        return Err(reasons);
    }
    if !usable(qty) {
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
    let Some(q) = floor_to(&js::num(qty), &step) else {
        // the lot size can't be read, or the size is more lots than can be counted exactly
        if closing {
            no(
                "bad_holding",
                format!("The size of your {sym} position, or its lot size, can't be right. {CLOSE_YOURSELF}"),
            );
        } else if usable(number_of(Some(&step))) {
            no("size", "That size can't be right, so nothing was sent.".into());
        } else {
            no(
                "bad_instrument",
                "This instrument's lot size isn't a readable number, so the order can't be sized.".into(),
            );
        }
        return Err(reasons);
    };
    let qn = js::str_to_num(&q);
    let est_usd = qn * reference * pv;
    let least = |k: &str| match inst.get(k) {
        v if !given(v) => 0.0,
        v if known(v) => number_of(v),
        _ => f64::NAN,
    };
    let (min_qty, min_notional) = (least("minQty"), if futures { 0.0 } else { least("minNotional") });
    // (closing: a smallest size that can't be right is left to the broker, so it never keeps him in a position)
    let readable = min_qty >= 0.0 && min_notional >= 0.0;
    if !(closing || readable) {
        no(
            "bad_instrument",
            "This instrument's smallest order isn't a readable number, so the order can't be checked.".into(),
        );
    } else if !(qn > 0.0) || qn < min_qty - 1e-12 {
        let shown = if js::truthy(inst.get("minQty")) { s(inst.get("minQty")) } else { s(Some(&step)) };
        no("too_small", format!("That's below the smallest order for {sym} ({shown})."));
    } else if est_usd < min_notional - 1e-9 {
        no("too_small", format!("That's below the smallest order value for {sym} ({}).", money(min_notional)));
    } else if !closing && !usable(est_usd) {
        no(
            "unknown_size",
            "The order's value can't be worked out, so it can't be checked against this account's limits.".into(),
        );
    }
    let tick = inst.get("tickSize").cloned().unwrap_or(Value::Null);
    // a price that was asked for and can't be read refuses the order: it must never go out without its stop loss or its limit
    let mut px = |wanted: bool, k: &str, what: &str| -> Option<String> {
        let v = order.get(k).filter(|_| wanted)?;
        let readable = usable(number_of(Some(v)));
        let p = if readable { round_to(v, &tick).filter(|p| usable(js::str_to_num(p))) } else { None };
        if p.is_none() {
            if readable && !usable(number_of(Some(&tick))) {
                no(
                    "bad_instrument",
                    "This instrument's price step isn't a readable number, so the order's prices can't be set.".into(),
                );
            } else {
                no("bad_price", format!("The {what} isn't a price that can be used, so nothing was sent."));
            }
        }
        p
    };
    let price = px(ty == "limit", "limit", "limit price");
    let stop_px = px(ty == "stop", "stop", "stop price");
    let sl = px(given(order.get("stopLoss")), "stopLoss", "stop loss");
    let tp = px(given(order.get("takeProfit")), "takeProfit", "take profit");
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
        let today = state.get("ordersToday");
        let today = if given(today) { number_of(today) } else { 0.0 };
        if !(today >= 0.0 && today < lim("maxOrdersPerDay")) {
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
        // (PAPER may go without one, but not with one that can't be right)
        let unread = |k: &str| (live || given(state.get(k))) && !known(state.get(k));
        if unread("dayStartEquity") || unread("equity") {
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
        "symbol": sym, "side": side, "type": ty, "qty": q, "price": opt(&price), "stop": opt(&stop_px),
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
    if !usable(est_usd) {
        return false; // a value that can't be worked out is never pre-approved
    }
    let expires = number_of(st.get("expiresAt"));
    if !(expires > 0.0) || !(number_of(state.get("now")) <= expires) {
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
    let lim = |k: &str| limit_of(st.get(k));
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
        || !usable(est_usd)
    {
        return false;
    }
    // (what can't be read in a plan never covers anything: each test asks "is it inside?", which NaN never is)
    let expires = number_of(plan.get("expiresAt"));
    if given(state.get("now"))
        && given(plan.get("expiresAt"))
        && expires != 0.0
        && !(number_of(state.get("now")) <= expires)
    {
        return false;
    }
    let used = if given(plan.get("used")) { number_of(plan.get("used")) } else { 0.0 };
    if !(used >= 0.0 && used < limit_of(plan.get("maxOrders"))) {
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
    let lim = |k: &str| limit_of(plan.get(k));
    if futures { num(o.get("qty")) <= lim("maxContracts") } else { est_usd <= lim("maxOrderUsd") + 1e-9 }
}

js_re!(PLAIN, r"^[0-9]+(\.[0-9]+)?$");

/// The last look before a checked order goes to a broker: every number in it is a plain decimal above 0. Whoever sends an
/// order calls this last, on the order as it will be sent (with `refPrice`, which its brackets are measured from).
pub fn sendable(o: &Value) -> bool {
    let ok = |v: &Value| v.as_str().is_some_and(|s| js::test(&PLAIN, s) && usable(js::str_to_num(s)));
    let part = |k: &str, must: bool| match o.get(k) {
        None | Some(Value::Null) => !must,
        Some(v) => ok(v),
    };
    let ty = o.get("type").and_then(Value::as_str);
    let none = |k: &str| o.get(k).is_none_or(Value::is_null);
    part("qty", true)
        && part("price", ty == Some("limit"))
        && part("stop", ty == Some("stop"))
        && part("stopLoss", false)
        && part("takeProfit", false)
        && ((none("stopLoss") && none("takeProfit")) || usable(number_of(o.get("refPrice"))))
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
///
/// `Unsure`: a futures position is there in that contract, but its size or direction, or the order's side, can't be
/// read, so the order may be its protection. It's kept then too, and he's told (R26): an order left open can be
/// cancelled later, a position that lost its stop loss can't be helped.
pub fn guard_of(order: &Value, positions: &Value) -> Guard {
    let sym = js::upper(js::trim(&js::str_or_empty(order.get("symbol"))));
    let side = js::lower(&js::str_or_empty(order.get("side")));
    let mut found = Guard::No;
    if sym.is_empty() {
        return found;
    }
    for p in js::arr(Some(positions)) {
        let same = js::upper(js::trim(&js::str_or_empty(p.get("symbol")))) == sym;
        if !same || !(given(p.get("type")) || given(p.get("contractId"))) {
            continue;
        }
        let (size, direction) = (number_of(p.get("size")), number_of(p.get("type")));
        if size == 0.0 {
            continue; // read, and closed
        }
        let guard = if direction == 1.0 {
            Some("sell")
        } else if direction == 2.0 {
            Some("buy")
        } else {
            None
        };
        match guard.filter(|_| side == "buy" || side == "sell") {
            Some(g) if g != side => {} // on the position's own side: it adds to it
            Some(_) if sane(size) => return Guard::Yes,
            _ => found = Guard::Unsure,
        }
    }
    found
}

/// Whether an open order guards an open position ([`guard_of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    /// It doesn't.
    No,
    /// It does: leave it alone.
    Yes,
    /// It may, and that can't be read: leave it alone, and tell him.
    Unsure,
}

/// Whether an order must be left alone: it guards a position, or may.
pub fn protects_position(order: &Value, positions: &Value) -> bool {
    guard_of(order, positions) != Guard::No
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
