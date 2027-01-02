//! # Phase 5 UniFFI exports (`atlas-voice` & `atlas-engines`)
//!
//! Thin boundary layer between Kotlin (`RustVoice.kt`) and `atlas-voice` / `atlas-engines`.
//! No business logic lives here; every error variant field avoids the name `message` so UniFFI's generated Kotlin
//! exceptions do not clash with `Throwable.message`.

use atlas_voice::{
    Endpointer, EndpointerConfig, FinishAmount, Heard, LaptopFail, Pace, Trust, WhileWorking, apply_pcm16_le, chunks,
    drop_wake_leftover, ends_talk, explain_elevenlabs, fix_heard, heard_from, hotword_check_passes,
    hotword_listener_heard, hotword_partial_heard, iso_name, laptop_reply, min_voice_for, request_start, rms_i16,
    sentences, tts_rest_ms, wav_data, wav_pcm16_mono, while_working,
};

/// Error returned across UniFFI for voice calls. Field is named `why` (never `message`) for Kotlin compatibility.
#[derive(Debug, PartialEq, Eq, uniffi::Error)]
pub enum VoiceError {
    /// Invalid input passed from Kotlin (caller falls back to Kotlin and counts it).
    InvalidInput {
        /// Human-readable reason.
        why: String,
    },
}

impl std::fmt::Display for VoiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VoiceError::InvalidInput { why } => f.write_str(why),
        }
    }
}

/// Transcript returned by `voice_heard_from`.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct VoiceTranscript {
    /// Trimmed recognized text.
    pub text: String,
    /// Detected ISO 639-1 language code, if known.
    pub language: Option<String>,
    /// True when the model's scores indicate low confidence / repetition / silence.
    pub unsure: bool,
    /// Whether a yes in it may approve anything: `typed`, `sure`, `none` or `unsure` (`HearSure.Trust`).
    pub trust: String,
}

impl From<atlas_voice::Transcript> for VoiceTranscript {
    fn from(t: atlas_voice::Transcript) -> Self {
        VoiceTranscript { text: t.text, language: t.language, unsure: t.unsure, trust: t.trust.as_str().to_owned() }
    }
}

/// The laptop's answer to a recording (`LaptopHear.decode`): its words, or why there are none.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct VoiceLaptopReply {
    /// What it heard, when it wrote something down.
    pub heard: Option<VoiceTranscript>,
    /// Else why not: `unsupported`, `busy`, `broke` or `no_words`.
    pub fails: Option<String>,
}

/// Result of running `Endpointer` over a sequence of 20 ms frame RMS values.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct VoiceEndpointerResult {
    /// `"going"`, `"done"`, or `"nothing"`.
    pub verdict: String,
    /// Accumulated voiced speech duration (ms).
    pub speech_ms: i32,
    /// Frame index where speech began (`-1` before any).
    pub start_frame: i32,
    /// Internal pauses (>= 200 ms) between voiced runs.
    pub pauses: Vec<i32>,
    /// Mean RMS loudness of voiced frames.
    pub voice_level: f32,
    /// True while pausing long enough for a "Still listening…" cue.
    pub pausing: bool,
}

/// Learned speaker pause statistics (`Speech.Pace`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct VoicePace {
    /// 90th-percentile internal pause (ms).
    pub p90: i32,
    /// Number of observed pauses.
    pub n: i32,
}

/// Sample rate and payload bytes parsed from a WAV buffer.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct VoiceWavResult {
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Raw PCM payload bytes.
    pub data: Vec<u8>,
}

/// Compiled native voice engine capabilities (`atlas-engines`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct VoiceEngineInfo {
    /// True when compiled with `--features sherpa-onnx`.
    pub sherpa_onnx: bool,
    /// True when compiled with `--features llama-cpp`.
    pub llama_cpp: bool,
    /// Rust target triple for this binary.
    pub target_triple: String,
    /// Pinned `sherpa-onnx` release version.
    pub sherpa_version: String,
}

/// Reports which optional native C++ engines are compiled into this binary.
#[uniffi::export]
pub fn voice_engine_info() -> VoiceEngineInfo {
    let caps = atlas_engines::capabilities();
    VoiceEngineInfo {
        sherpa_onnx: caps.sherpa_onnx,
        llama_cpp: caps.llama_cpp,
        target_triple: caps.target_triple.to_owned(),
        sherpa_version: atlas_engines::sherpa_runtime_version(),
    }
}

/// Applies the "AI system" audio finish to 16-bit little-endian mono PCM (`AudioFinish.apply`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Vec
pub fn voice_finish_pcm16(pcm: Vec<u8>, sample_rate: u32) -> Vec<u8> {
    apply_pcm16_le(&pcm, sample_rate, FinishAmount::default())
}

/// Computes normalized RMS loudness (`0.0..=1.0`) of 16-bit PCM samples (`Speech.rms`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Vec
pub fn voice_rms_i16(samples: Vec<i16>) -> f32 {
    rms_i16(&samples)
}

/// Runs the adaptive endpointer over a batch of 20 ms frame RMS levels (`Speech.Endpointer`).
#[uniffi::export]
pub fn voice_endpointer_run(
    levels: Vec<f32>,
    end_silence_ms: i32,
    no_speech_ms: i32,
    max_ms: i32,
    min_voice: f32,
) -> VoiceEndpointerResult {
    let mut ep = Endpointer::new(EndpointerConfig { end_silence_ms, no_speech_ms, max_ms, min_voice });
    let mut verdict = Heard::Going;
    for level in levels {
        if verdict == Heard::Going {
            verdict = ep.feed(level);
        }
    }
    let verdict_str = match verdict {
        Heard::Going => "going",
        Heard::Done => "done",
        Heard::Nothing => "nothing",
    }
    .to_owned();
    VoiceEndpointerResult {
        verdict: verdict_str,
        speech_ms: ep.speech_ms(),
        start_frame: ep.start_frame(),
        pauses: ep.pauses().to_vec(),
        voice_level: ep.voice_level(),
        pausing: ep.pausing(),
    }
}

/// Learns speaker pause statistics from one turn's pauses (`Speech.Pace.learn`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Vec
pub fn voice_pace_learn(p90: i32, n: i32, turn_pauses: Vec<i32>) -> VoicePace {
    let next = Pace { p90, n }.learn(&turn_pauses);
    VoicePace { p90: next.p90, n: next.n }
}

/// Computes end-of-speech silence duration (ms) from learned pace (`Speech.Pace.endSilenceMs`).
#[uniffi::export]
pub fn voice_pace_end_silence_ms(p90: i32, n: i32, patient: bool) -> i32 {
    Pace { p90, n }.end_silence_ms(patient)
}

/// Computes minimum voice RMS threshold for a calibrated speaker (`Speech.minVoiceFor`).
#[uniffi::export]
pub fn voice_min_voice_for(level: Option<f32>) -> f32 {
    min_voice_for(level)
}

/// Parses Whisper `verbose_json` or OpenAI `gpt-transcribe` JSON (`Speech.heardFrom`).
#[uniffi::export]
pub fn voice_heard_from(json: &str) -> Result<VoiceTranscript, VoiceError> {
    Ok(heard_from(json).map_err(|why| VoiceError::InvalidInput { why })?.into())
}

/// Reads the laptop's answer (`LaptopHear.decode`): never trusted further than a short, plain yes.
#[uniffi::export]
pub fn voice_laptop_reply(json: &str) -> Result<VoiceLaptopReply, VoiceError> {
    let reply = serde_json::from_str(json).map_err(|_| VoiceError::InvalidInput { why: "not JSON".into() })?;
    let fails = |why: &str| VoiceLaptopReply { heard: None, fails: Some(why.to_owned()) };
    Ok(match laptop_reply(&reply) {
        Ok(t) => VoiceLaptopReply { heard: Some(t.into()), fails: None },
        Err(LaptopFail::Unsupported) => fails("unsupported"),
        Err(LaptopFail::Busy) => fails("busy"),
        Err(LaptopFail::Broke) => fails("broke"),
        Err(LaptopFail::NoWords) => fails("no_words"),
    })
}

/// Normalizes a language name or BCP-47 tag to ISO 639-1 (`Speech.isoName`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn voice_iso_name(lang: Option<String>) -> Option<String> {
    iso_name(lang.as_deref())
}

/// Splits text into speakable sentences (`Speech.sentences`).
#[uniffi::export]
pub fn voice_sentences(text: &str) -> Vec<String> {
    sentences(text)
}

/// Cuts text into speakable chunks (`Speech.chunks`). `most`: the longest one sentence may be before it's cut.
#[uniffi::export]
pub fn voice_chunks(text: &str, first: u32, rest: u32, most: u32) -> Vec<String> {
    chunks(text, first as usize, rest as usize, most as usize)
}

/// Tidies recognized speech text (`Speech.fixHeard`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn voice_fix_heard(text: Option<String>, speech_ms: i32, hint: &str, trust: Option<String>) -> String {
    fix_heard(text.as_deref(), speech_ms, hint, trust.as_deref().map(Trust::named))
}

/// Returns true when the phrase ends a spoken conversation (`Speech.endsTalk`).
#[uniffi::export]
pub fn voice_ends_talk(text: &str) -> bool {
    ends_talk(text)
}

/// Classifies an utterance spoken while Atlas is working (`"stop"`, `"end_talk"`, or `"pass_on"`).
#[uniffi::export]
pub fn voice_while_working(text: &str) -> String {
    match while_working(text) {
        WhileWorking::Stop => "stop",
        WhileWorking::EndTalk => "end_talk",
        WhileWorking::PassOn => "pass_on",
    }
    .to_owned()
}

/// Finds where a request starts in a Vosk word-timed JSON result (`Speech.requestStart`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn voice_request_start(vosk_json: Option<String>) -> Option<f64> {
    request_start(vosk_json.as_deref())
}

/// Strips leftover wake-word fragments at the start of a request (`Speech.dropWakeLeftover`).
#[uniffi::export]
pub fn voice_drop_wake_leftover(text: &str) -> String {
    drop_wake_leftover(text)
}

/// Extracts `(sample_rate, data)` from a WAV buffer (`Speech.wavData`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Vec
pub fn voice_wav_data(bytes: Vec<u8>) -> VoiceWavResult {
    let (sample_rate, data) = wav_data(&bytes);
    VoiceWavResult { sample_rate, data }
}

/// Parses a WAV buffer only if it is plain 16-bit mono PCM (`Speech.wavPcm16Mono`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Vec
pub fn voice_wav_pcm16_mono(bytes: Vec<u8>) -> Option<VoiceWavResult> {
    wav_pcm16_mono(&bytes).map(|(sample_rate, data)| VoiceWavResult { sample_rate, data })
}

/// Checks a cached designed voice entry (`Speech.VoiceCache.read`).
/// Returns `Some(voice_id)` for a hit, `Some("-")` for a recent refusal, or `None` for a miss.
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn voice_cache_read(saved: Option<String>, rev: &str, key_tag: &str, now_ms: i64) -> Option<String> {
    match atlas_voice::voice_cache_read(saved.as_deref(), rev, key_tag, now_ms) {
        atlas_voice::VoiceCacheHit::Use(id) => Some(id),
        atlas_voice::VoiceCacheHit::Refused => Some("-".to_owned()),
        atlas_voice::VoiceCacheHit::Miss => None,
    }
}

/// Computes key rest time (ms) after a TTS failure (`Speech.ttsRestMs`).
#[uniffi::export]
pub fn voice_tts_rest_ms(code: u16, message: &str, retry_after_ms: Option<i64>) -> i64 {
    tts_rest_ms(code, message, retry_after_ms)
}

/// Explains an ElevenLabs HTTP error in plain scrubbed words (`ElevenLabs.explain`).
#[uniffi::export]
pub fn voice_elevenlabs_explain(code: u16, body: &str) -> String {
    explain_elevenlabs(code, body)
}

/// Evaluates legacy Vosk hotword JSON checks (`"listener"`, `"partial"`, `"check"`).
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn voice_hotword_check(stage: &str, json: Option<String>, sensitive: bool) -> bool {
    match stage {
        "listener" => hotword_listener_heard(json.as_deref()),
        "partial" => hotword_partial_heard(json.as_deref()),
        "check" => hotword_check_passes(json.as_deref(), sensitive),
        _ => false,
    }
}
