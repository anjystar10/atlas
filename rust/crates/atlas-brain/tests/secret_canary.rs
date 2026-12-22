//! Secret-canary tests (ARCHITECTURE §2.5).
//!
//! Uses a **raw non-scrubbing** tracing subscriber (`P3-R14`) so any unredacted secret emitted by `atlas-brain`
//! or `atlas-core::http` immediately fails the test. Plants distinct fake provider keys and verifies ZERO of them
//! survive into any `Debug` output, `CallFailure`, `KeyEntry.problem`, HTTP error explanation, or raw log event.

#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_brain::http::{post_json, post_sse};
use atlas_brain::pool::{CallFailure, KeyEntry, apply_rest};
use atlas_brain::{gemini, types};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const CANARIES: &[&str] = &[
    "AIzaSyCanarySecret999999",
    "sk-ant-api03-CanarySecret888888",
    "sk-proj-CanarySecret777777",
    "gsk_CanarySecret666666",
    "xai-CanarySecret555555",
    "sk-ab****yz",
];

fn assert_no_canary(haystack: &str, context: &str) {
    for c in CANARIES {
        assert!(!haystack.contains(c), "canary {c} leaked in {context}: {haystack}");
    }
}

#[derive(Default)]
struct RawCaptureVisitor(String);

impl tracing::field::Visit for RawCaptureVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write;
        let _ = write!(self.0, "{}={value:?} ", field.name());
    }
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.0.push_str(field.name());
        self.0.push('=');
        self.0.push_str(value);
        self.0.push(' ');
    }
}

/// Intentionally does NOT scrub captured events: catches real leaks in library tracing calls.
struct RawCaptureSubscriber(Arc<Mutex<Vec<String>>>);

impl tracing::Subscriber for RawCaptureSubscriber {
    fn enabled(&self, _metadata: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _span: &tracing::span::Id, _values: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut visitor = RawCaptureVisitor::default();
        event.record(&mut visitor);
        if let Ok(mut lines) = self.0.lock() {
            lines.push(visitor.0);
        }
    }
    fn enter(&self, _span: &tracing::span::Id) {}
    fn exit(&self, _span: &tracing::span::Id) {}
}

#[tokio::test]
async fn planted_secrets_never_leak_in_errors_debug_or_raw_logs() {
    let logs = Arc::new(Mutex::new(Vec::<String>::new()));
    let subscriber = RawCaptureSubscriber(logs.clone());
    let _guard = tracing::subscriber::set_default(subscriber);

    for &canary in CANARIES {
        let mut entry = KeyEntry::new(canary);
        assert_no_canary(&format!("{entry:?}"), "KeyEntry::Debug");

        let f = CallFailure::new(format!("bad key {canary}"), 401, false, 0);
        assert_no_canary(&f.message, "CallFailure::message");
        assert_no_canary(&format!("{f:?}"), "CallFailure::Debug");

        let echoed_body = json!({ "error": { "message": format!("Invalid API key provided: {canary}") } }).to_string();
        let g = gemini::explain_in_zone(400, &echoed_body, 0, Some("Africa/Lagos"));
        assert_no_canary(&g, "gemini::explain_in_zone");

        let o = types::explain_common("OpenAI", 401, &echoed_body);
        assert_no_canary(&o, "types::explain_common");

        apply_rest(&mut entry, 401, &format!("refused {canary}"), 0, 0);
        assert_no_canary(&entry.problem, "KeyEntry::problem");
        assert_no_canary(&format!("{entry:?}"), "KeyEntry::Debug after rest");
    }

    // Drive real HTTP error paths across both post_json and post_sse echoing every canary.
    for status in [400u16, 401, 403, 429, 500] {
        let echoed = CANARIES.join(" ");
        let body = json!({ "error": { "message": format!("echo {echoed}") } }).to_string();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let body_clone = body.clone();
        tokio::spawn(async move {
            for _ in 0..2 {
                if let Ok((mut s, _)) = listener.accept().await {
                    let mut buf = [0u8; 2048];
                    let _ = s.read(&mut buf).await;
                    let resp = format!(
                        "HTTP/1.1 {status} Status\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body_clone}",
                        body_clone.len()
                    );
                    let _ = s.write_all(resp.as_bytes()).await;
                }
            }
        });
        let err = post_json(
            &format!("http://{addr}/test"),
            &[("x-goog-api-key", CANARIES[0])],
            &json!({}),
            "Gemini",
            true,
            Duration::from_secs(2),
            0,
            Some("Africa/Lagos"),
        )
        .await
        .unwrap_err();
        assert_no_canary(&err.message, &format!("post_json HTTP {status} error"));

        let err = post_sse(
            &format!("http://{addr}/stream"),
            &[("x-goog-api-key", CANARIES[0])],
            &json!({}),
            "Gemini",
            true,
            Duration::from_secs(2),
            0,
            Some("Africa/Lagos"),
            |_| true,
        )
        .await
        .unwrap_err();
        assert_no_canary(&err.message, &format!("post_sse HTTP {status} error"));
    }

    // Drive cleartext refusal logging path in atlas-core::http as well.
    let err = post_json(
        "http://evil.example.com/v1/chat/completions",
        &[("Authorization", &format!("Bearer {}", CANARIES[2]))],
        &json!({}),
        "OpenAI",
        false,
        Duration::from_secs(2),
        0,
        None,
    )
    .await
    .unwrap_err();
    assert_no_canary(&err.message, "cleartext refusal error");

    for line in logs.lock().unwrap().iter() {
        assert_no_canary(line, "raw tracing log");
    }
}

#[test]
fn r12_scrub_vectors_match_secrets_test_kt() {
    assert_eq!(
        types::explain_common(
            "DeepSeek",
            401,
            r#"{"error":{"message":"Authentication Fails, Your api key: ****abcd is invalid"}}"#
        ),
        "DeepSeek turned the key down: Authentication Fails, Your api key: [key] is invalid"
    );
    assert_eq!(
        types::explain_common(
            "OpenAI",
            401,
            r#"{"error":{"message":"Incorrect API key provided: sk-ab12************************wxyz. You can find your API key at https://platform.openai.com/account/api-keys."}}"#
        ),
        "OpenAI turned the key down: Incorrect API key provided: [key]. You can find your API key at https://platform.openai.com/account/api-keys."
    );
    assert_eq!(atlas_core::scrub::scrub("Invalid API key: gsk_abcdefgh1234"), "Invalid API key: [key]");
    assert_eq!(
        atlas_core::scrub::scrub("API key AIzaSyA-abcdefghijklmnopqrstu is invalid"),
        "API key [key] is invalid"
    );
    for same in [
        "API key not valid. Please pass a valid API key.",
        "invalid x-api-key",
        "skip the risk-free sk- path",
        "press_keys failed",
    ] {
        assert_eq!(atlas_core::scrub::scrub(same), same, "{same}");
    }
}
