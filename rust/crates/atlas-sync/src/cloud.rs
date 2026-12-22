//! # The cloud: the Supabase RPCs sync and Device Link call
//!
//! Atlas's cloud is a handful of Postgres functions in the user's own Supabase project, called over HTTPS as
//! `POST {base}/{function}` with a JSON body and the project's publishable key (public by design: the database lets
//! that key call these functions and nothing else). The functions only ever see ciphertext, the owner hash and device
//! ids.
//!
//! | Function | Used by | What it does |
//! |---|---|---|
//! | `sync_time` | sync | the cloud's clock (edit times are kept in cloud time, so a phone with a fast clock can't win every disagreement) |
//! | `sync_pull` | sync | rows after a position, oldest first |
//! | `sync_push2` | sync | upserts rows; refuses an edit older than the one it holds ("rejected") and answers its clock |
//! | `sync_claim` | sync | one device at a time holds a job (atomic lease) |
//! | `link_beat`, `link_head`, `link_pull`, `link_send`, `link_frame_put`, `link_frame_get` | Device Link | presence, the message relay, remote-screen frames |
//!
//! [`Cloud`] is the seam: [`HttpCloud`] calls the real thing through the core's one HTTP client; tests use
//! [`Pretend`], which follows the same rules as the database functions (the same rules `desktop/test/sync.e2e.mjs`
//! pretends with), in memory. The engine is synchronous code (one sync runs on one background thread, as on the phone
//! today), so `Cloud` is too: [`HttpCloud`] waits on the core's runtime for each call.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use atlas_core::{Failure, http, rt};
use serde_json::{Value, json};

/// Why a cloud call failed, in the two classes sync's problem words need (`SyncPlan.problem`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudError {
    /// No connection could be made, so **nothing was sent**: offline, or this client can't connect where another could
    /// (its certificates, TLS setup, name lookup, a network that needs a proxy). The phone then tries its Kotlin
    /// client, which can't send anything twice (P2-R15). Status 0 in `SyncPlan.problem`, like `Unreachable`.
    CantConnect,
    /// The request went out but no answer came back: silence, or a broken connection (the phone's `IOException`;
    /// status 0 in `SyncPlan.problem`). The cloud may have acted on it.
    Unreachable,
    /// The cloud answered with an error status. `body` is kept (scrubbed, at most 300 characters) because the
    /// problem words read it ("Project paused", "Could not find the function"); it is never logged.
    Status {
        /// The HTTP status.
        status: u16,
        /// The start of the answer's body.
        body: String,
    },
}

impl CloudError {
    /// The status `SyncPlan.problem` takes (0 for no answer).
    pub fn status(&self) -> i64 {
        match self {
            CloudError::CantConnect | CloudError::Unreachable => 0,
            CloudError::Status { status, .. } => i64::from(*status),
        }
    }

    /// The body `SyncPlan.problem` reads.
    pub fn body(&self) -> &str {
        match self {
            CloudError::CantConnect | CloudError::Unreachable => "",
            CloudError::Status { body, .. } => body,
        }
    }
}

/// One RPC call. `wait` is how long a long poll may hold the answer (Device Link); 0 for ordinary calls.
pub trait Cloud: Send + Sync {
    /// Calls `function` with `body` and returns the answer's text.
    fn rpc(&self, function: &str, body: &Value, wait: Duration) -> Result<String, CloudError>;
}

/// The real cloud over HTTPS. `base` is `https://<project>.supabase.co/rest/v1/rpc` (a local stand-in in tests).
///
/// Timeouts are about *progress*, as the phone's `HttpURLConnection` timeouts are (P2-R6): a call fails when the
/// cloud stays silent for the idle time (30 s for sync, 9 s for Device Link, a long poll's wait plus 9 s), never because
/// a big send or a big page takes long while bytes keep moving. The connect timeout is the client's (15 s; 7 s
/// for Device Link, below its 9 s).
pub struct HttpCloud {
    base: String,
    key: String,
    idle: Duration,
}

impl HttpCloud {
    /// Sync's idle time: `Sync.kt`'s `readTimeout`.
    pub const SYNC_IDLE: Duration = Duration::from_secs(30);
    /// Device Link's idle time for ordinary calls: `Link.kt`'s `readTimeout`.
    pub const LINK_IDLE: Duration = Duration::from_secs(9);
    /// The slowest upload still counted as progress: 8 KB/s (64 kbit/s, an EDGE uplink). reqwest can't time an
    /// upload chunk by chunk without streaming the body, so the wait for the answer grows with the body instead.
    pub const MIN_UPLOAD_BYTES_PER_SEC: u64 = 8 * 1024;
    /// The largest answer read (a runaway server can't fill the phone's memory).
    pub const MAX_ANSWER: usize = 256 * 1024 * 1024;

    /// A sync cloud at `base`, called with the project's publishable key.
    pub fn new(base: &str, key: &str) -> Self {
        HttpCloud::with_idle(base, key, HttpCloud::SYNC_IDLE)
    }

    /// The same with another idle time ([`HttpCloud::LINK_IDLE`] for Device Link).
    pub fn with_idle(base: &str, key: &str, idle: Duration) -> Self {
        HttpCloud { base: base.trim_end_matches('/').to_owned(), key: key.to_owned(), idle }
    }
}

impl Cloud for HttpCloud {
    fn rpc(&self, function: &str, body: &Value, wait: Duration) -> Result<String, CloudError> {
        let url = format!("{}/{function}", self.base);
        let key = self.key.clone();
        let text = body.to_string();
        // a long poll may hold the answer for its wait, plus the phone's 9 s
        let idle = if wait.is_zero() { self.idle } else { wait + Duration::from_secs(9) };
        // Device Link's calls are shorter than the ordinary connect timeout: connecting must give up first (P2-R17)
        let quick = self.idle <= http::CONNECT_TIMEOUT;
        let upload = Duration::from_secs(text.len() as u64 / HttpCloud::MIN_UPLOAD_BYTES_PER_SEC);
        if rt::runtime().is_err() {
            return Err(CloudError::CantConnect); // logged as a bug there; nothing can be sent without it
        }
        let out = rt::block_on(async move {
            // the phone's network policy: HTTPS, or the phone itself on 127.0.0.1 (stand-ins); anything else is refused
            let req = if quick { http::post_quick(&url) } else { http::post(&url) };
            let Ok(req) = req else { return Ok(Err(CloudError::CantConnect)) };
            let req = req.header("apikey", key).header("Content-Type", "application/json").body(text);
            // until the answer's headers: the upload at the slowest rate still called progress, then one idle period
            let resp = match http::try_send_idle(req, upload + idle, "sync").await {
                Ok(r) => r,
                Err(http::SendError::NotSent(_)) => return Ok(Err(CloudError::CantConnect)),
                Err(http::SendError::Sent(_)) => return Ok(Err(CloudError::Unreachable)),
            };
            let status = resp.status().as_u16();
            // the body: the idle time per read, however long the whole answer takes
            let Ok(body) = http::read_text_idle(resp, idle, HttpCloud::MAX_ANSWER, "sync").await else {
                return Ok(Err(CloudError::Unreachable));
            };
            if (200..300).contains(&status) {
                Ok(Ok(body))
            } else {
                let start: String = body.chars().take(300).collect();
                Ok(Err(CloudError::Status { status, body: atlas_core::scrub::scrub(&start).into_owned() }))
            }
        });
        match out {
            Ok(r) => r,
            Err(f) => {
                // the call died underneath us: it may have been sent, so nobody else may repeat it
                tracing::error!(target: "atlas::sync", kind = ?f.kind, id = %f.id, "cloud call couldn't run");
                Err(CloudError::Unreachable)
            }
        }
    }
}

/// A pretend cloud in memory with the database functions' rules: newest edit wins, a dead heat goes to the higher
/// device id, edit times are clamped to the cloud's clock, a record over 1,500,000 characters or a send of more than
/// 500 is refused, pulls are numbered by `rev`. For tests (the engine's own, and anything that needs a cloud without a
/// network).
pub struct Pretend {
    inner: Mutex<PretendState>,
}

/// The pretend cloud's contents, for tests to inspect and to steer.
#[derive(Default)]
pub struct PretendState {
    /// `owner|kind|id` → row.
    pub rows: BTreeMap<String, Value>,
    /// The last rev handed out.
    pub rev: i64,
    /// Milliseconds the cloud's clock runs ahead of the machine's.
    pub clock_ahead: i64,
    /// While true every call fails as unreachable (airplane mode).
    pub offline: bool,
    /// Every function called, in order.
    pub calls: Vec<String>,
    /// `owner|id` → (holder, until) for `sync_claim`.
    pub claims: BTreeMap<String, (String, i64)>,
}

impl Default for Pretend {
    fn default() -> Self {
        Pretend::new()
    }
}

impl Pretend {
    /// An empty pretend cloud.
    pub fn new() -> Self {
        Pretend { inner: Mutex::new(PretendState::default()) }
    }

    /// Runs `f` on the cloud's state (to look, or to steer: go offline, move the clock).
    pub fn with<T>(&self, f: impl FnOnce(&mut PretendState) -> T) -> T {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        f(&mut g)
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[allow(clippy::cast_possible_truncation)] // a JSON number holding a time or a rev, read as the phone's optLong
fn num(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn s(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or_default().to_owned()
}

impl Cloud for Pretend {
    fn rpc(&self, function: &str, body: &Value, _wait: Duration) -> Result<String, CloudError> {
        self.with(|st| {
            st.calls.push(function.to_owned());
            if st.offline {
                return Err(CloudError::CantConnect);
            }
            let now = now_ms() + st.clock_ahead;
            let owner = s(body.get("p_owner"));
            match function {
                "sync_time" => Ok(now.to_string()),
                "sync_pull" => {
                    let since = num(body.get("p_since"));
                    let limit = usize::try_from(num(body.get("p_limit")).clamp(1, 1000)).unwrap_or(1);
                    let mut rows: Vec<&Value> = st
                        .rows
                        .values()
                        .filter(|r| r.get("owner").and_then(Value::as_str) == Some(&owner) && num(r.get("rev")) > since)
                        .collect();
                    rows.sort_by_key(|r| num(r.get("rev")));
                    let out: Vec<Value> = rows
                        .into_iter()
                        .take(limit)
                        .map(|r| {
                            json!({"kind": r["kind"], "id": r["id"], "updated_ms": r["updated_ms"], "deleted": r["deleted"],
                                   "payload": r["payload"], "device": r["device"], "rev": r["rev"]})
                        })
                        .collect();
                    Ok(Value::Array(out).to_string())
                }
                "sync_push2" => {
                    let items = body.get("p_items").and_then(Value::as_array).cloned().unwrap_or_default();
                    if items.len() > 500 {
                        return Err(CloudError::Status { status: 400, body: "send at most 500 records at a time".into() });
                    }
                    let mut rejected = Vec::new();
                    for it in items {
                        if s(it.get("payload")).len() > 1_500_000 {
                            return Err(CloudError::Status { status: 400, body: "bad record".into() });
                        }
                        let ms = num(it.get("updated_ms")).clamp(0, now);
                        let (kind, id, device) = (s(it.get("kind")), s(it.get("id")), s(it.get("device")));
                        let k = format!("{owner}|{kind}|{id}");
                        let wins = st.rows.get(&k).is_none_or(|old| {
                            let old_ms = num(old.get("updated_ms"));
                            old_ms < ms || (old_ms == ms && s(old.get("device")) <= device)
                        });
                        if wins {
                            st.rev += 1;
                            let deleted = it.get("deleted").and_then(Value::as_bool).unwrap_or(false);
                            st.rows.insert(
                                k,
                                json!({"owner": owner, "kind": kind, "id": id, "updated_ms": ms, "deleted": deleted,
                                       "payload": s(it.get("payload")), "device": device, "rev": st.rev}),
                            );
                        } else {
                            rejected.push(json!({"kind": kind, "id": id}));
                        }
                    }
                    Ok(json!({"now": now, "rejected": rejected, "rev": st.rev}).to_string())
                }
                "sync_claim" => {
                    let id = s(body.get("p_id"));
                    let device = s(body.get("p_device"));
                    let lease = num(body.get("p_lease_ms")).clamp(0, 3_600_000);
                    let k = format!("{owner}|{id}");
                    let held = st.claims.get(&k).filter(|(_, until)| *until > now).cloned();
                    let (holder, until) = match held {
                        Some((h, u)) if h != device => (Some(h), u),
                        _ if lease == 0 => {
                            st.claims.remove(&k);
                            (None, 0)
                        }
                        _ => {
                            st.claims.insert(k, (device.clone(), now + lease));
                            (Some(device.clone()), now + lease)
                        }
                    };
                    let mine = holder.as_deref() == Some(device.as_str());
                    Ok(json!({"holder": holder, "mine": mine, "until_ms": until}).to_string())
                }
                _ => Err(CloudError::Status { status: 404, body: "Could not find the function".into() }),
            }
        })
    }
}

/// A cloud error as a [`Failure`] (for callers outside sync's own problem words: claims, Device Link).
pub fn failure(e: &CloudError) -> Failure {
    match e {
        CloudError::CantConnect | CloudError::Unreachable => Failure::new(atlas_core::Kind::Offline).service("sync"),
        CloudError::Status { status, .. } => Failure::from_status(*status, None).service("sync"),
    }
}
