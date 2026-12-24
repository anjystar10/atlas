//! # The ProjectX Gateway: prop firms such as TopstepX, futures (`Trading.kt`'s `ProjectX`)
//!
//! Everything is a POST with a JSON body and a bearer token from signing in with the user name and API key. Signing in
//! belongs to the transport ([`Reads`]): the shadow's tape replays Kotlin's sign-in result (never the key or the token),
//! the network transport signs in for itself. This module is the rest, as `Trading.kt` does it:
//!
//! - a 401 drops the session and tries once more; a 429 is "too many requests"; a body that isn't JSON is
//!   "unreadable" (unsure); `success: false` or an `errorCode` other than 0 is the firm's own refusal, in its words;
//! - contracts are looked up once per connection and cached under both the name asked for and the contract's name;
//! - a position's symbol comes from that cache (a contract id this connection never looked up stays an id);
//! - **placing an order with a stop and target**: first as one order with brackets, in ticks from the price it will
//!   fill at. If the account refuses brackets (error 2, "Position Brackets" mode): a limit or stop entry is refused
//!   outright (its protection would rest without a position); a market entry goes alone, then the stop as its own
//!   order, and if that stop is refused the position is closed straight away.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use atlas_rules::trade as rules;

use crate::answer;
use crate::bybit::{code_of, code_text, finite, get_object, obj, put_money};
use crate::jvm::{self, Obj, opt_array, opt_int, opt_object, opt_string};
use crate::wire::{MutOp, Mutation, Read, ReadOp, Reads, Reply, Stop, order_reply};

/// The default prop firm address.
pub const TOPSTEPX: &str = "https://api.topstepx.com";

/// Order types by name, as the Gateway numbers them.
const TYPE: [(&str, i64); 3] = [("limit", 1), ("market", 2), ("stop", 4)];

fn type_code(name: &str) -> Option<i64> {
    TYPE.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// How a call failed: like any other stop, or the firm's own refusal with its error code (`PxError`), which
/// `place` looks at.
enum PxErr {
    Stop(Stop),
    Firm { msg: String, code: i32 },
}

impl From<Stop> for PxErr {
    fn from(s: Stop) -> PxErr {
        PxErr::Stop(s)
    }
}

impl From<jvm::NotANumber> for PxErr {
    fn from(e: jvm::NotANumber) -> PxErr {
        PxErr::Stop(e.into())
    }
}

impl PxErr {
    /// `safe()`: the firm's refusal becomes a plain `TradeError`.
    fn plain(self) -> Stop {
        match self {
            PxErr::Stop(s) => s,
            PxErr::Firm { msg, .. } => Stop::trade(msg),
        }
    }
}

/// What a caught exception's message would be in Kotlin, or the stop itself when it must not be caught (the
/// shadow's divergence, and the order this build doesn't send).
pub(crate) fn caught(e: Stop) -> Result<String, Stop> {
    match e {
        Stop::Trade { text, .. } | Stop::Crash(text) => Ok(text),
        other @ (Stop::Diverged(_) | Stop::NotSent(_)) => Err(other),
    }
}

fn caught_px(e: PxErr) -> Result<String, Stop> {
    match e {
        PxErr::Firm { msg, .. } => Ok(msg),
        PxErr::Stop(s) => caught(s),
    }
}

/// Where a call goes.
enum Target {
    Read(ReadOp),
    Order(MutOp),
}

/// One ProjectX connection's lasting state.
#[derive(Clone, Debug, Default)]
pub struct ProjectX {
    /// The firm's account this connection trades (`remoteId`), once the user chose one.
    pub account_id: Option<i64>,
    /// Contracts looked up so far, by the name asked for and by the contract's own name (`contracts`).
    pub contracts: BTreeMap<String, Obj>,
}

impl ProjectX {
    /// A connection with what it has already cached.
    pub fn new(account_id: Option<i64>, contracts: BTreeMap<String, Obj>) -> ProjectX {
        ProjectX { account_id, contracts }
    }

    /// `ProjectX.call`.
    #[allow(clippy::needless_pass_by_value)] // bodies are built for the call
    fn call(io: &mut dyn Reads, target: &Target, body: Value) -> Result<Obj, PxErr> {
        let mut retried = false;
        loop {
            let reply = match target {
                Target::Read(op) => io.read(&Read { op: *op, query: String::new(), body: body.clone() })?,
                Target::Order(op) => order_reply(io, Mutation { op: *op, body: body.clone() })?,
            };
            let (code, text) = match reply {
                Reply::Io { host, class } => {
                    return Err(Stop::unsure(format!("Couldn't reach {host} ({class}).")).into());
                }
                Reply::Http { code, body } => (code, body),
            };
            if code == 401 && !retried {
                io.new_session();
                retried = true;
                continue;
            }
            if code == 429 {
                return Err(Stop::trade("The prop firm says too many requests; wait a little and try again.").into());
            }
            if code == 401 {
                return Err(Stop::trade("The prop firm turned down the sign-in.").into());
            }
            if answer::fault(code) {
                return Err(Stop::unsure(format!("The prop firm had a problem of its own (HTTP {code}).")).into());
            }
            let j = jvm::parse_object(&text)
                .ok_or_else(|| Stop::unsure(format!("The prop firm sent back something unreadable (HTTP {code}).")))?;
            // a call that trades must say it succeeded; and what isn't a clear no may have gone through (R13-R10)
            let place = matches!(target, Target::Order(MutOp::PxPlace));
            let close = matches!(target, Target::Order(MutOp::PxCloseContract));
            let code = code_of(&j, "errorCode");
            if !jvm::opt_bool_or(&j, "success", !(place || close)) || code.unwrap_or(0) != 0 {
                let m = opt_string(&j, "errorMessage");
                let msg = format!(
                    "The prop firm said: {} (code {}).",
                    if m.is_empty() { "error" } else { &m },
                    code_text(code)
                );
                let refused = if place { answer::px_place_refused(code) } else { !close };
                return Err(if refused {
                    PxErr::Firm { msg, code: code.unwrap_or(0) }
                } else {
                    Stop::unsure(msg).into()
                });
            }
            return Ok(j);
        }
    }

    /// `safe()`: a call whose refusal is a plain `TradeError`.
    fn safe(io: &mut dyn Reads, target: &Target, body: Value) -> Result<Obj, Stop> {
        Self::call(io, target, body).map_err(PxErr::plain)
    }

    fn acct(&self) -> Result<i64, Stop> {
        self.account_id
            .ok_or_else(|| Stop::trade("No trading account is chosen for this connection yet (Me → Trading)."))
    }

    /// A contract by root (NQ), name (NQZ6) or id (CON.F.US.ENQ.Z26), with its tick size and point value
    /// (`contract`). Cached per connection.
    pub fn contract(&mut self, io: &mut dyn Reads, symbol: &str) -> Result<Obj, Stop> {
        let sym = symbol.to_uppercase();
        if let Some(c) = self.contracts.get(&sym) {
            return Ok(c.clone());
        }
        let found: Option<Obj> = if sym.starts_with("CON.") {
            let r = Self::safe(io, &Target::Read(ReadOp::PxContractById), json!({ "contractId": sym }))?;
            opt_object(&r, "contract").cloned()
        } else {
            let r = Self::safe(io, &Target::Read(ReadOp::PxContract), json!({ "searchText": sym, "live": false }))?;
            match opt_array(&r, "contracts") {
                None => None,
                Some(a) => {
                    let list = a.iter().enumerate().map(|(i, v)| get_object(v, i)).collect::<Result<Vec<_>, _>>()?;
                    let name = |c: &Obj| opt_string(c, "name").to_uppercase();
                    let active = |c: &Obj| jvm::opt_bool(c, "activeContract");
                    list.iter()
                        .find(|c| name(c) == sym)
                        .or_else(|| list.iter().find(|c| active(c) && name(c).starts_with(&sym)))
                        .or_else(|| list.iter().find(|c| active(c)))
                        .map(|c| (*c).clone())
                }
            }
        };
        let c = found.ok_or_else(|| {
            Stop::trade(format!(
                "No contract called {sym} found. Try the root (NQ, ES, GC, MNQ) or the full name (NQZ6)."
            ))
        })?;
        let tick = rules::number_of(c.get("tickSize"));
        let tv = rules::number_of(c.get("tickValue"));
        let name = opt_string(&c, "name").to_uppercase();
        // a step or point value that can't be right stays as text, which the rules refuse
        let tick_s = if tick.is_nan() { "unreadable".to_owned() } else { jvm::big_str(tick)? };
        let real = |x: f64| if x.is_finite() { json!(x) } else { json!("unreadable") };
        let out = obj(json!({
            "id": opt_string(&c, "id"), "symbol": name, "tickSize": tick_s, "tickValue": real(tv), "pointValue": real(tv / tick),
            "futures": true, "qtyStep": "1", "minQty": "1",
        }));
        self.contracts.insert(sym, out.clone());
        self.contracts.insert(name, out.clone());
        Ok(out)
    }

    /// The latest one-minute close as bid, ask and last (`quote`). `now_ms` frames the last 20 minutes.
    pub fn quote(&mut self, io: &mut dyn Reads, symbol: &str, now_ms: i64) -> Result<Obj, Stop> {
        let c = self.contract(io, symbol)?;
        let body = json!({
            "contractId": opt_string(&c, "id"), "live": false, "startTime": iso_instant(now_ms - 20 * 60_000),
            "endTime": iso_instant(now_ms), "unit": 2, "unitNumber": 1, "limit": 20, "includePartialBar": true,
        });
        let r = Self::safe(io, &Target::Read(ReadOp::PxBars), body)?;
        let bars = match opt_array(&r, "bars") {
            Some(a) => a.iter().enumerate().map(|(i, v)| get_object(v, i)).collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };
        // maxByOrNull { it.optString("t") }: the first of the latest
        let mut best: Option<&Obj> = None;
        for b in bars {
            if best.is_none_or(|x| jvm::utf16_cmp(&opt_string(b, "t"), &opt_string(x, "t")).is_gt()) {
                best = Some(b);
            }
        }
        let sym = opt_string(&c, "symbol");
        let b = best.ok_or_else(|| Stop::trade(format!("No recent price for {sym} (the market may be closed).")))?;
        let mut out = obj(json!({ "symbol": sym }));
        for k in ["bid", "ask", "last"] {
            put_money(&mut out, k, b.get("c"));
        }
        out.insert("note".into(), json!("last 1-minute close"));
        Ok(out)
    }

    /// The firm's active accounts (`remoteAccounts`).
    pub fn remote_accounts(io: &mut dyn Reads) -> Result<Vec<Value>, Stop> {
        let r = Self::safe(io, &Target::Read(ReadOp::PxAccounts), json!({ "onlyActiveAccounts": true }))?;
        Ok(opt_array(&r, "accounts").cloned().unwrap_or_default())
    }

    /// The account (`account`): balance as equity and cash (left out when unreadable), positions, open orders.
    pub fn account(&mut self, io: &mut dyn Reads) -> Result<Obj, Stop> {
        let id = self.acct()?;
        let list = Self::remote_accounts(io)?;
        let mut mine = None;
        for (i, a) in list.iter().enumerate() {
            let a = get_object(a, i)?;
            if mine.is_none() && jvm::opt_long(a, "id") == id {
                mine = Some(a.clone());
            }
        }
        let a = mine.ok_or_else(|| Stop::trade(format!("Account {id} isn't active at the prop firm any more.")))?;
        let by_id: BTreeMap<String, String> =
            self.contracts.values().map(|c| (opt_string(c, "id"), opt_string(c, "symbol"))).collect();
        let sym_of = |cid: &str| by_id.get(cid).cloned().unwrap_or_else(|| cid.to_owned());
        let mut positions = Vec::new();
        let r = Self::safe(io, &Target::Read(ReadOp::PxPositions), json!({ "accountId": id }))?;
        for (i, x) in opt_array(&r, "positions").into_iter().flatten().enumerate() {
            let x = get_object(x, i)?;
            let cid = opt_string(x, "contractId");
            // a size that can't be read stays as its text, never 0: the position is there, and its stop loss stays
            let size = rules::number_of(x.get("size"));
            #[allow(clippy::cast_possible_truncation, clippy::float_cmp)] // a whole number below 10^9
            let size = if size == size.round_ties_even() && size.abs() < 1e9 {
                json!(size as i32)
            } else {
                json!(opt_string(x, "size"))
            };
            let mut p = obj(json!({ "symbol": sym_of(&cid), "contractId": cid, "size": size,
                "type": x.get("type").cloned().unwrap_or(Value::Null) }));
            put_money(&mut p, "avgPrice", x.get("averagePrice"));
            positions.push(Value::Object(p));
        }
        let mut orders = Vec::new();
        let r = Self::safe(io, &Target::Read(ReadOp::PxOrders), json!({ "accountId": id }))?;
        for (i, x) in opt_array(&r, "orders").into_iter().flatten().enumerate() {
            let x = get_object(x, i)?;
            let cid = opt_string(x, "contractId");
            let t = opt_int(x, "type");
            let ty = TYPE
                .iter()
                .find(|(_, c)| *c == i64::from(t))
                .map_or_else(|| opt_string(x, "type"), |(n, _)| (*n).to_owned());
            let mut o = obj(json!({ "id": opt_string(x, "id"), "symbol": sym_of(&cid),
                "side": side_of(x), "type": ty, "qty": opt_string(x, "size") }));
            // opt("limitPrice") unless null, else opt("stopPrice"); put(name, null) leaves the key out
            if let Some(v) = x.get("limitPrice").filter(|v| !v.is_null()).or_else(|| x.get("stopPrice")) {
                o.insert("price".into(), v.clone());
            }
            orders.push(Value::Object(o));
        }
        let mut out = obj(json!({ "positions": positions, "orders": orders }));
        put_money(&mut out, "equity", a.get("balance"));
        put_money(&mut out, "cash", a.get("balance"));
        Ok(out)
    }

    /// Places `o` (`place`), with the bracket fallback in the module docs: the entry's id and notes.
    pub fn place(&mut self, io: &mut dyn Reads, o: &Obj, tag: &str) -> Result<(String, Vec<String>), Stop> {
        let id = self.acct()?;
        let c = self.contract(io, &opt_string(o, "symbol"))?;
        let cid = opt_string(&c, "id");
        let tick = jvm::parse_double(&opt_string(&c, "tickSize"))?;
        let side = i64::from(opt_string(o, "side") != "buy"); // 0 buy, 1 sell
        let ty = opt_string(o, "type");
        #[allow(clippy::cast_possible_truncation)]
        let size = jvm::parse_double(&opt_string(o, "qty"))? as i32;
        let price_of = |k: &str| -> Result<Value, Stop> { Ok(json!(finite(jvm::parse_double(&opt_string(o, k))?)?)) };
        let body = || -> Result<Value, Stop> {
            Ok(json!({
                "accountId": id, "contractId": cid, "type": type_code(&ty).unwrap_or(2), "side": side, "size": size,
                "limitPrice": if ty == "limit" { price_of("price")? } else { Value::Null },
                "stopPrice": if ty == "stop" { price_of("stop")? } else { Value::Null },
                "trailPrice": Value::Null, "customTag": tag,
            }))
        };
        let reference = jvm::opt_double(o, "refPrice");
        #[allow(clippy::cast_possible_truncation)]
        let ticks = |k: &str| -> Result<i32, Stop> {
            let p = jvm::parse_double(&opt_string(o, k))?;
            Ok((jvm::math_round((reference - p).abs() / tick) as i32).max(1))
        };
        let (has_sl, has_tp) = (!jvm::is_null(o, "stopLoss"), !jvm::is_null(o, "takeProfit"));
        let mut with_brackets = body()?;
        if has_sl {
            with_brackets["stopLossBracket"] = json!({ "ticks": ticks("stopLoss")?, "type": 4 });
        }
        if has_tp {
            with_brackets["takeProfitBracket"] = json!({ "ticks": ticks("takeProfit")?, "type": 1 });
        }
        match Self::call(io, &Target::Order(MutOp::PxPlace), with_brackets) {
            Ok(r) => return Ok((opt_string(&r, "orderId"), Vec::new())),
            Err(PxErr::Firm { msg, code }) => {
                if code != 2 || (!has_sl && !has_tp) {
                    return Err(Stop::trade(msg));
                }
            }
            Err(PxErr::Stop(s)) => return Err(s),
        }
        // the stop and target can only go as their own orders: safe once a market entry has filled; a limit or stop
        // entry may not fill for a while, and a stop resting without its position would open one the other way
        if ty != "market" {
            return Err(Stop::trade(
                "This prop firm account doesn't take a stop loss or target attached to an order (it's in Position Brackets mode), so a limit or stop entry can't carry its protection. Nothing was placed. Use a market order, or turn on Auto OCO Brackets in the platform's Risk Settings.",
            ));
        }
        // with a tag of its own: tags must be unique across the account, the refused order's perhaps included
        let mut again = body()?;
        again["customTag"] = json!(format!("{tag}-2"));
        let entry = match Self::safe(io, &Target::Order(MutOp::PxPlace), again) {
            Ok(r) => opt_string(&r, "orderId"),
            Err(Stop::Trade { text, unsure: true, .. }) if has_sl => {
                return Err(Stop::unsure(format!("{text} If it did go through, its stop loss is NOT in place.")));
            }
            Err(e) => return Err(e),
        };
        let mut notes = Vec::new();
        let opp = 1 - side;
        if has_sl {
            let stop = (|| -> Result<(), PxErr> {
                let b = json!({ "accountId": id, "contractId": cid, "type": 4, "side": opp, "size": size,
                    "limitPrice": Value::Null, "stopPrice": finite(jvm::parse_double(&opt_string(o, "stopLoss"))?)?,
                    "trailPrice": Value::Null, "customTag": format!("{tag}-sl") });
                Self::call(io, &Target::Order(MutOp::PxPlace), b).map(|_| ())
            })();
            match stop {
                Ok(()) => notes.push("stop placed as its own order".to_owned()),
                Err(e) => {
                    let why = caught_px(e)?;
                    // close the position at once; when that can't be confirmed, he is told it may be open
                    let close = Self::call(
                        io,
                        &Target::Order(MutOp::PxCloseContract),
                        json!({ "accountId": id, "contractId": cid }),
                    );
                    let then = match close {
                        Ok(_) => "so Atlas closed the position straight away. Check that no stop order is left open.",
                        Err(e) => {
                            caught_px(e)?;
                            "and Atlas couldn't confirm closing the position either. It may be open with no stop loss: check it at your broker now."
                        }
                    };
                    return Err(Stop::traded(format!(
                        "The entry filled but the protective stop wasn't confirmed ({why}), {then}"
                    )));
                }
            }
        }
        if has_tp {
            let target = (|| -> Result<(), PxErr> {
                let b = json!({ "accountId": id, "contractId": cid, "type": 1, "side": opp, "size": size,
                    "limitPrice": finite(jvm::parse_double(&opt_string(o, "takeProfit"))?)?, "stopPrice": Value::Null,
                    "trailPrice": Value::Null, "customTag": format!("{tag}-tp") });
                Self::call(io, &Target::Order(MutOp::PxPlace), b).map(|_| ())
            })();
            match target {
                Ok(()) => notes.push("take profit placed as its own order".to_owned()),
                Err(e) => notes.push(format!("take profit could not be placed: {}", caught_px(e)?)),
            }
        }
        Ok((entry, notes))
    }

    /// Cancels an order (`cancel`).
    pub fn cancel(&self, io: &mut dyn Reads, id: &str) -> Result<(), Stop> {
        let acct = self.acct()?;
        let order_id = jvm::to_long(id)?;
        Self::safe(io, &Target::Order(MutOp::PxCancel), json!({ "accountId": acct, "orderId": order_id })).map(|_| ())
    }

    /// Closes the position in a contract at market (`closeContract`).
    pub fn close_contract(&self, io: &mut dyn Reads, contract_id: &str) -> Result<(), Stop> {
        let acct = self.acct()?;
        Self::safe(io, &Target::Order(MutOp::PxCloseContract), json!({ "accountId": acct, "contractId": contract_id }))
            .map(|_| ())
    }

    /// The order that would close the position in `symbol` (`closeOrder`), or `None`.
    pub fn close_order(&mut self, io: &mut dyn Reads, symbol: &str) -> Result<Option<Obj>, Stop> {
        let c = self.contract(io, symbol)?;
        let acct = self.account(io)?;
        let cid = opt_string(&c, "id");
        for p in opt_array(&acct, "positions").into_iter().flatten() {
            let Some(p) = p.as_object() else { continue };
            if opt_string(p, "contractId") == cid {
                return Ok(Some(obj(json!({
                    "symbol": opt_string(&c, "symbol"), "side": if opt_int(p, "type") == 2 { "buy" } else { "sell" },
                    "qty": p.get("size").cloned().unwrap_or(Value::Null), "type": "market", "closing": true, "closeContract": cid,
                }))));
            }
        }
        Ok(None)
    }
}

/// An order's side; empty when it can't be read (it then counts as one that may guard a position).
fn side_of(x: &Obj) -> &'static str {
    #[allow(clippy::float_cmp)] // exactly 0 or 1
    match rules::number_of(x.get("side")) {
        0.0 => "buy",
        1.0 => "sell",
        _ => "",
    }
}

/// Java's `Instant.ofEpochMilli(ms).toString()`: `2026-12-21T10:00:00Z`, with `.123` when there are milliseconds.
pub fn iso_instant(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let milli = ms.rem_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (h, mi, s) = (rem / 3600, rem % 3600 / 60, rem % 60);
    let frac = if milli == 0 { String::new() } else { format!(".{milli:03}") };
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}{frac}Z")
}

#[cfg(test)]
mod tests {
    #[test]
    fn instants_print_as_java_prints_them() {
        assert_eq!(super::iso_instant(0), "1970-01-01T00:00:00Z");
        assert_eq!(super::iso_instant(1_766_311_200_123), "2025-12-21T10:00:00.123Z");
        assert_eq!(super::iso_instant(951_782_400_000), "2000-02-29T00:00:00Z");
    }
}
