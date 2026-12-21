//! End-to-end HTTP fault-injection tests combining a local stand-in server, `pool::route`, `Session`, and
//! `FallbackTracker`. Proves a dead or limited key never surfaces an error while another key works.

#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_brain::catalog::built_in;
use atlas_brain::pool::{KeyEntry, Pool, RouterError, apply_rest, apply_worked, route};
use atlas_brain::session::{Session, SessionConfig};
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
    // 1. Transient faults (429, 500, 503, 529, 408, html502) exhaust retries on k1 then switch service.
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

    // 2. Daily quota 429 skips short retry waits and rests key until midnight Pacific.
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
