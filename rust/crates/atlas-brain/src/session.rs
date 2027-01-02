//! # Unified provider sessions and streaming accumulators
//!
//! Hides the wire differences between Gemini (`generateContent`), OpenAI Chat Completions, and Anthropic Messages
//! behind one [`Session`], matching `Providers.kt` (`GeminiSession`, `OpenAiSession`, `AnthropicSession`).
//!
//! Also provides:
//! - [`call_turn`]: stateless one-shot turn execution (used directly by `atlas-ffi`).
//! - [`StreamChunk`] / [`StreamAccumulator`]: incremental SSE delta parsing and turn assembly for all three styles.

use std::collections::BTreeMap;
use std::time::Duration;

use atlas_core::Secret;
use serde_json::{Map, Value, json};

use crate::anthropic;
use crate::catalog::{Provider, Style};
use crate::gemini;
use crate::http::{post_json, post_sse, refs, sent_keys};
use crate::openai;
use crate::pool::CallFailure;
use crate::sse::SseEvent;
use crate::tools::ToolRegistry;
use crate::types::{Media, ToolCall, Turn};

/// Parameters for opening a [`Session`].
pub struct SessionConfig<'a> {
    /// Target provider metadata.
    pub provider: &'a Provider,
    /// Initial API key (wrapped in [`Secret`]).
    pub api_key: Secret<String>,
    /// Model ID to call.
    pub model: String,
    /// Effective base URL (for `custom` or loopback stand-ins).
    pub base_url: String,
    /// Earlier `(from_user, text)` turns.
    pub history: &'a [(bool, String)],
    /// Current user message.
    pub user: &'a str,
    /// Attachments sent with the current user message.
    pub media: &'a [Media],
    /// Tool declarations in Gemini-style JSON array format.
    pub tools_gemini: Value,
}

/// Stateful multi-turn conversation with one AI service.
#[derive(Debug)]
pub struct Session {
    style: Style,
    provider_id: String,
    service_name: String,
    key: Secret<String>,
    model: String,
    base_url: String,
    messages: Vec<Value>,
    tools_gemini: Value,
}

impl Session {
    /// Opens a session, validating media compatibility (videos are Gemini-only, matching `Providers.session`).
    pub fn open(cfg: SessionConfig<'_>) -> Result<Self, CallFailure> {
        if cfg.media.iter().any(Media::is_video) && cfg.provider.style != Style::Gemini {
            return Err(CallFailure::new(
                format!(
                    "{} can't watch videos. Gemini can: switch to it in Me → Brain, or send a picture instead.",
                    cfg.provider.name
                ),
                0,
                false,
                0,
            ));
        }
        let messages = build_initial_messages(cfg.provider.style, cfg.history, cfg.user, cfg.media);
        Ok(Self {
            style: cfg.provider.style,
            provider_id: cfg.provider.id.clone(),
            service_name: cfg.provider.name.clone(),
            key: cfg.api_key,
            model: cfg.model,
            base_url: cfg.base_url,
            messages,
            tools_gemini: cfg.tools_gemini,
        })
    }

    /// Replaces the active API key (used by KeyRouter when failing over within the same service).
    pub fn set_key(&mut self, key: String) {
        self.key = Secret::new(key);
    }

    /// Exposes the current API key for request headers only.
    pub fn current_key(&self) -> &str {
        self.key.expose_secret()
    }

    /// Read-only view of the accumulated message/content history.
    pub fn messages(&self) -> &[Value] {
        &self.messages
    }

    /// Executes one non-streaming round trip, appends the assistant turn to history, and returns it.
    pub async fn call(
        &mut self,
        system: &str,
        idle: Duration,
        now_ms: i64,
        zone: Option<&str>,
    ) -> Result<Turn, CallFailure> {
        let req = TurnRequest {
            style: self.style,
            provider_id: &self.provider_id,
            service_name: &self.service_name,
            api_key: &self.key,
            model: &self.model,
            base_url: &self.base_url,
            system,
            messages: &self.messages,
            tools_gemini: &self.tools_gemini,
            idle,
            now_ms,
            zone,
        };
        let turn = call_turn(&req).await?;
        self.messages.push(turn.raw_content.clone());
        Ok(turn)
    }

    /// Executes one streaming round trip via SSE, invoking `on_text_delta` for each text fragment.
    /// Returning `false` from `on_text_delta` cancels reading early and returns the accumulated turn.
    pub async fn call_stream(
        &mut self,
        system: &str,
        idle: Duration,
        on_text_delta: impl FnMut(&str) -> bool,
    ) -> Result<Turn, CallFailure> {
        self.call_stream_in_zone(system, idle, 0, None, on_text_delta).await
    }

    /// Executes one streaming round trip via SSE with explicit `now_ms` and IANA `zone` for Gemini daily-quota errors.
    pub async fn call_stream_in_zone(
        &mut self,
        system: &str,
        idle: Duration,
        now_ms: i64,
        zone: Option<&str>,
        mut on_text_delta: impl FnMut(&str) -> bool,
    ) -> Result<Turn, CallFailure> {
        let wire = prepare_wire(
            self.style,
            &self.provider_id,
            &self.service_name,
            &self.key,
            &self.model,
            &self.base_url,
            system,
            &self.messages,
            &self.tools_gemini,
            true,
        )?;
        let header_refs: Vec<(&str, &str)> = wire.headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let mut body = wire.body;
        if self.style != Style::Gemini
            && let Some(obj) = body.as_object_mut()
        {
            obj.insert("stream".into(), Value::Bool(true));
        }
        let is_gemini = self.style == Style::Gemini;
        let mut acc = StreamAccumulator::new(self.style);
        let mut stream_err: Option<CallFailure> = None;
        let mut cancelled = false;
        let mut shown = false;
        let service_name = self.service_name.clone();
        let keys = sent_keys(&wire.url, &header_refs);
        let secrets = refs(&keys);
        let read = post_sse(&wire.url, &header_refs, &body, &service_name, is_gemini, idle, now_ms, zone, |mut ev| {
            clean_error_event(&mut ev, &secrets);
            let chunks = match parse_sse_event(self.style, &service_name, &ev) {
                Ok(c) => c,
                Err(e) => {
                    stream_err = Some(e);
                    return false;
                }
            };
            for chunk in chunks {
                if let StreamChunk::TextDelta(ref t) = chunk
                    && !t.is_empty()
                {
                    shown = true;
                    if !on_text_delta(t) {
                        cancelled = true;
                        acc.apply(chunk);
                        return false;
                    }
                }
                acc.apply(chunk);
            }
            // the answer is complete: a server that keeps the connection open after it isn't waited for (P3-R21)
            !acc.done
        })
        .await;
        // what was already shown can't be taken back, so a second try would say it twice (P3-R21): the failure is final
        let last =
            |f: CallFailure| if shown { CallFailure { code: 0, offline: false, retry_after_ms: 0, ..f } } else { f };
        if let Some(err) = stream_err {
            return Err(last(err));
        }
        match read {
            // it said it was finished before the connection went: that is a whole answer
            Err(_) if acc.saw_end => {}
            Err(f) => return Err(last(f)),
            Ok(()) => {}
        }
        let turn = acc.finish_with_cancel(&self.service_name, cancelled).map_err(last)?;
        self.messages.push(turn.raw_content.clone());
        Ok(turn)
    }

    /// Appends tool results from the preceding turn in the provider's dialect.
    pub fn push_results(&mut self, results: &[(ToolCall, String)]) {
        match self.style {
            Style::Gemini => self.messages.push(gemini::tool_results(results)),
            Style::OpenAi => self.messages.extend(openai::tool_results(results)),
            Style::Anthropic => self.messages.push(anthropic::tool_results(results)),
        }
    }
}

/// Stateless parameters for a single HTTP model turn.
pub struct TurnRequest<'a> {
    /// Wire dialect.
    pub style: Style,
    /// Provider ID (`gemini`, `openai`, `openrouter`, `anthropic`, `custom`, ...).
    pub provider_id: &'a str,
    /// Display name for user-safe error messages.
    pub service_name: &'a str,
    /// Secret API key.
    pub api_key: &'a Secret<String>,
    /// Model ID.
    pub model: &'a str,
    /// Base URL (Gemini `models/` prefix, OpenAI `/v1`, Anthropic `/v1`).
    pub base_url: &'a str,
    /// System prompt.
    pub system: &'a str,
    /// Dialect-native message/content list.
    pub messages: &'a [Value],
    /// Gemini-style tool declaration JSON array.
    pub tools_gemini: &'a Value,
    /// Per-read idle timeout.
    pub idle: Duration,
    /// Current epoch milliseconds (for Gemini daily quota reset messages).
    pub now_ms: i64,
    /// Optional IANA time zone (e.g. `"Africa/Lagos"`).
    pub zone: Option<&'a str>,
}

/// Executes one non-streaming model turn over the shared pooled HTTP client.
pub async fn call_turn(req: &TurnRequest<'_>) -> Result<Turn, CallFailure> {
    call_turn_with(req, None).await
}

/// [`call_turn`] with `extra` fields in the request (asking an OpenAI-style service for no thinking).
pub async fn call_turn_with(req: &TurnRequest<'_>, extra: Option<&Value>) -> Result<Turn, CallFailure> {
    let wire = prepare_turn(req, false, extra)?;
    let header_refs: Vec<(&str, &str)> = wire.headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let is_gemini = req.style == Style::Gemini;
    let json_body =
        post_json(&wire.url, &header_refs, &wire.body, req.service_name, is_gemini, req.idle, req.now_ms, req.zone)
            .await?;
    parse_whole(req, &json_body)
}

/// Reads a whole answer, in the service's own form.
pub(crate) fn parse_whole(req: &TurnRequest<'_>, body: &Value) -> Result<Turn, CallFailure> {
    match req.style {
        Style::Gemini => gemini::parse_response(body),
        Style::OpenAi => openai::parse_response(req.service_name, body),
        Style::Anthropic => anthropic::parse_response(body),
    }
}

/// The request `req` stands for, with `extra` fields where the service takes them.
pub(crate) fn prepare_turn(
    req: &TurnRequest<'_>,
    stream: bool,
    extra: Option<&Value>,
) -> Result<WireRequest, CallFailure> {
    let mut wire = prepare_wire(
        req.style,
        req.provider_id,
        req.service_name,
        req.api_key,
        req.model,
        req.base_url,
        req.system,
        req.messages,
        req.tools_gemini,
        stream,
    )?;
    if req.style == Style::OpenAi
        && let (Some(body), Some(more)) = (wire.body.as_object_mut(), extra.and_then(Value::as_object))
    {
        body.extend(more.clone());
    }
    if req.style == Style::Anthropic
        && let Some(to) = extra.and_then(|x| x.get("remember_to")).and_then(Value::as_i64)
    {
        anthropic::remember(&mut wire.body, to);
    }
    Ok(wire)
}

fn build_initial_messages(style: Style, history: &[(bool, String)], user: &str, media: &[Media]) -> Vec<Value> {
    let mut messages = Vec::with_capacity(history.len() + 1);
    match style {
        Style::Gemini => {
            for &(from_user, ref text) in history {
                messages.push(if from_user { gemini::user_text(text) } else { gemini::model_text(text) });
            }
            if media.is_empty() {
                messages.push(gemini::user_text(user));
            } else {
                let mut parts = Vec::with_capacity(media.len() + 1);
                for m in media {
                    if m.file_uri.is_empty() {
                        parts.push(json!({ "inline_data": { "mime_type": m.mime, "data": m.base64 } }));
                    } else {
                        parts.push(json!({ "file_data": { "mime_type": m.mime, "file_uri": m.file_uri } }));
                    }
                }
                parts.push(json!({ "text": user }));
                messages.push(json!({ "role": "user", "parts": parts }));
            }
        }
        Style::OpenAi => {
            for &(from_user, ref text) in history {
                messages.push(json!({ "role": if from_user { "user" } else { "assistant" }, "content": text }));
            }
            if media.is_empty() {
                messages.push(json!({ "role": "user", "content": user }));
            } else {
                let mut parts = Vec::with_capacity(media.len() + 1);
                parts.push(json!({ "type": "text", "text": user }));
                for m in media {
                    if m.is_pdf() {
                        let filename = if m.name.trim().is_empty() { "document.pdf" } else { m.name.as_str() };
                        parts.push(json!({
                            "type": "file",
                            "file": {
                                "filename": filename,
                                "file_data": format!("data:application/pdf;base64,{}", m.base64),
                            }
                        }));
                    } else {
                        parts.push(json!({
                            "type": "image_url",
                            "image_url": { "url": format!("data:{};base64,{}", m.mime, m.base64) }
                        }));
                    }
                }
                messages.push(json!({ "role": "user", "content": parts }));
            }
        }
        Style::Anthropic => {
            for &(from_user, ref text) in history {
                messages.push(json!({ "role": if from_user { "user" } else { "assistant" }, "content": text }));
            }
            if media.is_empty() {
                messages.push(json!({ "role": "user", "content": user }));
            } else {
                let mut parts = Vec::with_capacity(media.len() + 1);
                for m in media {
                    let kind = if m.is_pdf() { "document" } else { "image" };
                    parts.push(json!({
                        "type": kind,
                        "source": {
                            "type": "base64",
                            "media_type": m.mime,
                            "data": m.base64,
                        }
                    }));
                }
                parts.push(json!({ "type": "text", "text": user }));
                messages.push(json!({ "role": "user", "content": parts }));
            }
            anthropic::normalize_leading_user(&mut messages);
        }
    }
    messages
}

pub(crate) struct WireRequest {
    pub(crate) url: String,
    pub(crate) headers: Vec<(&'static str, String)>,
    pub(crate) body: Value,
}

#[allow(clippy::too_many_arguments)]
fn prepare_wire(
    style: Style,
    provider_id: &str,
    service_name: &str,
    api_key: &Secret<String>,
    model: &str,
    base_url: &str,
    system: &str,
    messages: &[Value],
    tools_gemini: &Value,
    stream: bool,
) -> Result<WireRequest, CallFailure> {
    let trimmed_base = base_url.trim();
    let trimmed_model = model.trim();
    let key = api_key.expose_secret().trim();
    match style {
        Style::Gemini => {
            let base = if trimmed_base.is_empty() {
                gemini::endpoint(None)
            } else if trimmed_base.starts_with("http://127.0.0.1:") {
                trimmed_base
            } else {
                gemini::endpoint(Some(trimmed_base))
            };
            let suffix = if stream { ":streamGenerateContent?alt=sse" } else { ":generateContent" };
            let url = format!("{base}{trimmed_model}{suffix}");
            let trimmed_contents = gemini::trim_screens(messages, 2);
            let body = gemini::build_request(system, &trimmed_contents, tools_gemini, trimmed_model);
            Ok(WireRequest { url, headers: vec![("x-goog-api-key", key.to_owned())], body })
        }
        Style::OpenAi => {
            if trimmed_base.is_empty() {
                return Err(CallFailure::new("Set the address of your service in Me.", 0, false, 0));
            }
            if trimmed_model.is_empty() {
                return Err(CallFailure::new(format!("Choose a model for {service_name} in Me."), 0, false, 0));
            }
            let url = format!("{}/chat/completions", trimmed_base.trim_end_matches('/'));
            let tools = translate_tools_openai(tools_gemini)?;
            let body = openai::build_request(provider_id, trimmed_model, system, messages, &tools);
            let mut headers = vec![("Authorization", format!("Bearer {key}"))];
            if provider_id == "openrouter" {
                headers.push(("HTTP-Referer", "https://github.com/anjystar10/atlas".to_owned()));
                headers.push(("X-Title", "Atlas".to_owned()));
            }
            Ok(WireRequest { url, headers, body })
        }
        Style::Anthropic => {
            let url = format!("{}/messages", trimmed_base.trim_end_matches('/'));
            let tools = translate_tools_anthropic(tools_gemini)?;
            let body = anthropic::build_request(trimmed_model, system, messages, &tools);
            let headers =
                vec![("x-api-key", key.to_owned()), ("anthropic-version", anthropic::ANTHROPIC_VERSION.to_owned())];
            Ok(WireRequest { url, headers, body })
        }
    }
}

/// Converts a Gemini-style tool declaration array to OpenAI Chat Completions format.
pub fn translate_tools_openai(tools_gemini: &Value) -> Result<Value, CallFailure> {
    if tools_gemini.as_array().is_some_and(Vec::is_empty) {
        return Ok(Value::Array(Vec::new()));
    }
    ToolRegistry::from_gemini_declarations(tools_gemini)
        .map(|reg| reg.to_openai_array())
        .map_err(|e| CallFailure::new(e, 0, false, 0))
}

/// Converts a Gemini-style tool declaration array to Anthropic Messages format.
pub fn translate_tools_anthropic(tools_gemini: &Value) -> Result<Value, CallFailure> {
    if tools_gemini.as_array().is_some_and(Vec::is_empty) {
        return Ok(Value::Array(Vec::new()));
    }
    ToolRegistry::from_gemini_declarations(tools_gemini)
        .map(|reg| reg.to_anthropic_array())
        .map_err(|e| CallFailure::new(e, 0, false, 0))
}

/// One incremental chunk decoded from a provider's SSE stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamChunk {
    /// Assistant text fragment.
    TextDelta(String),
    /// Incremental tool call fragment.
    ToolCallDelta {
        /// Zero-based tool call index within the turn.
        index: usize,
        /// Optional tool call ID.
        id: Option<String>,
        /// Optional tool name.
        name: Option<String>,
        /// Partial JSON argument fragment.
        args_fragment: String,
    },
    /// Gemini returns complete functionCall objects in a stream chunk.
    CompleteToolCall(ToolCall),
    /// Raw Gemini part preserved verbatim (including `thought` and `thoughtSignature`, `P3-R7` H6).
    GeminiRawPart(Value),
    /// Stop/finish reason reported by the provider.
    Finish(String),
    /// Explicit end-of-stream marker (`[DONE]` or `message_stop`).
    Done,
}

/// Whether the answer ended because it got too long, in each service's word for it.
fn ended_at_limit(finish_reason: &str) -> bool {
    ["length", "max_tokens", "model_length", "model_context_window_exceeded"]
        .iter()
        .any(|w| finish_reason.eq_ignore_ascii_case(w))
}

/// Takes the keys out of an error sent as a stream event (P3-R20), before its message is read and shortened.
fn clean_error_event(ev: &mut SseEvent, secrets: &[&str]) {
    if ev.data.contains("\"error\"")
        && let Ok(mut v) = serde_json::from_str::<Value>(&ev.data)
    {
        atlas_core::echo::mask_error(&mut v, secrets);
        ev.data = v.to_string();
    }
}

/// Parses one [`SseEvent`] for `style` into zero or more [`StreamChunk`] items.
pub fn parse_sse_event(style: Style, service: &str, ev: &SseEvent) -> Result<Vec<StreamChunk>, CallFailure> {
    let data = ev.data.trim();
    if data.is_empty() {
        return Ok(Vec::new());
    }
    if data == "[DONE]" {
        return Ok(vec![StreamChunk::Done]);
    }
    let val: Value = serde_json::from_str(data)
        .map_err(|_| CallFailure::new(format!("{service} sent back something unreadable."), 0, false, 0))?;
    match style {
        Style::OpenAi => parse_openai_sse(service, &val),
        Style::Anthropic => parse_anthropic_sse(&ev.event, &val),
        Style::Gemini => parse_gemini_sse(&val),
    }
}

fn parse_openai_sse(service: &str, val: &Value) -> Result<Vec<StreamChunk>, CallFailure> {
    if let Some(err) = openai::body_error(service, val) {
        return Err(err);
    }
    let mut out = Vec::new();
    let Some(choice) = val.get("choices").and_then(Value::as_array).and_then(|a| a.first()) else {
        return Ok(out);
    };
    if let Some(delta) = choice.get("delta") {
        if let Some(text) = delta.get("content").and_then(Value::as_str)
            && !text.is_empty()
        {
            out.push(StreamChunk::TextDelta(text.to_owned()));
        }
        if let Some(tcs) = delta.get("tool_calls").and_then(Value::as_array) {
            for (pos, tc) in tcs.iter().enumerate() {
                let index =
                    tc.get("index").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(pos);
                let id = tc.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned);
                let name = tc
                    .get("function")
                    .and_then(|f| f.get("name"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let args_fragment = tc
                    .get("function")
                    .and_then(|f| f.get("arguments"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                out.push(StreamChunk::ToolCallDelta { index, id, name, args_fragment });
            }
        }
    }
    if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str)
        && !reason.is_empty()
    {
        out.push(StreamChunk::Finish(reason.to_owned()));
    }
    Ok(out)
}

fn parse_anthropic_sse(event: &str, val: &Value) -> Result<Vec<StreamChunk>, CallFailure> {
    let ev_type = if event.is_empty() { val.get("type").and_then(Value::as_str).unwrap_or("") } else { event };
    let mut out = Vec::new();
    match ev_type {
        "content_block_start" => {
            if let Some(block) = val.get("content_block")
                && block.get("type").and_then(Value::as_str) == Some("tool_use")
            {
                let index = val.get("index").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
                let id = block.get("id").and_then(Value::as_str).map(str::to_owned);
                let name = block.get("name").and_then(Value::as_str).map(str::to_owned);
                out.push(StreamChunk::ToolCallDelta { index, id, name, args_fragment: String::new() });
            }
        }
        "content_block_delta" => {
            if let Some(delta) = val.get("delta") {
                match delta.get("type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        if let Some(t) = delta.get("text").and_then(Value::as_str)
                            && !t.is_empty()
                        {
                            out.push(StreamChunk::TextDelta(t.to_owned()));
                        }
                    }
                    Some("input_json_delta") => {
                        let index =
                            val.get("index").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
                        let partial = delta.get("partial_json").and_then(Value::as_str).unwrap_or("").to_owned();
                        out.push(StreamChunk::ToolCallDelta { index, id: None, name: None, args_fragment: partial });
                    }
                    _ => {}
                }
            }
        }
        "message_delta" => {
            if let Some(reason) = val.get("delta").and_then(|d| d.get("stop_reason")).and_then(Value::as_str)
                && !reason.is_empty()
            {
                out.push(StreamChunk::Finish(reason.to_owned()));
            }
        }
        "message_stop" => out.push(StreamChunk::Done),
        "error" => {
            let msg = val.get("error").and_then(|e| e.get("message")).and_then(Value::as_str).unwrap_or("stream error");
            return Err(CallFailure::new(format!("Claude error: {msg}"), 502, false, 0));
        }
        _ => {}
    }
    Ok(out)
}

fn parse_gemini_sse(val: &Value) -> Result<Vec<StreamChunk>, CallFailure> {
    if let Some(block) =
        val.get("promptFeedback").and_then(|pf| pf.get("blockReason")).and_then(Value::as_str).filter(|s| !s.is_empty())
    {
        return Err(CallFailure::new(format!("Gemini refused that message ({block})."), 0, false, 0));
    }
    let mut out = Vec::new();
    let Some(cand) = val.get("candidates").and_then(Value::as_array).and_then(|a| a.first()) else {
        return Ok(out);
    };
    if let Some(parts) = cand.get("content").and_then(|c| c.get("parts")).and_then(Value::as_array) {
        for p in parts {
            // Preserve every Gemini part verbatim in order, including thought & thoughtSignature (P3-R7 H6).
            out.push(StreamChunk::GeminiRawPart(p.clone()));
            if p.get("thought").and_then(Value::as_bool).unwrap_or(false) {
                continue;
            }
            if let Some(t) = p.get("text").and_then(Value::as_str)
                && !t.is_empty()
            {
                out.push(StreamChunk::TextDelta(t.to_owned()));
            }
            if let Some(fc) = p.get("functionCall").and_then(Value::as_object) {
                let name = fc.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
                let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                let id = fc.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned);
                out.push(StreamChunk::CompleteToolCall(ToolCall::new(name, args, id)));
            }
        }
    }
    if let Some(reason) = cand.get("finishReason").and_then(Value::as_str)
        && !reason.is_empty()
    {
        out.push(StreamChunk::Finish(reason.to_owned()));
    }
    Ok(out)
}

#[derive(Default)]
struct PartialCall {
    id: Option<String>,
    name: String,
    args: String,
}

/// Assembles incremental [`StreamChunk`] items into a complete [`Turn`].
pub struct StreamAccumulator {
    style: Style,
    text: String,
    partials: BTreeMap<usize, PartialCall>,
    complete_calls: Vec<ToolCall>,
    gemini_parts: Vec<Value>,
    finish_reason: String,
    saw_end: bool,
    /// The service's own "that was all" (`[DONE]`, `message_stop`) was seen: nothing more is coming.
    done: bool,
}

impl StreamAccumulator {
    /// Creates an empty accumulator for `style`.
    pub fn new(style: Style) -> Self {
        Self {
            style,
            text: String::new(),
            partials: BTreeMap::new(),
            complete_calls: Vec::new(),
            gemini_parts: Vec::new(),
            finish_reason: String::new(),
            saw_end: false,
            done: false,
        }
    }

    /// Applies one decoded stream chunk.
    pub fn apply(&mut self, chunk: StreamChunk) {
        match chunk {
            StreamChunk::TextDelta(t) => self.text.push_str(&t),
            StreamChunk::ToolCallDelta { index, id, name, args_fragment } => {
                let entry = self.partials.entry(index).or_default();
                if let Some(i) = id {
                    entry.id = Some(i);
                }
                if let Some(n) = name {
                    entry.name.push_str(&n);
                }
                entry.args.push_str(&args_fragment);
            }
            StreamChunk::CompleteToolCall(call) => self.complete_calls.push(call),
            StreamChunk::GeminiRawPart(part) => self.gemini_parts.push(part),
            StreamChunk::Finish(reason) => {
                if !reason.is_empty() && (self.style == Style::OpenAi || self.style == Style::Gemini) {
                    self.saw_end = true;
                }
                self.finish_reason = reason;
            }
            StreamChunk::Done => {
                self.done = true;
                if self.style == Style::OpenAi || self.style == Style::Anthropic {
                    self.saw_end = true;
                }
            }
        }
    }

    /// Finalizes the accumulated stream into a [`Turn`], requiring the dialect's end marker (`P3-R8`).
    pub fn finish(self, service: &str) -> Result<Turn, CallFailure> {
        self.finish_with_cancel(service, false)
    }

    /// Finalizes the accumulated stream into a [`Turn`]. When `cancelled` is false, requires the dialect's end
    /// marker (OpenAI `[DONE]` or `finish_reason`, Anthropic `message_stop`, Gemini `finishReason`), else returns
    /// an offline failure (`"{service} stopped before finishing."`) so KeyRouter retries (`P3-R8`).
    pub fn finish_with_cancel(self, service: &str, cancelled: bool) -> Result<Turn, CallFailure> {
        if !cancelled && !self.saw_end {
            return Err(CallFailure::new(format!("{service} stopped before finishing."), 0, true, 0));
        }
        let cut_off = || {
            let why = format!("{service} was cut off in the middle of a step, so nothing was done. Try again.");
            CallFailure::new(why, 0, false, 0)
        };
        // at the length limit, the last call may have been cut before its first argument: nothing written isn't the same
        // as nothing needed (014-R5)
        let at_limit = ended_at_limit(&self.finish_reason);
        let last = self.partials.keys().next_back().copied();
        let mut calls = Vec::new();
        let mut gemini_parts = self.gemini_parts;
        if cancelled {
            // he stopped it: whatever it was about to do, half written or whole, isn't done (P3-R21)
            gemini_parts.retain(|p| p.get("functionCall").is_none());
        } else {
            calls = self.complete_calls;
            let unsaid = |c: &ToolCall| c.args.as_object().is_none_or(Map::is_empty);
            if at_limit && last.is_none() && calls.last().is_some_and(unsaid) {
                return Err(cut_off());
            }
            for (idx, partial) in self.partials {
                if at_limit && last == Some(idx) && partial.args.trim().is_empty() {
                    return Err(cut_off());
                }
                let id = partial.id.unwrap_or_else(|| format!("call_{idx}"));
                let call = ToolCall::from_text(partial.name, &partial.args, Some(id));
                if call.raw_args.is_some() {
                    // cut off in the middle (the length limit): never run with its arguments missing (P3-R21)
                    return Err(cut_off());
                }
                calls.push(call);
            }
        }
        let trimmed = self.text.trim().to_owned();
        if calls.is_empty() && trimmed.is_empty() {
            let msg = match self.style {
                Style::Gemini => match self.finish_reason.as_str() {
                    "SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "SPII" => {
                        "Gemini wouldn't answer that one.".to_owned()
                    }
                    "MAX_TOKENS" => "Gemini ran out of room before answering.".to_owned(),
                    "MALFORMED_FUNCTION_CALL" => "Gemini got muddled calling a tool. Try asking again.".to_owned(),
                    "" => "Gemini sent back an empty answer.".to_owned(),
                    other => format!("Gemini sent back an empty answer ({other})."),
                },
                Style::OpenAi | Style::Anthropic => {
                    format!("{service} sent back an empty answer ({}).", self.finish_reason)
                }
            };
            return Err(CallFailure::new(msg, 0, false, 0));
        }
        let raw_content = build_raw_content(self.style, &self.text, &calls, &gemini_parts);
        Ok(Turn { raw_content, text: trimmed, calls, finish_reason: self.finish_reason, thought_in_text: false })
    }
}

fn build_raw_content(style: Style, text: &str, calls: &[ToolCall], gemini_parts: &[Value]) -> Value {
    match style {
        Style::Gemini => {
            if !gemini_parts.is_empty() {
                return json!({ "role": "model", "parts": gemini_parts });
            }
            let mut parts = Vec::new();
            if !text.is_empty() {
                parts.push(json!({ "text": text }));
            }
            for c in calls {
                let mut fc = Map::new();
                fc.insert("name".into(), Value::String(c.name.clone()));
                fc.insert("args".into(), c.args.clone());
                if let Some(id) = &c.id {
                    fc.insert("id".into(), Value::String(id.clone()));
                }
                parts.push(json!({ "functionCall": Value::Object(fc) }));
            }
            json!({ "role": "model", "parts": parts })
        }
        Style::OpenAi => {
            let mut obj = Map::new();
            obj.insert("role".into(), Value::String("assistant".into()));
            if text.is_empty() && !calls.is_empty() {
                obj.insert("content".into(), Value::Null);
            } else {
                obj.insert("content".into(), Value::String(text.to_owned()));
            }
            if !calls.is_empty() {
                let tcs: Vec<Value> = calls
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        json!({
                            "id": c.id.clone().unwrap_or_else(|| format!("call_{i}")),
                            "type": "function",
                            "function": {
                                "name": c.name,
                                "arguments": c.args.to_string(),
                            }
                        })
                    })
                    .collect();
                obj.insert("tool_calls".into(), Value::Array(tcs));
            }
            Value::Object(obj)
        }
        Style::Anthropic => {
            let mut content = Vec::new();
            if !text.is_empty() {
                content.push(json!({ "type": "text", "text": text }));
            }
            for c in calls {
                content.push(json!({
                    "type": "tool_use",
                    "id": c.id.clone().unwrap_or_default(),
                    "name": c.name,
                    "input": c.args,
                }));
            }
            json!({ "role": "assistant", "content": content })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::built_in;

    #[test]
    fn rejects_video_on_non_gemini_provider() {
        let openai = built_in().into_iter().find(|p| p.id == "openai").unwrap();
        let err = Session::open(SessionConfig {
            provider: &openai,
            api_key: Secret::new("sk-test".into()),
            model: openai.default_model.clone(),
            base_url: openai.base_url.clone(),
            history: &[],
            user: "watch this",
            media: &[Media {
                mime: "video/mp4".into(),
                base64: "AAAA".into(),
                name: "clip.mp4".into(),
                file_uri: String::new(),
            }],
            tools_gemini: json!([]),
        })
        .unwrap_err();
        assert!(err.message.contains("can't watch videos"));
    }

    #[test]
    fn accumulates_openai_anthropic_and_gemini_streams() {
        // OpenAI text + tool call deltas
        let mut oai = StreamAccumulator::new(Style::OpenAi);
        let evs = [
            SseEvent { event: String::new(), data: r#"{"choices":[{"delta":{"content":"Hi "}}]}"#.into(), id: None, retry_ms: None },
            SseEvent { event: String::new(), data: r#"{"choices":[{"delta":{"content":"there"}}]}"#.into(), id: None, retry_ms: None },
            SseEvent { event: String::new(), data: r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"tap","arguments":"{\"el\":"}}]}}]}"#.into(), id: None, retry_ms: None },
            SseEvent { event: String::new(), data: r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"3}"}}]},"finish_reason":"tool_calls"}]}"#.into(), id: None, retry_ms: None },
            SseEvent { event: String::new(), data: "[DONE]".into(), id: None, retry_ms: None },
        ];
        for ev in &evs {
            for ch in parse_sse_event(Style::OpenAi, "OpenAI", ev).unwrap() {
                oai.apply(ch);
            }
        }
        let t = oai.finish("OpenAI").unwrap();
        assert_eq!(t.text, "Hi there");
        assert_eq!(t.calls.len(), 1);
        assert_eq!(t.calls[0].name, "tap");
        assert_eq!(t.calls[0].args["el"], 3);
        assert_eq!(t.finish_reason, "tool_calls");

        // Anthropic text + input_json_delta
        let mut ant = StreamAccumulator::new(Style::Anthropic);
        let aevs = [
            SseEvent {
                event: "content_block_start".into(),
                data: r#"{"index":0,"content_block":{"type":"tool_use","id":"tu1","name":"read_log"}}"#.into(),
                id: None,
                retry_ms: None,
            },
            SseEvent {
                event: "content_block_delta".into(),
                data: r#"{"index":0,"delta":{"type":"input_json_delta","partial_json":"{\"limit\":5}"}}"#.into(),
                id: None,
                retry_ms: None,
            },
            SseEvent {
                event: "message_delta".into(),
                data: r#"{"delta":{"stop_reason":"tool_use"}}"#.into(),
                id: None,
                retry_ms: None,
            },
            SseEvent { event: "message_stop".into(), data: "{}".into(), id: None, retry_ms: None },
        ];
        for ev in &aevs {
            for ch in parse_sse_event(Style::Anthropic, "Claude", ev).unwrap() {
                ant.apply(ch);
            }
        }
        let t = ant.finish("Claude").unwrap();
        assert_eq!(t.calls[0].name, "read_log");
        assert_eq!(t.calls[0].args["limit"], 5);
        assert_eq!(t.finish_reason, "tool_use");

        // Gemini skips thought parts
        let mut gem = StreamAccumulator::new(Style::Gemini);
        let gev = SseEvent {
            event: String::new(),
            data: r#"{"candidates":[{"content":{"parts":[{"text":"hmm","thought":true},{"text":"Done."}]},"finishReason":"STOP"}]}"#.into(),
            id: None,
            retry_ms: None,
        };
        for ch in parse_sse_event(Style::Gemini, "Gemini", &gev).unwrap() {
            gem.apply(ch);
        }
        let t = gem.finish("Gemini").unwrap();
        assert_eq!(t.text, "Done.");
        assert_eq!(t.finish_reason, "STOP");
    }
}
