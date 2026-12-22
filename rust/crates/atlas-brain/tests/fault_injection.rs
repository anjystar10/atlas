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
