//! # atlas-voice
//!
//! Hearing and speaking. Phase 5.
//!
//! - Cloud speech-to-text and text-to-speech clients over `atlas_core::http` and `Secret`.
//! - Audio DSP: "AI system" finish (`AudioFinish.kt`), RMS, resampling, PCM conversion, and WAV codec.
//! - Adaptive endpointer, learned speaking pace, and Silero-VAD fusion.
//! - Pure speech, hotword, voice-cache, and laptop-voice rules shared across Android, Windows, and Linux.
//! - Wake-word coordinator over `atlas-engines` (Vosk remains default until `hotword_eval` wins).

pub mod clients;
pub mod dsp;
pub mod endpointer;
pub mod hearsure;
pub mod pauses;
pub mod speech;
mod text;
pub mod wake;

pub use clients::{
    ELEVENLABS_DESIGN, ELEVENLABS_DESIGN_MODEL, ELEVENLABS_RATE, ELEVENLABS_SEED, ELEVENLABS_SPEECH_MODEL,
    MAX_AUDIO_BYTES, MAX_ERROR_BODY_BYTES, STT_IDLE_TIMEOUT, SttProvider, TTS_IDLE_TIMEOUT, VoiceHttpError,
    build_stt_multipart, decode_base64, design_elevenlabs_voice, explain_elevenlabs, synthesize_elevenlabs_pcm,
    synthesize_gemini_pcm, synthesize_openai_pcm, transcribe_wav, validate_voice_url,
};
pub use dsp::{
    Biquad, FinishAmount, TAIL_SECS, apply_pcm16_le, encode_wav_pcm16_mono, f32_to_pcm16_le, pcm16_le_to_f32,
    process_f64, resample_f32, rms_f32, rms_i16, wav_data, wav_pcm16_mono,
};
pub use endpointer::{Endpointer, EndpointerConfig, FRAME_MS, Heard, Pace, VadEndpointer, min_voice_for};
pub use hearsure::{LaptopFail, Trust, drop_wake_leftover, laptop_reply, trust_of};
pub use speech::{
    NATURAL_FIRST, NATURAL_REST, Transcript, VOICE_CACHE_RETRY_MS, VOICE_CACHE_REV, VoiceCacheHit, WAKE_PHRASE,
    WhileWorking, british_male, chunks, ends_talk, fallback_note, fix_heard, heard_from, heard_note, hint_of,
    hotword_check_passes, hotword_listener_heard, hotword_partial_heard, iso_name, laptop_can_speak,
    laptop_choose_voice, laptop_language_name, manner, memo_text, missed_names, missed_words, pace, rate,
    request_start, sentences, speed, tail_fresh, teach_phrases, tts_key_problem, tts_rest_ms, voice_cache_entry,
    voice_cache_read, voice_cache_rev, voice_id, while_working,
};
pub use wake::{WakeBackendChoice, WakeConfig, WakeCoordinator, WakeEvent};
