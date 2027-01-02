//! # Bybit V5, spot only (`Trading.kt`'s `Bybit`)
//!
//! PAPER accounts use Bybit's Demo Trading (`api-demo.bybit.com`), LIVE ones `api.bybit.com`. Spot only, no margin
//! (`isLeverage: 0`). Every answer is read exactly as `Trading.kt` reads it, including its error words, which the
//! model and the user see:
//!
//! | What happened | What the tool run says |
//! |---|---|
//! | no connection | "Couldn't reach api.bybit.com (SocketTimeoutException)." (unsure: it may have happened) |
//! | 401 / 403 | "Bybit turned down the API key (check it, its permissions and its IP restriction)." |
//! | a body that isn't JSON | "Bybit sent back something unreadable (HTTP 502)." (unsure) |
//! | `retCode` 10002 (clock skew) | read Bybit's clock, then try once more |
//! | any other `retCode` ≠ 0 | "Bybit said: … (code …)." |
//!
//! Sans-IO: requests go out through a [`Reads`] (the shadow's tape, or the network), orders through
//! [`order_reply`], which in this build only ever answers from a recording of what Kotlin sent.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use atlas_rules::trade as rules;

use crate::answer;
use crate::jvm::{self, Obj, opt_array, opt_object, opt_string};
use crate::wire::{MutOp, Mutation, Read, ReadOp, Reads, Reply, Stop, order_reply};

/// Bybit's Demo Trading (PAPER accounts).
pub const DEMO: &str = "https://api-demo.bybit.com";
/// Bybit itself (LIVE accounts).
pub const LIVE: &str = "https://api.bybit.com";
/// The receive window sent with every signed request, in milliseconds.
pub const RECV_WINDOW: &str = "5000";

/// A request parameter: Kotlin's map holds strings and numbers, and a number goes into a JSON body as a number.
#[derive(Clone, Debug)]
pub(crate) enum P {
    S(String),
    I(i64),
}

impl P {
    fn text(&self) -> String {
        match self {
            P::S(s) => s.clone(),
            P::I(i) => i.to_string(),
        }
    }
}

fn s(v: impl Into<String>) -> P {
    P::S(v.into())
}

/// `params.filterValues { it != null && it.toString().isNotEmpty() }`, in order.
fn clean(params: Vec<(&'static str, P)>) -> Vec<(&'static str, P)> {
    params.into_iter().filter(|(_, v)| !v.text().is_empty()).collect()
}

/// The query string Kotlin builds and signs: `k=v&k=v`, each side `URLEncoder.encode`d.
pub(crate) fn query(params: &[(&'static str, P)]) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", jvm::url_encode(k), jvm::url_encode(&v.text())))
        .collect::<Vec<_>>()
        .join("&")
}

/// The JSON body Kotlin builds (`JSONObject(clean).toString()`), keys in the same order.
fn body(params: &[(&'static str, P)]) -> Value {
    let mut m = Map::new();
    for (k, v) in params {
        m.insert(
            (*k).to_owned(),
            match v {
                P::S(x) => json!(x),
                P::I(i) => json!(i),
            },
        );
    }
    Value::Object(m)
}

/// The first element of `list` in a `result`, if it is an object (`optJSONArray("list")?.optJSONObject(0)`).
fn first_of_list(r: &Obj) -> Option<&Obj> {
    opt_array(r, "list").and_then(|l| l.first()).and_then(Value::as_object)
}

/// Java's `JSONArray.getJSONObject(i)`: an element that isn't an object throws (a crash in `Trading.kt`).
pub(crate) fn get_object(v: &Value, i: usize) -> Result<&Obj, Stop> {
    v.as_object().ok_or_else(|| Stop::Crash(format!("JSONArray[{i}] is not a JSONObject.")))
}

/// Android's `JSONObject.put(name, double)`: NaN and the infinities throw (a crash in `Trading.kt`).
pub(crate) fn finite(x: f64) -> Result<f64, Stop> {
    if x.is_finite() { Ok(x) } else { Err(Stop::Crash(format!("Forbidden numeric value: {}", jvm::double_string(x)))) }
}

/// `(j.opt(k) as? Number)?.toInt()`: a code that isn't a number is no code.
#[allow(clippy::cast_possible_truncation)] // Java's Number.toInt()
pub(crate) fn code_of(j: &Obj, k: &str) -> Option<i32> {
    match j.get(k) {
        Some(Value::Number(n)) => n.as_i64().map(|i| i as i32).or_else(|| n.as_f64().map(|f| f as i32)),
        _ => None,
    }
}

/// A code as Kotlin prints it.
pub(crate) fn code_text(code: Option<i32>) -> String {
    code.map_or_else(|| "null".into(), |c| c.to_string())
}

/// `putMoney`: an amount as a number; one that is there but can't be real as its text, which the rules refuse (never as
/// 0, and never dropped); nothing when it isn't there (R26).
pub(crate) fn put_money(out: &mut Obj, k: &str, v: Option<&Value>) {
    if let Some(given) = v.filter(|v| rules::given(Some(v))) {
        let x = rules::number_of(Some(given));
        out.insert(k.into(), if rules::sane(x) { json!(x) } else { json!(jvm::java_string(given)) });
    }
}

/// A list that must be in a broker's answer: one that is missing isn't an empty one, or "you hold nothing" could be said
/// while he holds something (R26-R13).
pub(crate) fn whole<'a>(o: &'a Obj, k: &str, who: &str, what: &str) -> Result<&'a Vec<Value>, Stop> {
    opt_array(o, k).ok_or_else(|| {
        Stop::trade(format!(
            "{who} sent an incomplete answer (no {what}), so Atlas can't tell what is open. Try again in a moment."
        ))
    })
}

/// The symbols of a list, as Kotlin's `symbols()` lists them.
pub(crate) fn symbols(list: &[Value]) -> Value {
    list.iter().map(|p| json!(p.as_object().map(|p| opt_string(p, "symbol")).unwrap_or_default())).collect()
}

/// Coins that are cash, not a holding.
const STABLE: [&str; 5] = ["USDT", "USDC", "USD", "DAI", "FDUSD"];

/// What can be sold of a coin: never more than is held. `None` when what is held or locked can't be read, or the
/// locked part is below 0 (R26-R7).
fn free_of(c: &Obj) -> Option<f64> {
    let locked = if rules::given(c.get("locked")) { rules::number_of(c.get("locked")) } else { 0.0 };
    let free = rules::number_of(c.get("walletBalance")) - locked;
    (locked >= 0.0 && !free.is_nan()).then_some(free)
}

/// Where a call goes: a read, or an order action (answered only from a recording).
enum Target {
    Read(ReadOp),
    Order(MutOp),
}

/// One Bybit connection's state that outlives a single call: the instruments it has already looked up.
#[derive(Clone, Debug, Default)]
pub struct Bybit {
    /// Instrument rules by upper-case symbol (`Trading.kt`'s `insts`, kept for the life of the connection).
    pub insts: BTreeMap<String, Obj>,
}

impl Bybit {
    /// A connection with what it has already cached.
    pub fn new(insts: BTreeMap<String, Obj>) -> Bybit {
        Bybit { insts }
    }

    /// `Bybit.call`: one request, its answer read as `Trading.kt` reads it; the `result` object on success.
    fn call(io: &mut dyn Reads, target: &Target, params: Vec<(&'static str, P)>) -> Result<Obj, Stop> {
        let params = clean(params);
        let mut retried = false;
        loop {
            let reply = match target {
                Target::Read(op) => io.read(&Read { op: *op, query: query(&params), body: Value::Null })?,
                Target::Order(op) => order_reply(io, Mutation { op: *op, body: body(&params) })?,
            };
            let (code, text) = match reply {
                Reply::Io { host, class } => return Err(Stop::unsure(format!("Couldn't reach {host} ({class})."))),
                Reply::Http { code, body } => (code, body),
            };
            if code == 401 || code == 403 {
                return Err(Stop::trade(
                    "Bybit turned down the API key (check it, its permissions and its IP restriction).",
                ));
            }
            if answer::fault(code) {
                return Err(Stop::unsure(format!("Bybit had a problem of its own (HTTP {code}).")));
            }
            let j = jvm::parse_object(&text)
                .ok_or_else(|| Stop::unsure(format!("Bybit sent back something unreadable (HTTP {code}).")))?;
            let rc = code_of(&j, "retCode");
            if rc == Some(10_002) && !retried {
                // the request's timestamp was outside Bybit's window: read its clock (any failure ignored, as in
                // Kotlin) and try once more
                match io.read(&Read { op: ReadOp::BybitTime, query: String::new(), body: Value::Null }) {
                    Ok(Reply::Http { body, .. }) => {
                        if let Some(t) = jvm::parse_object(&body) {
                            io.clock(t.get("time").map(|_| jvm::opt_long(&t, "time")));
                        }
                    }
                    Ok(Reply::Io { .. }) | Err(Stop::Trade { .. } | Stop::Crash(_)) => {}
                    Err(other) => return Err(other),
                }
                retried = true;
                continue;
            }
            if rc != Some(0) {
                let msg = opt_string(&j, "retMsg");
                let text =
                    format!("Bybit said: {} (code {}).", if msg.is_empty() { "error" } else { &msg }, code_text(rc));
                return Err(if answer::bybit_refused(rc) { Stop::trade(text) } else { Stop::unsure(text) });
            }
            return Ok(opt_object(&j, "result").cloned().unwrap_or_default());
        }
    }

    /// A spot market's rules (`inst`): tick size, quantity step, minimums. Cached per connection.
    pub fn inst(&mut self, io: &mut dyn Reads, symbol: &str) -> Result<Obj, Stop> {
        let sym = symbol.to_uppercase();
        if let Some(i) = self.insts.get(&sym) {
            return Ok(i.clone());
        }
        let r = Self::call(
            io,
            &Target::Read(ReadOp::BybitInstruments),
            vec![("category", s("spot")), ("symbol", s(&sym))],
        )?;
        let i = first_of_list(&r).ok_or_else(|| {
            Stop::trade(format!("Bybit has no spot market called {sym}. Use the pair name, like BTCUSDT."))
        })?;
        let empty = Obj::new();
        let lot = opt_object(i, "lotSizeFilter").unwrap_or(&empty);
        let pf = opt_object(i, "priceFilter").unwrap_or(&empty);
        let out = json!({
            "symbol": sym, "tickSize": opt_string(pf, "tickSize"), "qtyStep": opt_string(lot, "basePrecision"),
            "minQty": opt_string(lot, "minOrderQty"), "minNotional": opt_string(lot, "minOrderAmt"), "pointValue": 1,
            "futures": false, "tpslLimitOnly": true,
        });
        let mut out = out.as_object().cloned().unwrap_or_default();
        // what it is priced in, by Bybit's own word, and only if the answer is about this very pair (LIVE-R1)
        if i.get("symbol").and_then(Value::as_str) == Some(sym.as_str()) {
            for (k, from) in [("base", "baseCoin"), ("quote", "quoteCoin")] {
                if let Some(v) = i.get(from).filter(|v| !v.is_null()) {
                    out.insert(k.into(), v.clone());
                }
            }
        }
        self.insts.insert(sym, out.clone());
        Ok(out)
    }

    /// The best bid, ask and last price (`quote`).
    pub fn quote(io: &mut dyn Reads, symbol: &str) -> Result<Obj, Stop> {
        let r = Self::call(
            io,
            &Target::Read(ReadOp::BybitTickers),
            vec![("category", s("spot")), ("symbol", s(symbol.to_uppercase()))],
        )?;
        // a price is for the very pair that was asked for (LIVE-R8)
        let t = first_of_list(&r)
            .filter(|t| opt_string(t, "symbol") == symbol.to_uppercase())
            .ok_or_else(|| Stop::trade(format!("No price for {symbol} on Bybit.")))?;
        let mut out = obj(json!({ "symbol": opt_string(t, "symbol") }));
        for (k, from) in [("bid", "bid1Price"), ("ask", "ask1Price"), ("last", "lastPrice")] {
            put_money(&mut out, k, t.get(from));
        }
        Ok(out)
    }

    /// The wallet (`wallet`).
    fn wallet(io: &mut dyn Reads) -> Result<Obj, Stop> {
        let r = Self::call(io, &Target::Read(ReadOp::BybitWallet), vec![("accountType", s("UNIFIED"))])?;
        whole(&r, "list", "Bybit", "wallet")?;
        Ok(first_of_list(&r).cloned().unwrap_or_default())
    }

    /// The account (`account`): equity (left out when unreadable, never 0), cash in stablecoins, holdings worth more
    /// than $1 as positions, and open orders.
    pub fn account(io: &mut dyn Reads) -> Result<Obj, Stop> {
        let w = Self::wallet(io)?;
        let mut positions = Vec::new();
        let mut cash = 0.0;
        {
            let coins = whole(&w, "coin", "Bybit", "list of coins")?;
            for (i, c) in coins.iter().enumerate() {
                let c = get_object(c, i)?;
                let usd = rules::number_of(c.get("usdValue"));
                let coin = opt_string(c, "coin");
                if STABLE.contains(&coin.as_str()) {
                    if !usd.is_nan() {
                        cash += usd;
                    }
                } else if usd > 1.0 || (usd.is_nan() && rules::number_of(c.get("walletBalance")) != 0.0) {
                    // one whose value can't be read is still held; a size that can't be read is left out, never 0
                    let mut p = obj(json!({ "symbol": format!("{coin}USDT"), "size": opt_string(c, "walletBalance") }));
                    if let Some(free) = free_of(c) {
                        p.insert("free".into(), json!(finite(free)?));
                    }
                    if !usd.is_nan() {
                        p.insert("usd".into(), json!(finite(usd)?));
                    }
                    positions.push(Value::Object(p));
                }
            }
        }
        let r = Self::call(io, &Target::Read(ReadOp::BybitOrders), vec![("category", s("spot"))])?;
        let mut orders = Vec::new();
        {
            let list = whole(&r, "list", "Bybit", "list of open orders")?;
            for (i, o) in list.iter().enumerate() {
                let o = get_object(o, i)?;
                orders.push(json!({ "id": opt_string(o, "orderId"), "symbol": opt_string(o, "symbol"),
                    "side": opt_string(o, "side").to_lowercase(), "type": opt_string(o, "orderType").to_lowercase(),
                    "qty": opt_string(o, "qty"), "price": opt_string(o, "price") }));
            }
        }
        // after both reads, as in Kotlin: a cash total that isn't a number throws here
        let mut out = obj(json!({ "cash": finite(cash)?, "positions": positions, "orders": orders }));
        put_money(&mut out, "equity", w.get("totalEquity"));
        Ok(out)
    }

    /// The parameters `Trading.kt` sends to place `o` (`place`). A stop entry is refused here.
    fn order_params(o: &Obj, tag: &str) -> Result<Vec<(&'static str, P)>, Stop> {
        let ty = opt_string(o, "type");
        if ty == "stop" {
            return Err(Stop::trade(
                "Stop entry orders aren't supported on Bybit spot here. Use a market or limit order with a stop loss.",
            ));
        }
        let mut p = vec![
            ("category", s("spot")),
            ("symbol", s(opt_string(o, "symbol"))),
            ("side", s(if opt_string(o, "side") == "buy" { "Buy" } else { "Sell" })),
            ("orderType", s(if ty == "limit" { "Limit" } else { "Market" })),
            ("qty", s(opt_string(o, "qty"))),
            ("isLeverage", P::I(0)),
            ("orderLinkId", s(tag)),
        ];
        if ty == "market" {
            p.push(("marketUnit", s("baseCoin")));
        }
        if ty == "limit" {
            p.push(("price", s(opt_string(o, "price"))));
            p.push(("timeInForce", s("GTC")));
        }
        if !jvm::is_null(o, "stopLoss") {
            p.push(("stopLoss", s(opt_string(o, "stopLoss"))));
        }
        if !jvm::is_null(o, "takeProfit") {
            p.push(("takeProfit", s(opt_string(o, "takeProfit"))));
        }
        Ok(p)
    }

    /// The order `Trading.kt` would send to place `o`, as an inert [`Mutation`].
    pub fn order_for(o: &Obj, tag: &str) -> Result<Mutation, Stop> {
        Ok(Mutation { op: MutOp::BybitCreate, body: body(&clean(Self::order_params(o, tag)?)) })
    }

    /// Places `o` (`place`): the order id and no notes. Only a recording can answer it in this build.
    pub fn place(io: &mut dyn Reads, o: &Obj, tag: &str) -> Result<(String, Vec<String>), Stop> {
        let r = Self::call(io, &Target::Order(MutOp::BybitCreate), Self::order_params(o, tag)?)?;
        Ok((opt_string(&r, "orderId"), Vec::new()))
    }

    /// Cancels an order (`cancel`).
    pub fn cancel(io: &mut dyn Reads, id: &str, symbol: &str) -> Result<(), Stop> {
        Self::call(
            io,
            &Target::Order(MutOp::BybitCancel),
            vec![("category", s("spot")), ("symbol", s(symbol.to_uppercase())), ("orderId", s(id))],
        )
        .map(|_| ())
    }

    /// The order that would close what he holds of `symbol` (`closeOrder`): sell what is free of it at market. Without
    /// `closing`: `{many: [symbols]}` or `{none, held: [symbols]}`, when which one he means isn't clear or there is none.
    /// Read from the wallet itself: a holding its broker values at 0 is still held. A size that can't be read is null,
    /// which the rules refuse, never 0.
    pub fn close_order(io: &mut dyn Reads, symbol: &str) -> Result<Obj, Stop> {
        let acct = Self::account(io)?;
        let w = Self::wallet(io)?;
        let mut held = Vec::new();
        for (i, c) in whole(&w, "coin", "Bybit", "list of coins")?.iter().enumerate() {
            let c = get_object(c, i)?;
            let coin = opt_string(c, "coin");
            if STABLE.contains(&coin.as_str()) || rules::number_of(c.get("walletBalance")) == 0.0 {
                continue;
            }
            let free = free_of(c).map(finite).transpose()?;
            held.push(json!({ "symbol": format!("{coin}USDT"), "free": free }));
        }
        let held = Value::Array(held);
        let mut m = obj(rules::held_match(&json!(symbol), &held));
        let Some(at) = m.get("at").and_then(Value::as_u64).and_then(|i| held.get(usize::try_from(i).ok()?)) else {
            let open = opt_array(&acct, "positions").map_or(json!([]), |p| symbols(p));
            m.insert("held".into(), open);
            return Ok(m);
        };
        Ok(obj(json!({ "symbol": at["symbol"], "side": "sell", "qty": at["free"], "type": "market", "closing": true })))
    }
}

/// A `json!` object as an [`Obj`].
pub(crate) fn obj(v: Value) -> Obj {
    match v {
        Value::Object(m) => m,
        _ => Obj::new(),
    }
}
