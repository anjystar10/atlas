//! # Phase 3 UniFFI exports (`atlas-brain`)
//!
//! Thin boundary layer between Kotlin (`RustBrain.kt`) and `atlas-brain`. No business logic lives here: every function
//! converts UniFFI records/JSON strings, calls `atlas-brain`, and maps errors cleanly to [`BrainError`].

use std::sync::{Arc, mpsc};
use std::time::Duration;

use atlas_brain::catalog::{Provider, Style};
use atlas_brain::pool::{CallFailure, Cause};
use atlas_brain::session::{TurnRequest, call_turn_with, translate_tools_anthropic, translate_tools_openai};
use atlas_brain::stream::{Said, write_turn};
use atlas_brain::tools::{ToolAccess, classify_access};
use atlas_brain::{Turn, catalog, gemini, openai, pool, types};
use atlas_core::Secret;
use serde_json::Value;

/// Retry wait computed by `KeyRouter.waitFor`.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BrainWait {
    /// Delay in milliseconds.
    pub ms: u64,
    /// True when the wait came from the server's own hint (`Retry-After`, `retryDelay`, etc.).
    pub asked: bool,
}

/// One tool call returned by a model.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BrainToolCall {
    /// Function name.
    pub name: String,
    /// Arguments JSON object text; as the model wrote it when Rust couldn't read it (Kotlin's reader is more forgiving).
    pub args_json: String,
    /// Optional provider call ID.
    pub id: Option<String>,
}

/// One reply turn from a model.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BrainTurn {
    /// Raw assistant turn JSON (preserves Gemini thought signatures, OpenAI tool_calls, etc.).
    pub raw_content_json: String,
    /// Trimmed assistant text.
    pub text: String,
    /// Tool calls requested by the model.
    pub calls: Vec<BrainToolCall>,
    /// Provider finish/stop reason.
    pub finish_reason: String,
    /// Some of the model's thinking stood in its text (it's out of `text`).
    #[uniffi(default = false)]
    pub thought_in_text: bool,
}

/// Structured failure returned by `body_error` or provider HTTP calls.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BrainCallFailure {
    /// User-safe scrubbed error message.
    pub message: String,
    /// HTTP status code (0 if none).
    pub code: u16,
    /// True if the failure happened before receiving an HTTP response.
    pub offline: bool,
    /// Server-requested retry delay in milliseconds (0 if none).
    pub retry_after_ms: u64,
}

/// Parameters for one synchronous (blocking via `atlas_core::rt::block_on`) model turn.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrainCallRequest {
    /// `"gemini"`, `"openai"`, or `"anthropic"`.
    pub style: String,
    /// Provider ID (`gemini`, `openai`, `openrouter`, `anthropic`, `custom`, ...).
    pub provider_id: String,
    /// Display name for user-safe error messages.
    pub service_name: String,
    /// API key (redacted in `Debug`, immediately wrapped in `Secret<String>`, and never logged).
    pub api_key: String,
    /// Model ID.
    pub model: String,
    /// Base URL.
    pub base_url: String,
    /// System prompt.
    pub system: String,
    /// Dialect-native message/content list as a JSON array string.
    pub messages_json: String,
    /// Gemini-style tool declaration JSON array string.
    pub tools_json: String,
    /// Per-read idle timeout in milliseconds (0 uses default 120 s).
    pub idle_timeout_ms: u64,
    /// Current epoch milliseconds.
    pub now_ms: i64,
    /// Optional IANA time zone name (e.g. `"Africa/Lagos"`).
    pub zone: Option<String>,
    /// Fields to add to an OpenAI-style request, as a JSON object (asking for no thinking).
    #[uniffi(default = None)]
    pub extra_json: Option<String>,
    /// Whether this model's thinking came in its text the last time; none when it hasn't been seen yet.
    #[uniffi(default = None)]
    pub thought_in_text_before: Option<bool>,
}

// P3-R9 (H9): hand-written Debug so an API key never leaks into logs, assertions, or panic payloads.
impl std::fmt::Debug for BrainCallRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrainCallRequest")
            .field("style", &self.style)
            .field("provider_id", &self.provider_id)
            .field("service_name", &self.service_name)
            .field("api_key", &"[redacted]")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .field("system", &self.system)
            .field("messages_json", &self.messages_json)
            .field("tools_json", &self.tools_json)
            .field("idle_timeout_ms", &self.idle_timeout_ms)
            .field("now_ms", &self.now_ms)
            .field("zone", &self.zone)
            .field("extra_json", &self.extra_json)
            .field("thought_in_text_before", &self.thought_in_text_before)
            .finish()
    }
}

/// Error returned across UniFFI for brain calls. Not flat so `CallFailed` preserves status/offline/retry metadata
/// and `NotSent` vs `Panicked` prevent double-sending after a request leaves (`P3-R15`).
#[derive(Debug, PartialEq, Eq, uniffi::Error)]
pub enum BrainError {
    /// Provider or model returned an error (do NOT fall back to Kotlin HTTP for this; rethrow as `Gemini.Failure`).
    CallFailed {
        /// User-safe scrubbed message (named `msg` so UniFFI's generated Kotlin exception does not clash with `Throwable.message`).
        msg: String,
        /// HTTP status code (0 if none).
        code: u16,
        /// Whether the network call failed before getting a response.
        offline: bool,
        /// Server-requested wait in milliseconds (0 if none).
        retry_after_ms: u64,
        /// What the service said when it didn't accept the request (400, 422), keys out of it; else empty. Never shown.
        body: String,
        /// The answer was empty; true when all it held was the model's thinking.
        empty: Option<bool>,
    },
    /// Nothing was sent: bad JSON or an unknown dialect, or no connection could be made (a certificate refused, no CA files, a
    /// Wi-Fi that needs a proxy, P3-R19). Kotlin tries once.
    NotSent {
        /// Description of the bad input.
        why: String,
    },
    /// Rust runtime panicked during or after sending (count as fallback, do NOT re-send via Kotlin HTTP).
    Panicked {
        /// User-safe scrubbed failure message.
        msg: String,
    },
}

impl std::fmt::Display for BrainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BrainError::CallFailed { msg, .. } | BrainError::Panicked { msg } => f.write_str(msg),
            BrainError::NotSent { why } => f.write_str(why),
        }
    }
}

fn map_call_failure(f: CallFailure) -> BrainError {
    if f.not_sent {
        // no connection was made: Kotlin's own way may get through, and nothing can happen twice (P3-R19)
        return BrainError::NotSent { why: f.message };
    }
    BrainError::CallFailed {
        msg: f.message,
        code: f.code,
        offline: f.offline,
        retry_after_ms: f.retry_after_ms,
        body: f.body,
        empty: f.empty,
    }
}

fn map_turn(t: Turn) -> BrainTurn {
    let calls = t
        .calls
        .into_iter()
        .map(|c| BrainToolCall { name: c.name, args_json: c.raw_args.unwrap_or_else(|| c.args.to_string()), id: c.id })
        .collect();
    BrainTurn {
        raw_content_json: t.raw_content.to_string(),
        text: t.text,
        calls,
        finish_reason: t.finish_reason,
        thought_in_text: t.thought_in_text,
    }
}

fn parse_json(text: &str, what: &str) -> Result<Value, BrainError> {
    serde_json::from_str::<Value>(text).map_err(|e| BrainError::NotSent { why: format!("invalid {what}: {e}") })
}

fn parse_style(style: &str) -> Result<Style, BrainError> {
    match style {
        "gemini" => Ok(Style::Gemini),
        "openai" => Ok(Style::OpenAi),
        "anthropic" => Ok(Style::Anthropic),
        other => Err(BrainError::NotSent { why: format!("unknown style: {other}") }),
    }
}

/// Guesses which provider a pasted key belongs to from its prefix (`Providers.guess`).
#[uniffi::export]
pub fn brain_guess_provider(key: &str) -> Option<String> {
    catalog::guess_provider(key).map(str::to_owned)
}

/// Picks the target provider ID for a pasted key (`Providers.keyTarget`).
/// `providers_json` is a JSON array of `{ "id": "...", "style": "gemini"|"openai"|"anthropic" }` objects.
#[uniffi::export]
pub fn brain_key_target(providers_json: &str, key: &str, shown_id: &str) -> String {
    let list: Vec<Provider> =
        serde_json::from_str::<Vec<Value>>(providers_json).ok().map_or_else(catalog::built_in, |arr| {
            arr.into_iter()
                .filter_map(|v| {
                    let id = v.get("id").and_then(Value::as_str)?.to_owned();
                    let style = match v.get("style").and_then(Value::as_str) {
                        Some("gemini") => Style::Gemini,
                        Some("anthropic") => Style::Anthropic,
                        _ => Style::OpenAi,
                    };
                    Some(Provider {
                        id,
                        name: String::new(),
                        style,
                        base_url: String::new(),
                        default_model: String::new(),
                        key_url: String::new(),
                        key_hint: String::new(),
                        note: String::new(),
                        custom: false,
                    })
                })
                .collect()
        });
    catalog::key_target(&list, key, shown_id).to_owned()
}

/// Whether a 400 error message blames the API key (`KeyRouter.keyProblem`).
#[uniffi::export]
pub fn brain_key_problem(message: &str) -> bool {
    pool::key_problem(message)
}

/// Masks key-shaped strings in `text` (`KeyRouter.scrubKeys` / `atlas_core::scrub::scrub`).
#[uniffi::export]
pub fn brain_scrub_keys(text: &str) -> String {
    atlas_core::scrub::scrub(text).into_owned()
}

/// Classifies a failure as `"passing"`, `"key"`, or `"other"` (`KeyRouter.cause`).
#[uniffi::export]
pub fn brain_cause(code: u16, offline: bool, message: &str) -> String {
    match pool::cause(code, offline, message) {
        Cause::Passing => "passing",
        Cause::Key => "key",
        Cause::Other => "other",
    }
    .to_owned()
}

/// Extracts a server retry delay hint in milliseconds (`KeyRouter.retryHint`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn brain_retry_hint(body: Option<String>, header: Option<String>) -> u64 {
    pool::retry_hint(body.as_deref(), header.as_deref())
}

/// Returns ms until midnight Pacific for Gemini daily quota bodies, or 0 (`KeyRouter.dailyResetMs`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn brain_daily_reset_ms(body: Option<String>, now_ms: i64) -> u64 {
    pool::daily_reset_ms(body.as_deref(), now_ms)
}

/// Computes the retry delay and whether it came from the server's hint (`KeyRouter.waitFor`).
#[uniffi::export]
pub fn brain_wait_for(code: u16, retry_after_ms: u64, attempt: u32) -> BrainWait {
    let (ms, asked) = pool::wait_for(code, retry_after_ms, attempt as usize);
    BrainWait { ms, asked }
}

/// Returns the safe Gemini endpoint (allows loopback `http://127.0.0.1:` overrides only).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn brain_gemini_endpoint(override_url: Option<String>) -> String {
    gemini::endpoint(override_url.as_deref()).to_owned()
}

/// Builds a Gemini `generateContent` JSON request body (`Gemini.request`).
#[uniffi::export]
pub fn brain_gemini_request(
    system: &str,
    contents_json: &str,
    tools_json: &str,
    model: &str,
) -> Result<String, BrainError> {
    let contents_val = parse_json(contents_json, "contents")?;
    let contents = contents_val
        .as_array()
        .ok_or_else(|| BrainError::NotSent { why: "contents must be a JSON array".to_owned() })?;
    let tools = parse_json(tools_json, "tools")?;
    Ok(gemini::build_request(system, contents, &tools, model).to_string())
}

/// Parses a Gemini `generateContent` JSON response (`Gemini.parse`).
#[uniffi::export]
pub fn brain_gemini_parse(body_json: &str) -> Result<BrainTurn, BrainError> {
    let val = parse_json(body_json, "gemini response")?;
    gemini::parse_response(&val).map(map_turn).map_err(map_call_failure)
}

/// Explains a Gemini HTTP error in plain scrubbed words (`Gemini.explain`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn brain_gemini_explain(code: u16, body: &str, now_ms: i64, zone: Option<String>) -> String {
    gemini::explain_in_zone(code, body, now_ms, zone.as_deref())
}

/// Trims older screen readings inside Gemini `functionResponse` turns (`Gemini.trimScreens`).
#[uniffi::export]
pub fn brain_gemini_trim_screens(contents_json: &str, keep: u32) -> Result<String, BrainError> {
    let val = parse_json(contents_json, "contents")?;
    let arr = val.as_array().ok_or_else(|| BrainError::NotSent { why: "contents must be a JSON array".to_owned() })?;
    Ok(Value::Array(gemini::trim_screens(arr, keep as usize)).to_string())
}

/// Converts Gemini-style tool declarations to OpenAI format (`Providers.openAiTools`).
#[uniffi::export]
pub fn brain_openai_tools(decl_json: &str) -> Result<String, BrainError> {
    let val = parse_json(decl_json, "tool declarations")?;
    translate_tools_openai(&val).map(|v| v.to_string()).map_err(map_call_failure)
}

/// Converts Gemini-style tool declarations to Anthropic format (`Providers.anthropicTools`).
#[uniffi::export]
pub fn brain_anthropic_tools(decl_json: &str) -> Result<String, BrainError> {
    let val = parse_json(decl_json, "tool declarations")?;
    translate_tools_anthropic(&val).map(|v| v.to_string()).map_err(map_call_failure)
}

/// Trims older screen readings inside OpenAI `tool` / Anthropic `tool_result` messages (`Providers.trimToolScreens`).
#[uniffi::export]
pub fn brain_trim_tool_screens(messages_json: &str, keep: u32) -> Result<String, BrainError> {
    let val = parse_json(messages_json, "messages")?;
    let arr = val.as_array().ok_or_else(|| BrainError::NotSent { why: "messages must be a JSON array".to_owned() })?;
    Ok(Value::Array(openai::trim_tool_screens(arr, keep as usize)).to_string())
}

/// Explains an OpenAI/Anthropic HTTP error in plain scrubbed words (`Providers.explain`).
#[uniffi::export]
pub fn brain_provider_explain(service: &str, code: u16, body: &str) -> String {
    types::explain_common(service, code, body)
}

/// Detects an error object inside an HTTP 200 OpenAI/OpenRouter body (`Providers.bodyError`).
#[uniffi::export]
pub fn brain_openai_body_error(service: &str, body_json: &str) -> Option<BrainCallFailure> {
    let val = serde_json::from_str::<Value>(body_json).ok()?;
    openai::body_error(service, &val).map(|f| BrainCallFailure {
        message: f.message,
        code: f.code,
        offline: f.offline,
        retry_after_ms: f.retry_after_ms,
    })
}

/// Returns `"read"` or `"write"` for a tool name (fail-closed to `"write"`).
#[uniffi::export]
pub fn brain_classify_tool_access(name: &str) -> String {
    match classify_access(name) {
        ToolAccess::Read => "read",
        ToolAccess::Write => "write",
    }
    .to_owned()
}

fn map_core_result(res: Result<Result<Turn, CallFailure>, atlas_core::Failure>) -> Result<BrainTurn, BrainError> {
    match res {
        Ok(Ok(turn)) => Ok(map_turn(turn)),
        Ok(Err(f)) => Err(map_call_failure(f)),
        Err(core_fail) => Err(BrainError::Panicked { msg: core_fail.words() }),
    }
}

/// A [`BrainCallRequest`] with its JSON read.
struct Ready {
    style: Style,
    provider_id: String,
    service_name: String,
    key: Secret<String>,
    model: String,
    base_url: String,
    system: String,
    messages: Vec<Value>,
    tools: Value,
    idle: Duration,
    now_ms: i64,
    zone: Option<String>,
    extra: Option<Value>,
    thought_before: Option<bool>,
}

impl Ready {
    fn from(req: BrainCallRequest) -> Result<Self, BrainError> {
        let style = parse_style(&req.style)?;
        let Value::Array(messages) = parse_json(&req.messages_json, "messages")? else {
            return Err(BrainError::NotSent { why: "messages must be a JSON array".to_owned() });
        };
        let tools = parse_json(&req.tools_json, "tools")?;
        let extra = req.extra_json.as_deref().map(|e| parse_json(e, "extra fields")).transpose()?;
        let idle = if req.idle_timeout_ms == 0 {
            atlas_brain::http::DEFAULT_IDLE_TIMEOUT
        } else {
            Duration::from_millis(req.idle_timeout_ms)
        };
        Ok(Self {
            style,
            provider_id: req.provider_id,
            service_name: req.service_name,
            key: Secret::new(req.api_key),
            model: req.model,
            base_url: req.base_url,
            system: req.system,
            messages,
            tools,
            idle,
            now_ms: req.now_ms,
            zone: req.zone,
            extra,
            thought_before: req.thought_in_text_before,
        })
    }

    fn turn(&self) -> TurnRequest<'_> {
        TurnRequest {
            style: self.style,
            provider_id: &self.provider_id,
            service_name: &self.service_name,
            api_key: &self.key,
            model: &self.model,
            base_url: &self.base_url,
            system: &self.system,
            messages: &self.messages,
            tools_gemini: &self.tools,
            idle: self.idle,
            now_ms: self.now_ms,
            zone: self.zone.as_deref(),
        }
    }
}

/// Opens a line to a service ahead of a request (`atlas_brain::http::warm`): a bare `HEAD /`, without a key.
#[uniffi::export]
pub fn brain_warm(url: &str) -> bool {
    let url = url.to_owned();
    atlas_core::rt::block_on(async move { Ok(atlas_brain::http::warm(&url).await) }).unwrap_or(false)
}

/// For tests on a phone: from now on nothing the core sends leaves this machine (`atlas_core::http::only_this_machine`). It can't be undone,
/// and nothing in the app calls it (NoInternetTest).
#[uniffi::export]
pub fn net_only_this_machine() {
    atlas_core::http::only_this_machine();
}

/// For tests on a phone: does a request to `url` get an answer? (To show that it doesn't.)
#[uniffi::export]
pub fn brain_try_reach(url: &str) -> bool {
    let url = url.to_owned();
    let ask = async move {
        let req = atlas_core::http::get(&url)?;
        Ok(atlas_core::http::try_send_idle(req, std::time::Duration::from_secs(8), "a test").await.is_ok())
    };
    atlas_core::rt::block_on(ask).unwrap_or(false)
}

/// For tests on a phone: the addresses the core asked for since [`net_only_this_machine`] and didn't get.
#[uniffi::export]
pub fn net_refused() -> Vec<String> {
    atlas_core::http::refused_so_far()
}

/// Executes one provider HTTP turn through `atlas-core`'s pooled client and runtime.
#[uniffi::export]
pub fn brain_call_turn(req: BrainCallRequest) -> Result<BrainTurn, BrainError> {
    let req = Ready::from(req)?;
    map_core_result(atlas_core::rt::block_on(async move { Ok(call_turn_with(&req.turn(), req.extra.as_ref()).await) }))
}

/// Gets an answer's words while it's being written. Called on the thread that called [`brain_write_turn`].
#[uniffi::export(with_foreign)]
pub trait BrainWords: Send + Sync {
    /// More words: to add to those before, or (`instead`) all of them so far. False: nobody wants the answer any more.
    fn words(&self, text: String, instead: bool) -> bool;
    /// It is thinking, not answering yet.
    fn thinking(&self);
}

enum Piece {
    Said(Said),
    Over(Box<Result<Turn, CallFailure>>),
}

/// [`brain_call_turn`] for an answer whose first sentence is spoken while the rest is still being written: `words` hears it
/// as it comes, and the whole turn comes back at the end, the same as from `brain_call_turn`.
///
/// What `words` does (the screen, the voice) runs here on the caller's thread, not on one of the phone's two network threads.
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires an owned Arc
pub fn brain_write_turn(req: BrainCallRequest, words: Arc<dyn BrainWords>) -> Result<BrainTurn, BrainError> {
    let req = Ready::from(req)?;
    let stopped = format!("Couldn't reach {}: stopped", req.service_name);
    let (send, pieces) = mpsc::channel::<Piece>();
    let work = async move {
        let tell = |said| send.send(Piece::Said(said)).is_ok();
        let out = write_turn(&req.turn(), req.extra.as_ref(), req.thought_before, tell).await;
        let _ = send.send(Piece::Over(Box::new(out)));
    };
    let rt = atlas_core::rt::runtime().map_err(|f| BrainError::NotSent { why: f.words() })?;
    let task = rt.spawn(work);
    for piece in pieces {
        let wanted = match piece {
            Piece::Over(out) => return (*out).map(map_turn).map_err(map_call_failure),
            Piece::Said(Said::More(text)) => words.words(text, false),
            Piece::Said(Said::Instead(text)) => words.words(text, true),
            Piece::Said(Said::Thinking) => {
                words.thinking();
                true
            }
        };
        if !wanted {
            task.abort(); // ends the connection now, not at the next word
            return Err(map_call_failure(CallFailure::new(stopped, 0, true, 0)));
        }
    }
    // the work ended without an answer: it panicked, perhaps after sending, so it's never sent again
    Err(BrainError::Panicked { msg: "Atlas hit a bug of its own while reading the answer.".to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brain_call_request_debug_redacts_api_key() {
        let canary = "sk-proj-DEBUG-CANARY-123456";
        let req = BrainCallRequest {
            style: "openai".into(),
            provider_id: "openai".into(),
            service_name: "OpenAI".into(),
            api_key: canary.into(),
            model: "gpt-6-sol".into(),
            base_url: "https://api.openai.com/v1".into(),
            system: "sys".into(),
            messages_json: "[]".into(),
            tools_json: "[]".into(),
            idle_timeout_ms: 0,
            now_ms: 0,
            zone: None,
            extra_json: None,
            thought_in_text_before: None,
        };
        let dbg = format!("{req:?}");
        assert!(!dbg.contains(canary), "api_key leaked in BrainCallRequest Debug: {dbg}");
        assert!(dbg.contains("[redacted]"));
    }

    #[test]
    fn runtime_panic_maps_to_brain_error_panicked() {
        let res = atlas_core::rt::block_on::<_, Result<Turn, CallFailure>>(async {
            panic!("simulated panic with sk-proj-PANIC-CANARY");
        });
        let err = map_core_result(res).unwrap_err();
        assert!(matches!(err, BrainError::Panicked { .. }), "expected Panicked, got {err:?}");
        assert!(!format!("{err:?}").contains("sk-proj-PANIC-CANARY"));
    }

    struct Hears {
        on: std::thread::ThreadId,
        stop: bool,
        said: std::sync::Mutex<String>,
    }
    impl BrainWords for Hears {
        fn words(&self, text: String, instead: bool) -> bool {
            assert_eq!(std::thread::current().id(), self.on, "on the caller's thread");
            let mut said = self.said.lock().unwrap();
            if instead {
                said.clear();
            }
            said.push_str(&text);
            !self.stop
        }
        fn thinking(&self) {}
    }

    /// Asks a stand-in that says "It is " and, half a second later, "five."; returns what was heard, the answer and the time.
    fn ask(stop: bool) -> (String, Result<BrainTurn, BrainError>, Duration) {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let _ = s.read(&mut [0_u8; 4096]);
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
            for (text, finish) in [("It is ", "null"), ("five.", "\"stop\"")] {
                let e = format!(r#"{{"choices":[{{"delta":{{"content":"{text}"}},"finish_reason":{finish}}}]}}"#);
                let _ = s.write_all(format!("data: {e}\n\n").as_bytes());
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        let req = BrainCallRequest {
            style: "openai".into(),
            provider_id: "custom".into(),
            service_name: "Mine".into(),
            api_key: "k".into(),
            model: "m".into(),
            base_url,
            system: "sys".into(),
            messages_json: r#"[{"role":"user","content":"hi"}]"#.into(),
            tools_json: "[]".into(),
            idle_timeout_ms: 5_000,
            now_ms: 0,
            zone: None,
            extra_json: None,
            thought_in_text_before: None,
        };
        let hears = Arc::new(Hears { on: std::thread::current().id(), stop, said: std::sync::Mutex::default() });
        let start = std::time::Instant::now();
        let out = brain_write_turn(req, hears.clone());
        let said = hears.said.lock().unwrap().clone();
        (said, out, start.elapsed())
    }

    #[test]
    fn words_are_heard_on_the_callers_thread_and_stop_ends_it() {
        let (said, out, _) = ask(false);
        assert_eq!((said.as_str(), out.unwrap().text.as_str()), ("It is five.", "It is five."));
        let (said, out, took) = ask(true);
        assert_eq!(said, "It is ");
        assert!(matches!(out, Err(BrainError::CallFailed { offline: true, .. })));
        assert!(took < Duration::from_millis(450), "it didn't wait for the next word: {took:?}");
    }
}
