//! Safe RAII wrappers over `sherpa-onnx`'s C API (`--features sherpa-onnx`).
//!
//! When the feature is disabled, constructor stubs return [`EngineError::FeatureDisabled`] so callers compile
//! cleanly on machines without prebuilt ONNX Runtime libraries.

#[cfg(feature = "sherpa-onnx")]
mod ffi;

use crate::error::EngineError;
use crate::traits::{
    KeywordSpotterEngine, KwsConfig, OfflineSttConfig, OfflineSttEngine, OfflineTtsConfig, OfflineTtsEngine, VadConfig,
    VadEngine,
};

#[cfg(feature = "sherpa-onnx")]
use crate::traits::{
    GeneratedAudio, KeywordHit, OfflineSttKind, SpeechSegment, SttResult, validate_c_str, validate_sample_rate,
};
#[cfg(feature = "sherpa-onnx")]
use std::ffi::{CStr, CString, c_char, c_int};
#[cfg(feature = "sherpa-onnx")]
use std::ptr;

/// Reads an optional C string into an owned Rust `String`.
///
/// # Safety
/// `p` must be either null or point to a valid NUL-terminated C string alive for this call.
#[cfg(feature = "sherpa-onnx")]
unsafe fn read_c_str(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: Caller guarantees `p` is non-null and NUL-terminated.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Converts a C array of C string pointers into a `Vec<String>`.
///
/// # Safety
/// If `count > 0` and `arr` is non-null, `arr` must contain `count` valid pointers (each null or NUL-terminated).
#[cfg(feature = "sherpa-onnx")]
unsafe fn read_tokens_and_timestamps(
    tokens_arr: *const *const c_char,
    timestamps_ptr: *const f32,
    count: c_int,
) -> (Vec<String>, Vec<f32>) {
    let n = usize::try_from(count).unwrap_or(0);
    let mut tokens = Vec::with_capacity(n);
    if !tokens_arr.is_null() && n > 0 {
        // SAFETY: Caller guarantees `tokens_arr` holds `n` readable C string pointers.
        let slice = unsafe { std::slice::from_raw_parts(tokens_arr, n) };
        for &tp in slice {
            // SAFETY: Each element is null or a valid NUL-terminated C string.
            tokens.push(unsafe { read_c_str(tp) });
        }
    }
    let timestamps = if !timestamps_ptr.is_null() && n > 0 {
        // SAFETY: Caller guarantees `timestamps_ptr` holds `n` valid `f32` elements.
        unsafe { std::slice::from_raw_parts(timestamps_ptr, n) }.to_vec()
    } else {
        Vec::new()
    };
    (tokens, timestamps)
}

/// Safe RAII wrapper around `SherpaOnnxKeywordSpotter` + its active online stream.
#[cfg(feature = "sherpa-onnx")]
pub struct SherpaKeywordSpotter {
    spotter: *const ffi::SherpaOnnxKeywordSpotter,
    stream: *const ffi::SherpaOnnxOnlineStream,
}

#[cfg(feature = "sherpa-onnx")]
// SAFETY: Both pointers are uniquely owned by this struct and only accessed through `&mut self`.
// sherpa-onnx spotter/stream handles are safe to move between threads when not shared concurrently.
unsafe impl Send for SherpaKeywordSpotter {}

#[cfg(feature = "sherpa-onnx")]
impl SherpaKeywordSpotter {
    /// Creates a live `sherpa-onnx` keyword spotter from validated model paths.
    pub fn new(cfg: &KwsConfig) -> Result<Self, EngineError> {
        cfg.validate()?;
        let encoder = validate_c_str(&cfg.encoder_path, "encoder_path")?;
        let decoder = validate_c_str(&cfg.decoder_path, "decoder_path")?;
        let joiner = validate_c_str(&cfg.joiner_path, "joiner_path")?;
        let tokens = validate_c_str(&cfg.tokens_path, "tokens_path")?;
        let keywords = validate_c_str(&cfg.keywords_file, "keywords_file")?;
        let provider = validate_c_str(&cfg.provider, "provider")?;
        let empty = CString::new("").map_err(|_| EngineError::InvalidInput("empty cstr".to_owned()))?;

        let raw_cfg = ffi::SherpaOnnxKeywordSpotterConfig {
            feat_config: ffi::SherpaOnnxFeatureConfig {
                sample_rate: c_int::try_from(cfg.sample_rate).unwrap_or(16_000),
                feature_dim: cfg.feature_dim,
            },
            model_config: ffi::SherpaOnnxOnlineModelConfig {
                transducer: ffi::SherpaOnnxOnlineTransducerModelConfig {
                    encoder: encoder.as_ptr(),
                    decoder: decoder.as_ptr(),
                    joiner: joiner.as_ptr(),
                },
                paraformer: ffi::SherpaOnnxOnlineParaformerModelConfig {
                    encoder: empty.as_ptr(),
                    decoder: empty.as_ptr(),
                },
                zipformer2_ctc: ffi::SherpaOnnxOnlineZipformer2CtcModelConfig { model: empty.as_ptr() },
                tokens: tokens.as_ptr(),
                num_threads: cfg.num_threads,
                provider: provider.as_ptr(),
                debug: 0,
                model_type: empty.as_ptr(),
                modeling_unit: empty.as_ptr(),
                bpe_vocab: empty.as_ptr(),
                tokens_buf: ptr::null(),
                tokens_buf_size: 0,
                nemo_ctc: ffi::SherpaOnnxOnlineNemoCtcModelConfig { model: empty.as_ptr() },
                t_one_ctc: ffi::SherpaOnnxOnlineToneCtcModelConfig { model: empty.as_ptr() },
            },
            max_active_paths: 4,
            num_trailing_blanks: cfg.num_trailing_blanks,
            keywords_score: cfg.keywords_score,
            keywords_threshold: cfg.keywords_threshold,
            keywords_file: keywords.as_ptr(),
            keywords_buf: ptr::null(),
            keywords_buf_size: 0,
        };

        // SAFETY: All pointers in `raw_cfg` remain valid for the duration of this call.
        let spotter = unsafe { ffi::SherpaOnnxCreateKeywordSpotter(&raw const raw_cfg) };
        if spotter.is_null() {
            return Err(EngineError::ModelLoadFailed("SherpaOnnxCreateKeywordSpotter returned null".to_owned()));
        }
        // SAFETY: `spotter` is non-null and freshly created.
        let stream = unsafe { ffi::SherpaOnnxCreateKeywordStream(spotter) };
        if stream.is_null() {
            // SAFETY: Clean up `spotter` before returning error.
            unsafe { ffi::SherpaOnnxDestroyKeywordSpotter(spotter) };
            return Err(EngineError::NullPointer("SherpaOnnxCreateKeywordStream"));
        }
        Ok(Self { spotter, stream })
    }
}

#[cfg(feature = "sherpa-onnx")]
impl KeywordSpotterEngine for SherpaKeywordSpotter {
    fn feed_pcm_f32(&mut self, samples: &[f32], sample_rate: u32) -> Result<Option<KeywordHit>, EngineError> {
        validate_sample_rate(sample_rate)?;
        if samples.is_empty() {
            return Ok(None);
        }
        let n = c_int::try_from(samples.len())
            .map_err(|_| EngineError::InvalidInput("audio chunk exceeds c_int::MAX".to_owned()))?;
        let sr = c_int::try_from(sample_rate).unwrap_or(16_000);
        // SAFETY: `self.stream` is valid and `samples` contains `n` initialized floats.
        unsafe { ffi::SherpaOnnxOnlineStreamAcceptWaveform(self.stream, sr, samples.as_ptr(), n) };
        // SAFETY: `self.spotter` and `self.stream` are valid and non-null.
        while unsafe { ffi::SherpaOnnxIsKeywordStreamReady(self.spotter, self.stream) } != 0 {
            // SAFETY: Same invariant as above.
            unsafe { ffi::SherpaOnnxDecodeKeywordStream(self.spotter, self.stream) };
            // SAFETY: `result` is destroyed via `SherpaOnnxDestroyKeywordResult` before returning.
            let res = unsafe { ffi::SherpaOnnxGetKeywordResult(self.spotter, self.stream) };
            if res.is_null() {
                continue;
            }
            // SAFETY: `res` is non-null and owned until destroyed below.
            let kw = unsafe { read_c_str((*res).keyword) };
            if !kw.is_empty() {
                // SAFETY: `tokens_arr`/`timestamps`/`count` come from valid `res`.
                let (tokens, timestamps) =
                    unsafe { read_tokens_and_timestamps((*res).tokens_arr, (*res).timestamps, (*res).count) };
                // SAFETY: Release result and reset stream after detection.
                unsafe {
                    ffi::SherpaOnnxDestroyKeywordResult(res);
                    ffi::SherpaOnnxResetKeywordStream(self.spotter, self.stream);
                }
                return Ok(Some(KeywordHit { keyword: kw, tokens, timestamps }));
            }
            // SAFETY: Release empty result.
            unsafe { ffi::SherpaOnnxDestroyKeywordResult(res) };
        }
        Ok(None)
    }

    fn reset(&mut self) -> Result<(), EngineError> {
        // SAFETY: Both handles are valid and exclusively owned by `&mut self`.
        unsafe { ffi::SherpaOnnxResetKeywordStream(self.spotter, self.stream) };
        Ok(())
    }
}

#[cfg(feature = "sherpa-onnx")]
impl Drop for SherpaKeywordSpotter {
    fn drop(&mut self) {
        // SAFETY: Destroy the child stream before the parent spotter.
        unsafe {
            if !self.stream.is_null() {
                ffi::SherpaOnnxDestroyOnlineStream(self.stream);
            }
            if !self.spotter.is_null() {
                ffi::SherpaOnnxDestroyKeywordSpotter(self.spotter);
            }
        }
    }
}

/// Safe RAII wrapper around `SherpaOnnxVoiceActivityDetector` (Silero VAD).
#[cfg(feature = "sherpa-onnx")]
pub struct SherpaVad {
    vad: *const ffi::SherpaOnnxVoiceActivityDetector,
}

#[cfg(feature = "sherpa-onnx")]
// SAFETY: Uniquely owned pointer, accessed exclusively via `&self` / `&mut self`.
unsafe impl Send for SherpaVad {}

#[cfg(feature = "sherpa-onnx")]
impl SherpaVad {
    /// Creates a live Silero VAD instance.
    pub fn new(cfg: &VadConfig) -> Result<Self, EngineError> {
        cfg.validate()?;
        let model = validate_c_str(&cfg.model_path, "model_path")?;
        let provider = validate_c_str(&cfg.provider, "provider")?;
        let empty = CString::new("").map_err(|_| EngineError::InvalidInput("empty cstr".to_owned()))?;

        let raw_cfg = ffi::SherpaOnnxVadModelConfig {
            silero_vad: ffi::SherpaOnnxSileroVadModelConfig {
                model: model.as_ptr(),
                threshold: cfg.threshold,
                min_silence_duration: cfg.min_silence_duration,
                min_speech_duration: cfg.min_speech_duration,
                window_size: cfg.window_size,
                max_speech_duration: cfg.max_speech_duration,
            },
            sample_rate: c_int::try_from(cfg.sample_rate).unwrap_or(16_000),
            num_threads: cfg.num_threads,
            provider: provider.as_ptr(),
            debug: 0,
            ten_vad: ffi::SherpaOnnxTenVadModelConfig {
                model: empty.as_ptr(),
                threshold: 0.5,
                min_silence_duration: 0.5,
                min_speech_duration: 0.25,
                window_size: 256,
                max_speech_duration: 20.0,
            },
        };

        // SAFETY: All pointers in `raw_cfg` live through the call.
        let vad = unsafe { ffi::SherpaOnnxCreateVoiceActivityDetector(&raw const raw_cfg, cfg.buffer_size_in_seconds) };
        if vad.is_null() {
            return Err(EngineError::ModelLoadFailed("SherpaOnnxCreateVoiceActivityDetector returned null".to_owned()));
        }
        Ok(Self { vad })
    }
}

#[cfg(feature = "sherpa-onnx")]
impl VadEngine for SherpaVad {
    fn accept_waveform(&mut self, samples: &[f32]) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let n = c_int::try_from(samples.len())
            .map_err(|_| EngineError::InvalidInput("audio chunk exceeds c_int::MAX".to_owned()))?;
        // SAFETY: `self.vad` is valid and `samples` has `n` floats.
        unsafe { ffi::SherpaOnnxVoiceActivityDetectorAcceptWaveform(self.vad, samples.as_ptr(), n) };
        Ok(())
    }

    fn is_speech_detected(&self) -> bool {
        // SAFETY: `self.vad` is valid and non-null.
        unsafe { ffi::SherpaOnnxVoiceActivityDetectorDetected(self.vad) != 0 }
    }

    fn pop_segment(&mut self) -> Result<Option<SpeechSegment>, EngineError> {
        // SAFETY: `self.vad` is valid and non-null.
        if unsafe { ffi::SherpaOnnxVoiceActivityDetectorEmpty(self.vad) } != 0 {
            return Ok(None);
        }
        // SAFETY: Queue is non-empty; returned segment must be freed via `SherpaOnnxDestroySpeechSegment`.
        let seg = unsafe { ffi::SherpaOnnxVoiceActivityDetectorFront(self.vad) };
        if seg.is_null() {
            return Ok(None);
        }
        // SAFETY: Read start and sample slice before destroying `seg` and popping.
        let (start_sample, samples) = unsafe {
            let start = usize::try_from((*seg).start).unwrap_or(0);
            let n = usize::try_from((*seg).n).unwrap_or(0);
            let data = if !(*seg).samples.is_null() && n > 0 {
                std::slice::from_raw_parts((*seg).samples, n).to_vec()
            } else {
                Vec::new()
            };
            ffi::SherpaOnnxDestroySpeechSegment(seg);
            ffi::SherpaOnnxVoiceActivityDetectorPop(self.vad);
            (start, data)
        };
        Ok(Some(SpeechSegment { start_sample, samples }))
    }

    fn flush(&mut self) -> Result<(), EngineError> {
        // SAFETY: `self.vad` is valid and non-null.
        unsafe { ffi::SherpaOnnxVoiceActivityDetectorFlush(self.vad) };
        Ok(())
    }

    fn reset(&mut self) -> Result<(), EngineError> {
        // SAFETY: `self.vad` is valid and non-null.
        unsafe { ffi::SherpaOnnxVoiceActivityDetectorReset(self.vad) };
        Ok(())
    }
}

#[cfg(feature = "sherpa-onnx")]
impl Drop for SherpaVad {
    fn drop(&mut self) {
        if !self.vad.is_null() {
            // SAFETY: Uniquely owned pointer freed once on drop.
            unsafe { ffi::SherpaOnnxDestroyVoiceActivityDetector(self.vad) };
        }
    }
}

/// Safe RAII wrapper around `SherpaOnnxOfflineRecognizer` (Whisper / Moonshine).
#[cfg(feature = "sherpa-onnx")]
pub struct SherpaOfflineStt {
    recognizer: *const ffi::SherpaOnnxOfflineRecognizer,
}

#[cfg(feature = "sherpa-onnx")]
// SAFETY: Uniquely owned pointer, accessed exclusively via `&mut self`.
unsafe impl Send for SherpaOfflineStt {}

#[cfg(feature = "sherpa-onnx")]
impl SherpaOfflineStt {
    /// Creates an offline speech-to-text recognizer.
    pub fn new(cfg: &OfflineSttConfig) -> Result<Self, EngineError> {
        cfg.validate()?;
        let encoder = validate_c_str(&cfg.encoder_path, "encoder_path")?;
        let decoder = validate_c_str(&cfg.decoder_path, "decoder_path")?;
        let preprocessor = validate_c_str(&cfg.preprocessor_path, "preprocessor_path")?;
        let uncached = validate_c_str(&cfg.uncached_decoder_path, "uncached_decoder_path")?;
        let tokens = validate_c_str(&cfg.tokens_path, "tokens_path")?;
        let lang = validate_c_str(&cfg.language, "language")?;
        let provider = validate_c_str(&cfg.provider, "provider")?;
        let task = CString::new("transcribe").map_err(|_| EngineError::InvalidInput("task cstr".to_owned()))?;
        let decoding =
            CString::new("greedy_search").map_err(|_| EngineError::InvalidInput("decoding cstr".to_owned()))?;
        let empty = CString::new("").map_err(|_| EngineError::InvalidInput("empty cstr".to_owned()))?;

        let (whisper, moonshine) = match cfg.kind {
            OfflineSttKind::Whisper => (
                ffi::SherpaOnnxOfflineWhisperModelConfig {
                    encoder: encoder.as_ptr(),
                    decoder: decoder.as_ptr(),
                    language: lang.as_ptr(),
                    task: task.as_ptr(),
                    tail_paddings: -1,
                },
                ffi::SherpaOnnxOfflineMoonshineModelConfig {
                    preprocessor: empty.as_ptr(),
                    encoder: empty.as_ptr(),
                    uncached_decoder: empty.as_ptr(),
                    cached_decoder: empty.as_ptr(),
                },
            ),
            OfflineSttKind::Moonshine => (
                ffi::SherpaOnnxOfflineWhisperModelConfig {
                    encoder: empty.as_ptr(),
                    decoder: empty.as_ptr(),
                    language: empty.as_ptr(),
                    task: empty.as_ptr(),
                    tail_paddings: -1,
                },
                ffi::SherpaOnnxOfflineMoonshineModelConfig {
                    preprocessor: preprocessor.as_ptr(),
                    encoder: encoder.as_ptr(),
                    uncached_decoder: uncached.as_ptr(),
                    cached_decoder: decoder.as_ptr(),
                },
            ),
        };

        let raw_cfg = ffi::SherpaOnnxOfflineRecognizerConfig {
            feat_config: ffi::SherpaOnnxFeatureConfig {
                sample_rate: c_int::try_from(cfg.sample_rate).unwrap_or(16_000),
                feature_dim: cfg.feature_dim,
            },
            model_config: ffi::SherpaOnnxOfflineModelConfig {
                whisper,
                moonshine,
                tokens: tokens.as_ptr(),
                num_threads: cfg.num_threads,
                debug: 0,
                provider: provider.as_ptr(),
                model_type: empty.as_ptr(),
                ..Default::default()
            },
            decoding_method: decoding.as_ptr(),
            max_active_paths: 4,
            ..Default::default()
        };

        // SAFETY: All pointers in `raw_cfg` live for the duration of this call.
        let recognizer = unsafe { ffi::SherpaOnnxCreateOfflineRecognizer(&raw const raw_cfg) };
        if recognizer.is_null() {
            return Err(EngineError::ModelLoadFailed("SherpaOnnxCreateOfflineRecognizer returned null".to_owned()));
        }
        Ok(Self { recognizer })
    }
}

#[cfg(feature = "sherpa-onnx")]
impl OfflineSttEngine for SherpaOfflineStt {
    fn transcribe(&mut self, samples: &[f32], sample_rate: u32) -> Result<SttResult, EngineError> {
        validate_sample_rate(sample_rate)?;
        if samples.is_empty() {
            return Err(EngineError::InvalidInput("audio buffer is empty".to_owned()));
        }
        let n = c_int::try_from(samples.len())
            .map_err(|_| EngineError::InvalidInput("audio buffer exceeds c_int::MAX".to_owned()))?;
        let sr = c_int::try_from(sample_rate).unwrap_or(16_000);
        // SAFETY: `self.recognizer` is valid; stream is always destroyed before returning.
        let stream = unsafe { ffi::SherpaOnnxCreateOfflineStream(self.recognizer) };
        if stream.is_null() {
            return Err(EngineError::NullPointer("SherpaOnnxCreateOfflineStream"));
        }
        // SAFETY: `stream` and `samples` are valid for `n` floats.
        unsafe {
            ffi::SherpaOnnxAcceptWaveformOffline(stream, sr, samples.as_ptr(), n);
            ffi::SherpaOnnxDecodeOfflineStream(self.recognizer, stream);
        }
        // SAFETY: `res` is read and freed before `stream` is destroyed.
        let res = unsafe { ffi::SherpaOnnxGetOfflineStreamResult(stream) };
        let out = if res.is_null() {
            Err(EngineError::NullPointer("SherpaOnnxGetOfflineStreamResult"))
        } else {
            // SAFETY: `res` is non-null and valid until destroyed below.
            let text = unsafe { read_c_str((*res).text) };
            // SAFETY: Same invariant.
            let lang_raw = unsafe { read_c_str((*res).lang) };
            let language = if lang_raw.is_empty() { None } else { Some(lang_raw) };
            // SAFETY: Same invariant.
            let (tokens, timestamps) =
                unsafe { read_tokens_and_timestamps((*res).tokens_arr, (*res).timestamps, (*res).count) };
            // SAFETY: Free result once copied.
            unsafe { ffi::SherpaOnnxDestroyOfflineRecognizerResult(res) };
            Ok(SttResult { text: text.trim().to_owned(), language, tokens, timestamps })
        };
        // SAFETY: Destroy temporary stream before returning.
        unsafe { ffi::SherpaOnnxDestroyOfflineStream(stream) };
        out
    }
}

#[cfg(feature = "sherpa-onnx")]
impl Drop for SherpaOfflineStt {
    fn drop(&mut self) {
        if !self.recognizer.is_null() {
            // SAFETY: Uniquely owned pointer freed once on drop.
            unsafe { ffi::SherpaOnnxDestroyOfflineRecognizer(self.recognizer) };
        }
    }
}

/// Safe RAII wrapper around `SherpaOnnxOfflineTts` (Piper / VITS).
#[cfg(feature = "sherpa-onnx")]
pub struct SherpaOfflineTts {
    tts: *const ffi::SherpaOnnxOfflineTts,
}

#[cfg(feature = "sherpa-onnx")]
// SAFETY: Uniquely owned pointer, accessed exclusively via `&mut self`.
unsafe impl Send for SherpaOfflineTts {}

#[cfg(feature = "sherpa-onnx")]
impl SherpaOfflineTts {
    /// Creates an on-device TTS engine.
    pub fn new(cfg: &OfflineTtsConfig) -> Result<Self, EngineError> {
        cfg.validate()?;
        let model = validate_c_str(&cfg.model_path, "model_path")?;
        let tokens = validate_c_str(&cfg.tokens_path, "tokens_path")?;
        let data_dir = validate_c_str(&cfg.data_dir, "data_dir")?;
        let lexicon = validate_c_str(&cfg.lexicon_path, "lexicon_path")?;
        let provider = validate_c_str(&cfg.provider, "provider")?;
        let empty = CString::new("").map_err(|_| EngineError::InvalidInput("empty cstr".to_owned()))?;

        let raw_cfg = ffi::SherpaOnnxOfflineTtsConfig {
            model: ffi::SherpaOnnxOfflineTtsModelConfig {
                vits: ffi::SherpaOnnxOfflineTtsVitsModelConfig {
                    model: model.as_ptr(),
                    lexicon: lexicon.as_ptr(),
                    tokens: tokens.as_ptr(),
                    data_dir: data_dir.as_ptr(),
                    noise_scale: cfg.noise_scale,
                    noise_scale_w: cfg.noise_scale_w,
                    length_scale: cfg.length_scale,
                    dict_dir: empty.as_ptr(),
                },
                num_threads: cfg.num_threads,
                debug: 0,
                provider: provider.as_ptr(),
                ..Default::default()
            },
            rule_fsts: empty.as_ptr(),
            max_num_sentences: 1,
            rule_fars: empty.as_ptr(),
            silence_scale: 0.2,
        };

        // SAFETY: All pointers in `raw_cfg` live for this call.
        let tts = unsafe { ffi::SherpaOnnxCreateOfflineTts(&raw const raw_cfg) };
        if tts.is_null() {
            return Err(EngineError::ModelLoadFailed("SherpaOnnxCreateOfflineTts returned null".to_owned()));
        }
        Ok(Self { tts })
    }
}

#[cfg(feature = "sherpa-onnx")]
impl OfflineTtsEngine for SherpaOfflineTts {
    fn synthesize(&mut self, text: &str, speaker_id: i32, speed: f32) -> Result<GeneratedAudio, EngineError> {
        if text.trim().is_empty() {
            return Err(EngineError::InvalidInput("text must not be empty".to_owned()));
        }
        let c_text = validate_c_str(text, "text")?;
        // SAFETY: `self.tts` and `c_text` are valid. Returned audio is freed below.
        let audio = unsafe { ffi::SherpaOnnxOfflineTtsGenerate(self.tts, c_text.as_ptr(), speaker_id, speed) };
        if audio.is_null() {
            return Err(EngineError::NullPointer("SherpaOnnxOfflineTtsGenerate"));
        }
        // SAFETY: Copy samples into owned Vec before destroying C buffer.
        let (sample_rate, samples) = unsafe {
            let sr = u32::try_from((*audio).sample_rate).unwrap_or(22_050);
            let n = usize::try_from((*audio).n).unwrap_or(0);
            let data = if !(*audio).samples.is_null() && n > 0 {
                std::slice::from_raw_parts((*audio).samples, n).to_vec()
            } else {
                Vec::new()
            };
            ffi::SherpaOnnxDestroyOfflineTtsGeneratedAudio(audio);
            (sr, data)
        };
        Ok(GeneratedAudio { sample_rate, samples })
    }
}

#[cfg(feature = "sherpa-onnx")]
impl Drop for SherpaOfflineTts {
    fn drop(&mut self) {
        if !self.tts.is_null() {
            // SAFETY: Uniquely owned pointer freed once on drop.
            unsafe { ffi::SherpaOnnxDestroyOfflineTts(self.tts) };
        }
    }
}

/// Returns the linked `sherpa-onnx` C-API runtime version string (or the pinned manifest version when disabled).
pub fn sherpa_runtime_version() -> String {
    #[cfg(feature = "sherpa-onnx")]
    {
        // SAFETY: `SherpaOnnxGetVersionStr` returns a static NUL-terminated string.
        let s = unsafe { read_c_str(ffi::SherpaOnnxGetVersionStr()) };
        if !s.is_empty() {
            return s;
        }
    }
    crate::manifest::SHERPA_ONNX_VERSION.to_owned()
}

// ------------------------------------------------------------------ feature-disabled stubs

/// Attempts to create a `sherpa-onnx` keyword spotter (returns `FeatureDisabled` when built without the feature).
pub fn open_keyword_spotter(cfg: &KwsConfig) -> Result<Box<dyn KeywordSpotterEngine>, EngineError> {
    #[cfg(feature = "sherpa-onnx")]
    {
        Ok(Box::new(SherpaKeywordSpotter::new(cfg)?))
    }
    #[cfg(not(feature = "sherpa-onnx"))]
    {
        cfg.validate()?;
        Err(EngineError::FeatureDisabled("sherpa-onnx"))
    }
}

/// Attempts to create a `sherpa-onnx` Silero VAD instance (returns `FeatureDisabled` when built without the feature).
pub fn open_vad(cfg: &VadConfig) -> Result<Box<dyn VadEngine>, EngineError> {
    #[cfg(feature = "sherpa-onnx")]
    {
        Ok(Box::new(SherpaVad::new(cfg)?))
    }
    #[cfg(not(feature = "sherpa-onnx"))]
    {
        cfg.validate()?;
        Err(EngineError::FeatureDisabled("sherpa-onnx"))
    }
}

/// Attempts to create a `sherpa-onnx` offline STT recognizer (returns `FeatureDisabled` when built without the feature).
pub fn open_offline_stt(cfg: &OfflineSttConfig) -> Result<Box<dyn OfflineSttEngine>, EngineError> {
    #[cfg(feature = "sherpa-onnx")]
    {
        Ok(Box::new(SherpaOfflineStt::new(cfg)?))
    }
    #[cfg(not(feature = "sherpa-onnx"))]
    {
        cfg.validate()?;
        Err(EngineError::FeatureDisabled("sherpa-onnx"))
    }
}

/// Attempts to create a `sherpa-onnx` offline TTS engine (returns `FeatureDisabled` when built without the feature).
pub fn open_offline_tts(cfg: &OfflineTtsConfig) -> Result<Box<dyn OfflineTtsEngine>, EngineError> {
    #[cfg(feature = "sherpa-onnx")]
    {
        Ok(Box::new(SherpaOfflineTts::new(cfg)?))
    }
    #[cfg(not(feature = "sherpa-onnx"))]
    {
        cfg.validate()?;
        Err(EngineError::FeatureDisabled("sherpa-onnx"))
    }
}
