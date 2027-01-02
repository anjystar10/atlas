//! # Gemini dialect adapter
//!
//! Direct port of `Gemini.kt`: request construction (`generateContent`), thought-signature preservation,
//! `trim_screens`, response parsing (including `SAFETY`, `MAX_TOKENS`, `MALFORMED_FUNCTION_CALL`, empty and HTML
//! bodies), `explain` with daily-quota awareness, and the loopback-only endpoint override.

use serde_json::{Map, Value, json};

use crate::catalog::GEMINI_ENDPOINT;
use crate::pool::{CallFailure, daily_reset_ms};
use crate::types::{ToolCall, Turn, extract_error_object_message, take_chars, trim_screen_text};

/// Builds a Gemini `generateContent` request body matching `Gemini.request`.
pub fn build_request(system: &str, contents: &[Value], tools: &Value, model: &str) -> Value {
    let mut body = Map::new();
    body.insert("systemInstruction".into(), json!({ "parts": [{ "text": system }] }));
    body.insert("contents".into(), Value::Array(contents.to_vec()));
    body.insert("tools".into(), json!([{ "functionDeclarations": tools }]));
    if model.starts_with("gemini-3") {
        body.insert("generationConfig".into(), json!({ "thinkingConfig": { "thinkingLevel": "low" } }));
    }
    body.insert(
        "safetySettings".into(),
        json!([
            { "category": "HARM_CATEGORY_HARASSMENT", "threshold": "BLOCK_NONE" },
            { "category": "HARM_CATEGORY_HATE_SPEECH", "threshold": "BLOCK_NONE" },
            { "category": "HARM_CATEGORY_SEXUALLY_EXPLICIT", "threshold": "BLOCK_NONE" },
            { "category": "HARM_CATEGORY_DANGEROUS_CONTENT", "threshold": "BLOCK_NONE" },
        ]),
    );
    Value::Object(body)
}

/// Builds a Gemini user text turn.
pub fn user_text(text: &str) -> Value {
    json!({ "role": "user", "parts": [{ "text": text }] })
}

/// Builds a Gemini model text turn.
pub fn model_text(text: &str) -> Value {
    json!({ "role": "model", "parts": [{ "text": text }] })
}

/// Builds a Gemini `functionResponse` user turn from `(call, result)` pairs in order.
pub fn tool_results(results: &[(ToolCall, String)]) -> Value {
    let parts: Vec<Value> = results
        .iter()
        .map(|(call, out)| {
            let mut fr = Map::new();
            fr.insert("name".into(), Value::String(call.name.clone()));
            fr.insert("response".into(), json!({ "result": out }));
            if let Some(id) = &call.id {
                fr.insert("id".into(), Value::String(id.clone()));
            }
            json!({ "functionResponse": Value::Object(fr) })
        })
        .collect();
    json!({ "role": "user", "parts": parts })
}

/// Trims older screen readings inside Gemini `functionResponse` turns, keeping the latest `keep`.
pub fn trim_screens(contents: &[Value], keep: usize) -> Vec<Value> {
    let with_results: Vec<usize> = contents
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.get("parts")
                .and_then(Value::as_array)
                .is_some_and(|parts| parts.iter().any(|p| p.get("functionResponse").is_some()))
        })
        .map(|(i, _)| i)
        .collect();
    if with_results.len() <= keep {
        return contents.to_vec();
    }
    let old_count = with_results.len() - keep;
    let old = &with_results[..old_count];

    contents
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if !old.contains(&i) {
                return c.clone();
            }
            let mut copy = c.clone();
            if let Some(parts) = copy.get_mut("parts").and_then(Value::as_array_mut) {
                for p in parts {
                    if let Some(resp) = p
                        .get_mut("functionResponse")
                        .and_then(|fr| fr.get_mut("response"))
                        .and_then(Value::as_object_mut)
                        && let Some(r) = resp.get("result").and_then(Value::as_str)
                    {
                        let trimmed = trim_screen_text(r);
                        resp.insert("result".into(), Value::String(trimmed));
                    }
                }
            }
            copy
        })
        .collect()
}

/// Parses a Gemini `generateContent` JSON body into a [`Turn`], matching `Gemini.parse`.
pub fn parse_response(body: &Value) -> Result<Turn, CallFailure> {
    if let Some(block) = body
        .get("promptFeedback")
        .and_then(|pf| pf.get("blockReason"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        return Err(CallFailure::new(format!("Gemini refused that message ({block})."), 0, false, 0));
    }
    let Some(cands) = body.get("candidates").and_then(Value::as_array).filter(|a| !a.is_empty()) else {
        return Err(CallFailure::new("Gemini sent back an empty answer.", 0, false, 0));
    };
    let cand = &cands[0];
    let finish = cand.get("finishReason").and_then(Value::as_str).unwrap_or("").to_owned();
    let mut content = cand.get("content").cloned().unwrap_or_else(|| json!({ "role": "model", "parts": [] }));
    if let Some(obj) = content.as_object_mut() {
        obj.entry("role").or_insert_with(|| Value::String("model".into()));
        obj.entry("parts").or_insert_with(|| Value::Array(Vec::new()));
    }
    let mut text = String::new();
    let mut calls = Vec::new();
    if let Some(parts) = content.get("parts").and_then(Value::as_array) {
        for p in parts {
            if p.get("thought").and_then(Value::as_bool).unwrap_or(false) {
                continue;
            }
            if let Some(fc) = p.get("functionCall").and_then(Value::as_object) {
                let name = fc.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
                let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                let id = fc.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned);
                calls.push(ToolCall::new(name, args, id));
            }
            if let Some(t) = p.get("text").and_then(Value::as_str) {
                text.push_str(t);
            }
        }
    }
    if calls.is_empty() && text.trim().is_empty() {
        let msg = match finish.as_str() {
            "SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "SPII" => "Gemini wouldn't answer that one.".to_owned(),
            "MAX_TOKENS" => "Gemini ran out of room before answering.".to_owned(),
            "MALFORMED_FUNCTION_CALL" => "Gemini got muddled calling a tool. Try asking again.".to_owned(),
            "" => "Gemini sent back an empty answer.".to_owned(),
            other => format!("Gemini sent back an empty answer ({other})."),
        };
        return Err(CallFailure::new(msg, 0, false, 0));
    }
    Ok(Turn {
        raw_content: content,
        text: text.trim().to_owned(),
        calls,
        finish_reason: finish,
        thought_in_text: false,
    })
}

/// Turns a non-2xx Gemini response into one plain scrubbed sentence (matching `Gemini.explain`).
pub fn explain(code: u16, body: &str, now_ms: i64) -> String {
    explain_in_zone(code, body, now_ms, None)
}

/// Turns a non-2xx Gemini response into one plain scrubbed sentence, formatting daily-quota reset time in `zone`
/// (IANA name like `"Africa/Lagos"`) when provided.
pub fn explain_in_zone(code: u16, body: &str, now_ms: i64, zone: Option<&str>) -> String {
    let msg = extract_error_object_message(body);
    if code == 429 {
        let daily = daily_reset_ms(Some(body), now_ms);
        if daily > 0 {
            if let Some(z) = zone
                && let Ok(tz) = jiff::tz::TimeZone::get(z)
                && let Ok(daily_i64) = i64::try_from(daily)
                && let Ok(ts) = jiff::Timestamp::from_millisecond(now_ms.saturating_add(daily_i64))
            {
                let dt = tz.to_datetime(ts);
                return format!(
                    "Today's free Gemini limit is used up for this key. It resets at {:02}:{:02} your time (midnight Pacific time).",
                    dt.hour(),
                    dt.minute()
                );
            }
            return "Today's free Gemini limit is used up for this key. It resets at midnight Pacific time.".to_owned();
        }
    }
    let raw = match code {
        400 => {
            if msg.to_ascii_lowercase().contains("api key") {
                "That Gemini key isn't valid. Check it in Me.".to_owned()
            } else {
                let detail = if msg.trim().is_empty() { "bad request" } else { msg.as_str() };
                format!("Gemini didn't accept the request: {}", take_chars(detail, 180))
            }
        }
        401 | 403 => {
            let detail = if msg.trim().is_empty() { "permission denied" } else { msg.as_str() };
            format!("Gemini turned the key down: {}", take_chars(detail, 160))
        }
        404 => format!("Gemini doesn't know the model name set in Me: {}", take_chars(&msg, 160)),
        429 => "The free Gemini limit is used up for now. Wait a minute and try again.".to_owned(),
        500..=599 => format!("Gemini is having trouble right now ({code}). Try again shortly."),
        _ => {
            let detail = if msg.trim().is_empty() { body } else { msg.as_str() };
            format!("Gemini error {code}: {}", take_chars(detail, 160))
        }
    };
    atlas_core::scrub::scrub(&raw).into_owned()
}

/// Endpoint safety guard: allows overriding only to loopback (`http://127.0.0.1:`), so a key can never be sent to an
/// untrusted remote host. Matches `Gemini.endpoint`.
pub fn endpoint(override_url: Option<&str>) -> &str {
    match override_url {
        Some(u) if u.starts_with("http://127.0.0.1:") => u,
        _ => GEMINI_ENDPOINT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_only_allows_loopback_override() {
        assert_eq!(endpoint(Some("http://127.0.0.1:8080/")), "http://127.0.0.1:8080/");
        assert_eq!(endpoint(Some("https://evil.example.com/")), GEMINI_ENDPOINT);
        assert_eq!(endpoint(None), GEMINI_ENDPOINT);
    }

    #[test]
    fn parse_handles_thought_signature_and_error_finishes() {
        let ok = json!({
            "candidates": [{
                "finishReason": "STOP",
                "content": {
                    "role": "model",
                    "parts": [
                        { "text": "thinking...", "thought": true },
                        { "functionCall": { "name": "open_app", "args": { "name": "Settings" } }, "thoughtSignature": "SIG-open" }
                    ]
                }
            }]
        });
        let t = parse_response(&ok).unwrap();
        assert_eq!(t.calls.len(), 1);
        assert_eq!(t.calls[0].name, "open_app");
        assert_eq!(t.raw_content["parts"][1]["thoughtSignature"], "SIG-open");

        let max_tok =
            json!({ "candidates": [{ "finishReason": "MAX_TOKENS", "content": { "role": "model", "parts": [] } }] });
        assert_eq!(parse_response(&max_tok).unwrap_err().message, "Gemini ran out of room before answering.");

        let empty = json!({ "candidates": [] });
        assert_eq!(parse_response(&empty).unwrap_err().message, "Gemini sent back an empty answer.");
    }

    #[test]
    fn explain_scrubs_echoed_key() {
        let msg = explain(401, r#"{"error":{"message":"bad key AIzaSySecret12345"}}"#, 0);
        assert!(!msg.contains("AIzaSySecret12345"));
        assert!(msg.contains("[key]"));
    }
}
