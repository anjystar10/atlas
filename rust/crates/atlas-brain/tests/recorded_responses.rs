//! Recorded provider responses mirroring `tools/deep/stub.py` and `tools/mock_gemini.py`.
//!
//! Proves all three dialects (Gemini, OpenAI, Anthropic) handle ok, markdown, long replies, 429, 500, 503/529,
//! 400key, 403, html502, malformed JSON, empty/blocked replies, max-tokens, tool calls, thought-signature round
//! trips, and SSE streaming with mid-stream cancellation.

#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_brain::Style;
use atlas_brain::catalog::built_in;
use atlas_brain::http::CancelGuard;
use atlas_brain::session::{Session, SessionConfig};
use atlas_brain::tools::default_phone_tools;
use atlas_core::Secret;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const MD: &str = "**Bold**, _italic_, `code` and a [link](https://example.com).\n\n\
| Day | Plan |\n|---|---|\n| Mon | Gym |\n| Tue | Read |\n\n\
- Unicode: Ἀθηνᾶ, 漢字, العربية, עברית, हिन्दी";

async fn read_http_request(stream: &mut tokio::net::TcpStream) -> (String, Value) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut tmp).await.unwrap();
        if n == 0 {
            return (String::new(), Value::Null);
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
    }
    let headers = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let content_len = headers
        .lines()
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            if k.eq_ignore_ascii_case("content-length") { v.trim().parse::<usize>().ok() } else { None }
        })
        .unwrap_or(0);
    while buf.len() < header_end + content_len {
        let n = stream.read(&mut tmp).await.unwrap();
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let req_line = headers.lines().next().unwrap_or("").to_owned();
    let body = serde_json::from_slice::<Value>(&buf[header_end..]).unwrap_or(Value::Null);
    (req_line, body)
}

fn stub_response(style: Style, mode: &str) -> (u16, &'static str, String) {
    let long = "This is a very long answer to check scrolling, wrapping and memory. ".repeat(180);
    let text_answer = |t: &str, finish: &str| match style {
        Style::Gemini => json!({
            "candidates": [{ "content": { "role": "model", "parts": [{ "text": t }] }, "finishReason": finish, "index": 0 }],
            "usageMetadata": { "promptTokenCount": 10, "candidatesTokenCount": 10, "totalTokenCount": 20 }
        }),
        Style::OpenAi => json!({
            "id": "chatcmpl-deep",
            "object": "chat.completion",
            "model": "stub",
            "choices": [{ "index": 0, "message": { "role": "assistant", "content": t }, "finish_reason": "stop" }]
        }),
        Style::Anthropic => json!({
            "id": "msg_deep",
            "type": "message",
            "role": "assistant",
            "model": "stub",
            "content": [{ "type": "text", "text": t }],
            "stop_reason": "end_turn"
        }),
    };

    match mode {
        "ok" => (200, "application/json", text_answer("Stub reply: all good. Привет 👋", "STOP").to_string()),
        "md" => (200, "application/json", text_answer(MD, "STOP").to_string()),
        "long" => (200, "application/json", text_answer(long.trim(), "STOP").to_string()),
        "429" => {
            let body = match style {
                Style::Gemini => json!({
                    "error": {
                        "code": 429,
                        "message": "You exceeded your current quota, please check your plan and billing details.",
                        "status": "RESOURCE_EXHAUSTED",
                        "details": [{ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "37s" }]
                    }
                }),
                Style::OpenAi => json!({ "error": { "message": "Rate limit reached for requests", "type": "requests", "code": "rate_limit_exceeded" } }),
                Style::Anthropic => json!({ "type": "error", "error": { "type": "rate_limit_error", "message": "Number of request tokens has exceeded your per-minute rate limit" } }),
            };
            (429, "application/json", body.to_string())
        }
        "500" => {
            let body = match style {
                Style::Gemini => json!({ "error": { "code": 500, "message": "An internal error has occurred.", "status": "INTERNAL" } }),
                Style::OpenAi => json!({ "error": { "message": "The server had an error while processing your request.", "type": "server_error" } }),
                Style::Anthropic => json!({ "type": "error", "error": { "type": "api_error", "message": "Internal server error" } }),
            };
            (500, "application/json", body.to_string())
        }
        "503" => match style {
            Style::Gemini => (
                503,
                "application/json",
                json!({ "error": { "code": 503, "message": "The model is overloaded.", "status": "UNAVAILABLE" } })
                    .to_string(),
            ),
            Style::OpenAi => (
                503,
                "application/json",
                json!({ "error": { "message": "The engine is currently overloaded", "type": "server_error" } })
                    .to_string(),
            ),
            Style::Anthropic => (
                529,
                "application/json",
                json!({ "type": "error", "error": { "type": "overloaded_error", "message": "Overloaded" } })
                    .to_string(),
            ),
        },
        "400key" => match style {
            Style::Gemini => (
                400,
                "application/json",
                json!({
                    "error": {
                        "code": 400,
                        "message": "API key not valid. Please pass a valid API key.",
                        "status": "INVALID_ARGUMENT",
                        "details": [{ "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "API_KEY_INVALID" }]
                    }
                })
                .to_string(),
            ),
            Style::OpenAi => (
                401,
                "application/json",
                json!({ "error": { "message": "Incorrect API key provided: sk-deep****.", "type": "invalid_request_error", "code": "invalid_api_key" } }).to_string(),
            ),
            Style::Anthropic => (
                401,
                "application/json",
                json!({ "type": "error", "error": { "type": "authentication_error", "message": "invalid x-api-key" } })
                    .to_string(),
            ),
        },
        "403" => (
            403,
            "application/json",
            json!({ "error": { "code": 403, "message": "Permission denied." } }).to_string(),
        ),
        "html502" => (
            502,
            "text/html",
            "<html><head><title>502 Bad Gateway</title></head><body><h1>502 Bad Gateway</h1></body></html>".to_owned(),
        ),
        "malformed" => (
            200,
            "application/json",
            r#"{"candidates": [{"content": {"role": "model", "parts": [{"text": "cut of"#.to_owned(),
        ),
        "empty" => {
            let body = match style {
                Style::Gemini => json!({ "promptFeedback": { "blockReason": "SAFETY", "safetyRatings": [] } }),
                Style::OpenAi => json!({ "id": "x", "object": "chat.completion", "choices": [] }),
                Style::Anthropic => json!({ "type": "message", "role": "assistant", "content": [], "stop_reason": "refusal" }),
            };
            (200, "application/json", body.to_string())
        }
        "maxtokens" => {
            let body = match style {
                Style::Gemini => json!({ "candidates": [{ "content": { "role": "model" }, "finishReason": "MAX_TOKENS", "index": 0 }] }),
                Style::OpenAi => json!({ "id": "x", "object": "chat.completion", "choices": [{ "index": 0, "message": { "role": "assistant", "content": "" }, "finish_reason": "length" }] }),
                Style::Anthropic => json!({ "type": "message", "role": "assistant", "content": [], "stop_reason": "max_tokens" }),
            };
            (200, "application/json", body.to_string())
        }
        "tool" => {
            let body = match style {
                Style::Gemini => json!({
                    "candidates": [{
                        "content": { "role": "model", "parts": [{ "functionCall": { "name": "open_app", "args": { "name": "Settings" } }, "thoughtSignature": "deep-sig" }] },
                        "finishReason": "STOP"
                    }]
                }),
                Style::OpenAi => json!({
                    "id": "chatcmpl-deep",
                    "object": "chat.completion",
                    "choices": [{
                        "index": 0,
                        "message": { "role": "assistant", "content": null, "tool_calls": [{ "id": "call_deep", "type": "function", "function": { "name": "open_app", "arguments": "{\"name\":\"Settings\"}" } }] },
                        "finish_reason": "tool_calls"
                    }]
                }),
                Style::Anthropic => json!({
                    "id": "msg_deep",
                    "type": "message",
                    "role": "assistant",
                    "content": [{ "type": "tool_use", "id": "toolu_deep", "name": "open_app", "input": { "name": "Settings" } }],
                    "stop_reason": "tool_use"
                }),
            };
            (200, "application/json", body.to_string())
        }
        _ => panic!("unknown mode {mode}"),
    }
}

async fn spawn_single_stub(style: Style, mode: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let _ = read_http_request(&mut s).await;
            let (code, ctype, body) = stub_response(style, mode);
            let resp = format!(
                "HTTP/1.1 {code} Status\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    match style {
        Style::Gemini => format!("http://{addr}/v1beta/models/"),
        Style::OpenAi | Style::Anthropic => format!("http://{addr}/v1"),
    }
}

#[tokio::test]
async fn stub_modes_across_all_three_dialects() {
    let providers = built_in();
    let targets = [
        providers.iter().find(|p| p.id == "gemini").unwrap(),
        providers.iter().find(|p| p.id == "openai").unwrap(),
        providers.iter().find(|p| p.id == "anthropic").unwrap(),
    ];
    let tools = default_phone_tools().to_gemini_array();
    let modes = [
        "ok",
        "md",
        "long",
        "429",
        "500",
        "503",
        "400key",
        "403",
        "html502",
        "malformed",
        "empty",
        "maxtokens",
        "tool",
    ];

    for p in targets {
        for mode in modes {
            let base = spawn_single_stub(p.style, mode).await;
            let mut session = Session::open(SessionConfig {
                provider: p,
                api_key: Secret::new("fake-test-key".into()),
                model: p.default_model.clone(),
                base_url: base,
                history: &[],
                user: "hi",
                media: &[],
                tools_gemini: tools.clone(),
            })
            .unwrap();
            let res = session.call("sys", Duration::from_secs(2), 0, None).await;
            match mode {
                "ok" => assert!(res.unwrap().text.contains("all good"), "{}: ok", p.id),
                "md" => assert!(res.unwrap().text.contains("**Bold**"), "{}: md", p.id),
                "long" => assert!(res.unwrap().text.len() > 10_000, "{}: long", p.id),
                "tool" => {
                    let t = res.unwrap();
                    assert_eq!(t.calls.len(), 1);
                    assert_eq!(t.calls[0].name, "open_app");
                    assert_eq!(t.calls[0].args["name"], "Settings");
                }
                "429" => {
                    let e = res.unwrap_err();
                    assert_eq!(e.code, 429, "{}: 429", p.id);
                    if p.style == Style::Gemini {
                        assert_eq!(e.retry_after_ms, 37_000);
                    }
                }
                "500" => assert_eq!(res.unwrap_err().code, 500, "{}: 500", p.id),
                "503" => {
                    let want = if p.style == Style::Anthropic { 529 } else { 503 };
                    assert_eq!(res.unwrap_err().code, want, "{}: 503", p.id);
                }
                "400key" => {
                    let e = res.unwrap_err();
                    let want = if p.style == Style::Gemini { 400 } else { 401 };
                    assert_eq!(e.code, want, "{}: 400key", p.id);
                    assert!(!e.message.contains("sk-deep"), "masked key leaked: {}", e.message);
                }
                "403" => assert_eq!(res.unwrap_err().code, 403, "{}: 403", p.id),
                "html502" => assert_eq!(res.unwrap_err().code, 502, "{}: html502", p.id),
                "malformed" => assert!(res.unwrap_err().message.contains("unreadable"), "{}: malformed", p.id),
                "empty" => assert!(res.is_err(), "{}: empty", p.id),
                "maxtokens" => {
                    let e = res.unwrap_err();
                    assert!(
                        e.message.contains("room") || e.message.contains("empty answer"),
                        "{}: {}",
                        p.id,
                        e.message
                    );
                }
                _ => unreachable!(),
            }
        }
    }
}

#[tokio::test]
async fn mock_gemini_multi_turn_preserves_thought_signatures() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen_sigs: Arc<Mutex<Vec<Option<String>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = seen_sigs.clone();

    tokio::spawn(async move {
        for step in 0..4 {
            let Ok((mut s, _)) = listener.accept().await else {
                break;
            };
            let (_req_line, req) = read_http_request(&mut s).await;
            let resp = if step == 0 {
                json!({
                    "candidates": [{
                        "content": { "role": "model", "parts": [{ "functionCall": { "name": "open_app", "args": { "name": "Settings" } }, "thoughtSignature": "SIG-open" }] },
                        "finishReason": "STOP"
                    }]
                })
            } else {
                let contents = req["contents"].as_array().unwrap();
                let prev_model = &contents[contents.len() - 2];
                let sig = prev_model["parts"][0].get("thoughtSignature").and_then(Value::as_str).map(str::to_owned);
                seen_clone.lock().unwrap().push(sig);
                match step {
                    1 => json!({
                        "candidates": [{
                            "content": { "role": "model", "parts": [{ "functionCall": { "name": "tap", "args": { "element": 2 } }, "thoughtSignature": "SIG-tap" }] },
                            "finishReason": "STOP"
                        }]
                    }),
                    2 => json!({
                        "candidates": [{
                            "content": { "role": "model", "parts": [{ "functionCall": { "name": "press_key", "args": { "key": "back" } } }] },
                            "finishReason": "STOP"
                        }]
                    }),
                    _ => json!({
                        "candidates": [{
                            "content": { "role": "model", "parts": [{ "text": "Done. I opened Settings, tapped into it and came back." }] },
                            "finishReason": "STOP"
                        }]
                    }),
                }
            };
            let body = resp.to_string();
            let http = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(http.as_bytes()).await;
        }
    });

    let gemini = built_in().into_iter().find(|p| p.id == "gemini").unwrap();
    let mut session = Session::open(SessionConfig {
        provider: &gemini,
        api_key: Secret::new("fake-key".into()),
        model: gemini.default_model.clone(),
        base_url: format!("http://{addr}/v1beta/models/"),
        history: &[],
        user: "Open settings",
        media: &[],
        tools_gemini: default_phone_tools().to_gemini_array(),
    })
    .unwrap();

    let t1 = session.call("sys", Duration::from_secs(2), 0, None).await.unwrap();
    assert_eq!(t1.calls[0].name, "open_app");
    session.push_results(&[(t1.calls[0].clone(), "[2] Button \"Network & internet\"".to_owned())]);

    let t2 = session.call("sys", Duration::from_secs(2), 0, None).await.unwrap();
    assert_eq!(t2.calls[0].name, "tap");
    session.push_results(&[(t2.calls[0].clone(), "Tapped Network".to_owned())]);

    let t3 = session.call("sys", Duration::from_secs(2), 0, None).await.unwrap();
    assert_eq!(t3.calls[0].name, "press_key");
    session.push_results(&[(t3.calls[0].clone(), "Pressed back".to_owned())]);

    let t4 = session.call("sys", Duration::from_secs(2), 0, None).await.unwrap();
    assert_eq!(t4.text, "Done. I opened Settings, tapped into it and came back.");

    assert_eq!(*seen_sigs.lock().unwrap(), vec![Some("SIG-open".to_owned()), Some("SIG-tap".to_owned()), None]);
}

#[tokio::test]
async fn streaming_sse_end_to_end_and_early_cancel() {
    let cases = [
        (
            "openai",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"world\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
        ),
        (
            "anthropic",
            "event: content_block_delta\ndata: {\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello \"}}\n\nevent: content_block_delta\ndata: {\"delta\":{\"type\":\"text_delta\",\"text\":\"world\"}}\n\nevent: message_delta\ndata: {\"delta\":{\"stop_reason\":\"end_turn\"}}\n\nevent: message_stop\ndata: {}\n\n",
        ),
        (
            "gemini",
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Hello \"}]}}]}\n\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"world\"}]},\"finishReason\":\"STOP\"}]}\n\n",
        ),
    ];

    for (provider_id, sse_payload) in cases {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let payload = sse_payload.to_owned();
        tokio::spawn(async move {
            if let Ok((mut s, _)) = listener.accept().await {
                let _ = read_http_request(&mut s).await;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = s.write_all(resp.as_bytes()).await;
            }
        });

        let provider = built_in().into_iter().find(|p| p.id == provider_id).unwrap();
        let base_url = if provider.style == Style::Gemini {
            format!("http://{addr}/v1beta/models/")
        } else {
            format!("http://{addr}/v1")
        };
        let mut session = Session::open(SessionConfig {
            provider: &provider,
            api_key: Secret::new("fake".into()),
            model: provider.default_model.clone(),
            base_url,
            history: &[],
            user: "hi",
            media: &[],
            tools_gemini: json!([]),
        })
        .unwrap();

        let mut deltas = Vec::new();
        let turn = session
            .call_stream("sys", Duration::from_secs(2), |d| {
                deltas.push(d.to_owned());
                true
            })
            .await
            .unwrap();
        assert_eq!(deltas, vec!["Hello ", "world"], "{provider_id}");
        assert_eq!(turn.text, "Hello world", "{provider_id}");
    }

    // Mid-stream cancellation via callback returning false
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let _ = read_http_request(&mut s).await;
            let payload = "data: {\"choices\":[{\"delta\":{\"content\":\"First \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"Second\"}}]}\n\ndata: [DONE]\n\n";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{payload}",
                payload.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    let openai = built_in().into_iter().find(|p| p.id == "openai").unwrap();
    let mut session = Session::open(SessionConfig {
        provider: &openai,
        api_key: Secret::new("fake".into()),
        model: openai.default_model.clone(),
        base_url: format!("http://{addr}/v1"),
        history: &[],
        user: "hi",
        media: &[],
        tools_gemini: json!([]),
    })
    .unwrap();
    let mut deltas = Vec::new();
    let turn = session
        .call_stream("sys", Duration::from_secs(2), |d| {
            deltas.push(d.to_owned());
            false
        })
        .await
        .unwrap();
    assert_eq!(deltas, vec!["First "]);
    assert_eq!(turn.text, "First");

    // CancelGuard aborts a spawned task on drop
    let handle = tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(30)).await;
    });
    let abort_handle = handle.abort_handle();
    let guard = CancelGuard::new(abort_handle);
    drop(guard);
    assert!(handle.await.unwrap_err().is_cancelled());
}
