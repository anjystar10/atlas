//! # OpenAI Chat Completions dialect adapter
//!
//! Covers OpenAI, OpenRouter, Groq, Cerebras, SambaNova, Cohere, Mistral, Z.AI, Fireworks, OVHcloud, DeepSeek, xAI,
//! Ollama/LM Studio, and custom OpenAI-compatible services. Matches `Providers.OpenAiSession` and `bodyError`.

use serde_json::{Map, Value, json};

use crate::pool::{CallFailure, retry_hint};
use crate::thinking;
use crate::types::{ToolCall, Turn, cut_short, explain_common, trim_screen_text};

/// Builds a Chat Completions request body.
/// Sets `reasoning_effort: "none"` for OpenAI `gpt-6*` models (required for tool calling).
pub fn build_request(provider_id: &str, model: &str, system: &str, messages: &[Value], tools: &Value) -> Value {
    let mut msgs = Vec::with_capacity(messages.len() + 1);
    msgs.push(json!({ "role": "system", "content": system }));
    msgs.extend(trim_tool_screens(messages, 2));

    let mut body = Map::new();
    body.insert("model".into(), Value::String(model.to_owned()));
    body.insert("messages".into(), Value::Array(msgs));
    body.insert("tools".into(), tools.clone());
    if provider_id == "openai" && model.starts_with("gpt-6") {
        body.insert("reasoning_effort".into(), Value::String("none".into()));
    }
    Value::Object(body)
}

/// Detects an error reported inside an HTTP 200 response (OpenRouter sends top-level `error` or `choices[0].error`).
pub fn body_error(service: &str, body: &Value) -> Option<CallFailure> {
    let err_obj = body.get("error").filter(|v| v.is_object()).or_else(|| {
        body.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("error")).filter(|v| v.is_object())
    })?;
    let code = err_obj.get("code").and_then(opt_status_code).filter(|&c| (400..=599).contains(&c)).unwrap_or(502);
    let wrapped = json!({ "error": err_obj }).to_string();
    let msg = explain_common(service, code, &wrapped);
    let wait = retry_hint(Some(&wrapped), None);
    Some(CallFailure::new(msg, code, false, wait).refused_with(&wrapped))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn opt_status_code(v: &Value) -> Option<u16> {
    if let Some(n) = v.as_u64() {
        return u16::try_from(n).ok();
    }
    if let Some(f) = v.as_f64()
        && f.is_finite()
        && f >= 0.0
        && f <= f64::from(u16::MAX)
    {
        return Some(f as u16);
    }
    if let Some(s) = v.as_str()
        && let Ok(f) = s.trim().parse::<f64>()
        && f.is_finite()
        && f >= 0.0
        && f <= f64::from(u16::MAX)
    {
        return Some(f as u16);
    }
    None
}

fn extract_content_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => {
            let mut out = String::new();
            for item in arr {
                if let Some(s) = item.as_str() {
                    out.push_str(s);
                } else if let Some(s) = item.get("text").and_then(Value::as_str) {
                    out.push_str(s);
                }
            }
            out
        }
        _ => String::new(),
    }
}

/// Parses an OpenAI Chat Completions JSON body into a [`Turn`].
pub fn parse_response(service: &str, body: &Value) -> Result<Turn, CallFailure> {
    if let Some(err) = body_error(service, body) {
        return Err(err);
    }
    let nothing = || CallFailure::new(format!("{service} sent back an empty answer."), 0, false, 0).empty_answer(false);
    let choice = body.get("choices").and_then(Value::as_array).and_then(|a| a.first()).ok_or_else(nothing)?;
    let msg = choice.get("message").filter(|m| m.is_object()).ok_or_else(nothing)?;
    let said = extract_content_text(msg.get("content"));
    // some hosts leave the model's thinking in the text: never the answer, and never sent back to it
    let (text, thought_in_text) = (thinking::answer(&said, true), thinking::marked(&said));
    let mut calls = Vec::new();
    let raw_tool_calls = msg.get("tool_calls").and_then(Value::as_array);
    if let Some(arr) = raw_tool_calls {
        for (i, tc) in arr.iter().enumerate() {
            let Some(f) = tc.get("function") else {
                continue;
            };
            let name = f.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            // P3-R3: keep object arguments as-is (some OpenAI-compatible servers send JSON objects instead of strings).
            let id = tc
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map_or_else(|| format!("call_{i}"), str::to_owned);
            calls.push(match f.get("arguments") {
                Some(Value::String(text)) => ToolCall::from_text(name, text, Some(id)),
                Some(object @ Value::Object(_)) => ToolCall::new(name, object.clone(), Some(id)),
                _ => ToolCall::new(name, json!({}), Some(id)),
            });
        }
    }
    let finish = choice.get("finish_reason").and_then(Value::as_str).unwrap_or("").to_owned();
    if !calls.is_empty() && finish == "length" {
        return Err(cut_short(service));
    }
    let mut keep = Map::new();
    keep.insert("role".into(), Value::String("assistant".into()));
    if text.is_empty() && !calls.is_empty() {
        keep.insert("content".into(), Value::Null);
    } else {
        keep.insert("content".into(), Value::String(text.clone()));
    }
    if let Some(tc_val) = msg.get("tool_calls").filter(|v| v.is_array()) {
        keep.insert("tool_calls".into(), tc_val.clone());
    }
    if calls.is_empty() && text.trim().is_empty() {
        let why = format!("{service} sent back an empty answer ({finish}).");
        return Err(CallFailure::new(why, 0, false, 0).empty_answer(thought_in_text));
    }
    let text = text.trim().to_owned();
    Ok(Turn { raw_content: Value::Object(keep), text, calls, finish_reason: finish, thought_in_text })
}

/// Converts `(call, result)` pairs into OpenAI `tool` messages.
pub fn tool_results(results: &[(ToolCall, String)]) -> Vec<Value> {
    results
        .iter()
        .map(|(call, out)| {
            json!({
                "role": "tool",
                "tool_call_id": call.id.clone().unwrap_or_default(),
                "content": out,
            })
        })
        .collect()
}

/// Trims older screen-reading lines inside OpenAI `tool` or Anthropic `tool_result` messages.
/// Matches `Providers.trimToolScreens`.
pub fn trim_tool_screens(messages: &[Value], keep: usize) -> Vec<Value> {
    let idx: Vec<usize> =
        messages.iter().enumerate().filter(|(_, m)| is_tool_result_message(m)).map(|(i, _)| i).collect();
    if idx.len() <= keep {
        return messages.to_vec();
    }
    let old = &idx[..idx.len() - keep];
    messages
        .iter()
        .enumerate()
        .map(|(i, m)| {
            if !old.contains(&i) {
                return m.clone();
            }
            let mut copy = m.clone();
            if copy.get("role").and_then(Value::as_str) == Some("tool") {
                if let Some(s) = copy.get("content").and_then(Value::as_str) {
                    let trimmed = trim_screen_text(s);
                    if let Some(obj) = copy.as_object_mut() {
                        obj.insert("content".into(), Value::String(trimmed));
                    }
                }
            } else if let Some(arr) = copy.get_mut("content").and_then(Value::as_array_mut) {
                for item in arr {
                    if let Some(s) = item.get("content").and_then(Value::as_str) {
                        let trimmed = trim_screen_text(s);
                        if let Some(obj) = item.as_object_mut() {
                            obj.insert("content".into(), Value::String(trimmed));
                        }
                    }
                }
            }
            copy
        })
        .collect()
}

fn is_tool_result_message(m: &Value) -> bool {
    let role = m.get("role").and_then(Value::as_str);
    if role == Some("tool") {
        return true;
    }
    role == Some("user")
        && m.get("content")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|v| v.get("type"))
            .and_then(Value::as_str)
            == Some("tool_result")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_error_in_200_is_detected() {
        let body = json!({ "error": { "code": 503, "message": "upstream overloaded" } });
        let f = body_error("OpenRouter", &body).unwrap();
        assert_eq!(f.code, 503);
        assert!(f.message.contains("OpenRouter"));
    }

    #[test]
    fn parses_tool_call_and_malformed_args() {
        let body = json!({
            "choices": [{
                "finish_reason": "tool_calls",
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": "call_abc",
                        "function": { "name": "tap", "arguments": "{not json" }
                    }]
                }
            }]
        });
        let t = parse_response("OpenAI", &body).unwrap();
        assert_eq!(t.calls.len(), 1);
        assert_eq!(t.calls[0].id.as_deref(), Some("call_abc"));
        assert_eq!(t.calls[0].args, json!({}));
        assert_eq!(t.calls[0].raw_args.as_deref(), Some("{not json"), "the phone's own reader gets to try it");
    }
}
