//! # Shared wire types for model calls
//!
//! Provider-neutral representation of turns, tool calls, attached media, and per-provider Kotlin fallback counters.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A tool call requested by a model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    /// Function name.
    pub name: String,
    /// Arguments JSON object (empty object when omitted or malformed).
    pub args: Value,
    /// Optional provider-assigned call ID (required by OpenAI/Anthropic; optional on Gemini).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The arguments as they came, when they weren't JSON Rust can read (then `args` is empty). The phone's own reader is
    /// more forgiving, so it gets this text to try (P3-R22).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_args: Option<String>,
}

impl ToolCall {
    /// A call whose arguments were read.
    pub fn new(name: impl Into<String>, args: Value, id: Option<String>) -> Self {
        Self { name: name.into(), args, id, raw_args: None }
    }

    /// A call whose arguments came as text (`openai`'s way): read, or kept as `raw_args` when they can't be.
    pub fn from_text(name: impl Into<String>, text: &str, id: Option<String>) -> Self {
        match parse_args(text) {
            Some(args) => Self::new(name, args, id),
            None => {
                Self { raw_args: Some(text.to_owned()), ..Self::new(name, Value::Object(serde_json::Map::new()), id) }
            }
        }
    }
}

/// A tool's arguments from the text a model wrote: strict JSON first; if that fails, once more with the raw line breaks and
/// tabs inside strings escaped, which small models leave in and Android's reader accepts (P3-R22). Nothing at all means no
/// arguments. `None` when it still isn't JSON.
pub fn parse_args(text: &str) -> Option<Value> {
    if text.trim().is_empty() {
        return Some(Value::Object(serde_json::Map::new()));
    }
    serde_json::from_str(text).or_else(|_| serde_json::from_str(&escape_controls(text))).ok()
}

/// `text` with every control character that stands inside a JSON string written as its escape.
fn escape_controls(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let (mut in_string, mut escaped) = (false, false);
    for c in text.chars() {
        if in_string && c.is_ascii_control() && c != '\u{7f}' {
            // a backslash right before a real line break: the break is what was meant
            if escaped {
                out.pop();
                escaped = false;
            }
            match c {
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                other => {
                    let _ = write!(out, "\\u{:04x}", u32::from(other));
                }
            }
            continue;
        }
        out.push(c);
        if escaped {
            escaped = false;
        } else if in_string && c == '\\' {
            escaped = true;
        } else if c == '"' {
            in_string = !in_string;
        }
    }
    out
}

/// One reply from a model call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// Raw assistant turn to append to conversation history (preserves Gemini thought signatures, tool calls, etc.).
    pub raw_content: Value,
    /// Trimmed assistant text (empty when only calling tools).
    pub text: String,
    /// Tool calls requested by the model.
    pub calls: Vec<ToolCall>,
    /// Provider finish/stop reason (`STOP`, `stop`, `tool_calls`, `end_turn`, `MAX_TOKENS`, etc.).
    pub finish_reason: String,
    /// Some of the model's thinking stood in its text (it's out of [`Self::text`]): what the phone remembers about this model.
    pub thought_in_text: bool,
}

/// A tool call that was cut short isn't run; the answer is asked for again (502: it may pass). R35-R8.
pub fn cut_short(service: &str) -> crate::pool::CallFailure {
    let why = format!("{service}'s answer broke off in the middle of an action, so nothing was done.");
    crate::pool::CallFailure::new(why, 502, false, 0)
}

/// A picture, video, or PDF attached to a user message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Media {
    /// MIME type (`image/png`, `application/pdf`, `video/mp4`, etc.).
    pub mime: String,
    /// Base64-encoded bytes (empty when `file_uri` is set for Gemini Files API).
    #[serde(default)]
    pub base64: String,
    /// Original filename (used for PDFs on OpenAI-compatible services).
    #[serde(default)]
    pub name: String,
    /// URI for a file already uploaded to Gemini's Files API (Gemini only).
    #[serde(default)]
    pub file_uri: String,
}

impl Media {
    /// True if this attachment is a video.
    pub fn is_video(&self) -> bool {
        self.mime.starts_with("video/")
    }

    /// True if this attachment is a PDF.
    pub fn is_pdf(&self) -> bool {
        self.mime == "application/pdf"
    }
}

/// Per-provider switch back to Kotlin for one release, with counted fallbacks (required by section p3 & ROADMAP §2).
#[derive(Debug, Default)]
pub struct FallbackTracker {
    disabled_providers: Mutex<Vec<String>>,
    fallback_counts: Mutex<HashMap<String, u64>>,
}

impl FallbackTracker {
    /// Creates a new tracker with all providers enabled on Rust.
    pub fn new() -> Self {
        Self::default()
    }

    /// Switches `provider_id` back to the Kotlin implementation for this session.
    pub fn set_kotlin_override(&self, provider_id: &str, use_kotlin: bool) {
        let Ok(mut list) = self.disabled_providers.lock() else {
            return;
        };
        list.retain(|id| id != provider_id);
        if use_kotlin {
            list.push(provider_id.to_owned());
        }
    }

    /// Whether `provider_id` should run on Kotlin instead of Rust.
    pub fn use_kotlin(&self, provider_id: &str) -> bool {
        self.disabled_providers.lock().is_ok_and(|list| list.iter().any(|id| id == provider_id))
    }

    /// Records that a call for `provider_id` fell back to Kotlin and returns the new count.
    pub fn record_fallback(&self, provider_id: &str) -> u64 {
        let Ok(mut map) = self.fallback_counts.lock() else {
            return 0;
        };
        let entry = map.entry(provider_id.to_owned()).or_insert(0);
        *entry = entry.saturating_add(1);
        *entry
    }

    /// Snapshot of fallback counts per provider (for the Health page).
    pub fn counts(&self) -> HashMap<String, u64> {
        self.fallback_counts.lock().map(|m| m.clone()).unwrap_or_default()
    }
}

/// Truncates older screen-reading lines inside a tool result string (`> 300` chars with a newline).
/// Matches `Gemini.trimScreens` and `Providers.trimToolScreens`.
pub fn trim_screen_text(s: &str) -> String {
    if s.encode_utf16().count() > 300
        && let Some(nl) = s.find('\n')
        && nl > 0
    {
        return format!("{} (older screen reading left out)", &s[..nl]);
    }
    s.to_owned()
}

/// Formats a common HTTP error status into plain, user-safe words (shared by OpenAI and Anthropic adapters).
pub fn explain_common(service: &str, code: u16, body: &str) -> String {
    let msg = extract_error_message(body);
    let raw = match code {
        401 | 403 => {
            let detail = if msg.trim().is_empty() { "not authorised" } else { msg.as_str() };
            format!("{service} turned the key down: {}", take_chars(detail, 160))
        }
        400 => {
            if crate::pool::key_problem(&msg)
                && (msg.to_ascii_lowercase().contains("invalid") || msg.to_ascii_lowercase().contains("not valid"))
            {
                format!("That {service} key isn't valid. Check it in Me.")
            } else {
                let detail = if msg.trim().is_empty() { "bad request" } else { msg.as_str() };
                format!("{service} didn't accept the request: {}", take_chars(detail, 180))
            }
        }
        404 => format!("{service} doesn't know the model set in Me: {}", take_chars(&msg, 160)),
        402 => format!("{service} says the account has no credit left: {}", take_chars(&msg, 120)),
        429 => format!("The {service} limit is used up for now. Wait a minute and try again."),
        500..=599 => format!("{service} is having trouble right now ({code}). Try again shortly."),
        _ => {
            let detail = if msg.trim().is_empty() { body } else { msg.as_str() };
            format!("{service} error {code}: {}", take_chars(detail, 160))
        }
    };
    atlas_core::scrub::scrub(&raw).into_owned()
}

/// Extracts only `error.message` from a JSON error body (matching `Gemini.explainKt`).
/// If the body was truncated at 64 KiB (`P3-R13` H10), falls back to reading a complete `"error": { ... "message": "..." }`
/// string literal from the prefix.
pub fn extract_error_object_message(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        return v.get("error").and_then(|e| e.get("message")).and_then(Value::as_str).unwrap_or("").to_owned();
    }
    extract_error_message_from_prefix(body, true).unwrap_or_default()
}

/// Extracts `error.message` or top-level `message` from a JSON error body, or empty string if absent/non-JSON.
/// Falls back to reading a complete string literal from a truncated 64 KiB prefix (`P3-R13` H10).
pub fn extract_error_message(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(m) = v.get("error").and_then(|e| e.get("message")).and_then(Value::as_str)
            && !m.trim().is_empty()
        {
            return m.to_owned();
        }
        return v.get("message").and_then(Value::as_str).unwrap_or("").to_owned();
    }
    extract_error_message_from_prefix(body, false).unwrap_or_default()
}

fn extract_error_message_from_prefix(body: &str, require_error_obj: bool) -> Option<String> {
    let trimmed = body.trim_start();
    if !trimmed.starts_with('{') {
        return None;
    }
    let search = if let Some(err_idx) = trimmed.find("\"error\"") {
        &trimmed[err_idx..]
    } else if require_error_obj {
        return None;
    } else {
        trimmed
    };
    let msg_idx = search.find("\"message\"")?;
    let after_key = search[msg_idx + "\"message\"".len()..].trim_start();
    let after_colon = after_key.strip_prefix(':')?.trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let bytes = after_colon.as_bytes();
    let mut i = 1usize;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
        } else if b == b'\\' {
            escaped = true;
        } else if b == b'"' {
            return serde_json::from_str::<String>(&after_colon[..=i]).ok();
        }
        i += 1;
    }
    None
}

/// Takes at most `max_chars` Unicode scalar values from `s`.
pub fn take_chars(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => &s[..idx],
        None => s,
    }
}
