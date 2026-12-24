//! # The trading tools, decided (`Trading.kt`'s `run` and the tools under it)
//!
//! One tool run, start to end, exactly as `Trading.kt` does it today: which account (`pick`), what the exchange says
//! (`assess`: instrument, price, account, today's numbers), what the risk engine says (`atlas_rules::trade::check`,
//! the same rule the phone already calls), and then what happens: refuse with reasons, ask the user (LIVE outside a
//! plan or pre-approved limits), or send. Also closing a position, cancelling orders, the stop switch and plans.
//!
//! What this module adds over the risk rule is everything around it that also decides money: which account an order
//! lands on, which price it is measured from, the exact order body, the bracket fallback, whether an order with no
//! readable answer counts against today's limits (it does: fail closed), which open orders a cancel or the stop switch
//! may touch (never one that guards an open position, on LIVE), and what a plan may cover.
//!
//! The engine never sends anything. It talks to brokers through [`Brokers`], whose transports can only read; an
//! order is answered only from the shadow's recording of what Kotlin sent, and otherwise the run ends with
//! [`Ended::NotSent`] and the order it would have sent.

use serde_json::{Map, Value, json};

use atlas_rules::trade as rules;

use crate::bybit::{Bybit, get_object, obj};
use crate::jvm::{self, Obj, opt_array, opt_bool, opt_double, opt_int, opt_object, opt_string};
use crate::projectx::{ProjectX, caught};
use crate::wire::{Mutation, Reads, Stop};

/// The tools that may need the user's tap (`Trading.asking`).
pub const ASKING: [&str; 3] = ["trade_order", "trade_close", "trade_plan"];
/// The tools whose runs the shadow compares: every tool that can move money or change what may move it.
pub const DECIDING: [&str; 5] = ["trade_order", "trade_close", "trade_plan", "trade_cancel", "trade_stop_all"];

/// One account's broker connection: Bybit or ProjectX, with what it has cached.
#[derive(Clone, Debug)]
pub enum Client {
    /// Bybit spot.
    Bybit(Bybit),
    /// A prop firm on ProjectX.
    Px(ProjectX),
}

impl Client {
    /// The connection `Trading.make` builds for `account`, starting from `cache` (the phone's cache at the start of
    /// the run: `{insts}` for Bybit, `{contracts}` for ProjectX).
    pub fn for_account(account: &Obj, cache: &Obj) -> Client {
        let cached = |k: &str| {
            opt_object(cache, k)
                .map(|m| m.iter().filter_map(|(k, v)| v.as_object().map(|o| (k.clone(), o.clone()))).collect())
                .unwrap_or_default()
        };
        if opt_string(account, "broker") == "projectx" {
            let remote = (account.contains_key("remoteId") && !jvm::is_null(account, "remoteId"))
                .then(|| jvm::opt_long(account, "remoteId"));
            Client::Px(ProjectX::new(remote, cached("contracts")))
        } else {
            Client::Bybit(Bybit::new(cached("insts")))
        }
    }

    fn inst(&mut self, io: &mut dyn Reads, symbol: &str) -> Result<Obj, Stop> {
        match self {
            Client::Bybit(b) => b.inst(io, symbol),
            Client::Px(p) => p.contract(io, symbol),
        }
    }

    fn quote(&mut self, io: &mut dyn Reads, symbol: &str, now: i64) -> Result<Obj, Stop> {
        match self {
            Client::Bybit(_) => Bybit::quote(io, symbol),
            Client::Px(p) => p.quote(io, symbol, now),
        }
    }

    fn account(&mut self, io: &mut dyn Reads) -> Result<Obj, Stop> {
        match self {
            Client::Bybit(_) => Bybit::account(io),
            Client::Px(p) => p.account(io),
        }
    }

    fn place(&mut self, io: &mut dyn Reads, o: &Obj, tag: &str) -> Result<(String, Vec<String>), Stop> {
        match self {
            Client::Bybit(_) => Bybit::place(io, o, tag),
            Client::Px(p) => p.place(io, o, tag),
        }
    }

    fn cancel(&mut self, io: &mut dyn Reads, id: &str, symbol: &str) -> Result<(), Stop> {
        match self {
            Client::Bybit(_) => Bybit::cancel(io, id, symbol),
            Client::Px(p) => p.cancel(io, id),
        }
    }

    fn close_order(&mut self, io: &mut dyn Reads, symbol: &str) -> Result<Option<Obj>, Stop> {
        match self {
            Client::Bybit(_) => Bybit::close_order(io, symbol),
            Client::Px(p) => p.close_order(io, symbol),
        }
    }

    fn close_contract(&mut self, io: &mut dyn Reads, contract_id: &str) -> Result<(), Stop> {
        match self {
            // Trading.Broker's default: Bybit has no such thing
            Client::Bybit(_) => Err(Stop::trade("Not supported.")),
            Client::Px(p) => p.close_contract(io, contract_id),
        }
    }
}

/// Where the engine gets an account's broker connection and its transport.
pub trait Brokers {
    /// The connection for `account` (the same one for the whole run), or why there is none ("The keys for … are
    /// missing").
    fn open<'a>(&'a mut self, account: &Obj) -> Result<(&'a mut Client, &'a mut dyn Reads), Stop>;
}

/// The device's clock as the run read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// Today's local date ("2026-12-21").
    pub day: String,
    /// Minutes since local midnight.
    pub minute_of_day: i64,
    /// ISO weekday, 1 (Monday) to 7.
    pub iso_day: i64,
    /// Milliseconds since 1970.
    pub now: i64,
}

/// What `takeTicket` found for the approval id the run came with.
#[derive(Clone, Debug, Default)]
pub struct TicketFacts {
    /// There was a ticket under that id (single use: taking it removes it).
    pub found: bool,
    /// What it approves: "order", "close" or "plan".
    pub kind: String,
    /// The account it is for.
    pub account_id: String,
    /// The order, close or plan the user saw and approved.
    pub payload: Obj,
    /// When it stops being valid (3 minutes after it was issued).
    pub expires: i64,
    /// The time it was taken.
    pub now: i64,
}

/// Everything a run depends on besides the exchange: the tool call and the phone's state and clock.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// The tool ("trade_order", …).
    pub tool: String,
    /// Its arguments, as the model gave them.
    pub args: Obj,
    /// Only find out whether it needs the user's OK (bots, before a step runs); nothing is sent.
    pub prepare: bool,
    /// The run came with an approval id; what it found.
    pub ticket: Option<TicketFacts>,
    /// `trading.json` before the run: accounts, the stop switch, today's numbers, plans, pre-approved limits.
    pub pre: Obj,
    /// The clock the run used.
    pub clock: Clock,
    /// The tag the order carries (`atlas-<time>-<random>`, made by the phone).
    pub tag: String,
}

/// A tool's answer (`Trading.Res`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Res {
    /// What the model is told.
    pub out: Option<String>,
    /// The summary the user must approve.
    pub need: Option<String>,
    /// A single-use approval ticket was issued.
    pub ticket: bool,
    /// The approval sheet's title.
    pub title: String,
    /// Its button.
    pub button: String,
}

impl Res {
    fn out(text: impl Into<String>) -> Res {
        Res { out: Some(text.into()), need: None, ticket: false, title: "Allow This?".into(), button: "Allow".into() }
    }

    fn need(text: String, title: &str, button: &str) -> Res {
        Res { out: None, need: Some(text), ticket: true, title: title.into(), button: button.into() }
    }
}

/// How the run ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    /// It ran to its end (which may be a refusal or an error, in `res`).
    Normally,
    /// The shadow's tape didn't match what this run asked for: Rust and Kotlin did different things.
    Diverged(String),
    /// It reached an order and stopped: nothing in this build sends one.
    NotSent(Mutation),
}

/// What a run decided, in the shape the phone records its own run.
#[derive(Clone, Debug)]
pub struct Decision {
    /// The tool's answer.
    pub res: Res,
    /// Whether `res` can be compared word for word (not when it quotes a Java exception's own message or a
    /// `java.util.Date`, which Rust doesn't reproduce).
    pub res_comparable: bool,
    /// The steps that decide money: `st` (the state the check saw), `verdict`, `ticketIssued`, `counted`,
    /// `cancels`, `stops`, `plan`, `error`.
    pub notes: Map<String, Value>,
    /// How it ended.
    pub ended: Ended,
}

/// Runs one tool call to its end. See the module docs.
pub fn run(f: &Facts, b: &mut dyn Brokers) -> Decision {
    let mut e = Engine { f, b, notes: Map::new(), comparable: true };
    let got = if f.prepare && !ASKING.contains(&f.tool.as_str()) {
        Ok(Res::out("ok"))
    } else {
        match f.tool.as_str() {
            "trade_order" => e.order(),
            "trade_close" => e.close(),
            "trade_cancel" => e.cancel(),
            "trade_plan" => e.plan(),
            "trade_stop_all" => e.stop_all(),
            other => Ok(Res::out(format!("Error: no trading tool called {other}."))),
        }
    };
    let (res, ended) = match got {
        Ok(r) => (r, Ended::Normally),
        Err(Stop::Trade { text, .. }) => {
            e.notes.insert("error".into(), json!({ "crash": false }));
            (Res::out(format!("Error: {text}")), Ended::Normally)
        }
        Err(Stop::Crash(why)) => {
            e.notes.insert("error".into(), json!({ "crash": true }));
            e.comparable = false;
            (Res::out(format!("Error: something went wrong ({why})")), Ended::Normally)
        }
        Err(Stop::Diverged(d)) => (Res::out(""), Ended::Diverged(d)),
        Err(Stop::NotSent(m)) => (Res::out(""), Ended::NotSent(m)),
    };
    Decision { res, res_comparable: e.comparable, notes: e.notes, ended }
}

/// What `assess` found.
struct Assessed {
    verdict: Result<rules::Checked, Vec<rules::Reason>>,
    market: Obj,
}

struct Engine<'a> {
    f: &'a Facts,
    b: &'a mut dyn Brokers,
    notes: Map<String, Value>,
    comparable: bool,
}

fn live(a: &Obj) -> bool {
    opt_string(a, "mode") == "live"
}

/// "LIVE · Name" / "PAPER · Name".
fn label(a: &Obj) -> String {
    format!("{} · {}", if live(a) { "LIVE" } else { "PAPER" }, opt_string(a, "name"))
}

fn finite_or_null(x: f64) -> Value {
    if x.is_finite() { json!(x) } else { Value::Null }
}

impl Engine<'_> {
    /// `accounts(ctx)`: every account in the state (an entry that isn't an object throws).
    fn accounts(&self) -> Result<Vec<Obj>, Stop> {
        let list = opt_array(&self.f.pre, "accounts").cloned().unwrap_or_default();
        list.iter().enumerate().map(|(i, v)| get_object(v, i).cloned()).collect()
    }

    /// `pick`: the account an order lands on. One account and no name: that one. Otherwise by id, by exact name, or
    /// by the only name containing the words.
    fn pick(&self, reference: &str) -> Result<Obj, Stop> {
        let list = self.accounts()?;
        let names = || list.iter().map(|a| opt_string(a, "name")).collect::<Vec<_>>().join(", ");
        if list.is_empty() {
            return Err(Stop::trade(
                "No trading account is connected yet. The user can connect one in Me → Trading (Bybit, or a prop firm on ProjectX such as TopstepX).",
            ));
        }
        if jvm::kt_is_blank(reference) {
            return match list.as_slice() {
                [one] => Ok(one.clone()),
                _ => Err(Stop::trade(format!("Say which account: {}.", names()))),
            };
        }
        let r = reference.to_lowercase();
        if let Some(a) = list.iter().find(|a| opt_string(a, "id") == reference) {
            return Ok(a.clone());
        }
        if let Some(a) = list.iter().find(|a| opt_string(a, "name").to_lowercase() == r) {
            return Ok(a.clone());
        }
        let containing: Vec<&Obj> = list.iter().filter(|a| opt_string(a, "name").to_lowercase().contains(&r)).collect();
        match containing.as_slice() {
            [one] => Ok((*one).clone()),
            _ => {
                Err(Stop::trade(format!("There's no trading account called \"{reference}\". Connected: {}.", names())))
            }
        }
    }

    /// `takeTicket`: the approval the user gave, if it is still good (single use, 3 minutes, its account still here).
    fn take_ticket(&mut self, kind: &str) -> Result<(TicketFacts, Obj), Stop> {
        let t = self.f.ticket.clone().unwrap_or_default();
        if !t.found || t.kind != kind {
            return Err(Stop::trade("That approval has expired or was already used. Ask again."));
        }
        if t.expires < t.now {
            return Err(Stop::trade("That approval has expired (3 minutes). Check the price again and ask again."));
        }
        let a = self
            .accounts()?
            .into_iter()
            .find(|a| opt_string(a, "id") == t.account_id)
            .ok_or_else(|| Stop::trade("That account was removed."))?;
        Ok((t, a))
    }

    /// `dayState`: today's record for the account (a new day starts at 0 orders, at this equity).
    fn day_state(&self, a: &Obj, equity: f64) -> Obj {
        let day = &self.f.clock.day;
        let cur = opt_object(&self.f.pre, "days").and_then(|d| opt_object(d, &opt_string(a, "id")));
        match cur {
            Some(c) if opt_string(c, "day") == *day => {
                let mut c = c.clone();
                if !opt_double(&c, "dayStartEquity").is_finite() && equity.is_finite() {
                    c.insert("dayStartEquity".into(), json!(equity));
                }
                c
            }
            _ => {
                let mut c = obj(json!({ "day": day, "ordersToday": 0 }));
                if equity.is_finite() {
                    c.insert("dayStartEquity".into(), json!(equity));
                }
                c
            }
        }
    }

    /// `planFor`: the account's plan unless it has expired.
    fn plan_for(&self, a: &Obj) -> Value {
        let now = self.f.clock.now;
        opt_object(&self.f.pre, "plans")
            .and_then(|p| opt_object(p, &opt_string(a, "id")))
            .filter(|p| {
                let e = jvm::opt_long(p, "expiresAt");
                e == 0 || e > now
            })
            .map_or(Value::Null, |p| Value::Object(p.clone()))
    }

    /// `assess`: the instrument, the price and the account from the exchange, today's numbers, then the check.
    fn assess(&mut self, a: &Obj, order: &Obj) -> Result<Assessed, Stop> {
        let now = self.f.clock.now;
        let (client, io) = self.b.open(a)?;
        let inst = client.inst(io, &opt_string(order, "symbol"))?;
        let market = client.quote(io, &opt_string(&inst, "symbol"), now)?;
        let acct = client.account(io)?;
        let equity = opt_double(&acct, "equity");
        let d = self.day_state(a, equity);
        let open: Vec<Value> = opt_array(&acct, "positions")
            .into_iter()
            .flatten()
            .map(|p| json!(p.as_object().map(|p| opt_string(p, "symbol")).unwrap_or_default()))
            .collect();
        let standing = opt_object(&self.f.pre, "standing")
            .and_then(|s| opt_object(s, &opt_string(a, "id")))
            .map_or(Value::Null, |s| Value::Object(s.clone()));
        let st = json!({
            "killed": opt_bool(&self.f.pre, "killed"), "day": opt_string(&d, "day"),
            "dayStartEquity": finite_or_null(opt_double(&d, "dayStartEquity")), "equity": finite_or_null(equity),
            "ordersToday": opt_int(&d, "ordersToday"), "openSymbols": open, "minuteOfDay": self.f.clock.minute_of_day,
            "isoDay": self.f.clock.iso_day, "now": now, "standing": standing,
        });
        let mut o = order.clone();
        o.insert("symbol".into(), json!(opt_string(&inst, "symbol")));
        let plan = self.plan_for(a);
        let verdict = rules::check(
            &Value::Object(o),
            &Value::Object(inst),
            &Value::Object(market.clone()),
            &Value::Object(a.clone()),
            &st,
            &plan,
        );
        self.notes.insert("st".into(), st);
        self.notes.insert("verdict".into(), verdict_note(&verdict));
        Ok(Assessed { verdict, market })
    }

    /// `refused`: "Not done (LIVE · Name): <reasons>".
    fn refused(a: &Obj, reasons: &[rules::Reason]) -> Res {
        let texts: Vec<&str> = reasons.iter().map(|r| r.text.as_str()).collect();
        Res::out(format!("Not done ({}): {}", label(a), texts.join(" ")))
    }

    /// `send`: the one place an order leaves Atlas. In this build it leaves only as a recording of what Kotlin sent.
    fn send(
        &mut self,
        a: &Obj,
        v: &rules::Checked,
        s: &Assessed,
        close_contract: Option<&str>,
    ) -> Result<String, Stop> {
        let n = v.order.as_object().cloned().unwrap_or_default();
        let side = opt_string(&n, "side");
        // the price it fills at; a stop entry fills at its stop, so its brackets are measured from there
        let quoted = {
            let q = opt_double(&s.market, if side == "buy" { "ask" } else { "bid" });
            if q > 0.0 { q } else { opt_double(&s.market, "last") }
        };
        let reference = match opt_string(&n, "type").as_str() {
            "limit" => jvm::parse_double(&opt_string(&n, "price"))?,
            "stop" => jvm::parse_double(&opt_string(&n, "stop"))?,
            _ => quoted,
        };
        let mut o = n.clone();
        o.insert("refPrice".into(), json!(crate::bybit::finite(reference)?));
        let closing = opt_bool(&o, "closing");
        let tag = self.f.tag.clone();
        let (client, io) = self.b.open(a)?;
        let sent = match (closing, close_contract) {
            (true, Some(cid)) => client.close_contract(io, cid).map(|()| ("close".to_owned(), Vec::new())),
            _ => client.place(io, &o, &tag),
        };
        let counted = json!({ "orders": !closing, "plan": v.covered_by_plan });
        let lv = live(a);
        match sent {
            // no readable answer after it went out: it may be at the broker. Counted against today's limits (fail
            // closed) and reported as unknown, so it is checked rather than sent a second time
            Err(Stop::Trade { text, unsure: true, .. }) => {
                self.notes.insert("counted".into(), counted);
                Ok(format!(
                    "Not sure it went through: {text} The order was sent, so it may have been placed. {}\nDon't send it again: check trade_account (open orders and positions) first.{}",
                    v.summary,
                    if lv { " This was a LIVE order with real money." } else { "" }
                ))
            }
            Err(e) => {
                // an opening order is counted before it goes out, and taken back only when it certainly didn't go
                // through (R13-R7); an order that filled and was closed again was a trade
                let stays = matches!(e, Stop::Trade { traded: true, .. } | Stop::Crash(_));
                if !closing && stays {
                    self.notes.insert("counted".into(), counted);
                }
                Err(e)
            }
            Ok((id, notes)) => {
                self.notes.insert("counted".into(), counted);
                let extra = if notes.is_empty() { String::new() } else { format!("\n{}", notes.join("\n")) };
                Ok(format!(
                    "Sent. {}\nOrder id: {id}{extra}\n{} Check fills with trade_account.",
                    v.summary,
                    if lv { "This was a LIVE order with real money." } else { "PAPER: no real money." }
                ))
            }
        }
    }

    fn issue_ticket(&mut self, kind: &str, a: &Obj, payload: &Value) {
        self.notes.insert(
            "ticketIssued".into(),
            json!({ "kind": kind, "accountId": opt_string(a, "id"), "payload": payload }),
        );
    }

    /// `trade_order`.
    fn order(&mut self) -> Result<Res, Stop> {
        if self.f.ticket.is_some() {
            let (t, a) = self.take_ticket("order")?;
            let s = self.assess(&a, &t.payload)?;
            return match &s.verdict {
                Err(reasons) => Ok(Self::refused(&a, reasons)),
                Ok(v) => Ok(Res::out(self.send(&a, v, &s, None)?)),
            };
        }
        let args = &self.f.args;
        let a = self.pick(&opt_string(args, "account"))?;
        let ty = {
            let t = opt_string(args, "type");
            if !t.is_empty() {
                t
            } else if args.contains_key("limit") {
                "limit".into()
            } else {
                "market".into()
            }
        };
        let mut o = obj(json!({ "symbol": opt_string(args, "symbol"), "side": opt_string(args, "side"), "type": ty }));
        for (from, to) in [
            ("qty", "qty"),
            ("notional", "notional"),
            ("limit", "limit"),
            ("stop", "stop"),
            ("stop_loss", "stopLoss"),
            ("take_profit", "takeProfit"),
        ] {
            if let Some(v) = args.get(from).filter(|v| !v.is_null()) {
                o.insert(to.into(), v.clone());
            }
        }
        let s = self.assess(&a, &o)?;
        let prepare = self.f.prepare;
        match &s.verdict {
            Ok(v) if v.needs_approval => {
                let n = v.order.as_object().cloned().unwrap_or_default();
                let g = |k: &str| n.get(k).cloned().unwrap_or(Value::Null);
                let frozen = json!({ "symbol": opt_string(&n, "symbol"), "side": opt_string(&n, "side"),
                    "type": opt_string(&n, "type"), "qty": opt_string(&n, "qty"), "limit": g("price"), "stop": g("stop"),
                    "stopLoss": g("stopLoss"), "takeProfit": g("takeProfit") });
                self.issue_ticket("order", &a, &frozen);
                Ok(Res::need(v.summary.clone(), "Place This LIVE Order?", "Place Order"))
            }
            _ if prepare => Ok(Res::out("ok")),
            Err(reasons) => Ok(Self::refused(&a, reasons)),
            Ok(v) => Ok(Res::out(self.send(&a, v, &s, None)?)),
        }
    }

    /// `trade_close`.
    fn close(&mut self) -> Result<Res, Stop> {
        if self.f.ticket.is_some() {
            let (t, a) = self.take_ticket("close")?;
            let s = self.assess(&a, &t.payload)?;
            let cc = Some(opt_string(&t.payload, "closeContract")).filter(|c| !c.is_empty());
            return match &s.verdict {
                Err(reasons) => Ok(Self::refused(&a, reasons)),
                Ok(v) => Ok(Res::out(self.send(&a, v, &s, cc.as_deref())?)),
            };
        }
        let a = self.pick(&opt_string(&self.f.args, "account"))?;
        let symbol = opt_string(&self.f.args, "symbol");
        let co = {
            let (client, io) = self.b.open(&a)?;
            client.close_order(io, &symbol)?
        };
        let Some(co) = co else {
            return Ok(if self.f.prepare {
                Res::out("ok")
            } else {
                Res::out(format!("{}: there's no open position in {}.", label(&a), symbol.to_uppercase()))
            });
        };
        let s = self.assess(&a, &co)?;
        let cc = Some(opt_string(&co, "closeContract")).filter(|c| !c.is_empty());
        match &s.verdict {
            Ok(v) if v.needs_approval => {
                self.issue_ticket("close", &a, &Value::Object(co.clone()));
                Ok(Res::need(v.summary.clone(), "Close This LIVE Position?", "Close It"))
            }
            _ if self.f.prepare => Ok(Res::out("ok")),
            Err(reasons) => Ok(Self::refused(&a, reasons)),
            Ok(v) => Ok(Res::out(self.send(&a, v, &s, cc.as_deref())?)),
        }
    }

    /// `trade_cancel`: on LIVE, an order that guards an open position is never cancelled here.
    fn cancel(&mut self) -> Result<Res, Stop> {
        let a = self.pick(&opt_string(&self.f.args, "account"))?;
        let oid = opt_string(&self.f.args, "order_id");
        let all = opt_bool(&self.f.args, "all");
        let (client, io) = self.b.open(&a)?;
        let acct = client.account(io)?;
        let orders: Vec<Obj> =
            opt_array(&acct, "orders").into_iter().flatten().filter_map(|o| o.as_object().cloned()).collect();
        let which: Vec<Obj> = if !oid.is_empty() {
            orders.into_iter().filter(|o| opt_string(o, "id") == oid).collect()
        } else if all {
            orders
        } else {
            Vec::new()
        };
        if which.is_empty() {
            return Ok(Res::out(if oid.is_empty() {
                "Say which order (order_id), or all: true.".to_owned()
            } else {
                format!("{}: no open order #{oid}.", label(&a))
            }));
        }
        let positions = acct.get("positions").cloned().unwrap_or(Value::Null);
        let mut done = Vec::new();
        let mut cancels = Vec::new();
        for o in &which {
            let (id, sym) = (opt_string(o, "id"), opt_string(o, "symbol"));
            if live(&a) && rules::protects_position(&Value::Object(o.clone()), &positions) {
                done.push(format!("#{id} (not cancelled: it guards your open {sym} position; close the position with trade_close instead)"));
                cancels.push(json!({ "id": id, "result": "kept" }));
                continue;
            }
            match client.cancel(io, &id, &sym) {
                Ok(()) => {
                    done.push(format!("#{id}"));
                    cancels.push(json!({ "id": id, "result": "cancelled" }));
                }
                Err(e) => {
                    let crash = matches!(e, Stop::Crash(_));
                    let why = caught(e)?;
                    if crash {
                        self.comparable = false;
                    }
                    done.push(format!("#{id} (not cancelled: {why})"));
                    cancels.push(if crash {
                        json!({ "id": id, "result": "failed", "crash": true })
                    } else {
                        json!({ "id": id, "result": "failed", "text": why })
                    });
                }
            }
        }
        self.notes.insert("cancels".into(), Value::Array(cancels));
        Ok(Res::out(format!("{}: cancelled {}.", label(&a), done.join(", "))))
    }

    /// `trade_stop_all`: no new orders anywhere, and every open order cancelled except those guarding a position.
    fn stop_all(&mut self) -> Result<Res, Stop> {
        // what was done, and what wasn't cancelled (said first)
        let (mut parts, mut warn): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        let mut stops = Vec::new();
        for a in self.accounts()? {
            let name = opt_string(&a, "name");
            let mut orders_note = Vec::new();
            let leg = (|| -> Result<(), Stop> {
                let (client, io) = self.b.open(&a)?;
                let acct = client.account(io)?;
                let positions = acct.get("positions").cloned().unwrap_or(Value::Null);
                let orders = opt_array(&acct, "orders").cloned().unwrap_or_default();
                for (i, x) in orders.iter().enumerate() {
                    let x = get_object(x, i)?;
                    let (id, sym) = (opt_string(x, "id"), opt_string(x, "symbol"));
                    // an open position's stop loss and target stay: stopping never strips a position of protection
                    if rules::protects_position(&Value::Object(x.clone()), &positions) {
                        parts.push(format!("{name} #{id} kept (it guards the open {sym} position)"));
                        orders_note.push(json!({ "id": id, "result": "kept" }));
                        continue;
                    }
                    match client.cancel(io, &id, &sym) {
                        Ok(()) => {
                            parts.push(format!("{name} #{id} cancelled"));
                            orders_note.push(json!({ "id": id, "result": "cancelled" }));
                        }
                        Err(e) => {
                            let crash = matches!(e, Stop::Crash(_));
                            let why = caught(e)?;
                            warn.push(format!(
                                "{name}: order #{id} was NOT cancelled ({why}) Cancel it at your broker."
                            ));
                            orders_note.push(json!({ "id": id, "result": "failed", "crash": crash }));
                        }
                    }
                }
                Ok(())
            })();
            let mut note = json!({ "account": opt_string(&a, "id"), "orders": orders_note });
            if let Err(e) = leg {
                let crash = matches!(e, Stop::Crash(_));
                let why = caught(e)?;
                warn.push(format!("{name}: open orders couldn't be cancelled ({why}) Check them at your broker."));
                note["unreachable"] = json!(true);
                note["crash"] = json!(crash);
            }
            if note["orders"].as_array().is_some_and(|o| o.iter().any(|x| x["crash"] == json!(true)))
                || note["crash"] == json!(true)
            {
                self.comparable = false;
            }
            stops.push(note);
        }
        self.notes.insert("stops".into(), Value::Array(stops));
        Ok(Res::out(format!(
            "Trading is STOPPED on every account. {}{}Open positions were left as they are, with their stop losses and targets (close them with trade_close if the user wants). Only the user can turn trading back on, in Me → Trading.",
            if warn.is_empty() { String::new() } else { format!("{} ", warn.join(" ")) },
            if parts.is_empty() { String::new() } else { format!("{}. ", parts.join("; ")) }
        )))
    }

    /// `trade_plan`: what a plan the user confirms may cover (never more than the account's own limits).
    fn plan(&mut self) -> Result<Res, Stop> {
        if self.f.ticket.is_some() {
            self.take_ticket("plan")?;
            // the confirmation quotes a java.util.Date, which isn't reproduced: only whether the approval was still
            // good is compared (an error note, or none)
            self.comparable = false;
            return Ok(Res::out(String::new()));
        }
        let args = &self.f.args;
        let a = self.pick(&opt_string(args, "account"))?;
        let l = KtLimits::of(&a);
        let list = |k: &str| -> Vec<String> {
            opt_array(args, k).map(|x| x.iter().map(array_opt_string).collect()).unwrap_or_default()
        };
        let summary = jvm::kt_take(&opt_string(args, "summary"), 1200);
        if jvm::kt_is_blank(&summary) {
            return Ok(Res::out("Error: describe the plan (strategy, entries and exits, risk per trade) in summary."));
        }
        let hours = {
            let h = jvm::opt_double_or(args, "hours", 24.0);
            (if h.is_finite() { h } else { 24.0 }).clamp(1.0, 24.0 * 7.0)
        };
        if l.max_orders_per_day < 1 {
            // coerceIn(1, max) with max < 1: Kotlin throws IllegalArgumentException
            return Err(Stop::Crash(format!(
                "Cannot coerce value to an empty range: maximum {} is less than minimum 1.",
                l.max_orders_per_day
            )));
        }
        let max_orders = jvm::opt_int_or(args, "max_orders", 1).clamp(1, l.max_orders_per_day);
        let capped = |k: &str, cap: f64| -> f64 {
            let x = jvm::opt_double_or(args, k, cap);
            java_min(if x.is_finite() && x > 0.0 { x } else { cap }, cap)
        };
        let max_order_usd = crate::bybit::finite(capped("max_order_usd", l.max_order_usd))?;
        let max_contracts = crate::bybit::finite(capped("max_contracts", l.max_contracts))?;
        let syms: Vec<String> = list("symbols").iter().map(|s| s.to_uppercase()).collect();
        let sides = list("sides");
        #[allow(clippy::cast_possible_truncation)]
        let expires = self.f.clock.now + (hours * 3_600_000.0) as i64;
        let p = json!({
            "accountId": opt_string(&a, "id"), "summary": summary, "symbols": syms.iter().take(10).collect::<Vec<_>>(),
            "sides": sides.iter().filter(|s| *s == "buy" || *s == "sell").collect::<Vec<_>>(), "maxOrders": max_orders,
            "maxOrderUsd": max_order_usd, "maxContracts": max_contracts, "expiresAt": expires, "used": 0, "confirmed": false,
        });
        #[allow(clippy::cast_possible_truncation)]
        let (contracts_i, hours_i) = (max_contracts as i32, hours as i32);
        let usd = rules::money(max_order_usd);
        let text = format!(
            "Covers up to {max_orders} LIVE order(s), each up to {usd} (spot) or {contracts_i} contract(s) (futures).\n\n{}\n{summary}\n\nUp to {max_orders} order(s){}{}, each at most {usd} (spot) or {contracts_i} contract(s) (futures), for {hours_i} hours. Every account limit still applies. Losses are possible; nothing is guaranteed.",
            label(&a),
            if syms.is_empty() { String::new() } else { format!(" in {}", syms.join(", ")) },
            if sides.is_empty() { String::new() } else { format!(" ({} only)", sides.join("/")) },
        );
        self.notes.insert("plan".into(), p.clone());
        if !live(&a) {
            if self.f.prepare {
                return Ok(Res::out("ok"));
            }
            return Ok(Res::out(format!("PAPER plan saved (no OK needed for paper):\n{text}")));
        }
        self.issue_ticket("plan", &a, &p);
        Ok(Res::need(text, "Confirm This Trading Plan?", "Confirm Plan"))
    }
}

/// `JSONArray.optString(i)` (Android): as `optString` on an object.
fn array_opt_string(v: &Value) -> String {
    jvm::java_string(v)
}

/// Kotlin's `minOf(a, b)` on doubles (`Math.min`): NaN if either is NaN.
fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// The verdict as the phone records it.
fn verdict_note(v: &Result<rules::Checked, Vec<rules::Reason>>) -> Value {
    match v {
        Err(reasons) => json!({ "ok": false, "codes": reasons.iter().map(|r| r.code).collect::<Vec<_>>(),
            "texts": reasons.iter().map(|r| r.text.clone()).collect::<Vec<_>>() }),
        Ok(c) => {
            json!({ "ok": true, "order": c.order, "needsApproval": c.needs_approval, "coveredByPlan": c.covered_by_plan,
            "coveredByLimits": c.covered_by_limits, "estUsd": finite_or_null(c.est_usd),
            "worstCaseUsd": c.worst_case_usd.map_or(Value::Null, finite_or_null), "summary": c.summary })
        }
    }
}

/// `TradeRules.limitsFor` in Kotlin (the plan tool reads these three through it, not through the core's rule).
#[allow(clippy::struct_field_names)] // named as TradeRules.Limits names them
struct KtLimits {
    max_order_usd: f64,
    max_contracts: f64,
    max_orders_per_day: i32,
}

impl KtLimits {
    fn of(account: &Obj) -> KtLimits {
        let (usd, contracts, per_day) = if live(account) { (50.0, 1.0, 2) } else { (1000.0, 2.0, 20) };
        let Some(l) = opt_object(account, "limits") else {
            return KtLimits { max_order_usd: usd, max_contracts: contracts, max_orders_per_day: per_day };
        };
        let set = |k: &str| l.contains_key(k) && !jvm::is_null(l, k);
        KtLimits {
            max_order_usd: if set("maxOrderUsd") { jvm::opt_double_or(l, "maxOrderUsd", usd) } else { usd },
            max_contracts: if set("maxContracts") {
                jvm::opt_double_or(l, "maxContracts", contracts)
            } else {
                contracts
            },
            max_orders_per_day: if set("maxOrdersPerDay") {
                jvm::opt_int_or(l, "maxOrdersPerDay", per_day)
            } else {
                per_day
            },
        }
    }
}
