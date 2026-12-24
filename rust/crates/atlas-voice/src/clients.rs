//! Cloud STT and TTS HTTP clients over `atlas_core::http` and `atlas_core::Secret`.
//!
//! All API keys are held in [`Secret<String>`] so `Debug`/`Display` always redact them, and every error body is read
//! through [`error_body`]: bounded, with the key that was sent and anything shaped like a key taken out.

use std::time::Duration;

use atlas_core::http::reqwest::header::RETRY_AFTER;
use atlas_core::{Kind, Secret};
use serde_json::{Value, json};

use crate::speech::{Transcript, heard_from};

/// Default per-read idle timeout for cloud STT requests (45 s).
pub const STT_IDLE_TIMEOUT: Duration = Duration::from_secs(45);
/// Default per-read idle timeout for cloud TTS requests (90 s, matching `ElevenLabs.kt`).
pub const TTS_IDLE_TIMEOUT: Duration = Duration::from_secs(90);
/// Maximum error body read before truncation (64 KiB).
pub const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;
/// Maximum TTS audio bytes returned from a single call (16 MiB).
pub const MAX_AUDIO_BYTES: usize = 16 * 1024 * 1024;

/// Default ElevenLabs Atlas voice design description (original traits only, no real person or character).
pub const ELEVENLABS_DESIGN: &str = "A composed, impeccably polite British assistant in his forties with a crisp Received Pronunciation accent \
     and a low, smooth, even baritone; unhurried and precise, quietly warm, with an understated dry wit.";
/// ElevenLabs design seed (stable voice generation).
pub const ELEVENLABS_SEED: u64 = 42;
/// ElevenLabs PCM output sample rate.
pub const ELEVENLABS_RATE: u32 = 24_000;
/// ElevenLabs speech model ID.
pub const ELEVENLABS_SPEECH_MODEL: &str = "eleven_multilingual_v2";
/// ElevenLabs design model ID.
pub const ELEVENLABS_DESIGN_MODEL: &str = "eleven_ttv_v3";

/// Error returned by cloud STT/TTS calls, with user-safe scrubbed text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceHttpError {
    /// Scrubbed plain-language message.
    pub message: String,
    /// HTTP status code (`0` if none).
    pub code: u16,
    /// True when the service couldn't be reached or timed out.
    pub offline: bool,
    /// Optional server retry hint in milliseconds.
    pub retry_after_ms: u64,
}

impl VoiceHttpError {
    /// Creates a new scrubbed voice HTTP error.
    pub fn new(message: impl Into<String>, code: u16, offline: bool, retry_after_ms: u64) -> Self {
        Self { message: atlas_core::scrub::scrub(&message.into()).into_owned(), code, offline, retry_after_ms }
    }
}

impl std::fmt::Display for VoiceHttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for VoiceHttpError {}

/// Validates a voice endpoint URL with `reqwest::Url` before sending credentials or audio (`P5-R4`).
///
/// Uses the exact same WHATWG URL parser that `reqwest` sends to, so tricks like `http://evil.com\@127.0.0.1/v1`
/// are rejected instead of fooling a hand-split host check.
/// - Malformed URLs or non-`http`/`https` schemes fail with `offline: false`.
/// - Plain `http://` to any host other than exact `127.0.0.1` fails with `offline: true`.
pub fn validate_voice_url(url: &str, service: &str) -> Result<atlas_core::http::reqwest::Url, VoiceHttpError> {
    let trimmed = url.trim();
    let Ok(parsed) = atlas_core::http::reqwest::Url::parse(trimmed) else {
        return Err(VoiceHttpError::new(format!("The address for {service} isn't valid: {trimmed}"), 0, false, 0));
    };
    let scheme = parsed.scheme();
    let Some(host) = parsed.host_str() else {
        return Err(VoiceHttpError::new(format!("The address for {service} isn't valid: {trimmed}"), 0, false, 0));
    };
    if scheme != "https" && scheme != "http" {
        return Err(VoiceHttpError::new(format!("The address for {service} isn't valid: {trimmed}"), 0, false, 0));
    }
    if scheme == "http" && host != atlas_core::http::LOOPBACK_HOST {
        return Err(VoiceHttpError::new(
            format!("Couldn't reach {service}: Cleartext HTTP traffic to {host} not permitted"),
            0,
            true,
            0,
        ));
    }
    Ok(parsed)
}

fn map_transport(f: &atlas_core::Failure, service: &str) -> VoiceHttpError {
    match &f.kind {
        Kind::TimedOut => VoiceHttpError::new(format!("{service} took too long to answer."), 0, true, 0),
        Kind::TooBig => VoiceHttpError::new(format!("{service} sent back too large a reply."), 0, false, 0),
        Kind::PermissionDenied(what) => {
            let host = what
                .strip_prefix("plain HTTP to ")
                .and_then(|s| s.split(" (").next())
                .filter(|s| !s.is_empty())
                .unwrap_or("?");
            VoiceHttpError::new(
                format!("Couldn't reach {service}: Cleartext HTTP traffic to {host} not permitted"),
                0,
                true,
                0,
            )
        }
        Kind::Bug => VoiceHttpError::new(format!("Couldn't reach {service}: internal request error."), 0, false, 0),
        _ => VoiceHttpError::new(format!("Couldn't reach {service}."), 0, true, 0),
    }
}

/// The words of a refusal, up to [`MAX_ERROR_BODY_BYTES`], without the key that was sent: some services quote it back, and
/// not every key has a shape the scrubber knows (P3-R20).
async fn error_body(
    resp: atlas_core::http::reqwest::Response,
    idle: Duration,
    service: &str,
    key: &Secret<String>,
) -> String {
    let text = atlas_core::http::read_text_idle(resp, idle, MAX_ERROR_BODY_BYTES, service).await.unwrap_or_default();
    atlas_core::scrub::scrub(&atlas_core::echo::mask(&text, &[key.expose_secret()])).into_owned()
}

/// Formats a non-2xx STT/TTS HTTP response into one plain scrubbed sentence without leaking raw JSON (`P5-R6`).
pub fn explain_voice_http(service: &str, code: u16, body: &str) -> String {
    let msg = serde_json::from_str::<Value>(body).ok().map_or_else(String::new, |o| {
        if let Some(m) = o.get("error").and_then(|e| e.get("message")).and_then(Value::as_str)
            && !m.trim().is_empty()
        {
            return m.to_owned();
        }
        if let Some(m) = o.get("message").and_then(Value::as_str)
            && !m.trim().is_empty()
        {
            return m.to_owned();
        }
        if let Some(m) = o.get("detail").and_then(|d| d.get("message")).and_then(Value::as_str)
            && !m.trim().is_empty()
        {
            return m.to_owned();
        }
        String::new()
    });
    let raw = match code {
        401 | 403 => {
            let detail = if msg.trim().is_empty() { "not authorised" } else { msg.as_str() };
            format!("{service} turned the key down: {}", take_chars(detail, 160))
        }
        400 => {
            let detail = if msg.trim().is_empty() { "bad request" } else { msg.as_str() };
            format!("{service} didn't accept the request: {}", take_chars(detail, 180))
        }
        402 => {
            let detail = if msg.trim().is_empty() { "no credit left" } else { msg.as_str() };
            format!("{service} says the account has no credit left: {}", take_chars(detail, 120))
        }
        404 => format!("{service} couldn't find that endpoint."),
        429 => format!("The {service} limit is used up for now. Wait a minute and try again."),
        500..=599 => format!("{service} is having trouble right now ({code}). Try again shortly."),
        _ if !msg.trim().is_empty() => format!("{service} error {code}: {}", take_chars(&msg, 160)),
        _ => format!("{service} error {code}."),
    };
    atlas_core::scrub::scrub(&raw).into_owned()
}

fn parse_retry_after_ms(header: Option<&str>) -> u64 {
    header.and_then(|s| s.trim().parse::<f64>().ok()).filter(|&v| v.is_finite() && v > 0.0).map_or(0, |secs| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ms = (secs * 1000.0).min(86_400_000.0) as u64;
        ms
    })
}

/// Formats an ElevenLabs error body into one plain scrubbed sentence (`ElevenLabs.explain`).
pub fn explain_elevenlabs(code: u16, body: &str) -> String {
    let msg = serde_json::from_str::<Value>(body).ok().map_or_else(String::new, |o| {
        if let Some(m) = o.get("detail").and_then(|d| d.get("message")).and_then(Value::as_str)
            && !m.trim().is_empty()
        {
            return m.to_owned();
        }
        if let Some(m) = o
            .get("detail")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|e| e.get("msg"))
            .and_then(Value::as_str)
        {
            return m.to_owned();
        }
        o.get("detail").and_then(Value::as_str).unwrap_or("").to_owned()
    });
    let raw = match code {
        401 => format!(
            "ElevenLabs turned the key down: {}",
            take_chars(if msg.is_empty() { "not authorised" } else { &msg }, 160)
        ),
        402 => format!("ElevenLabs says the account has no credit left: {}", take_chars(&msg, 120)),
        403 => format!(
            "ElevenLabs won't allow that on this plan: {}",
            take_chars(if msg.is_empty() { "forbidden" } else { &msg }, 160)
        ),
        429 => "The ElevenLabs limit is used up for now.".to_owned(),
        500..=599 => format!("ElevenLabs is having trouble right now ({code})."),
        _ => format!("ElevenLabs error {code}: {}", take_chars(if msg.is_empty() { body } else { &msg }, 160)),
    };
    atlas_core::scrub::scrub(&raw).into_owned()
}

fn take_chars(s: &str, max: usize) -> &str {
    match s.char_indices().nth(max) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

/// Supported cloud speech-to-text providers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SttProvider {
    /// Groq Whisper (`whisper-large-v3-turbo`, `verbose_json`).
    Groq,
    /// OpenAI transcription (`gpt-4o-mini-transcribe` / `whisper-1`).
    OpenAi,
}

/// Builds a minimal RFC 7578 `multipart/form-data` body for WAV transcription uploads.
pub fn build_stt_multipart(
    boundary: &str,
    model: &str,
    prompt: &str,
    language: Option<&str>,
    wav: &[u8],
    response_format: &str,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav.len() + 512);
    push_field(&mut body, boundary, "model", model);
    push_field(&mut body, boundary, "response_format", response_format);
    if !prompt.trim().is_empty() {
        push_field(&mut body, boundary, "prompt", prompt.trim());
    }
    if let Some(l) = language.map(str::trim).filter(|s| !s.is_empty()) {
        push_field(&mut body, boundary, "language", l);
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

fn push_field(out: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    out.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes(),
    );
}

/// Uploads a WAV buffer to Groq or OpenAI transcription API and parses the transcript.
#[allow(clippy::too_many_arguments)]
pub async fn transcribe_wav(
    provider: SttProvider,
    endpoint_url: &str,
    api_key: &Secret<String>,
    model: &str,
    prompt: &str,
    language: Option<&str>,
    wav: &[u8],
    idle: Duration,
) -> Result<Transcript, VoiceHttpError> {
    let service = match provider {
        SttProvider::Groq => "Groq",
        SttProvider::OpenAi => "OpenAI",
    };
    let parsed = validate_voice_url(endpoint_url, service)?;
    let response_format = match provider {
        SttProvider::Groq => "verbose_json",
        SttProvider::OpenAi => "json",
    };
    let boundary = "atlas-voice-boundary-9f3a";
    let body = build_stt_multipart(boundary, model, prompt, language, wav, response_format);
    let req = atlas_core::http::post(parsed.as_str())
        .map_err(|f| map_transport(&f, service))?
        .header("Authorization", format!("Bearer {}", api_key.expose_secret()))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .body(body);
    let resp = atlas_core::http::send_idle(req, idle, service).await.map_err(|f| map_transport(&f, service))?;
    let status = resp.status().as_u16();
    let retry_ms = parse_retry_after_ms(resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()));
    if !(200..=299).contains(&status) {
        let err_body = error_body(resp, idle, service, api_key).await;
        return Err(VoiceHttpError::new(explain_voice_http(service, status, &err_body), status, false, retry_ms));
    }
    let text = atlas_core::http::read_text_idle(resp, idle, MAX_ERROR_BODY_BYTES * 8, service)
        .await
        .map_err(|f| map_transport(&f, service))?;
    heard_from(&text)
        .map_err(|_| VoiceHttpError::new(format!("{service} sent back something unreadable."), 0, false, 0))
}

async fn read_bytes_idle(
    mut resp: atlas_core::http::reqwest::Response,
    idle: Duration,
    max_bytes: usize,
    service: &str,
) -> Result<Vec<u8>, VoiceHttpError> {
    let mut out = Vec::new();
    while let Some(chunk) =
        atlas_core::http::next_chunk_idle(&mut resp, idle, service).await.map_err(|f| map_transport(&f, service))?
    {
        if out.len().saturating_add(chunk.len()) > max_bytes {
            return Err(VoiceHttpError::new(format!("{service} sent back too large an audio reply."), 0, false, 0));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Designs and saves Atlas's voice on ElevenLabs, returning the persistent `voice_id` (`ElevenLabs.voice`).
pub async fn design_elevenlabs_voice(
    api_base: &str,
    api_key: &Secret<String>,
    design: &str,
    idle: Duration,
) -> Result<String, VoiceHttpError> {
    let base = api_base.trim_end_matches('/');
    let design_url =
        validate_voice_url(&format!("{base}/text-to-voice/design?output_format=mp3_22050_32"), "ElevenLabs")?;
    let save_url = validate_voice_url(&format!("{base}/text-to-voice"), "ElevenLabs")?;
    let design_body = json!({
        "voice_description": design,
        "model_id": ELEVENLABS_DESIGN_MODEL,
        "auto_generate_text": true,
        "seed": ELEVENLABS_SEED,
    });
    let req1 = atlas_core::http::post(design_url.as_str())
        .map_err(|f| map_transport(&f, "ElevenLabs"))?
        .header("xi-api-key", api_key.expose_secret())
        .header("Content-Type", "application/json")
        .body(design_body.to_string());
    let resp1 =
        atlas_core::http::send_idle(req1, idle, "ElevenLabs").await.map_err(|f| map_transport(&f, "ElevenLabs"))?;
    let st1 = resp1.status().as_u16();
    let ra1 = parse_retry_after_ms(resp1.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()));
    if !(200..=299).contains(&st1) {
        let err_body = error_body(resp1, idle, "ElevenLabs", api_key).await;
        return Err(VoiceHttpError::new(explain_elevenlabs(st1, &err_body), st1, false, ra1));
    }
    let text1 = atlas_core::http::read_text_idle(resp1, idle, MAX_ERROR_BODY_BYTES * 8, "ElevenLabs")
        .await
        .map_err(|f| map_transport(&f, "ElevenLabs"))?;
    let v1: Value =
        serde_json::from_str(&text1).map_err(|_| VoiceHttpError::new("ElevenLabs designed no voice.", 0, false, 0))?;
    let gen_id = v1
        .get("previews")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|p| p.get("generated_voice_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| VoiceHttpError::new("ElevenLabs designed no voice.", 0, false, 0))?;

    let save_body = json!({
        "voice_name": "Atlas",
        "voice_description": design,
        "generated_voice_id": gen_id,
        "labels": { "made_by": "Atlas" },
    });
    let req2 = atlas_core::http::post(save_url.as_str())
        .map_err(|f| map_transport(&f, "ElevenLabs"))?
        .header("xi-api-key", api_key.expose_secret())
        .header("Content-Type", "application/json")
        .body(save_body.to_string());
    let resp2 =
        atlas_core::http::send_idle(req2, idle, "ElevenLabs").await.map_err(|f| map_transport(&f, "ElevenLabs"))?;
    let st2 = resp2.status().as_u16();
    let ra2 = parse_retry_after_ms(resp2.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()));
    if !(200..=299).contains(&st2) {
        let err_body = error_body(resp2, idle, "ElevenLabs", api_key).await;
        return Err(VoiceHttpError::new(explain_elevenlabs(st2, &err_body), st2, false, ra2));
    }
    let text2 = atlas_core::http::read_text_idle(resp2, idle, MAX_ERROR_BODY_BYTES, "ElevenLabs")
        .await
        .map_err(|f| map_transport(&f, "ElevenLabs"))?;
    let v2: Value =
        serde_json::from_str(&text2).map_err(|_| VoiceHttpError::new("ElevenLabs saved no voice.", 0, false, 0))?;
    v2.get("voice_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| VoiceHttpError::new("ElevenLabs saved no voice.", 0, false, 0))
}

/// Synthesizes raw 16-bit mono PCM at [`ELEVENLABS_RATE`] from ElevenLabs (`ElevenLabs.speech`).
#[allow(clippy::too_many_arguments)]
pub async fn synthesize_elevenlabs_pcm(
    api_base: &str,
    api_key: &Secret<String>,
    voice_id: &str,
    text: &str,
    before: Option<&str>,
    after: Option<&str>,
    idle: Duration,
) -> Result<Vec<u8>, VoiceHttpError> {
    let base = api_base.trim_end_matches('/');
    let speech_url = validate_voice_url(
        &format!("{base}/text-to-speech/{voice_id}/stream?output_format=pcm_{ELEVENLABS_RATE}"),
        "ElevenLabs",
    )?;
    let mut body = json!({
        "text": text,
        "model_id": ELEVENLABS_SPEECH_MODEL,
        "voice_settings": {
            "stability": 0.55,
            "similarity_boost": 0.8,
            "style": 0.0,
            "use_speaker_boost": true,
        },
    });
    if let Some(obj) = body.as_object_mut() {
        if let Some(b) = before.filter(|s| !s.trim().is_empty()) {
            let tail: String = b.chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect();
            obj.insert("previous_text".to_owned(), Value::String(tail));
        }
        if let Some(a) = after.filter(|s| !s.trim().is_empty()) {
            obj.insert("next_text".to_owned(), Value::String(take_chars(a, 600).to_owned()));
        }
    }
    let req = atlas_core::http::post(speech_url.as_str())
        .map_err(|f| map_transport(&f, "ElevenLabs"))?
        .header("xi-api-key", api_key.expose_secret())
        .header("Content-Type", "application/json")
        .body(body.to_string());
    let resp =
        atlas_core::http::send_idle(req, idle, "ElevenLabs").await.map_err(|f| map_transport(&f, "ElevenLabs"))?;
    let status = resp.status().as_u16();
    let retry_ms = parse_retry_after_ms(resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()));
    if !(200..=299).contains(&status) {
        let err_body = error_body(resp, idle, "ElevenLabs", api_key).await;
        return Err(VoiceHttpError::new(explain_elevenlabs(status, &err_body), status, false, retry_ms));
    }
    read_bytes_idle(resp, idle, MAX_AUDIO_BYTES, "ElevenLabs").await
}

/// Synthesizes raw 16-bit mono PCM (24 kHz) via OpenAI `/v1/audio/speech`.
#[allow(clippy::too_many_arguments)]
pub async fn synthesize_openai_pcm(
    endpoint_url: &str,
    api_key: &Secret<String>,
    model: &str,
    voice: &str,
    text: &str,
    instructions: Option<&str>,
    idle: Duration,
) -> Result<Vec<u8>, VoiceHttpError> {
    let mut body = json!({
        "model": model,
        "voice": voice,
        "input": text,
        "response_format": "pcm",
    });
    if let Some(inst) = instructions.filter(|s| !s.trim().is_empty())
        && let Some(obj) = body.as_object_mut()
    {
        obj.insert("instructions".to_owned(), Value::String(inst.to_owned()));
    }
    let parsed = validate_voice_url(endpoint_url, "OpenAI")?;
    let req = atlas_core::http::post(parsed.as_str())
        .map_err(|f| map_transport(&f, "OpenAI"))?
        .header("Authorization", format!("Bearer {}", api_key.expose_secret()))
        .header("Content-Type", "application/json")
        .body(body.to_string());
    let resp = atlas_core::http::send_idle(req, idle, "OpenAI").await.map_err(|f| map_transport(&f, "OpenAI"))?;
    let status = resp.status().as_u16();
    let retry_ms = parse_retry_after_ms(resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()));
    if !(200..=299).contains(&status) {
        let err_body = error_body(resp, idle, "OpenAI", api_key).await;
        return Err(VoiceHttpError::new(explain_voice_http("OpenAI", status, &err_body), status, false, retry_ms));
    }
    read_bytes_idle(resp, idle, MAX_AUDIO_BYTES, "OpenAI").await
}

/// Synthesizes raw PCM audio via Gemini `generateContent` (`responseModalities: ["AUDIO"]`).
#[allow(clippy::too_many_arguments)]
pub async fn synthesize_gemini_pcm(
    endpoint_url: &str,
    api_key: &Secret<String>,
    voice_name: &str,
    text: &str,
    idle: Duration,
) -> Result<Vec<u8>, VoiceHttpError> {
    let body = json!({
        "contents": [{ "parts": [{ "text": text }] }],
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": {
                "voiceConfig": {
                    "prebuiltVoiceConfig": { "voiceName": voice_name }
                }
            }
        }
    });
    let parsed = validate_voice_url(endpoint_url, "Gemini")?;
    let req = atlas_core::http::post(parsed.as_str())
        .map_err(|f| map_transport(&f, "Gemini"))?
        .header("x-goog-api-key", api_key.expose_secret())
        .header("Content-Type", "application/json")
        .body(body.to_string());
    let resp = atlas_core::http::send_idle(req, idle, "Gemini").await.map_err(|f| map_transport(&f, "Gemini"))?;
    let status = resp.status().as_u16();
    let retry_ms = parse_retry_after_ms(resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()));
    if !(200..=299).contains(&status) {
        let err_body = error_body(resp, idle, "Gemini", api_key).await;
        return Err(VoiceHttpError::new(explain_voice_http("Gemini", status, &err_body), status, false, retry_ms));
    }
    let text_body = atlas_core::http::read_text_idle(resp, idle, MAX_AUDIO_BYTES, "Gemini")
        .await
        .map_err(|f| map_transport(&f, "Gemini"))?;
    let val: Value = serde_json::from_str(&text_body)
        .map_err(|_| VoiceHttpError::new("Gemini sent back something unreadable.", 0, false, 0))?;
    let b64 = val
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(Value::as_array)
        .and_then(|parts| {
            parts.iter().find_map(|p| {
                p.get("inlineData").or_else(|| p.get("inline_data")).and_then(|d| d.get("data")).and_then(Value::as_str)
            })
        })
        .ok_or_else(|| VoiceHttpError::new("Gemini sent back no audio.", 0, false, 0))?;
    decode_base64(b64).ok_or_else(|| VoiceHttpError::new("Gemini sent back invalid audio encoding.", 0, false, 0))
}

/// Zero-dependency RFC 4648 base64 decoder (ignores ASCII whitespace).
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let filtered: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if filtered.is_empty() {
        return Some(Vec::new());
    }
    if !filtered.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(filtered.len() / 4 * 3);
    let (chunks, _) = filtered.as_chunks::<4>();
    for chunk in chunks {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        } else if chunk[3] != b'=' {
            return None;
        }
    }
    Some(out)
}
