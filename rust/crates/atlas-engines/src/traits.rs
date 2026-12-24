//! Safe, engine-agnostic Rust traits for local wake word, VAD, offline STT, and offline TTS.

use std::ffi::CString;

use crate::error::EngineError;

/// Reports which native engines and target triple were compiled into this binary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineCapabilities {
    /// True when compiled with `--features sherpa-onnx`.
    pub sherpa_onnx: bool,
    /// True when compiled with `--features llama-cpp`.
    pub llama_cpp: bool,
    /// Rust target triple for this build (e.g. `aarch64-linux-android`).
    pub target_triple: &'static str,
}

impl EngineCapabilities {
    /// Returns capabilities for the current build.
    pub fn current() -> Self {
        crate::capabilities()
    }

    /// Returns capabilities tagged with an explicit target triple.
    pub fn for_target(target_triple: &'static str) -> Self {
        Self { sherpa_onnx: cfg!(feature = "sherpa-onnx"), llama_cpp: cfg!(feature = "llama-cpp"), target_triple }
    }
}

/// Configuration for a keyword spotter (`sherpa-onnx` transducer KWS).
#[derive(Clone, Debug, PartialEq)]
pub struct KwsConfig {
    /// Path to `encoder-*.onnx`.
    pub encoder_path: String,
    /// Path to `decoder-*.onnx`.
    pub decoder_path: String,
    /// Path to `joiner-*.onnx`.
    pub joiner_path: String,
    /// Path to `tokens.txt`.
    pub tokens_path: String,
    /// Path to `keywords.txt` (e.g. `"▁H EY ▁A T L A S @hey atlas"`).
    pub keywords_file: String,
    /// Execution provider (`"cpu"`, `"nnapi"`, `"xnnpack"`).
    pub provider: String,
    /// Number of CPU threads (1–4 recommended on phone).
    pub num_threads: i32,
    /// Expected input sample rate in Hz (typically 16000).
    pub sample_rate: u32,
    /// Acoustic feature dimension (typically 80).
    pub feature_dim: i32,
    /// Keyword boosting score (default 1.5).
    pub keywords_score: f32,
    /// Trigger probability threshold (default 0.25).
    pub keywords_threshold: f32,
    /// Trailing blanks required before emitting a hit (default 4).
    pub num_trailing_blanks: i32,
}

impl KwsConfig {
    /// Validates paths, sample rate, and thread count before crossing into FFI.
    pub fn validate(&self) -> Result<(), EngineError> {
        validate_path_str(&self.encoder_path, "encoder_path")?;
        validate_path_str(&self.decoder_path, "decoder_path")?;
        validate_path_str(&self.joiner_path, "joiner_path")?;
        validate_path_str(&self.tokens_path, "tokens_path")?;
        validate_path_str(&self.keywords_file, "keywords_file")?;
        validate_c_str(&self.provider, "provider")?;
        validate_sample_rate(self.sample_rate)?;
        if self.num_threads <= 0 {
            return Err(EngineError::InvalidConfig("num_threads must be positive".to_owned()));
        }
        if self.feature_dim <= 0 {
            return Err(EngineError::InvalidConfig("feature_dim must be positive".to_owned()));
        }
        Ok(())
    }
}

/// One detected wake-word occurrence.
#[derive(Clone, Debug, PartialEq)]
pub struct KeywordHit {
    /// Matched keyword text (e.g. `"hey atlas"`).
    pub keyword: String,
    /// Subword tokens matched.
    pub tokens: Vec<String>,
    /// Token timestamps in seconds relative to stream start.
    pub timestamps: Vec<f32>,
}

/// Streaming keyword spotter interface (safe wrapper around `SherpaOnnxKeywordSpotter`).
pub trait KeywordSpotterEngine: Send {
    /// Feeds mono `f32` PCM samples in `[-1.0, 1.0]` at `sample_rate`.
    /// Returns `Some(hit)` when a configured keyword fires.
    fn feed_pcm_f32(&mut self, samples: &[f32], sample_rate: u32) -> Result<Option<KeywordHit>, EngineError>;

    /// Resets the internal stream state after a detection or pause.
    fn reset(&mut self) -> Result<(), EngineError>;
}

/// Configuration for Silero VAD.
#[derive(Clone, Debug, PartialEq)]
pub struct VadConfig {
    /// Path to `silero_vad.onnx`.
    pub model_path: String,
    /// Speech probability threshold (0.0–1.0, default 0.5).
    pub threshold: f32,
    /// Minimum trailing silence (seconds) to end a segment (default 0.5).
    pub min_silence_duration: f32,
    /// Minimum speech length (seconds) to emit a segment (default 0.25).
    pub min_speech_duration: f32,
    /// Maximum single segment length (seconds, default 30.0).
    pub max_speech_duration: f32,
    /// Silero window size in samples (512 at 16 kHz).
    pub window_size: i32,
    /// Sample rate in Hz (16000 for Silero v4/v5).
    pub sample_rate: u32,
    /// Number of CPU threads.
    pub num_threads: i32,
    /// Ring buffer length in seconds (default 60.0).
    pub buffer_size_in_seconds: f32,
    /// Execution provider (`"cpu"`).
    pub provider: String,
}

impl VadConfig {
    /// Validates VAD parameters before crossing into FFI.
    pub fn validate(&self) -> Result<(), EngineError> {
        validate_path_str(&self.model_path, "model_path")?;
        validate_c_str(&self.provider, "provider")?;
        validate_sample_rate(self.sample_rate)?;
        if !(0.0..=1.0).contains(&self.threshold) {
            return Err(EngineError::InvalidConfig("threshold must be in 0.0..=1.0".to_owned()));
        }
        if self.window_size <= 0 {
            return Err(EngineError::InvalidConfig("window_size must be positive".to_owned()));
        }
        if self.num_threads <= 0 {
            return Err(EngineError::InvalidConfig("num_threads must be positive".to_owned()));
        }
        if self.buffer_size_in_seconds <= 0.0 {
            return Err(EngineError::InvalidConfig("buffer_size_in_seconds must be positive".to_owned()));
        }
        Ok(())
    }
}

/// One completed speech segment emitted by a VAD engine.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeechSegment {
    /// Start sample offset from stream start.
    pub start_sample: usize,
    /// Mono `f32` PCM samples in `[-1.0, 1.0]`.
    pub samples: Vec<f32>,
}

/// Voice activity detector interface (safe wrapper around `SherpaOnnxVoiceActivityDetector`).
pub trait VadEngine: Send {
    /// Accepts mono `f32` PCM samples in `[-1.0, 1.0]`.
    fn accept_waveform(&mut self, samples: &[f32]) -> Result<(), EngineError>;

    /// True if the detector currently hears speech.
    fn is_speech_detected(&self) -> bool;

    /// Pops the oldest completed speech segment, if available.
    fn pop_segment(&mut self) -> Result<Option<SpeechSegment>, EngineError>;

    /// Flushes any trailing buffered speech into the segment queue.
    fn flush(&mut self) -> Result<(), EngineError>;

    /// Clears internal VAD buffers and queued segments.
    fn reset(&mut self) -> Result<(), EngineError>;
}

/// Offline speech-to-text model variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfflineSttKind {
    /// OpenAI Whisper ONNX encoder/decoder pair.
    Whisper,
    /// Useful Sensors Moonshine ONNX bundle.
    Moonshine,
}

/// Configuration for offline speech-to-text (`sherpa-onnx` offline recognizer).
#[derive(Clone, Debug, PartialEq)]
pub struct OfflineSttConfig {
    /// Model architecture.
    pub kind: OfflineSttKind,
    /// Path to encoder ONNX file.
    pub encoder_path: String,
    /// Path to decoder ONNX file (Whisper or Moonshine cached/uncached decoder).
    pub decoder_path: String,
    /// Path to preprocessor ONNX file (Moonshine only).
    pub preprocessor_path: String,
    /// Path to uncached decoder ONNX file (Moonshine only).
    pub uncached_decoder_path: String,
    /// Path to `tokens.txt`.
    pub tokens_path: String,
    /// Optional ISO language code hint (e.g. `"en"`).
    pub language: String,
    /// Execution provider (`"cpu"`).
    pub provider: String,
    /// Number of CPU threads.
    pub num_threads: i32,
    /// Sample rate in Hz (16000).
    pub sample_rate: u32,
    /// Feature dimension (80 for Whisper).
    pub feature_dim: i32,
}

impl OfflineSttConfig {
    /// Validates paths and parameters before crossing into FFI.
    pub fn validate(&self) -> Result<(), EngineError> {
        validate_path_str(&self.encoder_path, "encoder_path")?;
        validate_path_str(&self.decoder_path, "decoder_path")?;
        validate_path_str(&self.tokens_path, "tokens_path")?;
        validate_c_str(&self.provider, "provider")?;
        validate_sample_rate(self.sample_rate)?;
        if self.kind == OfflineSttKind::Moonshine {
            validate_path_str(&self.preprocessor_path, "preprocessor_path")?;
            validate_path_str(&self.uncached_decoder_path, "uncached_decoder_path")?;
        }
        if !self.language.is_empty() {
            validate_c_str(&self.language, "language")?;
        }
        if self.num_threads <= 0 {
            return Err(EngineError::InvalidConfig("num_threads must be positive".to_owned()));
        }
        Ok(())
    }
}

/// Result of offline speech-to-text transcription.
#[derive(Clone, Debug, PartialEq)]
pub struct SttResult {
    /// Recognized text.
    pub text: String,
    /// Detected or hinted language code, if provided.
    pub language: Option<String>,
    /// Optional token list.
    pub tokens: Vec<String>,
    /// Optional token timestamps in seconds.
    pub timestamps: Vec<f32>,
}

/// Offline speech-to-text interface (safe wrapper around `SherpaOnnxOfflineRecognizer`).
pub trait OfflineSttEngine: Send {
    /// Transcribes a complete mono `f32` PCM buffer.
    fn transcribe(&mut self, samples: &[f32], sample_rate: u32) -> Result<SttResult, EngineError>;
}

/// Configuration for on-device text-to-speech (`sherpa-onnx` VITS / Piper).
#[derive(Clone, Debug, PartialEq)]
pub struct OfflineTtsConfig {
    /// Path to VITS/Piper ONNX model.
    pub model_path: String,
    /// Path to `tokens.txt`.
    pub tokens_path: String,
    /// Optional path to `espeak-ng-data` directory.
    pub data_dir: String,
    /// Optional path to lexicon file.
    pub lexicon_path: String,
    /// Execution provider (`"cpu"`).
    pub provider: String,
    /// Number of CPU threads.
    pub num_threads: i32,
    /// Noise scale (default 0.667).
    pub noise_scale: f32,
    /// Noise scale W (default 0.8).
    pub noise_scale_w: f32,
    /// Length scale (1.0 = normal speed).
    pub length_scale: f32,
}

impl OfflineTtsConfig {
    /// Validates paths and parameters before crossing into FFI.
    pub fn validate(&self) -> Result<(), EngineError> {
        validate_path_str(&self.model_path, "model_path")?;
        validate_path_str(&self.tokens_path, "tokens_path")?;
        validate_c_str(&self.provider, "provider")?;
        if !self.data_dir.is_empty() {
            validate_c_str(&self.data_dir, "data_dir")?;
        }
        if !self.lexicon_path.is_empty() {
            validate_c_str(&self.lexicon_path, "lexicon_path")?;
        }
        if self.num_threads <= 0 {
            return Err(EngineError::InvalidConfig("num_threads must be positive".to_owned()));
        }
        Ok(())
    }
}

/// Audio waveform returned by on-device TTS.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedAudio {
    /// Output sample rate in Hz.
    pub sample_rate: u32,
    /// Mono `f32` PCM samples in `[-1.0, 1.0]`.
    pub samples: Vec<f32>,
}

/// On-device text-to-speech interface (safe wrapper around `SherpaOnnxOfflineTts`).
pub trait OfflineTtsEngine: Send {
    /// Synthesizes `text` using speaker ID `speaker_id` and playback speed `speed`.
    fn synthesize(&mut self, text: &str, speaker_id: i32, speed: f32) -> Result<GeneratedAudio, EngineError>;
}

/// Checks that `value` is valid UTF-8 with no interior NUL byte and returns a [`CString`].
pub fn validate_c_str(value: &str, field: &str) -> Result<CString, EngineError> {
    CString::new(value).map_err(|_| EngineError::InvalidInput(format!("{field} contains an interior NUL byte")))
}

/// Checks that a required path field is non-empty and free of interior NUL bytes.
pub fn validate_path_str(value: &str, field: &str) -> Result<CString, EngineError> {
    if value.trim().is_empty() {
        return Err(EngineError::InvalidConfig(format!("{field} must not be empty")));
    }
    validate_c_str(value, field)
}

/// Ensures sample rate is within a realistic speech audio range (8 kHz–48 kHz).
pub fn validate_sample_rate(rate: u32) -> Result<(), EngineError> {
    if !(8_000..=48_000).contains(&rate) {
        return Err(EngineError::InvalidInput(format!("sample_rate {rate} out of supported range 8000..=48000")));
    }
    Ok(())
}
