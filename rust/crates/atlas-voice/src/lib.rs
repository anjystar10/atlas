//! # atlas-voice
//!
//! Hearing and speaking. Phase 5.
//!
//! - Cloud speech-to-text and text-to-speech clients (the designed Atlas voice; never a clone of a real person).
//! - Audio DSP: resampling, level, voice-activity gating, end-of-speech, done once in Rust for both devices.
//! - Local engines through `atlas-engines` (feature-gated): the "Hey Atlas" wake word, VAD and offline speech.
//!
//! On Android the microphone itself stays in Kotlin (a `microphone` foreground service); audio frames are handed to
//! this crate in 20 ms chunks.
