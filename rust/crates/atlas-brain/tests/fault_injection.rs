//! End-to-end HTTP fault-injection tests combining a local stand-in server, `pool::route`, `Session`,
//! `call_turn`, and `FallbackTracker`.
//!
//! Includes hostile regressions for:
//! - `P3-R1` H1: cleartext HTTP refused except exact host `127.0.0.1`
//! - `P3-R1` H2: 307/308/302 cross-host redirects refused without sending keys or body
//! - `P3-R2` H3: malformed custom URLs map to `offline: false` invalid-address error
//! - `P3-R13` H10: error body > 64 KiB still classifies key error from the first 64 KiB prefix

#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_brain::Style;
use atlas_brain::catalog::built_in;
use atlas_brain::pool::{KeyEntry, Pool, RouterError, apply_rest, apply_worked, route};
use atlas_brain::session::{Session, SessionConfig, TurnRequest, call_turn};
use atlas_brain::{FallbackTracker, Provider};
use atlas_core::Secret;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

type FaultEntry = (u16, &'static str, &'static str);

struct InMemoryPool {
    keys: Vec<KeyEntry>,
    fallback: Option<Provider>,
    dont_switch: bool,
    now_ms: i64,
    rested: Vec<(String, u16, i64)>,
}

impl Pool for InMemoryPool {
    fn ready_key(&mut self, _service_id: &str, except: &str) -> Option<String> {
        self.keys.iter().find(|e| e.usable(self.now_ms) && e.expose() != except).map(|e| e.expose().to_owned())
    }
    fn rest(&mut self, _service_id: &str, key: &str, code: u16, problem: &str, wait_ms: u64) {
        if let Some(e) = self.keys.iter_mut().find(|e| e.expose() == key) {
            apply_rest(e, code, problem, wait_ms, self.now_ms);
            self.rested.push((key.to_owned(), code, e.rest_until));
        }
    }
    fn worked(&mut self, _service_id: &str, key: &str) {
        if let Some(e) = self.keys.iter_mut().find(|e| e.expose() == key) {
            apply_worked(e);
        }
    }
    fn fallback(&self, _except: &str) -> Option<Provider> {
        self.fallback.clone()
    }
    fn dont_switch(&self) -> bool {
        self.dont_switch
    }
}

async fn read_request_key(stream: &mut tokio::net::TcpStream) -> String {
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).await.unwrap_or(0);
    let text = String::from_utf8_lossy(&buf[..n]);
    for line in text.lines() {
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("x-goog-api-key")
        {
            return v.trim().to_owned();
        }
    }
    String::new()
}

#[tokio::test]
async fn cleartext_http_except_127_0_0_1_is_refused_h1() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(4);
    tokio::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let n = s.read(&mut buf).await.unwrap_or(0);
            let _ = tx.send(String::from_utf8_lossy(&buf[..n]).into_owned()).await;
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await;
        }
    });

    let key = Secret::new("sk-proj-CLEARTEXT-CANARY".to_owned());
    let tools = json!([]);
    let msgs = vec![json!({ "role": "user", "content": "hi" })];
    for base in [
        format!("http://localhost:{port}/v1"),
        "http://192.168.1.5:1234/v1".to_owned(),
        format!("http://evil.com\\@127.0.0.1:{port}/v1"),
    ] {
        let req = TurnRequest {
            style: Style::OpenAi,
            provider_id: "custom",
            service_name: "My server",
            api_key: &key,
            model: "m",
            base_url: &base,
            system: "sys",
            messages: &msgs,
            tools_gemini: &tools,
            idle: Duration::from_secs(2),
            now_ms: 0,
            zone: None,
        };
        let err = call_turn(&req).await.unwrap_err();
        assert!(err.offline, "{base}: {err:?}");
        assert!(err.message.contains("Cleartext HTTP traffic to "), "{base}: {}", err.message);
        assert!(err.message.contains("not permitted"), "{base}: {}", err.message);
    }
    assert!(tokio::time::timeout(Duration::from_millis(200), rx.recv()).await.is_err(), "no bytes may reach server");
}

#[tokio::test]
async fn cross_host_redirects_never_carry_api_key_h2() {
    for code in ["307 Temporary Redirect", "308 Permanent Redirect", "302 Found"] {
        let other = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let other_port = other.local_addr().unwrap().port();
        let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(4);
        tokio::spawn(async move {
            while let Ok((mut s, _)) = other.accept().await {
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&buf[..n]).into_owned()).await;
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await;
            }
        });

        let first = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let first_addr = first.local_addr().unwrap();
        let code_owned = code.to_owned();
        tokio::spawn(async move {
            if let Ok((mut s, _)) = first.accept().await {
                let _ = read_request_key(&mut s).await;
                let resp = format!(
                    "HTTP/1.1 {code_owned}\r\nLocation: http://localhost:{other_port}/elsewhere\r\nContent-Length: 0\r\n\r\n"
                );
                let _ = s.write_all(resp.as_bytes()).await;
            }
        });

        let key = Secret::new("AIzaSyREDIRECT-CANARY".to_owned());
        let tools = json!([]);
        let msgs = vec![json!({ "role": "user", "parts": [{ "text": "secret prompt" }] })];
        let base = format!("http://{first_addr}/v1beta/models/");
        let req = TurnRequest {
            style: Style::Gemini,
            provider_id: "gemini",
            service_name: "Gemini",
            api_key: &key,
            model: "gemini-3.8-flash",
            base_url: &base,
            system: "sys",
            messages: &msgs,
            tools_gemini: &tools,
            idle: Duration::from_secs(2),
            now_ms: 0,
            zone: None,
        };
        let err = call_turn(&req).await.unwrap_err();
        assert!(!err.offline, "{code}: refused redirect should not be offline");
        assert!(
            tokio::time::timeout(Duration::from_millis(200), rx.recv()).await.is_err(),
            "{code}: redirect target must receive nothing"
        );
    }
}

#[tokio::test]
async fn malformed_custom_urls_are_not_offline_h3() {
    let key = Secret::new("sk-test".to_owned());
    let tools = json!([]);
    let msgs = vec![json!({ "role": "user", "content": "hi" })];
    for bad in ["localhost:1234/v1", "192.168.1.5:1234/v1", "htp//typo/v1"] {
        let req = TurnRequest {
            style: Style::OpenAi,
            provider_id: "custom",
            service_name: "My server",
            api_key: &key,
            model: "m",
            base_url: bad,
            system: "sys",
            messages: &msgs,
            tools_gemini: &tools,
            idle: Duration::from_secs(2),
            now_ms: 0,
            zone: None,
        };
        let err = call_turn(&req).await.unwrap_err();
        assert!(!err.offline, "{bad}: must not be offline");
        assert!(err.message.starts_with("The address for My server isn't valid:"), "{bad}: {}", err.message);
    }
}

#[tokio::test]
async fn error_body_over_64kib_keeps_prefix_for_classification_h10() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let _ = read_request_key(&mut s).await;
            let padding = "x".repeat(70 * 1024);
            let body = format!(
                r#"{{"error":{{"message":"API key not valid. Please pass a valid API key."}},"pad":"{padding}"}}"#
            );
            let resp = format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    let gemini = built_in().into_iter().find(|p| p.id == "gemini").unwrap();
    let mut session = Session::open(SessionConfig {
        provider: &gemini,
        api_key: Secret::new("dead-key".into()),
        model: gemini.default_model.clone(),
        base_url: format!("http://{addr}/v1beta/models/"),
        history: &[],
        user: "hi",
        media: &[],
        tools_gemini: json!([]),
    })
    .unwrap();
    let err = session.call("sys", Duration::from_secs(2), 0, None).await.unwrap_err();
    assert_eq!(err.code, 400);
    assert_eq!(err.message, "That Gemini key isn't valid. Check it in Me.");
}

#[tokio::test]
async fn dead_keys_fail_over_over_real_http_without_surfacing_error() {
    let cases = [
        (400, r#"{"error":{"message":"API key not valid."}}"#),
        (401, r#"{"error":{"message":"unauthorized"}}"#),
        (403, r#"{"error":{"message":"forbidden"}}"#),
        (402, r#"{"error":{"message":"no credit"}}"#),
    ];

    for (bad_status, bad_body) in cases {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let bad_body_owned = bad_body.to_owned();
        tokio::spawn(async move {
            for _ in 0..4 {
                let Ok((mut s, _)) = listener.accept().await else {
                    break;
                };
                let key = read_request_key(&mut s).await;
                let (status, body) = if key == "dead-key" {
                    (bad_status, bad_body_owned.clone())
                } else {
                    (
                        200,
                        json!({
                            "candidates": [{ "content": { "role": "model", "parts": [{ "text": "Recovered cleanly" }] }, "finishReason": "STOP" }]
                        })
                        .to_string(),
                    )
                };
                let resp = format!(
                    "HTTP/1.1 {status} Status\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes()).await;
            }
        });

        let gemini = built_in().into_iter().find(|p| p.id == "gemini").unwrap();
        let mut pool = InMemoryPool {
            keys: vec![KeyEntry::new("dead-key"), KeyEntry::new("good-key")],
            fallback: None,
            dont_switch: false,
            now_ms: 1_000_000,
            rested: Vec::new(),
        };
        let base_url = format!("http://{addr}/v1beta/models/");
        let mut active = "dead-key".to_owned();
        let turn = route(
            &mut pool,
            &gemini,
            active.clone(),
            |k| active = k.to_owned(),
            |_| {},
            |_| async {},
            |k| {
                let gemini = gemini.clone();
                let base_url = base_url.clone();
                let key_owned = k.to_owned();
                async move {
                    let mut session = Session::open(SessionConfig {
                        provider: &gemini,
                        api_key: Secret::new(key_owned),
                        model: gemini.default_model.clone(),
                        base_url,
                        history: &[],
                        user: "hello",
                        media: &[],
                        tools_gemini: json!([]),
                    })?;
                    session.call("sys", Duration::from_secs(2), 1_000_000, None).await
                }
            },
        )
        .await
        .unwrap();

        assert_eq!(turn.text, "Recovered cleanly");
        assert_eq!(active, "good-key");
        assert_eq!(pool.rested.len(), 1);
        assert_eq!(pool.rested[0].1, bad_status);
    }
}

#[tokio::test]
async fn transient_faults_and_daily_quota_fail_over_over_real_http() {
    let list = built_in();
    let gemini = list.iter().find(|p| p.id == "gemini").unwrap().clone();
    let openai = list.iter().find(|p| p.id == "openai").unwrap().clone();
    let fault_seq: Arc<Mutex<Vec<FaultEntry>>> = Arc::new(Mutex::new(vec![
        (429, "application/json", r#"{"error":{"message":"limit","details":[{"retryDelay":"2s"}]}}"#),
        (500, "application/json", r#"{"error":{"message":"boom"}}"#),
        (503, "application/json", r#"{"error":{"message":"overloaded"}}"#),
        (502, "text/html", "<html>502 Bad Gateway</html>"),
    ]));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seq_clone = fault_seq.clone();
    tokio::spawn(async move {
        for _ in 0..4 {
            let Ok((mut s, _)) = listener.accept().await else {
                break;
            };
            let _ = read_request_key(&mut s).await;
            let (status, ctype, body) = seq_clone.lock().unwrap().remove(0);
            let resp = format!(
                "HTTP/1.1 {status} Status\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    let mut pool = InMemoryPool {
        keys: vec![KeyEntry::new("k1")],
        fallback: Some(openai.clone()),
        dont_switch: false,
        now_ms: 1_000_000,
        rested: Vec::new(),
    };
    let base_url = format!("http://{addr}/v1beta/models/");
    let err = route(
        &mut pool,
        &gemini,
        "k1".into(),
        |_| {},
        |_| {},
        |_| async {},
        |k| {
            let gemini = gemini.clone();
            let base_url = base_url.clone();
            let key_owned = k.to_owned();
            async move {
                let mut session = Session::open(SessionConfig {
                    provider: &gemini,
                    api_key: Secret::new(key_owned),
                    model: gemini.default_model.clone(),
                    base_url,
                    history: &[],
                    user: "hello",
                    media: &[],
                    tools_gemini: json!([]),
                })?;
                session.call("sys", Duration::from_secs(2), 1_000_000, None).await
            }
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(err, RouterError::SwitchService { to, .. } if to.id == "openai"));

    let now_ms = "2026-11-25T10:00:00Z".parse::<jiff::Timestamp>().unwrap().as_millisecond();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        for _ in 0..2 {
            let Ok((mut s, _)) = listener.accept().await else {
                break;
            };
            let key = read_request_key(&mut s).await;
            let (status, body) = if key == "daily-exhausted" {
                (
                    429,
                    r#"{"error":{"code":429,"message":"quota","details":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"},{"retryDelay":"1s"}]}}"#.to_owned(),
                )
            } else {
                (
                    200,
                    json!({ "candidates": [{ "content": { "role": "model", "parts": [{ "text": "Key 2 worked" }] }, "finishReason": "STOP" }] }).to_string(),
                )
            };
            let resp = format!(
                "HTTP/1.1 {status} Status\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    let mut pool = InMemoryPool {
        keys: vec![KeyEntry::new("daily-exhausted"), KeyEntry::new("fresh-key")],
        fallback: None,
        dont_switch: false,
        now_ms,
        rested: Vec::new(),
    };
    let mut waits = Vec::new();
    let base_url = format!("http://{addr}/v1beta/models/");
    let turn = route(
        &mut pool,
        &gemini,
        "daily-exhausted".into(),
        |_| {},
        |_| {},
        |d| {
            waits.push(d);
            async {}
        },
        |k| {
            let gemini = gemini.clone();
            let base_url = base_url.clone();
            let key_owned = k.to_owned();
            async move {
                let mut session = Session::open(SessionConfig {
                    provider: &gemini,
                    api_key: Secret::new(key_owned),
                    model: gemini.default_model.clone(),
                    base_url,
                    history: &[],
                    user: "hello",
                    media: &[],
                    tools_gemini: json!([]),
                })?;
                session.call("sys", Duration::from_secs(2), now_ms, Some("Africa/Lagos")).await
            }
        },
    )
    .await
    .unwrap();
    assert_eq!(turn.text, "Key 2 worked");
    assert!(waits.iter().all(|d| d.as_millis() < 1_000));
    assert_eq!(pool.rested[0].2, now_ms + 22 * 3_600_000);
}

#[tokio::test]
async fn stalled_body_timeout_retries_and_switches_key() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        for _ in 0..4 {
            let Ok((mut s, _)) = listener.accept().await else {
                break;
            };
            let _ = read_request_key(&mut s).await;
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n").await;
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
    let gemini = built_in().into_iter().find(|p| p.id == "gemini").unwrap();
    let mut pool = InMemoryPool {
        keys: vec![KeyEntry::new("k1")],
        fallback: None,
        dont_switch: false,
        now_ms: 0,
        rested: Vec::new(),
    };
    let base_url = format!("http://{addr}/v1beta/models/");
    let err = route(
        &mut pool,
        &gemini,
        "k1".into(),
        |_| {},
        |_| {},
        |_| async {},
        |k| {
            let gemini = gemini.clone();
            let base_url = base_url.clone();
            let key_owned = k.to_owned();
            async move {
                let mut session = Session::open(SessionConfig {
                    provider: &gemini,
                    api_key: Secret::new(key_owned),
                    model: gemini.default_model.clone(),
                    base_url,
                    history: &[],
                    user: "hello",
                    media: &[],
                    tools_gemini: json!([]),
                })?;
                session.call("sys", Duration::from_millis(80), 0, None).await
            }
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(err, RouterError::Failed(f) if f.offline && f.message.contains("took too long")));
}

#[test]
fn fallback_tracker_switches_per_provider_and_counts() {
    let tracker = FallbackTracker::new();
    assert!(!tracker.use_kotlin("gemini"));
    assert!(!tracker.use_kotlin("openai"));

    tracker.set_kotlin_override("openai", true);
    assert!(!tracker.use_kotlin("gemini"));
    assert!(tracker.use_kotlin("openai"));

    assert_eq!(tracker.record_fallback("openai"), 1);
    assert_eq!(tracker.record_fallback("openai"), 2);
    assert_eq!(tracker.record_fallback("gemini"), 1);
    let counts = tracker.counts();
    assert_eq!(counts.get("openai"), Some(&2));
    assert_eq!(counts.get("gemini"), Some(&1));

    tracker.set_kotlin_override("openai", false);
    assert!(!tracker.use_kotlin("openai"));
}

#[tokio::test]
async fn refused_connection_is_couldnt_reach_not_no_internet_p3r17() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let list = built_in();
    for id in ["gemini", "openai", "anthropic"] {
        let p = list.iter().find(|p| p.id == id).unwrap();
        let base_url =
            if id == "gemini" { format!("http://{addr}/v1beta/models/") } else { format!("http://{addr}/v1") };
        let mut session = Session::open(SessionConfig {
            provider: p,
            api_key: Secret::new("test-key".into()),
            model: p.default_model.clone(),
            base_url,
            history: &[],
            user: "hi",
            media: &[],
            tools_gemini: json!([]),
        })
        .unwrap();
        let err = session.call("sys", Duration::from_secs(10), 0, None).await.unwrap_err();
        assert!(err.offline, "{id}: must be offline");
        assert_eq!(err.code, 0, "{id}: code must be 0");
        assert_eq!(err.message, format!("Couldn't reach {}.", p.name), "{id}: wrong message");
    }
}

/// Made up, and with no telling shape: only knowing what was sent can take it out.
const PLAIN_KEY: &str = "made-up-key-q7Zt4mXvB2nRk9LsWd3F";

/// A stand-in that answers its one connection with `answer` (written as it is), then keeps it open for `stay`.
async fn one_answer(answer: String, stay: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut s, _) = listener.accept().await.unwrap();
        let mut buf = vec![0u8; 64 * 1024];
        let _ = s.read(&mut buf).await;
        let _ = s.write_all(answer.as_bytes()).await;
        let _ = s.flush().await;
        tokio::time::sleep(stay).await;
    });
    format!("http://{addr}")
}

fn session_at(base: &str, id: &str, key: &str) -> Session {
    let mut provider = built_in().into_iter().find(|p| p.id == id).unwrap();
    base.clone_into(&mut provider.base_url);
    Session::open(SessionConfig {
        provider: &provider,
        api_key: Secret::new(key.to_owned()),
        model: "m".into(),
        base_url: base.to_owned(),
        history: &[],
        user: "hi",
        media: &[],
        tools_gemini: json!([]),
    })
    .unwrap()
}

/// P3-R19: with no connection, nothing was sent, and that is said, so the phone may try its own way once. A request that
/// may have arrived, and an address the network policy refuses, never say so.
#[tokio::test]
async fn only_a_request_that_never_left_is_marked_not_sent_p3r19() {
    let idle = Duration::from_secs(5);
    // a server that breaks the TLS handshake
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            let mut buf = [0u8; 64];
            let _ = s.read(&mut buf).await;
            let _ = s.write_all(b"this is not TLS").await;
        }
    });
    let f = session_at(&format!("https://{addr}"), "openai", PLAIN_KEY).call("s", idle, 0, None).await.unwrap_err();
    assert!(f.not_sent && f.offline, "{f:?}");

    // nobody listens there
    let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let gone = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let f = session_at(&gone, "openai", PLAIN_KEY).call("s", idle, 0, None).await.unwrap_err();
    assert!(f.not_sent, "{f:?}");

    // it took the request and hung up, and it took the request and never answered
    let base = one_answer(String::new(), Duration::ZERO).await;
    let f = session_at(&base, "openai", PLAIN_KEY).call("s", idle, 0, None).await.unwrap_err();
    assert!(!f.not_sent && f.offline, "{f:?}");
    let base = one_answer(String::new(), Duration::from_secs(5)).await;
    let f = session_at(&base, "openai", PLAIN_KEY).call("s", Duration::from_millis(200), 0, None).await.unwrap_err();
    assert!(!f.not_sent && f.offline, "{f:?}");

    // an address that must never be used, by anybody
    for base in ["http://192.0.2.1:9", "not a url"] {
        let f = session_at(base, "openai", PLAIN_KEY).call("s", idle, 0, None).await.unwrap_err();
        assert!(!f.not_sent, "{base}: {f:?}");
    }
}

/// P3-R20: a key with no telling shape, quoted back in each way a failure can come.
#[tokio::test]
async fn a_quoted_key_is_never_in_what_is_said_p3r20() {
    let long = "words before it ".repeat(9);
    let http = |code: u16, body: &str| {
        format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
    };
    let bodies = [
        http(
            401,
            &json!({ "error": { "message": format!("{long}Incorrect API key provided: {PLAIN_KEY}") } }).to_string(),
        ),
        http(401, &json!({ "error": { "message": format!("bad key {}", &PLAIN_KEY[..15]) } }).to_string()),
        http(418, &format!("refused Bearer {PLAIN_KEY}")),
        http(200, &json!({ "error": { "code": 401, "message": format!("no such key {PLAIN_KEY}") } }).to_string()),
    ];
    for id in ["mistral", "anthropic", "gemini"] {
        for body in &bodies {
            let base = one_answer(body.clone(), Duration::ZERO).await + if id == "gemini" { "/" } else { "" };
            let f = session_at(&base, id, PLAIN_KEY).call("s", Duration::from_secs(5), 0, None).await.unwrap_err();
            for i in 0..=PLAIN_KEY.len() - 6 {
                assert!(!f.message.contains(&PLAIN_KEY[i..i + 6]), "{id}: a piece of the key is in: {}", f.message);
            }
        }
    }
}

fn sse(events: &[&str]) -> String {
    let body: String = events.iter().flat_map(|e| ["data: ", e, "\n\n"]).collect();
    // no length, and the connection stays open: only the events say when it's over
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n{body}")
}

/// P3-R21: a finished answer counts even when the server keeps the connection open.
#[tokio::test]
async fn a_finished_stream_isnt_waited_for_p3r21() {
    for end in ["[DONE]", r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#] {
        let base =
            one_answer(sse(&[r#"{"choices":[{"delta":{"content":"All done."}}]}"#, end]), Duration::from_secs(5)).await;
        let t = session_at(&base, "openai", PLAIN_KEY)
            .call_stream("s", Duration::from_millis(400), |_| true)
            .await
            .unwrap();
        assert_eq!(t.text, "All done.");
    }
}

/// P3-R21: neither Stop nor the length limit leaves a half-written tool call to run with its arguments missing.
#[tokio::test]
async fn a_tool_call_cut_in_half_is_never_run_p3r21() {
    let half = r#"{"choices":[{"delta":{"content":"Sending","tool_calls":[{"index":0,"id":"c","function":{"name":"send_message","arguments":"{\"to\":\"An"}}]}}]}"#;
    let more = r#"{"choices":[{"delta":{"content":" it"}}]}"#;
    let base = one_answer(sse(&[half, more]), Duration::from_secs(5)).await;
    let mut n = 0;
    let t = session_at(&base, "openai", PLAIN_KEY)
        .call_stream("s", Duration::from_secs(2), |_| {
            n += 1;
            n < 2
        })
        .await
        .unwrap();
    assert!(t.calls.is_empty(), "{:?}", t.calls);
    assert!(t.raw_content.get("tool_calls").is_none(), "{}", t.raw_content);

    let base =
        one_answer(sse(&[half, r#"{"choices":[{"delta":{},"finish_reason":"length"}]}"#, "[DONE]"]), Duration::ZERO)
            .await;
    let f =
        session_at(&base, "openai", PLAIN_KEY).call_stream("s", Duration::from_secs(2), |_| true).await.unwrap_err();
    assert!(f.message.contains("cut off"), "{f:?}");
}

/// P3-R21: once words were shown, a broken stream isn't tried again (they would be read aloud twice); before that, it is.
#[tokio::test]
async fn a_stream_that_breaks_after_words_were_shown_isnt_repeated_p3r21() {
    let base = one_answer(sse(&[r#"{"choices":[{"delta":{"content":"The meeting is"}}]}"#]), Duration::ZERO).await;
    let f =
        session_at(&base, "openai", PLAIN_KEY).call_stream("s", Duration::from_secs(2), |_| true).await.unwrap_err();
    assert_eq!(atlas_brain::pool::cause(f.code, f.offline, &f.message), atlas_brain::Cause::Other, "{f:?}");
    let base = one_answer(sse(&[r#"{"choices":[{"delta":{}}]}"#]), Duration::ZERO).await;
    let f =
        session_at(&base, "openai", PLAIN_KEY).call_stream("s", Duration::from_secs(2), |_| true).await.unwrap_err();
    assert_eq!(atlas_brain::pool::cause(f.code, f.offline, &f.message), atlas_brain::Cause::Passing, "{f:?}");
}

/// P3-R22: a raw line break or tab inside a tool's text is read as Android reads it, not turned into an empty call.
#[tokio::test]
async fn a_raw_line_break_in_a_tools_text_arrives_p3r22() {
    let call = |arguments: &str| {
        let body = json!({ "choices": [{ "message": { "tool_calls": [{ "id": "c", "function": { "name": "file_write", "arguments": arguments } }] } }] });
        atlas_brain::openai::parse_response("X", &body).unwrap().calls.remove(0)
    };
    let c = call("{\"text\":\"line one\nline\ttwo \\\"quoted\\\" \\n end\",\n \"n\": 1}");
    assert_eq!(c.args, json!({ "text": "line one\nline\ttwo \"quoted\" \n end", "n": 1 }));
    assert!(c.raw_args.is_none());
    assert_eq!(call("").args, json!({}));
    assert_eq!(call("{'text': 'x'}").raw_args.as_deref(), Some("{'text': 'x'}"), "handed on as it came");
}

/// 014-R5: cut off right after a tool's name, before its first argument. "Nothing written" isn't "no arguments needed".
#[tokio::test]
async fn a_tool_call_cut_before_its_first_argument_is_never_run_014r5() {
    let open_ai = |args: &str, end: &str| {
        let call = json!({"choices": [{"delta": {"content": "Sending", "tool_calls": [{"index": 0, "id": "c", "function": {"name": "send_message", "arguments": args}}]}}]});
        vec![call.to_string(), json!({"choices": [{"delta": {}, "finish_reason": end}]}).to_string(), "[DONE]".into()]
    };
    let claude = |args: &str, end: &str| {
        vec![
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "tool_use", "id": "c", "name": "send_message"}}).to_string(),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": args}}).to_string(),
            json!({"type": "message_delta", "delta": {"stop_reason": end}}).to_string(),
            json!({"type": "message_stop"}).to_string(),
        ]
    };
    let google = |end: &str| {
        vec![json!({"candidates": [{"content": {"parts": [{"functionCall": {"name": "send_message", "args": {}}}]}, "finishReason": end}]}).to_string()]
    };
    let cases = [
        ("openai", open_ai("", "length"), false),
        ("openai", open_ai(" ", "length"), false),
        ("mistral", open_ai("", "model_length"), false),
        ("anthropic", claude("", "max_tokens"), false),
        ("gemini", google("MAX_TOKENS"), false),
        // a tool that needs nothing, and one that was written to its end
        ("openai", open_ai("", "tool_calls"), true),
        ("openai", open_ai("{}", "length"), true),
        ("anthropic", claude("", "tool_use"), true),
        ("gemini", google("STOP"), true),
    ];
    for (id, events, runs) in cases {
        let refs: Vec<&str> = events.iter().map(String::as_str).collect();
        let base = one_answer(sse(&refs), Duration::ZERO).await + if id == "gemini" { "/" } else { "" };
        let r = session_at(&base, id, PLAIN_KEY).call_stream("s", Duration::from_secs(2), |_| true).await;
        match r {
            Ok(t) => assert!(runs && t.calls.len() == 1, "{id}: {:?} from {events:?}", t.calls),
            Err(f) => assert!(!runs && f.message.contains("cut off"), "{id}: {f:?} from {events:?}"),
        }
    }
}

/// 014-R5: the service's own end marker ends it at once, not when the line has been quiet for the whole idle limit.
#[tokio::test]
async fn the_end_marker_ends_the_wait_014r5() {
    let open_ai = [r#"{"choices":[{"delta":{"content":"All done."}}]}"#, "[DONE]"];
    let claude = [
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"All done."}}"#,
        r#"{"type":"message_stop"}"#,
    ];
    for (id, events) in [("openai", &open_ai), ("anthropic", &claude)] {
        let base = one_answer(sse(events), Duration::from_secs(30)).await;
        let mut s = session_at(&base, id, PLAIN_KEY);
        let t =
            tokio::time::timeout(Duration::from_secs(5), s.call_stream("s", Duration::from_secs(25), |_| true)).await;
        assert_eq!(t.expect("still waiting after the end").unwrap().text, "All done.", "{id}");
    }
}

/// 014-R5 (P3-R20 on a stream): an error that comes as an event doesn't say the key either.
#[tokio::test]
async fn a_key_quoted_in_an_error_event_isnt_said_014r5() {
    let said = format!("no such key {PLAIN_KEY}");
    let cases = [
        ("openai", json!({"error": {"code": 401, "message": said}}).to_string()),
        ("anthropic", json!({"type": "error", "error": {"message": said}}).to_string()),
    ];
    for (id, event) in cases {
        let base = one_answer(sse(&[&event]), Duration::ZERO).await;
        let f = session_at(&base, id, PLAIN_KEY).call_stream("s", Duration::from_secs(2), |_| true).await.unwrap_err();
        assert!(f.message.contains("no such key [key]"), "{id}: {}", f.message);
    }
}

/// 014-R6: a custom service's key can stand in its address. It's as secret as one in a header.
#[tokio::test]
async fn a_key_in_the_address_is_never_in_what_is_said_014r6() {
    const IN_ADDRESS: &str = "pretend-token-Hx83Kd02LmQw95Tz";
    let clean = |f: &atlas_brain::CallFailure, what: &str| {
        for i in 0..=IN_ADDRESS.len() - 8 {
            assert!(!f.message.contains(&IN_ADDRESS[i..i + 8]), "{what}: {}", f.message);
        }
        assert!(f.message.contains("[key]"), "{what}: {}", f.message);
    };
    let idle = Duration::from_secs(2);
    let quoted = json!({"error": {"code": 401, "message": format!("bad token {IN_ADDRESS}")}}).to_string();
    let http = |code: u16| {
        format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{quoted}", quoted.len())
    };
    for code in [401, 200] {
        let base = one_answer(http(code), Duration::ZERO).await + "/v1?token=" + IN_ADDRESS;
        let f = session_at(&base, "openai", PLAIN_KEY).call("s", idle, 0, None).await.unwrap_err();
        clean(&f, &format!("a {code}"));
    }
    let base = one_answer(sse(&[&quoted]), Duration::ZERO).await + "/v1?token=" + IN_ADDRESS;
    let f = session_at(&base, "openai", PLAIN_KEY).call_stream("s", idle, |_| true).await.unwrap_err();
    clean(&f, "an error event");
    // an address that isn't one is shown, without its key
    let bad = format!("ftp://api.example.test/v1?token={IN_ADDRESS}");
    let f = session_at(&bad, "openai", PLAIN_KEY).call("s", idle, 0, None).await.unwrap_err();
    clean(&f, "an address that can't be used");
}
