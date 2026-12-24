//! Recorded provider responses loaded directly from `tools/brain-stub-fixtures.json` (generated from
//! `tools/deep/stub.py`), plus streaming thought-signature (`P3-R7` H6), early-EOF (`P3-R8` H7), daily-limit
//! streaming (`P3-R7`), and dialect parsing regression tests (`P3-R3`, `P3-R11`, `P3-R12`, `P3-R13`).

#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_brain::Style;
use atlas_brain::catalog::built_in;
use atlas_brain::http::CancelGuard;
use atlas_brain::session::{Session, SessionConfig};
use atlas_brain::tools::{ToolAccess, ToolRegistry, classify_access, default_phone_tools};
use atlas_brain::{gemini, openai, pool, types};
use atlas_core::Secret;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn load_fixtures() -> Value {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tools/brain-stub-fixtures.json"))
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}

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

async fn spawn_single_response(style: Style, code: u16, ctype: String, body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let _ = read_http_request(&mut s).await;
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
async fn stub_modes_across_all_three_dialects_from_generated_fixture() {
    let fixtures = load_fixtures();
    let providers = built_in();
    let targets = [
        ("gemini", providers.iter().find(|p| p.id == "gemini").unwrap()),
        ("openai", providers.iter().find(|p| p.id == "openai").unwrap()),
        ("anthropic", providers.iter().find(|p| p.id == "anthropic").unwrap()),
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

    for (style_key, p) in targets {
        for mode in modes {
            let entry = &fixtures["styles"][style_key][mode];
            let code = u16::try_from(entry["status"].as_u64().unwrap()).unwrap();
            let ctype = entry["content_type"].as_str().unwrap().to_owned();
            let body = entry["body"].as_str().unwrap().to_owned();
            let base = spawn_single_response(p.style, code, ctype, body.clone()).await;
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
                "ok" => {
                    let t = res.unwrap();
                    assert_eq!(t.text, "Stub reply: all good. Привет 👋", "{style_key}: ok");
                }
                "md" => {
                    let t = res.unwrap();
                    assert!(t.text.contains("Supercalifragilistic"), "{style_key}: md");
                    assert!(t.text.contains("Ünïcødé"), "{style_key}: md unicode");
                }
                "long" => {
                    let t = res.unwrap();
                    assert!(t.text.len() > 10_000, "{style_key}: long");
                }
                "tool" => {
                    let t = res.unwrap();
                    assert_eq!(t.calls.len(), 1);
                    assert_eq!(t.calls[0].name, "open_app");
                    assert_eq!(t.calls[0].args, json!({ "name": "Settings" }));
                    if p.style == Style::Gemini {
                        assert_eq!(t.raw_content["parts"][0]["thoughtSignature"], "deep-sig");
                    }
                }
                "429" => {
                    let e = res.unwrap_err();
                    assert_eq!(e.code, 429, "{style_key}: 429");
                    assert!(!e.offline, "{style_key}: 429");
                    if p.style == Style::Gemini {
                        assert_eq!(e.retry_after_ms, 37_000);
                    }
                }
                "500" => {
                    let e = res.unwrap_err();
                    assert_eq!(e.code, 500, "{style_key}: 500");
                    assert!(!e.offline);
                }
                "503" => {
                    let e = res.unwrap_err();
                    let want = if p.style == Style::Anthropic { 529 } else { 503 };
                    assert_eq!(e.code, want, "{style_key}: 503");
                    assert!(!e.offline);
                }
                "400key" => {
                    let e = res.unwrap_err();
                    let want = if p.style == Style::Gemini { 400 } else { 401 };
                    assert_eq!(e.code, want, "{style_key}: 400key");
                    assert!(!e.offline);
                    assert!(!e.message.contains("sk-deep"), "masked key leaked: {}", e.message);
                }
                "403" => {
                    let e = res.unwrap_err();
                    assert_eq!(e.code, 403, "{style_key}: 403");
                    assert!(!e.offline);
                }
                "html502" => {
                    let e = res.unwrap_err();
                    assert_eq!(e.code, 502, "{style_key}: html502");
                    assert!(!e.offline);
                }
                "malformed" => {
                    let e = res.unwrap_err();
                    assert_eq!(e.message, format!("{} sent back something unreadable.", p.name));
                    assert!(!e.offline);
                }
                "empty" => {
                    let e = res.unwrap_err();
                    assert!(!e.offline, "{style_key}: empty");
                    match p.style {
                        Style::Gemini => assert_eq!(e.message, "Gemini refused that message (SAFETY)."),
                        Style::OpenAi => assert_eq!(e.message, "OpenAI sent back an empty answer."),
                        Style::Anthropic => assert_eq!(e.message, "Claude sent back an empty answer (refusal)."),
                    }
                }
                "maxtokens" => {
                    let e = res.unwrap_err();
                    assert!(!e.offline, "{style_key}: maxtokens");
                    match p.style {
                        Style::Gemini => assert_eq!(e.message, "Gemini ran out of room before answering."),
                        Style::OpenAi => assert_eq!(e.message, "OpenAI sent back an empty answer (length)."),
                        Style::Anthropic => assert_eq!(e.message, "Claude sent back an empty answer (max_tokens)."),
                    }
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
async fn streaming_sse_end_to_end_early_cancel_h6_h7_and_daily_429() {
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

    // P3-R7 (H6): Gemini streaming preserves thought and thoughtSignature verbatim
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let _ = read_http_request(&mut s).await;
            let payload = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"thinking\",\"thought\":true},{\"functionCall\":{\"name\":\"open_app\",\"args\":{\"name\":\"Settings\"}},\"thoughtSignature\":\"SIG-must-come-back\"}]},\"finishReason\":\"STOP\"}]}\n\n";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{payload}",
                payload.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    let gemini = built_in().into_iter().find(|p| p.id == "gemini").unwrap();
    let mut session = Session::open(SessionConfig {
        provider: &gemini,
        api_key: Secret::new("fake".into()),
        model: gemini.default_model.clone(),
        base_url: format!("http://{addr}/v1beta/models/"),
        history: &[],
        user: "open",
        media: &[],
        tools_gemini: json!([]),
    })
    .unwrap();
    let turn = session.call_stream("sys", Duration::from_secs(2), |_| true).await.unwrap();
    assert_eq!(turn.calls.len(), 1);
    assert_eq!(turn.raw_content["parts"][0]["thought"], true);
    assert_eq!(turn.raw_content["parts"][1]["thoughtSignature"], "SIG-must-come-back");

    // P3-R7: Streamed Gemini daily-limit 429 uses midnight PT reset and zone-formatted message
    let now_ms = "2026-11-25T10:00:00Z".parse::<jiff::Timestamp>().unwrap().as_millisecond();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let _ = read_http_request(&mut s).await;
            let body = r#"{"error":{"code":429,"message":"quota","details":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"},{"retryDelay":"1s"}]}}"#;
            let resp = format!(
                "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    let mut session = Session::open(SessionConfig {
        provider: &gemini,
        api_key: Secret::new("fake".into()),
        model: gemini.default_model.clone(),
        base_url: format!("http://{addr}/v1beta/models/"),
        history: &[],
        user: "hi",
        media: &[],
        tools_gemini: json!([]),
    })
    .unwrap();
    let err = session
        .call_stream_in_zone("sys", Duration::from_secs(2), now_ms, Some("Africa/Lagos"), |_| true)
        .await
        .unwrap_err();
    assert_eq!(err.code, 429);
    assert_eq!(err.retry_after_ms, 22 * 3_600_000);
    assert!(err.message.contains("resets at 09:00 your time"), "{}", err.message);

    // P3-R8 (H7): a stream that stops early without its end marker is an error, never an answer. Its words were already
    // shown, so it isn't one KeyRouter tries again: they would be said twice (P3-R21)
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let _ = read_http_request(&mut s).await;
            let payload = "data: {\"choices\":[{\"delta\":{\"content\":\"The safe dose is \"}}]}\n\n";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{payload}",
                payload.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    let openai_p = built_in().into_iter().find(|p| p.id == "openai").unwrap();
    let mut session = Session::open(SessionConfig {
        provider: &openai_p,
        api_key: Secret::new("fake".into()),
        model: openai_p.default_model.clone(),
        base_url: format!("http://{addr}/v1"),
        history: &[],
        user: "dose?",
        media: &[],
        tools_gemini: json!([]),
    })
    .unwrap();
    let err = session.call_stream("sys", Duration::from_secs(2), |_| true).await.unwrap_err();
    assert!(!err.offline);
    assert_eq!(err.message, "OpenAI stopped before finishing.");

    // Mid-stream cancellation via callback returning false succeeds with partial turn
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
    let mut session = Session::open(SessionConfig {
        provider: &openai_p,
        api_key: Secret::new("fake".into()),
        model: openai_p.default_model.clone(),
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
    let guard = CancelGuard::new(handle.abort_handle());
    drop(guard);
    assert!(handle.await.unwrap_err().is_cancelled());
}

#[test]
fn dialect_and_rule_regressions_h4_h5_h11_h12_h13() {
    // P3-R3 (H4): OpenAI tool arguments sent as JSON object are preserved
    let obj_args = json!({
        "choices": [{
            "finish_reason": "tool_calls",
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{ "id": "c1", "function": { "name": "open_app", "arguments": { "name": "Settings" } } }]
            }
        }]
    });
    let t = openai::parse_response("OpenAI", &obj_args).unwrap();
    assert_eq!(t.calls[0].args, json!({ "name": "Settings" }));

    // P3-R13 (H11): OpenAI message.content array of parts
    let arr_content = json!({
        "choices": [{
            "finish_reason": "stop",
            "message": {
                "role": "assistant",
                "content": [{ "type": "text", "text": "Hello " }, { "type": "text", "text": "parts" }]
            }
        }]
    });
    let t = openai::parse_response("OpenAI", &arr_content).unwrap();
    assert_eq!(t.text, "Hello parts");

    // P3-R13: body_error reads string and float codes
    assert_eq!(openai::body_error("OR", &json!({ "error": { "code": "429", "message": "limit" } })).unwrap().code, 429);
    assert_eq!(openai::body_error("OR", &json!({ "error": { "code": 429.0, "message": "limit" } })).unwrap().code, 429);

    // P3-R13: gemini::parse_response skips non-object functionCall: null
    let null_fc = json!({
        "candidates": [{
            "finishReason": "STOP",
            "content": { "role": "model", "parts": [{ "functionCall": null }, { "text": "ok" }] }
        }]
    });
    let t = gemini::parse_response(&null_fc).unwrap();
    assert!(t.calls.is_empty());
    assert_eq!(t.text, "ok");

    // P3-R13: explain_common treats whitespace message as blank; gemini reads error.message only
    assert_eq!(
        types::explain_common("Groq", 401, r#"{"error":{"message":"   "}}"#),
        "Groq turned the key down: not authorised"
    );
    assert_eq!(
        gemini::explain_in_zone(400, r#"{"message":"top-level only"}"#, 0, None),
        "Gemini didn't accept the request: bad request"
    );

    // P3-R13 (H13): retry_hint matches line breaks
    assert_eq!(pool::retry_hint(Some("try again in\n20s"), None), 20_000);

    // P3-R11 (H5): trim_screen_text counts UTF-16 code units, not bytes
    let cyrillic = format!("Ok\n{}", "П".repeat(175)); // 178 UTF-16 units, 353 bytes
    assert_eq!(types::trim_screen_text(&cyrillic), cyrillic);
    let long_ascii = format!("Ok\n{}", "a".repeat(300)); // 303 UTF-16 units
    assert_eq!(types::trim_screen_text(&long_ascii), "Ok (older screen reading left out)");

    // P3-R12 (H12): duplicate declarations kept & null parameters become empty object schema
    let decls = json!([
        { "name": "dup", "description": "first", "parameters": null },
        { "name": "dup", "description": "second" },
        { "name": "other", "description": "third" }
    ]);
    let reg = ToolRegistry::from_gemini_declarations(&decls).unwrap();
    assert_eq!(reg.all().len(), 3);
    let oai = reg.to_openai_array();
    assert_eq!(oai[0]["function"]["parameters"], json!({ "type": "object", "properties": {} }));
    assert_eq!(classify_access("calendar_events"), ToolAccess::Read);
    assert_eq!(classify_access("find_contact"), ToolAccess::Read);
    assert_eq!(classify_access("get_location"), ToolAccess::Read);
    assert_eq!(classify_access("email_list"), ToolAccess::Read);
    assert_eq!(classify_access("trade_quote"), ToolAccess::Read);
    assert_eq!(classify_access("about_atlas"), ToolAccess::Read);
    assert_eq!(classify_access("calendar_add"), ToolAccess::Write);
    assert_eq!(classify_access("totally_unknown_tool"), ToolAccess::Write);
}
