//! # Shadow mode: Rust decides beside Kotlin, every difference counted
//!
//! For each trading tool run that can move money (`trade_order`, `trade_close`, `trade_cancel`, `trade_plan`,
//! `trade_stop_all`), the phone hands [`compare`] one record: the tool call, `trading.json` before it, the clock it
//! used, the requests it made with their replies (per account), and what it decided. Rust runs the same tool through
//! [`engine::run`] on that tape and compares, step by step:
//!
//! | Field | What it is |
//! |---|---|
//! | `reads` | the requests themselves: the same reads, then the same orders with the same bodies, nothing more or less |
//! | `st`, `verdict` | the state the risk check saw, and its verdict (refused with which reasons; or the normalised order, its size and worst case, and whether it needs the user's tap) |
//! | `ticketIssued` | what the user was asked to approve |
//! | `counted` | whether the order counted against today's limits and the plan (an unsure order does: fail closed) |
//! | `cancels`, `stops` | which open orders were cancelled, kept (they guard a position) or failed |
//! | `plan` | what a plan covers |
//! | `error` | whether the run ended in an error |
//! | `res.*` | the words the model was told and the approval sheet |
//!
//! Nothing here can change what Kotlin does: Kotlin has already finished when the record arrives. The answer is a
//! [`Report`]; the counters ([`stats`]) are what Health shows.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::engine::{self, Brokers, Client, Clock, DECIDING, Ended, Facts, TicketFacts};
use crate::jvm::{Obj, opt_string};
use crate::tape::{Exchange, Tape, check_clean, check_complete, same_json};
use crate::wire::{Reads, Stop};

/// The record format this version reads.
pub const VERSION: u32 = 1;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RecordIn {
    v: u32,
    tool: String,
    args: Obj,
    prepare: bool,
    ticket: Option<TicketIn>,
    pre: Obj,
    clock: ClockIn,
    tag: String,
    legs: Vec<LegIn>,
    kotlin: KotlinIn,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TicketIn {
    found: bool,
    kind: String,
    account_id: String,
    payload: Obj,
    expires: i64,
    now: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ClockIn {
    day: String,
    minute_of_day: i64,
    iso_day: i64,
    now: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LegIn {
    account: String,
    keys: bool,
    /// `keys` is false because saved keys couldn't be unlocked just now (kept, tried again), not because there are none.
    locked: bool,
    cache: Obj,
    exchanges: Vec<Exchange>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct KotlinIn {
    res: ResIn,
    notes: Map<String, Value>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ResIn {
    out: Option<String>,
    need: Option<String>,
    ticket: bool,
    title: String,
    button: String,
}

/// One difference between Kotlin's run and Rust's.
#[derive(Clone, Debug, PartialEq)]
pub struct Mismatch {
    /// Which step (see the module docs).
    pub field: String,
    /// What Kotlin did (scrubbed, shortened).
    pub kotlin: Value,
    /// What Rust would have done.
    pub rust: Value,
}

/// The answer for one record.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The tool.
    pub tool: String,
    /// Compared (false: the record was refused or isn't a deciding tool).
    pub compared: bool,
    /// Why the record was refused (unreadable, a newer format, or it holds something that could be a credential).
    pub rejected: Option<String>,
    /// Every difference; empty when Rust decided exactly as Kotlin did.
    pub mismatches: Vec<Mismatch>,
    /// How many order actions Rust matched (would have sent, identical to Kotlin's).
    pub orders: usize,
    /// The run was refused before any exchange was asked because the saved keys couldn't be unlocked just then
    /// (`"refusal": "keys_locked"`). Compared like any run, but counted on its own: nothing was decided, so it is
    /// neither agreement nor a difference.
    pub keys_locked: bool,
}

impl Report {
    /// The report as JSON for the phone (`{tool, compared, matched, rejected?, refusal?, mismatches, orders}`).
    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "tool": self.tool, "compared": self.compared, "matched": self.compared && self.mismatches.is_empty(),
            "orders": self.orders,
            "mismatches": self.mismatches.iter().map(|m| json!({ "field": m.field, "kotlin": m.kotlin, "rust": m.rust })).collect::<Vec<_>>(),
        });
        if let Some(r) = &self.rejected {
            v["rejected"] = json!(r);
        }
        if self.keys_locked {
            v["refusal"] = json!("keys_locked");
        }
        v
    }

    fn rejected(tool: &str, why: impl Into<String>) -> Report {
        Report { tool: tool.into(), rejected: Some(why.into()), ..Report::default() }
    }
}

/// The counters since the process started (the phone keeps the running totals).
#[derive(Debug, Default)]
struct Counters {
    records: AtomicU64,
    compared: AtomicU64,
    matched: AtomicU64,
    mismatched: AtomicU64,
    rejected: AtomicU64,
    keys_locked: AtomicU64,
}

static COUNTERS: Counters = Counters {
    records: AtomicU64::new(0),
    compared: AtomicU64::new(0),
    matched: AtomicU64::new(0),
    mismatched: AtomicU64::new(0),
    rejected: AtomicU64::new(0),
    keys_locked: AtomicU64::new(0),
};

/// `{records, compared, matched, mismatched, rejected, keysLocked}` since this process started.
pub fn stats() -> Value {
    let g = |c: &AtomicU64| c.load(Ordering::Relaxed);
    json!({ "records": g(&COUNTERS.records), "compared": g(&COUNTERS.compared), "matched": g(&COUNTERS.matched),
        "mismatched": g(&COUNTERS.mismatched), "rejected": g(&COUNTERS.rejected), "keysLocked": g(&COUNTERS.keys_locked) })
}

/// The brokers of a recorded run: each account's connection starts from the phone's cache and reads its tape.
struct TapeBrokers {
    pending: Vec<LegIn>,
    open: Vec<(String, bool, Client, Tape)>,
    /// Accounts whose saved keys couldn't be unlocked.
    locked: Vec<String>,
}

impl Brokers for TapeBrokers {
    fn open<'a>(&'a mut self, account: &Obj) -> Result<(&'a mut Client, &'a mut dyn Reads), Stop> {
        let id = opt_string(account, "id");
        let i = if let Some(i) = self.open.iter().position(|(a, ..)| *a == id) {
            i
        } else {
            let Some(p) = self.pending.iter().position(|l| l.account == id) else {
                return Err(Stop::Diverged(format!("Rust used account {id}; Kotlin never did")));
            };
            let leg = self.pending.remove(p);
            if !leg.keys && leg.locked {
                self.locked.push(id.clone());
            }
            let client = Client::for_account(account, &leg.cache);
            self.open.push((id.clone(), leg.keys, client, Tape::new(leg.exchanges)));
            self.open.len() - 1
        };
        let (_, keys, client, tape) = &mut self.open[i];
        if !*keys {
            // Trading.kt's missingKeys: either way nothing is sent (money fails closed)
            let name = opt_string(account, "name");
            return Err(Stop::trade(if self.locked.contains(&id) {
                format!(
                    "Atlas couldn't unlock the keys for {name} just now (they're kept), so nothing was sent. Try again in a moment."
                )
            } else {
                format!("The keys for {name} are missing; connect it again in Me → Trading.")
            }));
        }
        Ok((client, tape))
    }
}

fn scrubbed(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(atlas_core::scrub::scrub(s).into_owned()),
        Value::Array(a) => Value::Array(a.iter().map(scrubbed).collect()),
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), scrubbed(v))).collect()),
        other => other.clone(),
    }
}

/// Compares one recorded run (JSON from the phone's `RustTrade.kt`) with Rust's own. See the module docs.
pub fn compare(record_json: &str) -> Report {
    COUNTERS.records.fetch_add(1, Ordering::Relaxed);
    let report = compare_inner(record_json);
    let c = &COUNTERS;
    if report.rejected.is_some() {
        c.rejected.fetch_add(1, Ordering::Relaxed);
    } else if report.compared {
        c.compared.fetch_add(1, Ordering::Relaxed);
        let kind = if !report.mismatches.is_empty() {
            &c.mismatched
        } else if report.keys_locked {
            &c.keys_locked
        } else {
            &c.matched
        };
        kind.fetch_add(1, Ordering::Relaxed);
    }
    report
}

/// Rust's own run for a record, without comparing (tests and diagnostics). `Err`: the record is refused, and why.
pub fn replay(record_json: &str) -> Result<engine::Decision, String> {
    let rec = read_record(record_json).map_err(|r| r.rejected.unwrap_or_else(|| "not a deciding tool".into()))?;
    let (facts, mut brokers, _) = setup(rec);
    Ok(engine::run(&facts, &mut brokers))
}

/// The record, checked: readable, this format, a deciding tool, and free of anything that could be a credential.
fn read_record(record_json: &str) -> Result<RecordIn, Report> {
    let Ok(rec) = serde_json::from_str::<RecordIn>(record_json) else {
        return Err(Report::rejected("", "the record isn't readable JSON of the expected shape"));
    };
    if rec.v != VERSION {
        return Err(Report::rejected(&rec.tool, format!("record format {} (this core reads {VERSION})", rec.v)));
    }
    if !DECIDING.contains(&rec.tool.as_str()) {
        return Err(Report { tool: rec.tool, ..Report::default() });
    }
    for leg in &rec.legs {
        for x in &leg.exchanges {
            if let Err(why) = check_clean(x).and_then(|()| check_complete(x)) {
                return Err(Report::rejected(&rec.tool, why));
            }
        }
    }
    Ok(rec)
}

fn setup(rec: RecordIn) -> (Facts, TapeBrokers, KotlinIn) {
    let facts = Facts {
        tool: rec.tool.clone(),
        args: rec.args,
        prepare: rec.prepare,
        ticket: rec.ticket.map(|t| TicketFacts {
            found: t.found,
            kind: t.kind,
            account_id: t.account_id,
            payload: t.payload,
            expires: t.expires,
            now: t.now,
        }),
        pre: rec.pre,
        clock: Clock {
            day: rec.clock.day,
            minute_of_day: rec.clock.minute_of_day,
            iso_day: rec.clock.iso_day,
            now: rec.clock.now,
        },
        tag: rec.tag,
    };
    (facts, TapeBrokers { pending: rec.legs, open: Vec::new(), locked: Vec::new() }, rec.kotlin)
}

fn compare_inner(record_json: &str) -> Report {
    let rec = match read_record(record_json) {
        Ok(r) => r,
        Err(report) => return report,
    };
    let (facts, mut brokers, kotlin) = setup(rec);
    let d = engine::run(&facts, &mut brokers);
    let mut out = Report { tool: facts.tool.clone(), compared: true, ..Report::default() };
    out.keys_locked = !brokers.locked.is_empty() && !brokers.open.iter().any(|(_, keys, ..)| *keys);
    out.orders = brokers.open.iter().map(|(.., t)| t.orders.len()).sum();
    let mut miss = |field: &str, kotlin: Value, rust: Value| {
        out.mismatches.push(Mismatch { field: field.into(), kotlin: scrubbed(&kotlin), rust: scrubbed(&rust) });
    };
    match &d.ended {
        Ended::Diverged(why) => {
            // past a divergence the two runs saw different things: nothing after it is worth comparing
            miss("reads", json!("(see rust)"), json!(why));
            return out;
        }
        Ended::NotSent(m) => {
            miss("reads", json!("(recorded)"), json!(format!("the tape didn't answer {}", m.op.name())));
            return out;
        }
        Ended::Normally => {}
    }
    let mut leftover: Vec<String> = brokers.open.iter().flat_map(|(.., t)| t.leftover()).collect();
    leftover.extend(brokers.pending.iter().map(|l| format!("account {} (never used by Rust)", l.account)));
    if !leftover.is_empty() {
        miss("reads", json!(leftover), json!("(no more requests)"));
    }
    let k = &kotlin;
    for key in ["st", "verdict", "ticketIssued", "counted", "cancels", "stops", "plan", "error"] {
        let (kv, rv) = (k.notes.get(key).unwrap_or(&Value::Null), d.notes.get(key).unwrap_or(&Value::Null));
        if !same_json(kv, rv) {
            miss(key, kv.clone(), rv.clone());
        }
    }
    let kotlin_crashed = k.notes.get("error").is_some_and(|e| e["crash"] == json!(true));
    if d.res_comparable && !kotlin_crashed {
        let r = &d.res;
        if k.res.out != r.out {
            miss("res.out", json!(k.res.out), json!(r.out));
        }
        if k.res.need != r.need {
            miss("res.need", json!(k.res.need), json!(r.need));
        }
        if (k.res.ticket, &k.res.title, &k.res.button) != (r.ticket, &r.title, &r.button) {
            miss("res.sheet", json!([k.res.ticket, k.res.title, k.res.button]), json!([r.ticket, r.title, r.button]));
        }
    }
    out
}
