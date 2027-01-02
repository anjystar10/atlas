//! # HTTP transport for model providers
//!
//! Uses `atlas_core::http` (one pooled rustls HTTP client per process, plus `70d4301`'s `send_idle`, `next_chunk_idle`,
//! `read_text_idle`, and `read_error_body_scrubbed` helpers addressing `P2-R1` and `P2-R2`):
//!
//! - **HTTPS-only & same-origin redirects (`P3-R1`)**: validates every URL with `reqwest::Url` before sending
//!   (refusing non-`https` except exact host `127.0.0.1`) and builds requests through `atlas_core::http::post(url)`
//!   (pulled from `b4746fd`), which binds the builder to the checked URL and refuses cross-origin/downgrade redirects.
//! - **Per-read idle timeout (`P2-R1`)**: delegates waiting for response headers and every body chunk to
//!   `atlas_core::http::{send_idle, next_chunk_idle, read_text_idle}`. Default is 120 s (matching `Providers.kt:290`
//!   and `Gemini.kt:141`).
//! - **Bounded, scrubbed 4xx body prefix (`P2-R2`, `P3-R13` H10)**: reads the first [`MAX_ERROR_BODY_BYTES`] bytes of a
//!   non-2xx body (never discarding an oversized body as empty) so Gemini `400 API_KEY_INVALID` can be detected even on
//!   padded responses without ever logging or returning a raw secret.
//! - **Sent or not sent (`P3-R19`)**: a request that never got a connection (a certificate refused, no CA files, a Wi-Fi that
//!   needs a proxy) comes back marked `not_sent`, so the phone can let its Kotlin code try once; anything that may have
//!   reached the server never is.
//! - **Abort-on-drop cancellation (`P2-R4`)**: `atlas_core::rt::run` aborts on drop; [`CancelGuard`] remains as
//!   an explicit cancellation handle for spawned streaming tasks.

use std::time::Duration;

use atlas_core::http::SendError;
use atlas_core::http::reqwest::{
    self,
    header::{CONTENT_TYPE, RETRY_AFTER},
};
use atlas_core::{Kind, echo};
use serde_json::Value;

use crate::gemini;
use crate::pool::{CallFailure, daily_reset_ms, retry_hint};
use crate::sse::{SseEvent, SseParser};
use crate::types::explain_common;

/// Per-read idle timeout for model calls (matches `Providers.kt:290` and `Gemini.kt:141`).
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(120);
/// Maximum bytes read from an error response body (64 KiB and a little).
/// A little more than [`echo::LIMIT`], so the cut that is made is [`echo::mask`]'s own, never through a key.
pub const MAX_ERROR_BODY_BYTES: usize = echo::LIMIT + 4096;
/// Maximum bytes read from a successful JSON response body (16 MiB).
pub const MAX_RESPONSE_BODY_BYTES: usize = 16 * 1024 * 1024;

/// Validates `url` with `reqwest::Url` under the phone's network policy before any send (`P3-R1`, `P3-R2`).
///
/// - Unparsable URLs, schemes other than `http`/`https`, or missing hosts return an invalid-address error
///   with `offline: false`.
/// - Plain `http://` to any host other than exact `127.0.0.1` is refused before sending with
///   `"Couldn't reach {service}: Cleartext HTTP traffic to {host} not permitted"` and `offline: true`.
pub fn validate_url(url: &str, service: &str) -> Result<reqwest::Url, CallFailure> {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return Err(invalid_address(url, service));
    };
    let scheme = parsed.scheme();
    let Some(host) = parsed.host_str() else {
        return Err(invalid_address(url, service));
    };
    if scheme != "http" && scheme != "https" {
        return Err(invalid_address(url, service));
    }
    if scheme == "http" && host != atlas_core::http::LOOPBACK_HOST {
        return Err(CallFailure::new(
            format!("Couldn't reach {service}: Cleartext HTTP traffic to {host} not permitted"),
            0,
            true,
            0,
        ));
    }
    Ok(parsed)
}

async fn is_dns_failure(parsed: &reqwest::Url) -> bool {
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let bare = host.trim_matches(['[', ']']);
    if bare.parse::<std::net::IpAddr>().is_ok() {
        return false;
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    let host_owned = bare.to_owned();
    let lookup = tokio::task::spawn_blocking(move || {
        use std::net::ToSocketAddrs;
        (host_owned.as_str(), port).to_socket_addrs().is_ok_and(|mut it| it.next().is_some())
    });
    !matches!(tokio::time::timeout(Duration::from_secs(2), lookup).await, Ok(Ok(true)))
}

fn map_transport_failure(f: &atlas_core::Failure, service: &str, body_phase: bool, dns_failed: bool) -> CallFailure {
    match &f.kind {
        Kind::TimedOut => CallFailure::new(format!("{service} took too long to answer."), 0, true, 0),
        Kind::TooBig => CallFailure::new(format!("{service} sent back too large a reply."), 0, false, 0),
        Kind::PermissionDenied(what) => {
            // `atlas_core::http::cleartext_refused` uses "plain HTTP to <host> (Atlas only sends over HTTPS)".
            let host = what
                .strip_prefix("plain HTTP to ")
                .and_then(|s| s.split(" (").next())
                .filter(|s| !s.is_empty())
                .unwrap_or("?");
            CallFailure::new(
                format!("Couldn't reach {service}: Cleartext HTTP traffic to {host} not permitted"),
                0,
                true,
                0,
            )
        }
        Kind::Bug => CallFailure::new(format!("Couldn't reach {service}."), 0, false, 0),
        Kind::Offline if !body_phase && dns_failed => CallFailure::new("No internet connection.", 0, true, 0),
        Kind::Offline if !body_phase => CallFailure::new(format!("Couldn't reach {service}."), 0, true, 0),
        _ if body_phase => CallFailure::new(format!("Couldn't reach {service}: connection dropped."), 0, true, 0),
        _ if dns_failed => CallFailure::new("No internet connection.", 0, true, 0),
        _ => CallFailure::new(format!("Couldn't reach {service}."), 0, true, 0),
    }
}

/// Maps a failed send (`P3-R19`): nothing left this device when there was no connection, and an address the network policy
/// refuses is refused for every way of sending, so that one is never handed on.
async fn map_send_error(e: SendError, parsed: &reqwest::Url, service: &str) -> CallFailure {
    let (f, sent) = match e {
        SendError::NotSent(f) => (f, false),
        SendError::Sent(f) => (f, true),
    };
    let dns = matches!(f.kind, Kind::Offline) && is_dns_failure(parsed).await;
    let policy = matches!(f.kind, Kind::PermissionDenied(_));
    let mapped = map_transport_failure(&f, service, false, dns);
    if sent || policy { mapped } else { mapped.nothing_sent() }
}

/// Maps a request that couldn't even be started (the client didn't build): nothing was sent.
fn map_unstarted(f: &atlas_core::Failure, service: &str) -> CallFailure {
    let mapped = map_transport_failure(f, service, false, false);
    if matches!(f.kind, Kind::PermissionDenied(_)) { mapped } else { mapped.nothing_sent() }
}

/// What is secret in a request: the values in `headers` that are a key (`P3-R20`), and what the address holds (014-R6).
pub(crate) fn sent_keys(url: &str, headers: &[(&str, &str)]) -> Vec<String> {
    let secret = |k: &str| ["authorization", "x-api-key", "x-goog-api-key"].iter().any(|n| k.eq_ignore_ascii_case(n));
    let mut keys: Vec<String> = headers.iter().filter(|(k, _)| secret(k)).map(|&(_, v)| v.to_owned()).collect();
    keys.extend(echo::in_address(url));
    keys
}

/// The same, as the masks take them.
pub(crate) fn refs(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

/// An address Atlas can't use, as it's shown: without the key in it.
fn invalid_address(url: &str, service: &str) -> CallFailure {
    let shown = echo::mask(url, &refs(&echo::in_address(url)));
    CallFailure::new(format!("The address for {service} isn't valid: {shown}"), 0, false, 0)
}

/// Reads up to the first `max_bytes` of an error response body (preserving the prefix when larger than `max_bytes`,
/// `P3-R13` H10) with `idle` timeout per chunk, and takes out the `keys` that were sent (`P3-R20`) and key-shaped strings.
pub async fn read_error_body_prefix_scrubbed(
    mut resp: reqwest::Response,
    idle: Duration,
    max_bytes: usize,
    service: &str,
    keys: &[&str],
) -> String {
    let mut buf = Vec::new();
    while buf.len() < max_bytes {
        let Ok(Some(chunk)) = atlas_core::http::next_chunk_idle(&mut resp, idle, service).await else {
            break;
        };
        let remaining = max_bytes - buf.len();
        if chunk.len() >= remaining {
            buf.extend_from_slice(&chunk[..remaining]);
            break;
        }
        buf.extend_from_slice(&chunk);
    }
    let text = String::from_utf8_lossy(&buf);
    atlas_core::scrub::scrub(&echo::mask(&text, keys)).into_owned()
}

#[allow(clippy::too_many_arguments)]
/// Shared non-2xx handler for both [`post_json`] and [`post_sse`] (`P3-R7`).
async fn handle_http_error(
    resp: reqwest::Response,
    service: &str,
    is_gemini: bool,
    idle: Duration,
    now_ms: i64,
    zone: Option<&str>,
    keys: &[&str],
) -> CallFailure {
    let status = resp.status().as_u16();
    let retry_after_hdr = resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let err_body = read_error_body_prefix_scrubbed(resp, idle, MAX_ERROR_BODY_BYTES, service, keys).await;
    let wait = if is_gemini && status == 429 {
        let daily = daily_reset_ms(Some(&err_body), now_ms);
        if daily > 0 { daily } else { retry_hint(Some(&err_body), retry_after_hdr.as_deref()) }
    } else {
        retry_hint(Some(&err_body), retry_after_hdr.as_deref())
    };
    let msg = if is_gemini {
        gemini::explain_in_zone(status, &err_body, now_ms, zone)
    } else {
        explain_common(service, status, &err_body)
    };
    // again, now that JSON's own escapes are undone
    CallFailure::new(echo::mask(&msg, keys), status, false, wait).refused_with(&err_body)
}

/// Reads a response body up to `max_bytes`, enforcing `idle` timeout per chunk read via `atlas_core::http`.
pub async fn read_body_bounded(
    resp: reqwest::Response,
    idle: Duration,
    max_bytes: usize,
    service: &str,
) -> Result<String, CallFailure> {
    atlas_core::http::read_text_idle(resp, idle, max_bytes, service)
        .await
        .map_err(|f| map_transport_failure(&f, service, true, false))
}

/// Sends a JSON POST request through the shared pooled HTTP client and parses a JSON response.
/// Validates the URL, refuses cleartext except `127.0.0.1`, refuses cross-origin redirects (`P3-R1`),
/// handles non-2xx error bodies (prefix-capped, scrubbed) and detects Gemini daily quota resets when `is_gemini`.
#[allow(clippy::too_many_arguments)]
pub async fn post_json(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    service: &str,
    is_gemini: bool,
    idle: Duration,
    now_ms: i64,
    zone: Option<&str>,
) -> Result<Value, CallFailure> {
    let parsed = validate_url(url, service)?;
    let keys = sent_keys(url, headers);
    let mut req = atlas_core::http::post(parsed.as_str())
        .map_err(|f| map_unstarted(&f, service))?
        .header("Content-Type", "application/json; charset=utf-8")
        .body(body.to_string());
    for &(k, v) in headers {
        req = req.header(k, v);
    }
    let resp = match atlas_core::http::try_send_idle(req, idle, service).await {
        Ok(r) => r,
        Err(e) => return Err(map_send_error(e, &parsed, service).await),
    };

    let status = resp.status().as_u16();
    if !(200..=299).contains(&status) {
        return Err(handle_http_error(resp, service, is_gemini, idle, now_ms, zone, &refs(&keys)).await);
    }

    let text = read_body_bounded(resp, idle, MAX_RESPONSE_BODY_BYTES, service).await?;
    let mut answer = serde_json::from_str::<Value>(&text)
        .map_err(|_| CallFailure::new(format!("{service} sent back something unreadable."), 0, false, 0))?;
    echo::mask_error(&mut answer, &refs(&keys));
    Ok(answer)
}

/// Streams an SSE response chunk-by-chunk with per-read idle timeout, invoking `on_event` for each parsed event.
/// Uses the same URL guard, redirect policy (`P3-R1`), and non-2xx error handler (`P3-R7`) as [`post_json`].
#[allow(clippy::too_many_arguments)]
pub async fn post_sse(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    service: &str,
    is_gemini: bool,
    idle: Duration,
    now_ms: i64,
    zone: Option<&str>,
    mut on_event: impl FnMut(SseEvent) -> bool,
) -> Result<(), CallFailure> {
    let parsed = validate_url(url, service)?;
    let keys = sent_keys(url, headers);
    let mut req = atlas_core::http::post(parsed.as_str())
        .map_err(|f| map_unstarted(&f, service))?
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Accept", "text/event-stream")
        .body(body.to_string());
    for &(k, v) in headers {
        req = req.header(k, v);
    }
    let mut resp = match atlas_core::http::try_send_idle(req, idle, service).await {
        Ok(r) => r,
        Err(e) => return Err(map_send_error(e, &parsed, service).await),
    };

    let status = resp.status().as_u16();
    if !(200..=299).contains(&status) {
        return Err(handle_http_error(resp, service, is_gemini, idle, now_ms, zone, &refs(&keys)).await);
    }

    let mut parser = SseParser::new();
    while let Some(bytes) = atlas_core::http::next_chunk_idle(&mut resp, idle, service)
        .await
        .map_err(|f| map_transport_failure(&f, service, true, false))?
    {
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

/// Opens a line to the service at `url` ahead of a request, so the next one finds it ready (board R42): a bare `HEAD /`, with no key, no
/// path and nothing of what he says. `true` when the service answered, whatever it said.
pub async fn warm(url: &str) -> bool {
    let Ok(mut at) = validate_url(url, "the service") else { return false };
    at.set_path("/");
    at.set_query(None);
    let Ok(req) = atlas_core::http::request(reqwest::Method::HEAD, at.as_str()) else { return false };
    atlas_core::http::try_send_idle(req, Duration::from_secs(8), "the service").await.is_ok()
}

/// How an answer that was asked for bit by bit came.
pub enum Heard {
    /// The service sent it whole after all.
    Whole(Value),
    /// As events, each given to the caller.
    Events,
}

/// The longest line or event of an answer: a picture's or a long file's worth of a tool call comes as one.
const MAX_EVENT_BYTES: usize = 4 * 1024 * 1024;

/// How much may pass by in one answer. Far more than any real one: a service sends up to half a kilobyte of wrapping with
/// every word, and some send their thinking twice, so a long answer passes 16 MB while its words are a few hundred
/// kilobytes (ONE-R4). What is *kept* has its own, smaller limit (`crate::stream`); this one only ends what never ends.
const MAX_STREAM_BYTES: usize = 512 * 1024 * 1024;

/// A service's "I'm still here", which isn't a word of the answer.
fn is_ping(data: &str) -> bool {
    let Some(rest) = data.trim_start().strip_prefix('{') else { return false };
    let Some(rest) = rest.trim_start().strip_prefix("\"type\"") else { return false };
    rest.trim_start().strip_prefix(':').is_some_and(|r| r.trim_start().starts_with("\"ping\""))
}

/// Sends a request whose answer may come as events, and gives `each` the data of every one until it says that was the last
/// (`Ok(true)`): a service may leave the line open after its last word. One that only says "still here" for `idle` counts
/// as silent. The same as the phone's `Providers.ask` and `Sse.read`, with this module's address and key rules.
#[allow(clippy::too_many_arguments)]
pub async fn post_events(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    service: &str,
    is_gemini: bool,
    idle: Duration,
    now_ms: i64,
    zone: Option<&str>,
    mut each: impl FnMut(&str) -> Result<bool, CallFailure>,
) -> Result<Heard, CallFailure> {
    let parsed = validate_url(url, service)?;
    let keys = sent_keys(url, headers);
    let mut req = atlas_core::http::post(parsed.as_str())
        .map_err(|f| map_unstarted(&f, service))?
        .header("Content-Type", "application/json; charset=utf-8")
        .body(body.to_string());
    for &(k, v) in headers {
        req = req.header(k, v);
    }
    let mut resp = match atlas_core::http::try_send_idle(req, idle, service).await {
        Ok(r) => r,
        Err(e) => return Err(map_send_error(e, &parsed, service).await),
    };
    let status = resp.status().as_u16();
    if !(200..=299).contains(&status) {
        return Err(handle_http_error(resp, service, is_gemini, idle, now_ms, zone, &refs(&keys)).await);
    }
    let kind = resp.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if !kind.contains("event-stream") {
        let text = read_body_bounded(resp, idle, MAX_RESPONSE_BODY_BYTES, service).await?;
        let mut answer = serde_json::from_str::<Value>(&text)
            .map_err(|_| CallFailure::new(format!("{service} sent back something unreadable."), 0, false, 0))?;
        echo::mask_error(&mut answer, &refs(&keys));
        return Ok(Heard::Whole(answer));
    }

    let too_big = || CallFailure::new(format!("{service} sent back too large a reply."), 0, false, 0);
    let mut parser = SseParser::with_limits(MAX_EVENT_BYTES, MAX_EVENT_BYTES);
    let mut heard = tokio::time::Instant::now();
    let mut total = 0_usize;
    loop {
        let chunk = atlas_core::http::next_chunk_idle(&mut resp, idle, service)
            .await
            .map_err(|f| map_transport_failure(&f, service, true, false))?;
        // at the end, an event without its closing empty line still counts; half of one can't be read, and is left out
        let bytes = chunk.as_deref().unwrap_or(b"\n\n");
        total = total.saturating_add(bytes.len());
        if total > MAX_STREAM_BYTES {
            return Err(too_big());
        }
        for ev in parser.push(bytes).map_err(|_| too_big())? {
            if !is_ping(&ev.data) {
                heard = tokio::time::Instant::now();
            }
            if each(&ev.data)? {
                return Ok(Heard::Events);
            }
        }
        if chunk.is_none() {
            return Ok(Heard::Events);
        }
        if heard.elapsed() > idle {
            return Err(CallFailure::new(format!("{service} took too long to answer."), 0, true, 0));
        }
    }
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
            None,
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
                None,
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
            false,
            Duration::from_secs(2),
            0,
            None,
            |ev| {
                got.push(ev.data);
                true
            },
        )
        .await
        .unwrap();
        assert_eq!(got, vec![r#"{"delta":"Hi"}"#, "[DONE]"]);
    }

    #[tokio::test]
    async fn refused_connection_reports_couldnt_reach_not_no_internet() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let err = post_json(
            &format!("http://{addr}/test"),
            &[],
            &serde_json::json!({}),
            "StandIn",
            false,
            Duration::from_secs(10),
            0,
            None,
        )
        .await
        .unwrap_err();
        assert!(err.offline);
        assert_eq!(err.code, 0);
        assert_eq!(err.message, "Couldn't reach StandIn.");
    }

    #[tokio::test]
    async fn dns_failure_reports_no_internet_connection() {
        let err = post_json(
            "https://nonexistent.invalid/v1/chat/completions",
            &[],
            &serde_json::json!({}),
            "OpenAI",
            false,
            Duration::from_secs(5),
            0,
            None,
        )
        .await
        .unwrap_err();
        assert!(err.offline);
        assert_eq!(err.code, 0);
        assert_eq!(err.message, "No internet connection.");
    }
}
