//! Answers read while they're written, over real HTTP from a stand-in on this machine: the same cases as the phone's
//! `SseTest.kt`, and the shared ones in `tools/voice-stream.json` that the phone and the PC answer too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use atlas_brain::catalog::Style;
use atlas_brain::pool::{Cause, cause};
use atlas_brain::session::{TurnRequest, call_turn};
use atlas_brain::{CallFailure, Said, Turn, thinking, write_turn};
use atlas_core::Secret;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const SSE: &str = "text/event-stream; charset=utf-8";

/// One answer: its status, its type, its parts (`None` breaks the connection) and the wait after each.
struct Part(u16, &'static str, Vec<Option<String>>, u64);

fn sse(parts: &[String]) -> Part {
    Part(200, SSE, parts.iter().cloned().map(Some).collect(), 2)
}
fn whole(status: u16, body: &str) -> Part {
    Part(status, "application/json", vec![Some(body.to_owned())], 0)
}

type Asked = Arc<Mutex<Vec<(String, Value)>>>;

/// Answers each request with the next of `answers`, and keeps what was asked.
async fn server(answers: Vec<Part>) -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let asked: Asked = Arc::default();
    let kept = asked.clone();
    tokio::spawn(async move {
        for Part(status, kind, parts, pause) in answers {
            let Ok((mut s, _)) = listener.accept().await else { return };
            let (mut got, mut buf) = (Vec::new(), [0_u8; 4096]);
            let (path, body) = loop {
                let n = s.read(&mut buf).await.unwrap();
                assert!(n > 0, "the request was cut");
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).into_owned();
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let lower = head.to_ascii_lowercase();
                let len = lower.split("content-length: ").nth(1).unwrap().split("\r\n").next().unwrap();
                if body.len() >= len.parse::<usize>().unwrap() {
                    break (head.split(' ').nth(1).unwrap().to_owned(), serde_json::from_str(body).unwrap());
                }
            };
            kept.lock().unwrap().push((path, body));
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
            );
            let _ = s.write_all(head.as_bytes()).await;
            let mut cut = false;
            for p in parts {
                let Some(p) = p else {
                    cut = true;
                    break;
                };
                if s.write_all(format!("{:x}\r\n{p}\r\n", p.len()).as_bytes()).await.is_err() {
                    cut = true;
                    break;
                }
                let _ = s.flush().await;
                tokio::time::sleep(Duration::from_millis(pause)).await;
            }
            if !cut {
                let _ = s.write_all(b"0\r\n\r\n").await;
            }
        }
    });
    (at, asked)
}

/// One question: what was heard on the way (the words so far each time, as the screen and the voice get them), and the answer.
struct Heard {
    words: Vec<String>,
    thought: usize,
    answer: Result<Turn, CallFailure>,
}

struct Ask<'a> {
    style: Style,
    model: &'a str,
    extra: Option<Value>,
    was: Option<bool>,
    idle: Duration,
    stop_after: usize,
}
impl Default for Ask<'_> {
    fn default() -> Self {
        Self {
            style: Style::OpenAi,
            model: "m",
            extra: None,
            was: None,
            idle: Duration::from_secs(5),
            stop_after: usize::MAX,
        }
    }
}

async fn ask(at: &str, a: Ask<'_>) -> Heard {
    let key = Secret::new("sk-CANARY-abcdef0123456789".to_owned());
    let (id, name) = match a.style {
        Style::Gemini => ("gemini", "Gemini"),
        Style::OpenAi => ("c_x", "Mine"),
        Style::Anthropic => ("anthropic", "Claude"),
    };
    let base = if a.style == Style::Gemini { format!("{at}/models/") } else { at.to_owned() };
    let messages = if a.style == Style::Gemini {
        vec![json!({ "role": "user", "parts": [{ "text": "hi" }] })]
    } else {
        vec![json!({ "role": "user", "content": "hi" })]
    };
    let req = TurnRequest {
        style: a.style,
        provider_id: id,
        service_name: name,
        api_key: &key,
        model: a.model,
        base_url: &base,
        system: "sys",
        messages: &messages,
        tools_gemini: &json!([]),
        idle: a.idle,
        now_ms: 0,
        zone: None,
    };
    let (mut words, mut thought, mut so_far) = (Vec::new(), 0, String::new());
    let answer = write_turn(&req, a.extra.as_ref(), a.was, |said| {
        match said {
            Said::More(new) => so_far.push_str(&new),
            Said::Instead(all) => so_far = all,
            Said::Thinking => {
                thought += 1;
                return true;
            }
        }
        words.push(so_far.clone());
        words.len() < a.stop_after
    })
    .await;
    Heard { words, thought, answer }
}

fn ev(v: &Value) -> String {
    format!("data: {v}\n\n")
}
fn gem(part: &Value, finish: &str) -> String {
    let mut c = json!({ "content": { "parts": [part], "role": "model" } });
    if !finish.is_empty() {
        c["finishReason"] = finish.into();
    }
    ev(&json!({ "candidates": [c] }))
}
fn oa(delta: &Value, finish: &str) -> String {
    let finish = if finish.is_empty() { Value::Null } else { finish.into() };
    ev(
        &json!({ "object": "chat.completion.chunk", "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }] }),
    )
}
fn cl(v: &Value) -> String {
    format!("event: x\n{}", ev(v))
}

#[tokio::test]
async fn geminis_words_come_before_the_answer_is_over() {
    let mut a = sse(&[
        gem(&json!({ "text": "It is five. " }), ""),
        gem(&json!({ "text": "The shop " }), ""),
        gem(&json!({ "text": "is open." }), ""),
        gem(&json!({ "text": "", "thoughtSignature": "SIG" }), "STOP"),
    ]);
    a.3 = 250;
    let (at, asked) = server(vec![a]).await;
    let key = Secret::new("k".to_owned());
    let (base, messages, tools) = (format!("{at}/models/"), [json!({ "role": "user", "parts": [] })], json!([]));
    let req = TurnRequest {
        style: Style::Gemini,
        provider_id: "gemini",
        service_name: "Gemini",
        api_key: &key,
        model: "gemini-3.8-flash",
        base_url: &base,
        system: "sys",
        messages: &messages,
        tools_gemini: &tools,
        idle: Duration::from_secs(5),
        now_ms: 0,
        zone: None,
    };
    let (start, mut first) = (Instant::now(), None);
    let t = write_turn(&req, None, None, |_| {
        first.get_or_insert_with(|| start.elapsed());
        true
    })
    .await
    .unwrap();
    assert!(start.elapsed() > first.unwrap() + Duration::from_millis(500), "the first words came early");
    assert_eq!(t.text, "It is five. The shop is open.");
    assert!(asked.lock().unwrap()[0].0.ends_with(":streamGenerateContent?alt=sse"));
    // the signature goes back in a part of its own, as Google asks
    assert_eq!(t.raw_content["parts"].as_array().unwrap().len(), 2);
    assert_eq!(t.raw_content["parts"][1]["thoughtSignature"], "SIG");
}

#[tokio::test]
async fn geminis_calls_and_thinking() {
    let (at, _) = server(vec![sse(&[
        gem(&json!({ "text": "hmm", "thought": true }), ""),
        gem(&json!({ "text": "Let me check." }), ""),
        gem(&json!({ "functionCall": { "name": "read_log", "args": { "q": "x" } }, "thoughtSignature": "S1" }), ""),
        gem(&json!({ "functionCall": { "name": "wait", "args": {} } }), "STOP"),
    ])])
    .await;
    let h = ask(&at, Ask { style: Style::Gemini, ..Ask::default() }).await;
    assert_eq!(h.words, ["Let me check."]);
    let t = h.answer.unwrap();
    assert_eq!(t.calls.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["read_log", "wait"]);
    assert_eq!(t.calls[0].args["q"], "x");
    assert_eq!(t.raw_content["parts"][2]["thoughtSignature"], "S1");
}

#[tokio::test]
async fn an_answer_that_breaks_off_is_tried_again() {
    let half = gem(&json!({ "text": "It is" }), "");
    let busy = ev(&json!({ "error": { "code": 503, "message": "busy" } }));
    for parts in [vec![Some(half.clone())], vec![Some(half.clone()), None], vec![Some(half), Some(busy)]] {
        let (at, _) = server(vec![Part(200, SSE, parts, 2)]).await;
        let f = ask(&at, Ask { style: Style::Gemini, ..Ask::default() }).await.answer.unwrap_err();
        assert_eq!(cause(f.code, f.offline, &f.message), Cause::Passing, "{f:?}");
    }
    let (at, _) = server(vec![sse(&[ev(&json!({ "error": { "code": 403, "message": "no" } }))])]).await;
    let f = ask(&at, Ask { style: Style::Gemini, ..Ask::default() }).await.answer.unwrap_err();
    assert_eq!(cause(f.code, f.offline, &f.message), Cause::Key);
}

#[tokio::test]
async fn a_service_that_sends_it_whole_or_cant_stream_still_works() {
    let gemini = r#"{"candidates":[{"content":{"role":"model","parts":[{"text":"Hey."}]},"finishReason":"STOP"}]}"#;
    let (at, _) = server(vec![whole(200, gemini)]).await;
    let h = ask(&at, Ask { style: Style::Gemini, ..Ask::default() }).await;
    assert_eq!(h.answer.unwrap().text, "Hey.");

    let (at, asked) = server(vec![
        whole(400, r#"{"error":{"message":"stream is not supported with tools"}}"#),
        whole(200, r#"{"choices":[{"message":{"content":"Hi."},"finish_reason":"stop"}]}"#),
    ])
    .await;
    assert_eq!(ask(&at, Ask::default()).await.answer.unwrap().text, "Hi.");
    let asked = asked.lock().unwrap();
    assert_eq!(asked[0].1["stream"], true);
    assert!(asked[1].1.get("stream").is_none());
}

/// R34-R7: the answer is whole, but the service leaves the line open; or it only ever says it's still there.
#[tokio::test]
async fn a_finished_stream_is_finished_and_signs_of_life_arent_words() {
    for (style, last) in [
        (Style::Gemini, gem(&json!({ "text": "It is five." }), "STOP")),
        (Style::OpenAi, oa(&json!({ "content": "It is five." }), "stop")),
    ] {
        let open = [last, ": still here\n\n".into(), ": still here\n\n".into()];
        let (at, _) = server(vec![Part(200, SSE, open.into_iter().map(Some).collect(), 1500)]).await;
        let start = Instant::now();
        let h = ask(&at, Ask { style, ..Ask::default() }).await;
        assert_eq!(h.answer.unwrap().text, "It is five.");
        assert!(start.elapsed() < Duration::from_millis(1400), "{style:?}");
    }
    for sign in [": still here\n\n", "event: ping\ndata: {\"type\": \"ping\"}\n\n"] {
        let (at, _) = server(vec![Part(200, SSE, vec![Some(sign.to_owned()); 200], 40)]).await;
        let start = Instant::now();
        let h = ask(&at, Ask { style: Style::Anthropic, idle: Duration::from_millis(300), ..Ask::default() }).await;
        let f = h.answer.unwrap_err();
        assert!(f.offline && f.message.contains("took too long"), "{f:?}");
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}

#[tokio::test]
async fn openais_calls_come_in_pieces_and_keep_their_extras() {
    let call = |v: Value| oa(&json!({ "tool_calls": [v] }), "");
    let (at, asked) = server(vec![sse(&[
        oa(&json!({ "role": "assistant", "content": "" }), ""),
        oa(&json!({ "content": "Let me " }), ""),
        oa(&json!({ "content": "look." }), ""),
        call(json!({ "index": 0, "id": "c1", "type": "function", "extra_content": { "sig": "S" },
            "function": { "name": "read_log", "arguments": "" } })),
        call(json!({ "index": 0, "function": { "arguments": "{\"q\":" } })),
        call(json!({ "index": 0, "function": { "arguments": "\"x\"}" } })),
        call(json!({ "index": 1, "id": "c2", "type": "function", "function": { "name": "wait", "arguments": "{}" } })),
        oa(&json!({}), "tool_calls"),
        "data: [DONE]\n\n".into(),
    ])])
    .await;
    let h = ask(&at, Ask::default()).await;
    assert_eq!(h.words, ["Let me ", "Let me look."]);
    let t = h.answer.unwrap();
    let ids: Vec<_> = t.calls.iter().map(|c| format!("{}:{}", c.name, c.id.clone().unwrap())).collect();
    assert_eq!(ids, ["read_log:c1", "wait:c2"]);
    assert_eq!(t.calls[0].args["q"], "x");
    assert_eq!(t.raw_content["tool_calls"][0]["extra_content"]["sig"], "S");
    assert_eq!(asked.lock().unwrap()[0].1["stream"], true);
}

#[tokio::test]
async fn thinking_is_never_the_answer() {
    let c = |s: &str| oa(&json!({ "content": s }), "");
    let run = async |model: &str, was: Option<bool>, mut parts: Vec<String>| {
        parts.push(oa(&json!({}), "stop"));
        let (at, _) = server(vec![sse(&parts)]).await;
        ask(&at, Ask { model, was, ..Ask::default() }).await
    };
    // in the text, the tags cut anywhere
    let parts = vec![c("<thi"), c("nk>He wants. The time</th"), c("ink>\n\nIt is"), c(" five.")];
    let h = run("m2", None, parts).await;
    assert_eq!(h.words, ["It is", "It is five."]);
    let t = h.answer.unwrap();
    assert!(t.thought_in_text);
    assert_eq!((t.text.as_str(), t.raw_content["content"].as_str()), ("It is five.", Some("It is five.")));
    // only the closing tag: a model known to think has its words held back until it's known how they come (R34-R5)
    for was in [None, Some(true)] {
        let h = run("nemotron-x", was, vec![c("He wants. "), c("The time.</think>It is five.")]).await;
        assert_eq!(h.words, ["It is five."]);
    }
    // one that doesn't leave it there: whole the first time, as it's written from then on
    let clean = || vec![c("It is "), c("five.")];
    let h = run("nemotron-y", None, clean()).await;
    assert!(h.words.is_empty() && h.answer.unwrap().text == "It is five.");
    assert_eq!(run("nemotron-y", Some(false), clean()).await.words, ["It is ", "It is five."]);
    // nothing but thinking is an empty answer, and says so
    let f = run("m", None, vec![c("Hm.</think>")]).await.answer.unwrap_err();
    assert_eq!(f.empty, Some(true));
}

#[tokio::test]
async fn the_shared_cases() {
    let all: Value = serde_json::from_str(include_str!("../../../../tools/voice-stream.json")).unwrap();
    let list = |name: &str| all["thinking"][name].as_array().unwrap().clone();
    for c in list("streams") {
        let (at, _) = server(vec![sse(&c["chunks"].as_array().unwrap().iter().map(ev).collect::<Vec<_>>())]).await;
        let h = ask(&at, Ask::default()).await;
        assert_eq!(h.answer.unwrap().text, c["answer"].as_str().unwrap(), "{}", c["about"]);
        assert_eq!(json!(h.words), c["text"], "{}", c["about"]);
        assert_eq!(h.thought > 0, c["thought"].as_bool().unwrap(), "{}", c["about"]);
    }
    for c in list("thinkers") {
        assert_eq!(thinking::thinker(c["model"].as_str().unwrap()), c["thinks"].as_bool().unwrap(), "{c}");
    }
    for c in list("ready") {
        let s = |k: &str| c[k].as_str().unwrap();
        let was = c["was"].as_object().map(|w| w.get("text").and_then(Value::as_bool).unwrap_or(false));
        let ready = thinking::words_ready(was, s("model"), s("text"), c["apart"].as_bool().unwrap());
        assert_eq!(ready, c["ready"].as_bool().unwrap(), "{c}");
    }
    for c in list("inText") {
        // the PC keeps an opening tag in this step and takes it out in the next, so its answer is cleaned once more here
        let want = thinking::answer(c["answer"].as_str().unwrap(), true);
        assert_eq!(thinking::answer(c["t"].as_str().unwrap(), true), want, "{c}");
    }
    for name in ["streams", "thinkers", "ready", "inText"] {
        assert!(list(name).len() >= 4, "{name}");
    }
}

#[tokio::test]
async fn asking_for_no_thinking_and_what_a_refusal_said() {
    let extra = json!({ "reasoning": { "effort": "none" } });
    let why = r#"{"error":{"message":"Reasoning is mandatory for this endpoint and cannot be disabled."}}"#;
    let (at, asked) = server(vec![whole(400, why), sse(&[oa(&json!({ "content": "Hi." }), "stop")])]).await;
    let f = ask(&at, Ask { extra: Some(extra.clone()), ..Ask::default() }).await.answer.unwrap_err();
    assert_eq!(f.code, 400);
    assert!(f.body.contains("Reasoning is mandatory"), "the phone looks in it for the reason");
    assert_eq!(ask(&at, Ask::default()).await.answer.unwrap().text, "Hi.");
    let asked = asked.lock().unwrap().clone();
    assert_eq!(asked[0].1["reasoning"], extra["reasoning"]);
    assert!(asked[1].1.get("reasoning").is_none());

    // a key the service quotes back is in neither
    let quoted = r#"{"error":{"message":"reasoning refused for sk-CANARY-abcdef0123456789"}}"#;
    let (at, _) = server(vec![whole(422, quoted)]).await;
    let f = ask(&at, Ask::default()).await.answer.unwrap_err();
    assert!(!f.body.is_empty() && !format!("{f:?}").contains("CANARY"), "{f:?}");
}

#[tokio::test]
async fn claudes_events() {
    let delta = |i: u64, d: Value| cl(&json!({ "type": "content_block_delta", "index": i, "delta": d }));
    let start = |i: u64, b: Value| cl(&json!({ "type": "content_block_start", "index": i, "content_block": b }));
    let (at, _) = server(vec![sse(&[
        cl(&json!({ "type": "message_start", "message": { "content": [] } })),
        start(0, json!({ "type": "thinking", "thinking": "", "signature": "" })),
        delta(0, json!({ "type": "signature_delta", "signature": "SG" })),
        start(1, json!({ "type": "text", "text": "" })),
        cl(&json!({ "type": "ping" })),
        delta(1, json!({ "type": "text_delta", "text": "One " })),
        delta(1, json!({ "type": "text_delta", "text": "moment." })),
        start(2, json!({ "type": "tool_use", "id": "t1", "name": "read_log", "input": {} })),
        delta(2, json!({ "type": "input_json_delta", "partial_json": "{\"q\": \"x" })),
        delta(2, json!({ "type": "input_json_delta", "partial_json": "\"}" })),
        cl(&json!({ "type": "message_delta", "delta": { "stop_reason": "tool_use" } })),
        cl(&json!({ "type": "message_stop" })),
    ])])
    .await;
    let h = ask(&at, Ask { style: Style::Anthropic, ..Ask::default() }).await;
    assert_eq!(h.words, ["One ", "One moment."]);
    let t = h.answer.unwrap();
    assert_eq!((t.calls[0].args["q"].as_str(), t.calls[0].id.as_deref()), (Some("x"), Some("t1")));
    assert_eq!(t.raw_content["content"][0]["signature"], "SG", "its thinking goes back as it came");

    let busy = json!({ "type": "error", "error": { "type": "overloaded_error", "message": "Overloaded" } });
    let (at, _) = server(vec![sse(&[cl(&busy)])]).await;
    assert_eq!(ask(&at, Ask { style: Style::Anthropic, ..Ask::default() }).await.answer.unwrap_err().code, 529);
}

/// R35-R8: an action whose details were cut off is refused, never run with none.
#[tokio::test]
async fn a_tool_call_cut_short_is_not_run() {
    let start = cl(&json!({ "type": "content_block_start", "index": 0,
        "content_block": { "type": "tool_use", "id": "t1", "name": "send_sms", "input": {} } }));
    let half = cl(&json!({ "type": "content_block_delta", "index": 0,
        "delta": { "type": "input_json_delta", "partial_json": "{\"to\": \"Bo" } }));
    let end = |why: &str| {
        cl(&json!({ "type": "message_delta", "delta": { "stop_reason": why } }))
            + &cl(&json!({ "type": "message_stop" }))
    };
    let claude = async |parts: &[String]| {
        let (at, _) = server(vec![sse(parts)]).await;
        ask(&at, Ask { style: Style::Anthropic, ..Ask::default() }).await.answer
    };
    assert_eq!(claude(&[start.clone(), half, end("tool_use")]).await.unwrap_err().code, 502);
    assert_eq!(claude(&[start.clone(), end("max_tokens")]).await.unwrap_err().code, 502);
    assert_eq!(
        claude(&[start, end("tool_use")]).await.unwrap().calls[0].name,
        "send_sms",
        "one with no details is fine"
    );

    for (args, why) in [("{\"to\": \"Bo", "tool_calls"), ("", "length"), ("{}", "length")] {
        let calls = json!([{ "index": 0, "id": "c1", "type": "function",
            "function": { "name": "send_sms", "arguments": args } }]);
        let told =
            json!({ "choices": [{ "finish_reason": why, "message": { "content": null, "tool_calls": calls } }] });
        for answer in
            [sse(&[oa(&json!({ "tool_calls": calls }), ""), oa(&json!({}), why)]), whole(200, &told.to_string())]
        {
            let (at, _) = server(vec![answer]).await;
            match ask(&at, Ask::default()).await.answer {
                Err(f) => assert_eq!(f.code, 502, "{args} {why}"),
                // not cut by its own account: the phone's reader has the last word, and refuses it (RustBrain.toTurn)
                Ok(t) => assert_eq!(t.calls[0].raw_args.as_deref(), Some(args), "{args} {why}"),
            }
        }
    }
}

#[tokio::test]
async fn stop_ends_the_connection() {
    let word = gem(&json!({ "text": "word " }), "");
    let (at, _) = server(vec![Part(200, SSE, vec![Some(word); 100], 50)]).await;
    let start = Instant::now();
    let h = ask(&at, Ask { style: Style::Gemini, stop_after: 3, ..Ask::default() }).await;
    assert!(h.answer.is_err() && h.words.len() == 3);
    assert!(start.elapsed() < Duration::from_secs(3));
}

/// Bots ask for whole answers: the same rules there.
#[tokio::test]
async fn a_whole_answer_has_its_thinking_taken_out_too() {
    let body = json!({ "choices": [{ "message": { "content": "Hm.</think>\n\nFive." }, "finish_reason": "stop" }] });
    let (at, _) = server(vec![whole(200, &body.to_string())]).await;
    let (key, messages, tools) = (Secret::new("k".to_owned()), [json!({ "role": "user", "content": "hi" })], json!([]));
    let req = TurnRequest {
        style: Style::OpenAi,
        provider_id: "c_x",
        service_name: "Mine",
        api_key: &key,
        model: "m",
        base_url: &at,
        system: "sys",
        messages: &messages,
        tools_gemini: &tools,
        idle: Duration::from_secs(5),
        now_ms: 0,
        zone: None,
    };
    assert_eq!(call_turn(&req).await.unwrap().text, "Five.");
}

/// ONE-R4: a long answer is its words, not what they came wrapped in. 20 MB pass by here, most of it thinking and wrapping.
#[tokio::test]
async fn a_long_answer_isnt_thrown_away_for_its_wrapping() {
    let thought = "x".repeat(1024 * 1024);
    let mut parts = vec![oa(&json!({ "content": "First. " }), "")];
    parts.extend((0..20).map(|_| oa(&json!({ "reasoning": thought }), "")));
    parts.push(oa(&json!({ "content": "Last." }), "stop"));
    let (at, _) = server(vec![sse(&parts)]).await;
    let h = ask(&at, Ask { idle: Duration::from_secs(20), ..Ask::default() }).await;
    assert_eq!(h.answer.expect("the answer was thrown away").text, "First. Last.");
}

/// What is kept until the end still has a limit, in every style, and a service that never ends is stopped there.
#[tokio::test]
async fn an_answer_without_end_is_stopped() {
    let long = "x".repeat(1024 * 1024);
    for style in [Style::OpenAi, Style::Gemini, Style::Anthropic] {
        let mut parts: Vec<String> = match style {
            Style::Anthropic => {
                vec![cl(
                    &json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "" } }),
                )]
            }
            _ => Vec::new(),
        };
        parts.extend((0..18).map(|_| match style {
            Style::OpenAi => oa(&json!({ "content": long }), ""),
            Style::Gemini => gem(&json!({ "text": long }), ""),
            Style::Anthropic => cl(
                &json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": long } }),
            ),
        }));
        let (at, _) = server(vec![sse(&parts)]).await;
        let h = ask(&at, Ask { style, was: Some(false), idle: Duration::from_secs(20), ..Ask::default() }).await;
        let e = h.answer.expect_err("it was never stopped");
        assert!(e.message.contains("too large a reply"), "{}", e.message);
    }
}
