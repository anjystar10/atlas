//! # Reads over the network (for the PC and the wave after the shadow)
//!
//! The phone's shadow never uses this: it replays Kotlin's replies ([`crate::tape`]). This is the same [`Reads`]
//! over the real network, through the process's one HTTP client (`atlas_core::http`), so the clients can run on
//! their own: Bybit's signed reads (HMAC over timestamp, key, receive window and query, with the clock correction
//! after a 10002), and ProjectX's sign-in (a session token for 23 hours, dropped after a 401).
//!
//! Like every transport here it can only be handed a [`Read`]: the URL is the account's origin plus
//! [`crate::wire::ReadOp::path`], and an origin can't carry a path of its own ([`Origin`]), so no request this
//! module makes can reach an order endpoint. [`Reads::recorded_reply`] keeps its default: `None`, "not sent".
//!
//! Secrets: the keys are a [`Keys`]; the signature and the sign-in body are built from it at the moment of the
//! request; the session token is a [`Secret`]. No header and no body is ever logged.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::jvm::{self, opt_string};
use crate::keys::Keys;
use crate::wire::{Method, Read, Reads, Reply, Stop};
use atlas_core::Secret;
use atlas_core::http::{self, reqwest};

/// How long a read may go without a byte before it counts as no answer (`Trading.kt`: 15 s connect and read).
const IDLE: Duration = Duration::from_secs(15);
/// The most of a reply that is read (an exchange's answers are a few KB).
const MAX_REPLY: usize = 4 * 1024 * 1024;
/// How long a ProjectX session is used before signing in again (`Trading.kt`: 23 hours).
const SESSION: Duration = Duration::from_secs(23 * 3600);
/// The ProjectX sign-in. Not an order: it opens a session.
const SIGN_IN: &str = "/api/Auth/loginKey";

/// An exchange's address: scheme, host and port, and nothing else (no path, query, user or fragment), so appending
/// a read's path always lands on that read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin(String);

impl Origin {
    /// `https://host[:port]`, as `Trading.kt` requires for a prop firm's address
    /// (`^https://[a-z0-9.-]+(:\d+)?$`, any case).
    pub fn https(base: &str) -> Result<Origin, Stop> {
        let bad = || Stop::trade("The prop firm address must look like https://api.topstepx.com");
        let rest = base.get(..8).filter(|p| p.eq_ignore_ascii_case("https://")).map(|_| &base[8..]).ok_or_else(bad)?;
        let (host, port) = rest.split_once(':').unwrap_or((rest, ""));
        let host_ok = !host.is_empty() && host.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
        let port_ok = !rest.contains(':') || (!port.is_empty() && port.bytes().all(|c| c.is_ascii_digit()));
        if host_ok && port_ok { Ok(Origin(base.to_owned())) } else { Err(bad()) }
    }

    /// A stand-in exchange on this machine (tests only: plain HTTP, never across a network).
    #[cfg(test)]
    pub(crate) fn loopback(port: u16) -> Origin {
        Origin(format!("http://127.0.0.1:{port}"))
    }

    fn host(&self) -> &str {
        let rest = self.0.split_once("://").map_or(self.0.as_str(), |(_, r)| r);
        rest.split(':').next().unwrap_or(rest)
    }
}

/// Which exchange a [`Net`] talks to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exchange {
    /// Bybit V5.
    Bybit,
    /// A ProjectX Gateway.
    ProjectX,
}

/// Reads over the network for one account. See the module docs.
pub struct Net {
    /// Taken while a read is in flight on the runtime, and put back when it answers.
    inner: Option<Inner>,
}

struct Inner {
    origin: Origin,
    exchange: Exchange,
    keys: Option<Keys>,
    /// Bybit: the difference between its clock and ours, after a 10002.
    offset_ms: i64,
    /// ProjectX: the session token and when it was issued.
    session: Option<(Secret<String>, Instant)>,
}

impl std::fmt::Debug for Net {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("Net");
        if let Some(i) = &self.inner {
            d.field("origin", &i.origin).field("exchange", &i.exchange);
        }
        d.finish_non_exhaustive()
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

impl Net {
    /// Reads for an account at `origin` with its `keys` (Bybit's public market reads need none).
    pub fn new(origin: Origin, exchange: Exchange, keys: Option<Keys>) -> Net {
        Net { inner: Some(Inner { origin, exchange, keys, offset_ms: 0, session: None }) }
    }
}

impl Inner {
    /// The one place a URL is made: the account's origin, a path that is a `&'static str` (so it can only be one of
    /// the fixed paths in this crate, never text put together at run time), and the read's query.
    fn url(&self, path: &'static str, query: &str) -> String {
        if query.is_empty() { format!("{}{path}", self.origin.0) } else { format!("{}{path}?{query}", self.origin.0) }
    }

    /// A request bound to [`Inner::url`] under atlas-core's network policy (HTTPS anywhere, plain HTTP only to
    /// 127.0.0.1). Every request this module makes is built here and sent with `send_idle`.
    fn request(&self, method: Method, path: &'static str, query: &str) -> Result<reqwest::RequestBuilder, Stop> {
        let url = self.url(path, query);
        let built = match method {
            Method::Get => http::get(&url),
            Method::Post => http::post(&url),
        };
        built.map_err(|f| Stop::trade(f.words()))
    }

    fn io(&self, why: &atlas_core::Failure) -> Reply {
        Reply::Io { host: self.origin.host().to_owned(), class: format!("{:?}", why.kind) }
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> Reply {
        let service = if self.exchange == Exchange::Bybit { "Bybit" } else { "the prop firm" };
        let resp = match http::send_idle(req, IDLE, service).await {
            Ok(r) => r,
            Err(f) => return self.io(&f),
        };
        let code = resp.status().as_u16();
        match http::read_text_idle(resp, IDLE, MAX_REPLY, service).await {
            Ok(body) => Reply::Http { code, body },
            Err(f) => self.io(&f),
        }
    }

    /// ProjectX: a session token, signing in when there is none or it is older than 23 hours.
    async fn token(&mut self) -> Result<Secret<String>, Stop> {
        if let Some((t, at)) = &self.session
            && at.elapsed() < SESSION
        {
            return Ok(t.clone());
        }
        let body =
            self.keys.as_ref().and_then(Keys::sign_in_body).ok_or_else(|| Stop::trade("The keys are needed."))?;
        let req = self
            .request(Method::Post, SIGN_IN, "")?
            .header("Content-Type", "application/json")
            .header("accept", "text/plain")
            .body(body.expose_secret().clone());
        let (code, text) = match self.send(req).await {
            Reply::Io { host, class } => return Err(Stop::unsure(format!("Couldn't reach {host} ({class})."))),
            Reply::Http { code, body } => (code, body),
        };
        let j = jvm::parse_object(&text)
            .ok_or_else(|| Stop::unsure(format!("The prop firm sent back something unreadable (HTTP {code}).")))?;
        let token = opt_string(&j, "token");
        if !jvm::opt_bool(&j, "success") || token.is_empty() {
            let m = opt_string(&j, "errorMessage");
            return Err(Stop::trade(format!(
                "The prop firm turned down the sign-in: {}.",
                if m.is_empty() { "check the username (not the email) and the API key" } else { &m }
            )));
        }
        let token = Secret::new(token);
        self.session = Some((token.clone(), Instant::now()));
        Ok(token)
    }

    async fn fetch(&mut self, r: &Read) -> Result<Reply, Stop> {
        match r.op.method() {
            Method::Get => {
                let mut req =
                    self.request(Method::Get, r.op.path(), &r.query)?.header("Content-Type", "application/json");
                if r.op.signed() {
                    let keys = self.keys.as_ref().ok_or_else(|| Stop::trade("The keys are needed."))?;
                    let ts = (now_ms() + self.offset_ms).to_string();
                    let payload =
                        atlas_rules::trade::bybit_payload(&ts, keys.id(), crate::bybit::RECV_WINDOW, &r.query);
                    req = req
                        .header("X-BAPI-API-KEY", keys.id())
                        .header("X-BAPI-TIMESTAMP", ts)
                        .header("X-BAPI-RECV-WINDOW", crate::bybit::RECV_WINDOW)
                        .header("X-BAPI-SIGN", keys.sign(&payload));
                }
                Ok(self.send(req).await)
            }
            Method::Post => {
                let token = self.token().await?;
                let req = self
                    .request(Method::Post, r.op.path(), "")?
                    .header("Content-Type", "application/json")
                    .header("accept", "text/plain")
                    .header("Authorization", format!("Bearer {}", token.expose_secret()))
                    .body(serde_json::to_vec(&r.body).unwrap_or_default());
                Ok(self.send(req).await)
            }
        }
    }
}

impl Reads for Net {
    /// Blocks the calling thread until the answer. Call it off the runtime (a background thread, or
    /// `rt::blocking`): the request runs on the process's one runtime.
    fn read(&mut self, r: &Read) -> Result<Reply, Stop> {
        let Some(mut inner) = self.inner.take() else {
            return Err(Stop::Crash("this exchange connection was lost".into()));
        };
        let r = r.clone();
        match atlas_core::rt::block_on(async move {
            let answer = inner.fetch(&r).await;
            Ok((inner, answer))
        }) {
            Ok((inner, answer)) => {
                self.inner = Some(inner);
                answer
            }
            Err(f) => Err(Stop::Crash(format!("runtime: {:?}", f.kind))),
        }
    }

    fn new_session(&mut self) {
        if let Some(i) = &mut self.inner {
            i.session = None;
        }
    }

    fn clock(&mut self, server_ms: Option<i64>) {
        if let Some(i) = &mut self.inner {
            i.offset_ms = server_ms.map_or(0, |s| s - now_ms());
        }
    }
}

#[cfg(test)]
mod tests {
    //! The clients and the engine against a stand-in exchange on this machine: every read works, and the stand-in
    //! never sees a request for an order endpoint, whatever the tool.

    use super::*;
    use crate::engine::{self, Brokers, Client, Clock, Ended, Facts};
    use crate::jvm::Obj;
    use crate::wire::{MutOp, Reads};
    use serde_json::{Value, json};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Every request the stand-in saw: (method, path).
    type Seen = Arc<Mutex<Vec<(String, String)>>>;

    fn answer(path: &str, auth: Option<&str>) -> (u16, String) {
        let ok = |r: Value| json!({ "retCode": 0, "retMsg": "OK", "result": r }).to_string();
        let px = |v: Value| {
            let mut v = v;
            v["success"] = json!(true);
            v["errorCode"] = json!(0);
            v.to_string()
        };
        if !path.starts_with("/v5/market/")
            && path.starts_with("/api/")
            && path != SIGN_IN
            && auth != Some("Bearer tok")
        {
            return (401, String::new());
        }
        match path {
            "/v5/market/instruments-info" => (
                200,
                ok(json!({ "list": [{ "symbol": "BTCUSDT",
                "lotSizeFilter": { "basePrecision": "0.000001", "minOrderQty": "0.000048", "minOrderAmt": "1" },
                "priceFilter": { "tickSize": "0.01" } }] })),
            ),
            "/v5/market/tickers" => (
                200,
                ok(json!({ "list": [{ "symbol": "BTCUSDT", "bid1Price": "66999.9",
                "ask1Price": "67000.1", "lastPrice": "67000" }] })),
            ),
            "/v5/account/wallet-balance" => (
                200,
                ok(json!({ "list": [{ "totalEquity": "634", "coin": [
                { "coin": "USDT", "walletBalance": "500", "locked": "0", "usdValue": "500" }] }] })),
            ),
            "/v5/order/realtime" => (
                200,
                ok(json!({ "list": [{ "orderId": "o1", "symbol": "BTCUSDT", "side": "Buy",
                "orderType": "Limit", "qty": "0.001", "price": "60000" }] })),
            ),
            SIGN_IN => (200, json!({ "token": "tok", "success": true, "errorCode": 0 }).to_string()),
            "/api/Account/search" => {
                (200, px(json!({ "accounts": [{ "id": 465, "name": "PRAC", "balance": 50000 }] })))
            }
            "/api/Contract/search" => (
                200,
                px(json!({ "contracts": [{ "id": "CON.F.US.ENQ.Z26", "name": "NQZ6",
                "tickSize": 0.25, "tickValue": 5, "activeContract": true }] })),
            ),
            "/api/History/retrieveBars" => (200, px(json!({ "bars": [{ "t": "2026-12-21T10:00:00Z", "c": 21000 }] }))),
            "/api/Position/searchOpen" => (200, px(json!({ "positions": [] }))),
            "/api/Order/searchOpen" => (
                200,
                px(json!({ "orders": [{ "id": 77, "contractId": "CON.F.US.ENQ.Z26",
                "side": 0, "type": 1, "size": 1, "limitPrice": 20900 }] })),
            ),
            // anything else: the stand-in answers like an exchange would, so a stray order would "succeed" and be seen
            _ => (
                200,
                json!({ "retCode": 0, "result": { "orderId": "LEAK" }, "success": true, "orderId": 1 }).to_string(),
            ),
        }
    }

    /// A stand-in exchange on 127.0.0.1: one request per connection, every request remembered.
    fn stand_in() -> (u16, Seen) {
        let seen: Seen = Arc::default();
        let log = seen.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let rt = atlas_core::rt::runtime().unwrap();
        rt.spawn(async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(listener.local_addr().unwrap().port()).unwrap();
            loop {
                let Ok((mut s, _)) = listener.accept().await else { break };
                let log = log.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let head_end = loop {
                        let Ok(n) = s.read(&mut chunk).await else { return };
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            break i + 4;
                        }
                    };
                    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                    let mut lines = head.lines();
                    let first: Vec<&str> = lines.next().unwrap_or_default().split(' ').collect();
                    let header = |name: &str| {
                        head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_owned()))
                    };
                    let len: usize = header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
                    while buf.len() < head_end + len {
                        let Ok(n) = s.read(&mut chunk).await else { return };
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                    }
                    let (method, target) = (first.first().copied().unwrap_or(""), first.get(1).copied().unwrap_or(""));
                    let path = target.split('?').next().unwrap_or("").to_owned();
                    log.lock().unwrap().push((method.to_owned(), path.clone()));
                    let (code, body) = answer(&path, header("authorization").as_deref());
                    let resp = format!(
                        "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes()).await;
                });
            }
        });
        (rx.recv().unwrap(), seen)
    }

    struct NetBrokers {
        port: u16,
        open: Vec<(String, Client, Net)>,
    }

    impl Brokers for NetBrokers {
        fn open<'a>(&'a mut self, account: &Obj) -> Result<(&'a mut Client, &'a mut dyn Reads), Stop> {
            let id = opt_string(account, "id");
            if !self.open.iter().any(|(a, ..)| *a == id) {
                let px = opt_string(account, "broker") == "projectx";
                let keys =
                    if px { Keys::new("jane".into(), b"pk1".to_vec()) } else { Keys::new("k1".into(), b"s1".to_vec()) };
                let ex = if px { Exchange::ProjectX } else { Exchange::Bybit };
                let net = Net::new(Origin::loopback(self.port), ex, Some(keys));
                self.open.push((id.clone(), Client::for_account(account, &Obj::new()), net));
            }
            let (_, c, n) = self.open.iter_mut().find(|(a, ..)| *a == id).unwrap();
            Ok((c, n))
        }
    }

    #[allow(clippy::needless_pass_by_value)]
    fn facts(tool: &str, args: Value, accounts: Value) -> Facts {
        Facts {
            tool: tool.into(),
            args: args.as_object().cloned().unwrap(),
            pre: json!({ "accounts": accounts }).as_object().cloned().unwrap(),
            clock: Clock { day: "2026-12-21".into(), minute_of_day: 600, iso_day: 1, now: 1_766_311_200_000 },
            tag: "atlas-t1-1234".into(),
            ..Facts::default()
        }
    }

    const ORDER_PATHS: [&str; 2] = ["/v5/order/", "/api/Order/"];

    #[test]
    fn a_stand_in_exchange_never_sees_an_order_whatever_the_tool() {
        let (port, seen) = stand_in();
        let bybit = json!([{ "id": "b", "name": "Demo", "broker": "bybit", "mode": "paper" }]);
        let px = json!([{ "id": "p", "name": "Prop", "broker": "projectx", "mode": "paper", "remoteId": 465 }]);
        let both = json!([bybit[0], px[0]]);
        let runs = [
            (
                facts("trade_order", json!({ "symbol": "BTCUSDT", "side": "buy", "qty": "0.001" }), bybit.clone()),
                MutOp::BybitCreate,
            ),
            (
                facts(
                    "trade_order",
                    json!({ "symbol": "NQ", "side": "buy", "qty": 1, "stop_loss": 20990 }),
                    px.clone(),
                ),
                MutOp::PxPlace,
            ),
            (facts("trade_cancel", json!({ "all": true }), bybit.clone()), MutOp::BybitCancel),
            (facts("trade_cancel", json!({ "all": true }), px.clone()), MutOp::PxCancel),
            (facts("trade_stop_all", json!({}), both), MutOp::BybitCancel),
        ];
        for (f, wanted) in runs {
            // each run on its own thread, as the phone would call it (block_on never runs inside the runtime)
            let d = std::thread::spawn(move || {
                let mut b = NetBrokers { port, open: Vec::new() };
                engine::run(&f, &mut b)
            })
            .join()
            .unwrap();
            match d.ended {
                Ended::NotSent(m) => assert_eq!(m.op, wanted, "{:?}", d.res),
                other => panic!("expected the run to stop at an order it can't send: {other:?} {:?}", d.res),
            }
        }
        let seen = seen.lock().unwrap().clone();
        assert!(seen.len() >= 12, "the reads went out: {seen:?}");
        for (method, path) in &seen {
            let read = crate::wire::ReadOp::ALL.iter().any(|op| op.path() == path) || path == SIGN_IN;
            assert!(read, "{method} {path} is not a read");
            assert!(
                !ORDER_PATHS.iter().any(|p| path.starts_with(p))
                    || path.ends_with("/realtime")
                    || path.ends_with("/searchOpen"),
                "{path}"
            );
        }
    }

    #[test]
    fn signed_reads_and_sessions_work_against_the_stand_in() {
        let (port, _) = stand_in();
        std::thread::spawn(move || {
            let mut net =
                Net::new(Origin::loopback(port), Exchange::Bybit, Some(Keys::new("k1".into(), b"s1".to_vec())));
            let a = crate::bybit::Bybit::account(&mut net).unwrap();
            assert_eq!(a["equity"], json!(634.0));
            let mut px =
                Net::new(Origin::loopback(port), Exchange::ProjectX, Some(Keys::new("jane".into(), b"pk1".to_vec())));
            let mut c = crate::projectx::ProjectX::new(Some(465), std::collections::BTreeMap::new());
            assert_eq!(c.quote(&mut px, "NQ", now_ms()).unwrap()["last"], json!(21000.0));
            assert!(!format!("{px:?}").contains("tok"), "the session token never prints");
        })
        .join()
        .unwrap();
    }

    #[test]
    fn origins_are_scheme_host_and_port_only() {
        for good in ["https://api.topstepx.com", "https://gateway-api.example.com:8443", "HTTPS://API.X.COM"] {
            assert!(Origin::https(good).is_ok(), "{good}");
        }
        for bad in [
            "http://api.topstepx.com",
            "https://api.topstepx.com/",
            "https://api.topstepx.com/some/path#",
            "https://api.topstepx.com?x=1",
            "https://user@api.topstepx.com",
            "https://api.topstepx.com:",
            "https://",
            "ftp://x",
        ] {
            assert!(Origin::https(bad).is_err(), "{bad}");
        }
    }
}
