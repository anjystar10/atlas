//! # atlas-engines
//!
//! The only C++ in Atlas, used where it is obviously better than anything in Rust, through bindings. Phase 5.
//!
//! - **llama.cpp**: the phone's offline model (the PC talks to Ollama / LM Studio over HTTP instead of embedding one).
//! - **sherpa-onnx** (ONNX Runtime): wake word (keyword spotting), VAD, offline speech-to-text and on-device
//!   text-to-speech, one runtime instead of Vosk + whisper.cpp + a separate TTS engine.
//!
//! Every engine is behind a cargo feature, so the rest of the workspace builds and tests without a C++ toolchain.
//! `unsafe` is allowed in this crate only, wrapped in safe APIs with the invariants written down.
