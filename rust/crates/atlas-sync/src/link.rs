//! # Device Link: the live line between the phone and the PC
//!
//! The same protocol as `Link.kt` and the PC's `desktop/renderer/linkcore.js`, over the cloud relay (`link_*`
//! functions). Every message, every presence note and every screen frame is encrypted with the link code's key before
//! it leaves; the relay sees ciphertext, the owner hash and device ids, and keeps messages ten minutes at most.
//!
//! A message, before encryption: `{ v: 1, id, k: kind, from, to, at, ...fields }`. Which messages are this device's
//! is `atlas_rules::link::accept`; what each kind *does* (run a task, show a screen, take a remote tap) stays in the
//! phone's Kotlin, because those are Android actions.
//!
//! [`LinkClient`] is one link code's client: it remembers where it is in the relay (`cursor`) and the ids it has
//! already handed out, so a message that arrives twice is handled once. When the code changes, the phone makes a new
//! client. *When* to listen (a long poll while Atlas is on screen, every few seconds with "Reachable from your laptop")
//! is decided in Kotlin, which knows whether the screen is on.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_core::{Failure, Secret};
use atlas_rules::link as rules;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Map, Value, json};

use crate::cloud::{self, Cloud};
use crate::crypto::{LinkKey, owner};

/// How many message ids are remembered against repeats (`Link.kt`'s 500).
const SEEN_MAX: usize = 500;
/// The relay holds a long poll for at most this long.
const WAIT_MAX_MS: i64 = 2_200;

/// Another device on the same link, as it last said.
#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    /// Its device id.
    pub device: String,
    /// What it calls itself ("MSI laptop").
    pub name: String,
    /// "windows", "android", …
    pub platform: String,
    /// How long ago it last checked in, by the relay's clock.
    pub ago_ms: i64,
    /// Everything it said about itself (caps, reachable, capture…).
    pub info: Value,
}

impl Peer {
    /// Whether it checked in recently enough to count as online.
    pub fn online(&self) -> bool {
        self.ago_ms < rules::ONLINE_MS
    }
}

/// Why a relay call failed, and whether anything was sent (P2-R15).
#[derive(Clone, Debug, PartialEq)]
pub struct LinkError {
    /// What went wrong.
    pub failure: Failure,
    /// No connection was made, so the relay got nothing: the phone's Kotlin client may do the call instead.
    pub not_sent: bool,
}

impl From<Failure> for LinkError {
    fn from(failure: Failure) -> Self {
        LinkError { failure, not_sent: false }
    }
}

/// One link code's relay client. See the module docs.
pub struct LinkClient {
    cloud: Arc<dyn Cloud>,
    key: LinkKey,
    owner: String,
    /// This device's id. It changes while Atlas runs after damage or a restore (R19-S3); the position stays.
    me: Mutex<String>,
    /// The newest relay id seen; -1 before the first pull (then it starts at the relay's head: old messages are
    /// for a previous session).
    cursor: Mutex<i64>,
    seen: Mutex<(VecDeque<String>, HashSet<String>)>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[allow(clippy::cast_possible_truncation)] // a JSON number holding a relay id or a time
fn long(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn text(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// A random (version 4) UUID, as `UUID.randomUUID()` and `crypto.randomUUID()` make message ids.
pub fn uuid4() -> Result<String, Failure> {
    let mut b = [0u8; 16];
    SystemRandom::new().fill(&mut b).map_err(|_| Failure::bug("no randomness for a message id"))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().fold(String::with_capacity(32), |mut h, x| {
        use std::fmt::Write as _;
        let _ = write!(h, "{x:02x}");
        h
    });
    Ok(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
}

impl LinkClient {
    /// A client for `code` on device `me`.
    pub fn new(cloud: Arc<dyn Cloud>, code: &Secret<String>, me: &str) -> Self {
        LinkClient {
            cloud,
            key: LinkKey::new(code),
            owner: owner(code),
            me: Mutex::new(me.to_owned()),
            cursor: Mutex::new(-1),
            seen: Mutex::new((VecDeque::new(), HashSet::new())),
        }
    }

    /// This device goes by `me` from here on. What was read stays read, and nothing is skipped.
    pub fn set_me(&self, me: &str) {
        let mut own = self.me.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *own != me {
            me.clone_into(&mut own);
        }
    }

    fn me(&self) -> String {
        self.me.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    fn rpc(&self, function: &str, body: &Value, wait_ms: i64) -> Result<String, LinkError> {
        let wait = Duration::from_millis(u64::try_from(wait_ms.max(0)).unwrap_or(0));
        self.cloud.rpc(function, body, wait).map_err(|e| LinkError {
            failure: cloud::failure(&e).service("Device Link"),
            not_sent: e == cloud::CloudError::CantConnect,
        })
    }

    fn seal(&self, v: &Value) -> Result<String, Failure> {
        self.key.encrypt(&v.to_string()).map_err(|e| Failure::bug(&format!("link encrypt: {e}")))
    }

    /// Says this device is here (`info`: name, platform, caps, reachable…; `at` is added) and learns who else is.
    pub fn beat(&self, info: Map<String, Value>) -> Result<Vec<Peer>, LinkError> {
        let me = self.me();
        let mut info = info;
        info.shift_insert(0, "at".into(), json!(now_ms()));
        let body = json!({"p_owner": self.owner, "p_device": me, "p_info": self.seal(&Value::Object(info))?});
        let rows: Value = serde_json::from_str(&self.rpc("link_beat", &body, 0)?)
            .map_err(|_| Failure::new(atlas_core::Kind::ServiceDown).service("Device Link"))?;
        let mut peers = Vec::new();
        for r in rows.as_array().map(Vec::as_slice).unwrap_or_default() {
            let device = text(r.get("device"));
            if device == me {
                continue;
            }
            // a peer whose note doesn't open is on another code: not ours
            let Some(inf) = self
                .key
                .decrypt(&text(r.get("info")))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .filter(Value::is_object)
            else {
                continue;
            };
            let name = inf.get("name").and_then(Value::as_str).unwrap_or("Device").to_owned();
            let platform = text(inf.get("platform"));
            peers.push(Peer { device, name, platform, ago_ms: long(r.get("ago_ms")), info: inf });
        }
        Ok(peers)
    }

    /// Messages for this device since the last pull, decrypted, accepted (`link::accept`) and never the same id twice.
    /// `wait_ms` > 0 holds the call open until something arrives (the relay caps it at 2.2 s).
    pub fn pull(&self, wait_ms: i64) -> Result<Vec<Value>, LinkError> {
        let mut cursor = self.cursor.lock().map_or(-1, |c| *c);
        if cursor < 0 {
            let head = self.rpc("link_head", &json!({"p_owner": self.owner}), 0)?;
            cursor = long(Some(&Value::String(head)));
            // kept at once: if the pull below fails, whoever carries on starts here, not at a later head
            if let Ok(mut c) = self.cursor.lock() {
                *c = cursor;
            }
        }
        let wait = wait_ms.clamp(0, WAIT_MAX_MS);
        let me = self.me();
        let body = json!({"p_owner": self.owner, "p_device": me, "p_since": cursor, "p_wait_ms": wait});
        let rows: Value = serde_json::from_str(&self.rpc("link_pull", &body, wait)?)
            .map_err(|_| Failure::new(atlas_core::Kind::ServiceDown).service("Device Link"))?;
        let mut out = Vec::new();
        for r in rows.as_array().map(Vec::as_slice).unwrap_or_default() {
            cursor = cursor.max(long(r.get("id")));
            let Some(m) =
                self.key.decrypt(&text(r.get("payload"))).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
            else {
                continue;
            };
            if !rules::accept(&m, &me) {
                continue;
            }
            if self.first_time(&text(m.get("id"))) {
                out.push(m);
            }
        }
        if let Ok(mut c) = self.cursor.lock() {
            *c = cursor;
        }
        Ok(out)
    }

    /// The newest relay id read; -1 before the first pull. Another client given this position misses nothing and
    /// repeats nothing.
    pub fn cursor(&self) -> i64 {
        self.cursor.lock().map_or(-1, |c| *c)
    }

    /// Remembers `id`; false if it was already handed out.
    fn first_time(&self, id: &str) -> bool {
        let Ok(mut g) = self.seen.lock() else { return true };
        let (order, set) = &mut *g;
        if !set.insert(id.to_owned()) {
            return false;
        }
        order.push_back(id.to_owned());
        if order.len() > SEEN_MAX
            && let Some(old) = order.pop_front()
        {
            set.remove(&old);
        }
        true
    }

    /// Sends one message of kind `k` to device `to` ("*": every device), with `fields`. Returns the message as sent.
    pub fn send(&self, to: &str, k: &str, fields: Map<String, Value>) -> Result<Value, LinkError> {
        let me = self.me();
        let mut msg = fields;
        msg.insert("v".into(), json!(rules::VERSION));
        // a caller that may send this again another way gives the id: the receiver takes each id once
        if msg.get("id").and_then(Value::as_str).unwrap_or_default().is_empty() {
            msg.insert("id".into(), json!(uuid4()?));
        }
        msg.insert("k".into(), json!(k));
        msg.insert("from".into(), json!(me));
        msg.insert("to".into(), json!(to));
        msg.insert("at".into(), json!(now_ms()));
        let msg = Value::Object(msg);
        let body = json!({"p_owner": self.owner, "p_from": me, "p_to": to, "p_payload": self.seal(&msg)?});
        self.rpc("link_send", &body, 0)?;
        Ok(msg)
    }

    /// Puts this device's newest screen frame (the relay keeps only the newest).
    pub fn frame_put(&self, seq: i64, frame: &Value) -> Result<(), LinkError> {
        let body = json!({"p_owner": self.owner, "p_device": self.me(), "p_seq": seq, "p_payload": self.seal(frame)?});
        self.rpc("link_frame_put", &body, 0).map(|_| ())
    }

    /// The newest frame of `device` after `after` (waits up to `wait_ms`); `None` when there's none yet.
    pub fn frame_get(&self, device: &str, after: i64, wait_ms: i64) -> Result<Option<(i64, Value)>, LinkError> {
        let wait = wait_ms.clamp(0, WAIT_MAX_MS);
        let body = json!({"p_owner": self.owner, "p_device": device, "p_after": after, "p_wait_ms": wait});
        let rows: Value = serde_json::from_str(&self.rpc("link_frame_get", &body, wait)?)
            .map_err(|_| Failure::new(atlas_core::Kind::ServiceDown).service("Device Link"))?;
        let Some(r) = rows.as_array().and_then(|a| a.first()) else { return Ok(None) };
        let frame = self
            .key
            .decrypt(&text(r.get("payload")))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .ok_or_else(|| Failure::new(atlas_core::Kind::ServiceDown).service("Device Link"))?;
        Ok(Some((long(r.get("seq")), frame)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::CloudError;

    /// A relay with two messages, one to each id this device had, that notes who asks.
    struct Relay {
        key: LinkKey,
        asked: Mutex<Vec<(String, Value)>>,
    }

    impl Cloud for Relay {
        fn rpc(&self, function: &str, body: &Value, _wait: Duration) -> Result<String, CloudError> {
            self.asked.lock().unwrap().push((function.to_owned(), body.clone()));
            let since = body["p_since"].as_i64().unwrap_or(0);
            let to = body["p_device"].as_str().unwrap_or_default();
            let row = |id: i64, whom: &str| {
                let m = json!({"v": rules::VERSION, "id": format!("m{id}"), "k": "chat", "from": "pc", "to": whom, "at": now_ms()});
                json!({"id": id, "payload": self.key.encrypt(&m.to_string()).unwrap()})
            };
            Ok(match function {
                "link_head" => "5".to_owned(),
                "link_pull" => {
                    let all = [(6, "old-id"), (7, "new-id")];
                    let rows: Vec<Value> = all
                        .iter()
                        .filter(|(id, whom)| *id > since && *whom == to)
                        .map(|(id, whom)| row(*id, whom))
                        .collect();
                    Value::Array(rows).to_string()
                }
                _ => "[]".to_owned(),
            })
        }
    }

    /// R19-S3: after damage or a restore this device has a new id at once, and the relay is read on from the same place.
    #[test]
    fn a_new_id_holds_at_once_and_skips_nothing() {
        let code = Secret::from("ABCD-EFGH-JKMN-PQRS-TVWX");
        let relay = Arc::new(Relay { key: LinkKey::new(&code), asked: Mutex::new(Vec::new()) });
        let link = LinkClient::new(relay.clone(), &code, "old-id");
        assert_eq!(link.pull(0).unwrap().len(), 1);
        link.set_me("new-id");
        let got = link.pull(0).unwrap();
        assert_eq!(got.iter().map(|m| m["id"].as_str().unwrap()).collect::<Vec<_>>(), ["m7"]);
        assert_eq!(link.cursor(), 7);
        assert_eq!(link.send("pc", "chat", Map::new()).unwrap()["from"], "new-id");
        link.beat(Map::new()).unwrap();
        link.frame_put(1, &json!({})).unwrap();
        let asked = relay.asked.lock().unwrap();
        assert_eq!(asked.iter().filter(|(f, _)| f == "link_head").count(), 1, "it doesn't start over");
        for (f, body) in asked.iter().rev().take(3) {
            let who = body.get("p_device").or_else(|| body.get("p_from")).unwrap();
            assert_eq!(who, "new-id", "{f}");
        }
    }
}
