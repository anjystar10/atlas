//! # Anthropic Messages dialect adapter
//!
//! Direct port of `Providers.AnthropicSession`: alternating user/assistant turns starting with `user`,
//! `max_tokens: 4096`, `anthropic-version: 2023-06-01`, and `text` / `tool_use` block parsing.

use serde_json::{Value, json};

use crate::openai::trim_tool_screens;
use crate::pool::CallFailure;
use crate::types::{ToolCall, Turn, cut_short};

/// Anthropic API version header value.
pub const ANTHROPIC_VERSION: &str = "2023-06-01";
/// Default max tokens for Anthropic Messages requests (matches `Providers.AnthropicSession`).
pub const DEFAULT_MAX_TOKENS: u32 = 4096;

/// Drops leading non-user messages so the conversation starts with a `user` turn (required by Claude).
pub fn normalize_leading_user(messages: &mut Vec<Value>) {
    while let Some(first) = messages.first() {
        if first.get("role").and_then(Value::as_str) == Some("user") {
            break;
        }
        messages.remove(0);
    }
}

/// Builds an Anthropic Messages request body.
pub fn build_request(model: &str, system: &str, messages: &[Value], tools: &Value) -> Value {
    let msgs = trim_tool_screens(messages, 2);
    json!({
        "model": model,
        "max_tokens": DEFAULT_MAX_TOKENS,
        "system": system,
        "messages": msgs,
        "tools": tools,
    })
}

/// Tells Claude that the tools and instructions, and the messages up to number `to`, stay the same from request to request
/// (`cache_control`, its documented prompt caching): what it read a few minutes ago it needn't read again. A message that isn't plain
/// words is left as it is.
pub fn remember(body: &mut Value, to: i64) {
    let marked = |text: &str| json!([{ "type": "text", "text": text, "cache_control": { "type": "ephemeral" } }]);
    if let Some(system) = body["system"].as_str().filter(|s| !s.is_empty()).map(marked) {
        body["system"] = system;
    }
    let last = usize::try_from(to).ok().and_then(|i| body["messages"].get_mut(i));
    if let Some(m) = last
        && let Some(words) = m["content"].as_str().filter(|s| !s.is_empty()).map(marked)
    {
        m["content"] = words;
    }
}

/// Parses an Anthropic Messages JSON body into a [`Turn`].
pub fn parse_response(body: &Value) -> Result<Turn, CallFailure> {
    let content = body.get("content").cloned().unwrap_or_else(|| Value::Array(Vec::new()));
    let mut text = String::new();
    let mut calls = Vec::new();
    if let Some(arr) = content.as_array() {
        for b in arr {
            match b.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(t) = b.get("text").and_then(Value::as_str) {
                        text.push_str(t);
                    }
                }
                Some("tool_use") => {
                    let name = b.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
                    let args = b.get("input").cloned().unwrap_or_else(|| json!({}));
                    let id = b.get("id").and_then(Value::as_str).map(str::to_owned);
                    calls.push(ToolCall::new(name, args, id));
                }
                _ => {}
            }
        }
    }
    let stop_reason = body.get("stop_reason").and_then(Value::as_str).unwrap_or("").to_owned();
    if calls.is_empty() && text.trim().is_empty() {
        return Err(CallFailure::new(format!("Claude sent back an empty answer ({stop_reason})."), 0, false, 0));
    }
    // it ran out of room in the middle of a tool call: what it has of the details isn't all of them (R35-R8)
    let last = content.as_array().and_then(|a| a.last()).and_then(|b| b.get("type")).and_then(Value::as_str);
    if stop_reason == "max_tokens" && last == Some("tool_use") {
        return Err(cut_short("Claude"));
    }
    let raw = json!({ "role": "assistant", "content": content });
    let text = text.trim().to_owned();
    Ok(Turn { raw_content: raw, text, calls, finish_reason: stop_reason, thought_in_text: false })
}

/// Converts `(call, result)` pairs into an Anthropic `user` message with `tool_result` blocks.
pub fn tool_results(results: &[(ToolCall, String)]) -> Value {
    let parts: Vec<Value> = results
        .iter()
        .map(|(call, out)| {
            json!({
                "type": "tool_result",
                "tool_use_id": call.id.clone().unwrap_or_default(),
                "content": out,
            })
        })
        .collect();
    json!({ "role": "user", "content": parts })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_is_told_what_stays_the_same() {
        let messages = [
            json!({ "role": "user", "content": "a" }),
            json!({ "role": "assistant", "content": "b" }),
            json!({ "role": "user", "content": "c" }),
        ];
        let plain = build_request("m", "sys", &messages, &json!([]));
        let mut body = plain.clone();
        remember(&mut body, 1);
        let mark = json!({ "type": "ephemeral" });
        assert_eq!(body["system"][0]["text"], "sys");
        assert_eq!(body["system"][0]["cache_control"], mark);
        assert_eq!(body["messages"][1]["content"][0]["cache_control"], mark);
        assert_eq!((&body["messages"][0], &body["messages"][2]), (&plain["messages"][0], &plain["messages"][2]));
        let mut first = plain.clone();
        remember(&mut first, -1); // the first message of a chat: only the instructions
        assert_eq!(first["messages"], plain["messages"]);
    }

    #[test]
    fn normalizes_leading_user_and_parses_blocks() {
        let mut msgs =
            vec![json!({ "role": "assistant", "content": "hi" }), json!({ "role": "user", "content": "hello" })];
        normalize_leading_user(&mut msgs);
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0]["role"], "user");

        let resp = json!({
            "stop_reason": "tool_use",
            "content": [
                { "type": "text", "text": "Checking. " },
                { "type": "tool_use", "id": "tu_1", "name": "read_log", "input": { "limit": 5 } }
            ]
        });
        let t = parse_response(&resp).unwrap();
        assert_eq!(t.text, "Checking.");
        assert_eq!(t.calls.len(), 1);
        assert_eq!(t.calls[0].id.as_deref(), Some("tu_1"));
    }
}
