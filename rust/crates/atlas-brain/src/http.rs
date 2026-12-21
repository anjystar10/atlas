//! # HTTP transport for model providers
//!
//! Uses `atlas_core::http::client()` (one pooled rustls HTTP client per process), with three local safeguards that
//! match 0.12 behaviour and address the open foundation review items (`P2-R1`, `P2-R2`, `P2-R4`):
//!
//! - **Per-read idle timeout (`P2-R1`)**: wraps the wait for response headers and every body `chunk()` read in
//!   `tokio::time::timeout(idle, ...)`. Default is 120 s (matching `Providers.kt:290` and `Gemini.kt:141`).
//! - **Bounded, scrubbed 4xx body classification (`P2-R2`)**: reads at most [`MAX_ERROR_BODY_BYTES`] bytes of a
//!   non-2xx body so Gemini `400 API_KEY_INVALID` can be detected as a dead key, then scrubs key-shaped strings before
//!   building a [`CallFailure`]. Raw response bodies are never logged or returned directly.
//! - **Abort-on-drop cancellation (`P2-R4`)**: [`spawn_cancellable`] aborts the underlying task if the caller drops
//!   the returned handle/future (e.g., when the user taps Stop on a stream).

use std::time::Duration;

use atlas_core::http::reqwest::{self, header::RETRY_AFTER};
use serde_json::Value;

use crate::gemini;
use crate::pool::{CallFailure, daily_reset_ms, retry_hint};
use crate::sse::{SseEvent, SseParser};
use crate::types::explain_common;

/// Per-read idle timeout for model calls (matches `Providers.kt:290` and `Gemini.kt:141`).
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(120);
/// Maximum bytes read from an error response body (64 KiB).
pub const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;
/// Maximum bytes read from a successful JSON response body (16 MiB).
pub const MAX_RESPONSE_BODY_BYTES: usize = 16 * 1024 * 1024;

/// Reads a response body up to `max_bytes`, enforcing `idle` timeout per chunk read.
pub async fn read_body_bounded(
    mut resp: reqwest::Response,
    idle: Duration,
    max_bytes: usize,
    service: &str,
) -> Result<String, CallFailure> {
    let mut buf = Vec::new();
    loop {
        let next = tokio::time::timeout(idle, resp.chunk())
            .await
            .map_err(|_| CallFailure::new(format!("{service} took too long to answer."), 0, true, 0))?;
        let chunk =
            next.map_err(|_| CallFailure::new(format!("Couldn't reach {service}: connection dropped."), 0, true, 0))?;
        let Some(bytes) = chunk else {
            break;
        };
        if buf.len().saturating_add(bytes.len()) > max_bytes {
            return Err(CallFailure::new(format!("{service} sent back too large a reply."), 0, false, 0));
        }
        buf.extend_from_slice(&bytes);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Sends a JSON POST request through the shared pooled HTTP client and parses a JSON response.
/// Handles non-2xx error bodies (scrubbed, bounded) and detects Gemini daily quota resets when `is_gemini` is true.
pub async fn post_json(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    service: &str,
    is_gemini: bool,
    idle: Duration,
    now_ms: i64,
) -> Result<Value, CallFailure> {
    let client =
        atlas_core::http::client().map_err(|_| CallFailure::new(format!("Couldn't reach {service}."), 0, true, 0))?;
    let mut req = client.post(url).header("Content-Type", "application/json; charset=utf-8").body(body.to_string());
    for &(k, v) in headers {
        req = req.header(k, v);
    }
    let resp = tokio::time::timeout(idle, req.send())
        .await
        .map_err(|_| CallFailure::new(format!("{service} took too long to answer."), 0, true, 0))?
        .map_err(|e| {
            let offline = e.is_connect() || e.is_timeout() || e.is_request();
            let msg = if e.is_timeout() {
                format!("{service} took too long to answer.")
            } else {
                format!("No connection: {service} couldn't be reached.")
            };
            CallFailure::new(msg, e.status().map_or(0, |s| s.as_u16()), offline, 0)
        })?;

    let status = resp.status().as_u16();
    let retry_after_hdr = resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()).map(str::to_owned);

    if !(200..=299).contains(&status) {
        let err_body = read_body_bounded(resp, idle, MAX_ERROR_BODY_BYTES, service).await.unwrap_or_default();
        let wait = if is_gemini && status == 429 {
            let daily = daily_reset_ms(Some(&err_body), now_ms);
            if daily > 0 { daily } else { retry_hint(Some(&err_body), retry_after_hdr.as_deref()) }
        } else {
            retry_hint(Some(&err_body), retry_after_hdr.as_deref())
        };
        let msg = if is_gemini {
            gemini::explain(status, &err_body, now_ms)
        } else {
            explain_common(service, status, &err_body)
        };
        return Err(CallFailure::new(msg, status, false, wait));
    }

    let text = read_body_bounded(resp, idle, MAX_RESPONSE_BODY_BYTES, service).await?;
    serde_json::from_str::<Value>(&text)
        .map_err(|_| CallFailure::new(format!("{service} sent back something unreadable."), 0, false, 0))
}

/// Streams an SSE response chunk-by-chunk with per-read idle timeout, invoking `on_event` for each parsed event.
pub async fn post_sse(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    service: &str,
    idle: Duration,
    mut on_event: impl FnMut(SseEvent) -> bool,
) -> Result<(), CallFailure> {
    let client =
        atlas_core::http::client().map_err(|_| CallFailure::new(format!("Couldn't reach {service}."), 0, true, 0))?;
    let mut req = client
        .post(url)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Accept", "text/event-stream")
        .body(body.to_string());
    for &(k, v) in headers {
        req = req.header(k, v);
    }
    let mut resp = tokio::time::timeout(idle, req.send())
        .await
        .map_err(|_| CallFailure::new(format!("{service} took too long to answer."), 0, true, 0))?
        .map_err(|_| CallFailure::new(format!("No connection: {service} couldn't be reached."), 0, true, 0))?;

    let status = resp.status().as_u16();
    let retry_after_hdr = resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()).map(str::to_owned);
    if !(200..=299).contains(&status) {
        let err_body = read_body_bounded(resp, idle, MAX_ERROR_BODY_BYTES, service).await.unwrap_or_default();
        let wait = retry_hint(Some(&err_body), retry_after_hdr.as_deref());
        let msg = explain_common(service, status, &err_body);
        return Err(CallFailure::new(msg, status, false, wait));
    }

    let mut parser = SseParser::new();
    loop {
        let next = tokio::time::timeout(idle, resp.chunk())
            .await
            .map_err(|_| CallFailure::new(format!("{service} took too long to answer."), 0, true, 0))?;
        let chunk =
            next.map_err(|_| CallFailure::new(format!("Couldn't reach {service}: connection dropped."), 0, true, 0))?;
        let Some(bytes) = chunk else {
            break;
        };
        let events = parser
            .push(&bytes)
            .map_err(|_| CallFailure::new(format!("{service} sent back an oversized stream event."), 0, false, 0))?;
        for ev in events {
            if !on_event(ev) {
                return Ok(());
            }
        }
    }
    let tail = parser
        .finish()
        .map_err(|_| CallFailure::new(format!("{service} sent back an oversized stream event."), 0, false, 0))?;
    for ev in tail {
        if !on_event(ev) {
            break;
        }
    }
    Ok(())
}

/// Abort-on-drop guard for background provider tasks (local mitigation for `P2-R4`).
pub struct CancelGuard {
    handle: tokio::task::AbortHandle,
}

impl CancelGuard {
    /// Creates a guard wrapping `handle`.
    pub fn new(handle: tokio::task::AbortHandle) -> Self {
        Self { handle }
    }

    /// Cancels the underlying task immediately.
    pub fn cancel(&self) {
        self.handle.abort();
    }
}

impl Drop for CancelGuard {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn idle_timeout_catches_stalled_response_body() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut s, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n").await;
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        });
        let err = post_json(
            &format!("http://{addr}/test"),
            &[],
            &serde_json::json!({}),
            "StandIn",
            false,
            Duration::from_millis(150),
            0,
        )
        .await
        .unwrap_err();
        assert!(err.offline);
        assert!(err.message.contains("took too long"));
    }

    #[tokio::test]
    async fn handles_429_500_503_html_malformed_and_400_bad_key() {
        let cases: Vec<(u16, &str, &str, bool)> = vec![
            (429, "Retry-After: 7\r\n", r#"{"error":{"message":"rate limit"}}"#, false),
            (500, "", "internal error", false),
            (503, "", "overloaded", false),
            (200, "", "<html><body>Sign in</body></html>", false),
            (200, "", "{not-json", false),
            (400, "", r#"{"error":{"message":"API key not valid: AIzaSyLeaked123"}}"#, true),
        ];

        for (status, extra_hdr, body, is_gemini) in cases {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let body_owned = body.to_owned();
            let extra_owned = extra_hdr.to_owned();
            tokio::spawn(async move {
                if let Ok((mut s, _)) = listener.accept().await {
                    let mut buf = [0u8; 2048];
                    let _ = s.read(&mut buf).await;
                    let resp = format!(
                        "HTTP/1.1 {status} Status\r\n{extra_owned}Content-Length: {}\r\n\r\n{body_owned}",
                        body_owned.len()
                    );
                    let _ = s.write_all(resp.as_bytes()).await;
                }
            });
            let err = post_json(
                &format!("http://{addr}/test"),
                &[],
                &serde_json::json!({}),
                "Gemini",
                is_gemini,
                Duration::from_secs(2),
                0,
            )
            .await
            .unwrap_err();
            if status == 429 {
                assert_eq!(err.code, 429);
                assert_eq!(err.retry_after_ms, 7_000);
            } else if status == 500 || status == 503 {
                assert_eq!(err.code, status);
            } else if status == 200 {
                assert!(err.message.contains("unreadable"), "got: {}", err.message);
            } else if status == 400 {
                assert_eq!(err.code, 400);
                assert!(!err.message.contains("AIzaSyLeaked123"));
            }
        }
    }

    #[tokio::test]
    async fn streams_sse_events_from_stand_in() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut s, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let payload = "data: {\"delta\":\"Hi\"}\n\ndata: [DONE]\n\n";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = s.write_all(resp.as_bytes()).await;
            }
        });
        let mut got = Vec::new();
        post_sse(
            &format!("http://{addr}/stream"),
            &[],
            &serde_json::json!({}),
            "OpenAI",
            Duration::from_secs(2),
            |ev| {
                got.push(ev.data);
                true
            },
        )
        .await
        .unwrap();
        assert_eq!(got, vec![r#"{"delta":"Hi"}"#, "[DONE]"]);
    }
}
