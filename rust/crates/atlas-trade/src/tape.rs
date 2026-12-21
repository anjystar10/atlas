//! # The shadow's tape: Kotlin's run, replayed for Rust
//!
//! While `Trading.kt` runs a tool, the phone records every request it makes and the reply it got, in order
//! ([`Exchange`]). Rust then runs the same tool with this tape as its transport: each read Rust asks for must be the
//! next read Kotlin made (same endpoint, same query or body), and is answered with Kotlin's reply; each order Rust
//! would send must be the next order Kotlin sent (same action, same body), and is answered with what the exchange
//! said to Kotlin. The first request that doesn't match ends Rust's run as [`Stop::Diverged`], with both sides in
//! the message: that is the shadow's most important finding ("Rust would send this order; Kotlin sent that one").
//!
//! What the tape never holds: a request header (Bybit's key and signature, ProjectX's bearer token) and the
//! ProjectX sign-in as it was (its request carries the API key, its reply the session token). The phone records a
//! sign-in only as `success`, whether a token came back (`"[token]"` or `""`) and the refusal's words; [`check_clean`]
//! refuses a tape that holds more.

use std::collections::VecDeque;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::jvm::{self, opt_string};
use crate::wire::{Method, Mutation, Read, ReadOp, Reads, Reply, Stop};

/// One request the phone made and what came back.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Exchange {
    /// What it was, in the shared vocabulary (`"bybit.tickers"`, `"px.place"`, `"px.login"`).
    pub op: String,
    /// The URL path Kotlin called (reads are checked against Rust's own path for the op).
    pub path: String,
    /// Bybit GET: the query string as sent (`None`: not recorded; only test vectors leave it out).
    pub query: Option<String>,
    /// POST: the JSON body as sent (`None`: not recorded; only test vectors leave it out).
    pub body: Option<String>,
    /// The HTTP status.
    pub code: Option<u16>,
    /// The reply body (for a ProjectX sign-in: only `{success, token: "[token]" or "", errorMessage}`).
    pub reply: Option<String>,
    /// No answer: Java's exception class ("SocketTimeoutException").
    pub io: Option<String>,
    /// The host it went to.
    pub host: String,
    /// A ProjectX sign-in whose reply wasn't JSON (its body is never recorded).
    pub unreadable: bool,
    /// Anything else. A tape with a field that could hold a credential is refused.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Exchange {
    fn reply(&self) -> Reply {
        match &self.io {
            Some(class) => Reply::Io { host: self.host.clone(), class: class.clone() },
            None => Reply::Http { code: self.code.unwrap_or(0), body: self.reply.clone().unwrap_or_default() },
        }
    }

    fn body_json(&self) -> Value {
        self.body.as_deref().and_then(|b| serde_json::from_str(b).ok()).unwrap_or(Value::Null)
    }
}

/// Field names a recorded exchange must never carry (a header, a key, a token).
const FORBIDDEN: [&str; 9] =
    ["headers", "header", "authorization", "apikey", "apiKey", "token", "secret", "x-bapi-api-key", "x-bapi-sign"];

/// Whether a recorded exchange is free of credentials (see the module docs). `Err` says what is wrong, without the
/// value.
pub fn check_clean(x: &Exchange) -> Result<(), String> {
    if let Some(k) = x.rest.keys().find(|k| FORBIDDEN.iter().any(|f| f.eq_ignore_ascii_case(k))) {
        return Err(format!("{} carries a field named {k}", x.op));
    }
    if x.op == "px.login" {
        if x.body.is_some() || x.query.is_some() {
            return Err("a ProjectX sign-in was recorded with its request".into());
        }
        if let Some(r) = &x.reply {
            let j = jvm::parse_object(r).ok_or("a ProjectX sign-in reply was recorded unsanitised")?;
            if j.keys().any(|k| !matches!(k.as_str(), "success" | "token" | "errorMessage")) {
                return Err("a ProjectX sign-in reply carries more than success, token and errorMessage".into());
            }
            match j.get("token") {
                None | Some(Value::Null) => {}
                Some(Value::String(t)) if t.is_empty() || t == "[token]" => {}
                Some(_) => return Err("a ProjectX sign-in reply carries a token".into()),
            }
        }
    }
    Ok(())
}

/// Whether a recorded exchange says what was sent: a Bybit read its query, every other request its body (the
/// sign-in excepted). A record without them could hide a different order body, so the shadow refuses it.
pub fn check_complete(x: &Exchange) -> Result<(), String> {
    if x.op == "px.login" {
        return Ok(());
    }
    let complete = match ReadOp::from_name(&x.op) {
        Some(op) if op.method() == Method::Get => x.query.is_some(),
        Some(_) => x.body.is_some(),
        None => crate::wire::MutOp::from_name(&x.op).is_some() && x.body.is_some(),
    };
    if complete { Ok(()) } else { Err(format!("{} was recorded without what was sent", x.op)) }
}

/// One account's recorded requests, consumed in order. See the module docs.
#[derive(Clone, Debug, Default)]
pub struct Tape {
    items: VecDeque<Exchange>,
    /// The orders matched so far (what Rust would have sent, identical to what Kotlin sent).
    pub orders: Vec<Mutation>,
}

/// Which body fields of a read depend on the moment it was made (Kotlin's clock, a few ms from Rust's), so aren't
/// compared.
fn time_fields(op: ReadOp) -> &'static [&'static str] {
    match op {
        ReadOp::PxBars => &["startTime", "endTime"],
        ReadOp::PxTrades => &["startTimestamp"],
        _ => &[],
    }
}

/// JSON equality as the phone means it: numbers by value (Kotlin writes 21000.0 as `21000`), objects by keys.
pub fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_i64(), y.as_i64()) {
            (Some(i), Some(j)) => i == j,
            _ => x.as_f64() == y.as_f64(),
        },
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same_json(v, w)))
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_json(v, w)),
        _ => a == b,
    }
}

fn without(v: &Value, keys: &[&str]) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter().filter(|(k, _)| !keys.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect(),
        ),
        other => other.clone(),
    }
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    let s = atlas_core::scrub::scrub(&s).into_owned();
    if s.len() > 400 { format!("{}…", jvm::kt_take(&s, 400)) } else { s }
}

impl Tape {
    /// A tape of Kotlin's exchanges for one account, in the order they happened.
    pub fn new(items: Vec<Exchange>) -> Tape {
        Tape { items: items.into(), orders: Vec::new() }
    }

    /// What Kotlin did that Rust never asked for.
    pub fn leftover(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|x| if x.body.is_some() { format!("{} {}", x.op, short(&x.body_json())) } else { x.op.clone() })
            .collect()
    }

    /// The ProjectX sign-ins Kotlin made before its next request, judged as `ProjectX.login` judges them.
    fn sign_in(&mut self) -> Result<(), Stop> {
        while self.items.front().is_some_and(|x| x.op == "px.login") {
            let Some(x) = self.items.pop_front() else { break };
            if let Some(class) = &x.io {
                return Err(Stop::unsure(format!("Couldn't reach {} ({class}).", x.host)));
            }
            let j = if x.unreadable { None } else { x.reply.as_deref().and_then(jvm::parse_object) };
            let Some(j) = j else {
                return Err(Stop::unsure(format!(
                    "The prop firm sent back something unreadable (HTTP {}).",
                    x.code.unwrap_or(0)
                )));
            };
            if !jvm::opt_bool(&j, "success") || opt_string(&j, "token").is_empty() {
                let m = opt_string(&j, "errorMessage");
                return Err(Stop::trade(format!(
                    "The prop firm turned down the sign-in: {}.",
                    if m.is_empty() { "check the username (not the email) and the API key" } else { &m }
                )));
            }
        }
        Ok(())
    }

    fn next(&mut self, wanted: &str) -> Result<Exchange, Stop> {
        self.items
            .pop_front()
            .ok_or_else(|| Stop::Diverged(format!("Rust asked for {wanted}; Kotlin made no more requests")))
    }
}

impl Reads for Tape {
    fn read(&mut self, r: &Read) -> Result<Reply, Stop> {
        if !r.op.is_bybit() {
            self.sign_in()?;
        }
        let x = self.next(r.op.name())?;
        if x.op != r.op.name() {
            return Err(Stop::Diverged(format!("Rust read {}; Kotlin's next request was {}", r.op.name(), x.op)));
        }
        if !x.path.is_empty() && x.path != r.op.path() {
            return Err(Stop::Diverged(format!("{}: Rust's path {}, Kotlin's {}", r.op.name(), r.op.path(), x.path)));
        }
        match r.op.method() {
            Method::Get => {
                if let Some(q) = &x.query
                    && *q != r.query
                {
                    return Err(Stop::Diverged(format!("{}: Rust's query {:?}, Kotlin's {q:?}", r.op.name(), r.query)));
                }
            }
            Method::Post if x.body.is_some() => {
                let skip = time_fields(r.op);
                let (mine, theirs) = (without(&r.body, skip), without(&x.body_json(), skip));
                if !same_json(&mine, &theirs) {
                    return Err(Stop::Diverged(format!(
                        "{}: Rust's body {}, Kotlin's {}",
                        r.op.name(),
                        short(&mine),
                        short(&theirs)
                    )));
                }
            }
            Method::Post => {}
        }
        Ok(x.reply())
    }

    fn recorded_reply(&mut self, m: &Mutation) -> Option<Result<Reply, Stop>> {
        let name = m.op.name();
        if name.starts_with("px.")
            && let Err(e) = self.sign_in()
        {
            return Some(Err(e));
        }
        let Some(x) = self.items.pop_front() else {
            return Some(Err(Stop::Diverged(format!(
                "Rust would send {name} {}; Kotlin sent nothing",
                short(&m.body)
            ))));
        };
        if x.op != name || (x.body.is_some() && !same_json(&m.body, &x.body_json())) {
            return Some(Err(Stop::Diverged(format!(
                "Rust would send {name} {}; Kotlin's next request was {} {}",
                short(&m.body),
                x.op,
                short(&x.body_json())
            ))));
        }
        self.orders.push(m.clone());
        Some(Ok(x.reply()))
    }
}
