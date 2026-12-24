//! Raw `extern "C"` declarations matching `sherpa-onnx/c-api/c-api.h` (`v1.12.23`).
//!
//! Only compiled when `--features sherpa-onnx` is enabled. Uses `std::ffi::c_char` everywhere so signedness stays
//! correct across x86_64 (`i8`) and Android arm64 (`u8`). Exact field sizes and offsets are verified in both Rust
//! (`tests::c_api_v1_12_23_layouts_match_header`) and C (`tests/c_layout_check.c`).

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_float, c_int};
use std::ptr;

// ------------------------------------------------------------------ opaque handles

#[repr(C)]
pub struct SherpaOnnxKeywordSpotter {
    _private: [u8; 0],
}

#[repr(C)]
pub struct SherpaOnnxOnlineStream {
    _private: [u8; 0],
}

#[repr(C)]
pub struct SherpaOnnxVoiceActivityDetector {
    _private: [u8; 0],
}

#[repr(C)]
pub struct SherpaOnnxOfflineRecognizer {
    _private: [u8; 0],
}

#[repr(C)]
pub struct SherpaOnnxOfflineStream {
    _private: [u8; 0],
}

#[repr(C)]
pub struct SherpaOnnxOfflineTts {
    _private: [u8; 0],
}

// ------------------------------------------------------------------ shared config structs

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SherpaOnnxFeatureConfig {
    pub sample_rate: c_int,
    pub feature_dim: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxHomophoneReplacerConfig {
    pub dict_dir: *const c_char,
    pub lexicon: *const c_char,
    pub rule_fsts: *const c_char,
}

impl Default for SherpaOnnxHomophoneReplacerConfig {
    fn default() -> Self {
        Self { dict_dir: ptr::null(), lexicon: ptr::null(), rule_fsts: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOnlineTransducerModelConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub joiner: *const c_char,
}

impl Default for SherpaOnnxOnlineTransducerModelConfig {
    fn default() -> Self {
        Self { encoder: ptr::null(), decoder: ptr::null(), joiner: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOnlineParaformerModelConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
}

impl Default for SherpaOnnxOnlineParaformerModelConfig {
    fn default() -> Self {
        Self { encoder: ptr::null(), decoder: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOnlineZipformer2CtcModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOnlineZipformer2CtcModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOnlineNemoCtcModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOnlineNemoCtcModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOnlineToneCtcModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOnlineToneCtcModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOnlineModelConfig {
    pub transducer: SherpaOnnxOnlineTransducerModelConfig,
    pub paraformer: SherpaOnnxOnlineParaformerModelConfig,
    pub zipformer2_ctc: SherpaOnnxOnlineZipformer2CtcModelConfig,
    pub tokens: *const c_char,
    pub num_threads: c_int,
    pub provider: *const c_char,
    pub debug: c_int,
    pub model_type: *const c_char,
    pub modeling_unit: *const c_char,
    pub bpe_vocab: *const c_char,
    pub tokens_buf: *const c_char,
    pub tokens_buf_size: c_int,
    pub nemo_ctc: SherpaOnnxOnlineNemoCtcModelConfig,
    pub t_one_ctc: SherpaOnnxOnlineToneCtcModelConfig,
}

impl Default for SherpaOnnxOnlineModelConfig {
    fn default() -> Self {
        Self {
            transducer: SherpaOnnxOnlineTransducerModelConfig::default(),
            paraformer: SherpaOnnxOnlineParaformerModelConfig::default(),
            zipformer2_ctc: SherpaOnnxOnlineZipformer2CtcModelConfig::default(),
            tokens: ptr::null(),
            num_threads: 0,
            provider: ptr::null(),
            debug: 0,
            model_type: ptr::null(),
            modeling_unit: ptr::null(),
            bpe_vocab: ptr::null(),
            tokens_buf: ptr::null(),
            tokens_buf_size: 0,
            nemo_ctc: SherpaOnnxOnlineNemoCtcModelConfig::default(),
            t_one_ctc: SherpaOnnxOnlineToneCtcModelConfig::default(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxKeywordSpotterConfig {
    pub feat_config: SherpaOnnxFeatureConfig,
    pub model_config: SherpaOnnxOnlineModelConfig,
    pub max_active_paths: c_int,
    pub num_trailing_blanks: c_int,
    pub keywords_score: c_float,
    pub keywords_threshold: c_float,
    pub keywords_file: *const c_char,
    pub keywords_buf: *const c_char,
    pub keywords_buf_size: c_int,
}

impl Default for SherpaOnnxKeywordSpotterConfig {
    fn default() -> Self {
        Self {
            feat_config: SherpaOnnxFeatureConfig::default(),
            model_config: SherpaOnnxOnlineModelConfig::default(),
            max_active_paths: 0,
            num_trailing_blanks: 0,
            keywords_score: 0.0,
            keywords_threshold: 0.0,
            keywords_file: ptr::null(),
            keywords_buf: ptr::null(),
            keywords_buf_size: 0,
        }
    }
}

#[repr(C)]
pub struct SherpaOnnxKeywordResult {
    pub keyword: *const c_char,
    pub tokens: *const c_char,
    pub tokens_arr: *const *const c_char,
    pub count: c_int,
    pub timestamps: *const c_float,
    pub start_time: c_float,
    pub json: *const c_char,
}

// ------------------------------------------------------------------ VAD structs

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxSileroVadModelConfig {
    pub model: *const c_char,
    pub threshold: c_float,
    pub min_silence_duration: c_float,
    pub min_speech_duration: c_float,
    pub window_size: c_int,
    pub max_speech_duration: c_float,
}

impl Default for SherpaOnnxSileroVadModelConfig {
    fn default() -> Self {
        Self {
            model: ptr::null(),
            threshold: 0.0,
            min_silence_duration: 0.0,
            min_speech_duration: 0.0,
            window_size: 0,
            max_speech_duration: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxTenVadModelConfig {
    pub model: *const c_char,
    pub threshold: c_float,
    pub min_silence_duration: c_float,
    pub min_speech_duration: c_float,
    pub window_size: c_int,
    pub max_speech_duration: c_float,
}

impl Default for SherpaOnnxTenVadModelConfig {
    fn default() -> Self {
        Self {
            model: ptr::null(),
            threshold: 0.0,
            min_silence_duration: 0.0,
            min_speech_duration: 0.0,
            window_size: 0,
            max_speech_duration: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxVadModelConfig {
    pub silero_vad: SherpaOnnxSileroVadModelConfig,
    pub sample_rate: c_int,
    pub num_threads: c_int,
    pub provider: *const c_char,
    pub debug: c_int,
    pub ten_vad: SherpaOnnxTenVadModelConfig,
}

impl Default for SherpaOnnxVadModelConfig {
    fn default() -> Self {
        Self {
            silero_vad: SherpaOnnxSileroVadModelConfig::default(),
            sample_rate: 0,
            num_threads: 0,
            provider: ptr::null(),
            debug: 0,
            ten_vad: SherpaOnnxTenVadModelConfig::default(),
        }
    }
}

#[repr(C)]
pub struct SherpaOnnxSpeechSegment {
    pub start: c_int,
    pub samples: *const c_float,
    pub n: c_int,
}

// ------------------------------------------------------------------ Offline STT structs (exact v1.12.23 order)

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTransducerModelConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub joiner: *const c_char,
}

impl Default for SherpaOnnxOfflineTransducerModelConfig {
    fn default() -> Self {
        Self { encoder: ptr::null(), decoder: ptr::null(), joiner: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineParaformerModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOfflineParaformerModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineNemoEncDecCtcModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOfflineNemoEncDecCtcModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineWhisperModelConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub language: *const c_char,
    pub task: *const c_char,
    pub tail_paddings: c_int,
}

impl Default for SherpaOnnxOfflineWhisperModelConfig {
    fn default() -> Self {
        Self { encoder: ptr::null(), decoder: ptr::null(), language: ptr::null(), task: ptr::null(), tail_paddings: 0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTdnnModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOfflineTdnnModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineLMConfig {
    pub model: *const c_char,
    pub scale: c_float,
}

impl Default for SherpaOnnxOfflineLMConfig {
    fn default() -> Self {
        Self { model: ptr::null(), scale: 0.0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineSenseVoiceModelConfig {
    pub model: *const c_char,
    pub language: *const c_char,
    pub use_itn: c_int,
}

impl Default for SherpaOnnxOfflineSenseVoiceModelConfig {
    fn default() -> Self {
        Self { model: ptr::null(), language: ptr::null(), use_itn: 0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineMoonshineModelConfig {
    pub preprocessor: *const c_char,
    pub encoder: *const c_char,
    pub uncached_decoder: *const c_char,
    pub cached_decoder: *const c_char,
}

impl Default for SherpaOnnxOfflineMoonshineModelConfig {
    fn default() -> Self {
        Self {
            preprocessor: ptr::null(),
            encoder: ptr::null(),
            uncached_decoder: ptr::null(),
            cached_decoder: ptr::null(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineFireRedAsrModelConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
}

impl Default for SherpaOnnxOfflineFireRedAsrModelConfig {
    fn default() -> Self {
        Self { encoder: ptr::null(), decoder: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineDolphinModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOfflineDolphinModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineZipformerCtcModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOfflineZipformerCtcModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineCanaryModelConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub src_lang: *const c_char,
    pub tgt_lang: *const c_char,
    pub use_pnc: c_int,
}

impl Default for SherpaOnnxOfflineCanaryModelConfig {
    fn default() -> Self {
        Self { encoder: ptr::null(), decoder: ptr::null(), src_lang: ptr::null(), tgt_lang: ptr::null(), use_pnc: 0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineWenetCtcModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOfflineWenetCtcModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineOmnilingualAsrCtcModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOfflineOmnilingualAsrCtcModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineMedAsrCtcModelConfig {
    pub model: *const c_char,
}

impl Default for SherpaOnnxOfflineMedAsrCtcModelConfig {
    fn default() -> Self {
        Self { model: ptr::null() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineFunASRNanoModelConfig {
    pub encoder_adaptor: *const c_char,
    pub llm: *const c_char,
    pub embedding: *const c_char,
    pub tokenizer: *const c_char,
    pub system_prompt: *const c_char,
    pub user_prompt: *const c_char,
    pub max_new_tokens: c_int,
    pub temperature: c_float,
    pub top_p: c_float,
    pub seed: c_int,
}

impl Default for SherpaOnnxOfflineFunASRNanoModelConfig {
    fn default() -> Self {
        Self {
            encoder_adaptor: ptr::null(),
            llm: ptr::null(),
            embedding: ptr::null(),
            tokenizer: ptr::null(),
            system_prompt: ptr::null(),
            user_prompt: ptr::null(),
            max_new_tokens: 0,
            temperature: 0.0,
            top_p: 0.0,
            seed: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineModelConfig {
    pub transducer: SherpaOnnxOfflineTransducerModelConfig,
    pub paraformer: SherpaOnnxOfflineParaformerModelConfig,
    pub nemo_ctc: SherpaOnnxOfflineNemoEncDecCtcModelConfig,
    pub whisper: SherpaOnnxOfflineWhisperModelConfig,
    pub tdnn: SherpaOnnxOfflineTdnnModelConfig,
    pub tokens: *const c_char,
    pub num_threads: c_int,
    pub debug: c_int,
    pub provider: *const c_char,
    pub model_type: *const c_char,
    pub modeling_unit: *const c_char,
    pub bpe_vocab: *const c_char,
    pub telespeech_ctc: *const c_char,
    pub sense_voice: SherpaOnnxOfflineSenseVoiceModelConfig,
    pub moonshine: SherpaOnnxOfflineMoonshineModelConfig,
    pub fire_red_asr: SherpaOnnxOfflineFireRedAsrModelConfig,
    pub dolphin: SherpaOnnxOfflineDolphinModelConfig,
    pub zipformer_ctc: SherpaOnnxOfflineZipformerCtcModelConfig,
    pub canary: SherpaOnnxOfflineCanaryModelConfig,
    pub wenet_ctc: SherpaOnnxOfflineWenetCtcModelConfig,
    pub omnilingual: SherpaOnnxOfflineOmnilingualAsrCtcModelConfig,
    pub medasr: SherpaOnnxOfflineMedAsrCtcModelConfig,
    pub funasr_nano: SherpaOnnxOfflineFunASRNanoModelConfig,
}

impl Default for SherpaOnnxOfflineModelConfig {
    fn default() -> Self {
        Self {
            transducer: SherpaOnnxOfflineTransducerModelConfig::default(),
            paraformer: SherpaOnnxOfflineParaformerModelConfig::default(),
            nemo_ctc: SherpaOnnxOfflineNemoEncDecCtcModelConfig::default(),
            whisper: SherpaOnnxOfflineWhisperModelConfig::default(),
            tdnn: SherpaOnnxOfflineTdnnModelConfig::default(),
            tokens: ptr::null(),
            num_threads: 0,
            debug: 0,
            provider: ptr::null(),
            model_type: ptr::null(),
            modeling_unit: ptr::null(),
            bpe_vocab: ptr::null(),
            telespeech_ctc: ptr::null(),
            sense_voice: SherpaOnnxOfflineSenseVoiceModelConfig::default(),
            moonshine: SherpaOnnxOfflineMoonshineModelConfig::default(),
            fire_red_asr: SherpaOnnxOfflineFireRedAsrModelConfig::default(),
            dolphin: SherpaOnnxOfflineDolphinModelConfig::default(),
            zipformer_ctc: SherpaOnnxOfflineZipformerCtcModelConfig::default(),
            canary: SherpaOnnxOfflineCanaryModelConfig::default(),
            wenet_ctc: SherpaOnnxOfflineWenetCtcModelConfig::default(),
            omnilingual: SherpaOnnxOfflineOmnilingualAsrCtcModelConfig::default(),
            medasr: SherpaOnnxOfflineMedAsrCtcModelConfig::default(),
            funasr_nano: SherpaOnnxOfflineFunASRNanoModelConfig::default(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineRecognizerConfig {
    pub feat_config: SherpaOnnxFeatureConfig,
    pub model_config: SherpaOnnxOfflineModelConfig,
    pub lm_config: SherpaOnnxOfflineLMConfig,
    pub decoding_method: *const c_char,
    pub max_active_paths: c_int,
    pub hotwords_file: *const c_char,
    pub hotwords_score: c_float,
    pub rule_fsts: *const c_char,
    pub rule_fars: *const c_char,
    pub blank_penalty: c_float,
    pub hr: SherpaOnnxHomophoneReplacerConfig,
}

impl Default for SherpaOnnxOfflineRecognizerConfig {
    fn default() -> Self {
        Self {
            feat_config: SherpaOnnxFeatureConfig::default(),
            model_config: SherpaOnnxOfflineModelConfig::default(),
            lm_config: SherpaOnnxOfflineLMConfig::default(),
            decoding_method: ptr::null(),
            max_active_paths: 0,
            hotwords_file: ptr::null(),
            hotwords_score: 0.0,
            rule_fsts: ptr::null(),
            rule_fars: ptr::null(),
            blank_penalty: 0.0,
            hr: SherpaOnnxHomophoneReplacerConfig::default(),
        }
    }
}

#[repr(C)]
pub struct SherpaOnnxOfflineRecognizerResult {
    pub text: *const c_char,
    pub timestamps: *const c_float,
    pub count: c_int,
    pub tokens: *const c_char,
    pub tokens_arr: *const *const c_char,
    pub json: *const c_char,
    pub lang: *const c_char,
    pub emotion: *const c_char,
    pub event: *const c_char,
    pub durations: *const c_float,
    pub ys_log_probs: *const c_float,
}

// ------------------------------------------------------------------ Offline TTS structs (exact v1.12.23 order)

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTtsVitsModelConfig {
    pub model: *const c_char,
    pub lexicon: *const c_char,
    pub tokens: *const c_char,
    pub data_dir: *const c_char,
    pub noise_scale: c_float,
    pub noise_scale_w: c_float,
    pub length_scale: c_float,
    pub dict_dir: *const c_char,
}

impl Default for SherpaOnnxOfflineTtsVitsModelConfig {
    fn default() -> Self {
        Self {
            model: ptr::null(),
            lexicon: ptr::null(),
            tokens: ptr::null(),
            data_dir: ptr::null(),
            noise_scale: 0.0,
            noise_scale_w: 0.0,
            length_scale: 0.0,
            dict_dir: ptr::null(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTtsMatchaModelConfig {
    pub acoustic_model: *const c_char,
    pub vocoder: *const c_char,
    pub lexicon: *const c_char,
    pub tokens: *const c_char,
    pub data_dir: *const c_char,
    pub noise_scale: c_float,
    pub length_scale: c_float,
    pub dict_dir: *const c_char,
}

impl Default for SherpaOnnxOfflineTtsMatchaModelConfig {
    fn default() -> Self {
        Self {
            acoustic_model: ptr::null(),
            vocoder: ptr::null(),
            lexicon: ptr::null(),
            tokens: ptr::null(),
            data_dir: ptr::null(),
            noise_scale: 0.0,
            length_scale: 0.0,
            dict_dir: ptr::null(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTtsKokoroModelConfig {
    pub model: *const c_char,
    pub voices: *const c_char,
    pub tokens: *const c_char,
    pub data_dir: *const c_char,
    pub length_scale: c_float,
    pub dict_dir: *const c_char,
    pub lexicon: *const c_char,
    pub lang: *const c_char,
}

impl Default for SherpaOnnxOfflineTtsKokoroModelConfig {
    fn default() -> Self {
        Self {
            model: ptr::null(),
            voices: ptr::null(),
            tokens: ptr::null(),
            data_dir: ptr::null(),
            length_scale: 0.0,
            dict_dir: ptr::null(),
            lexicon: ptr::null(),
            lang: ptr::null(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTtsKittenModelConfig {
    pub model: *const c_char,
    pub voices: *const c_char,
    pub tokens: *const c_char,
    pub data_dir: *const c_char,
    pub length_scale: c_float,
}

impl Default for SherpaOnnxOfflineTtsKittenModelConfig {
    fn default() -> Self {
        Self { model: ptr::null(), voices: ptr::null(), tokens: ptr::null(), data_dir: ptr::null(), length_scale: 0.0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTtsZipvoiceModelConfig {
    pub tokens: *const c_char,
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub vocoder: *const c_char,
    pub data_dir: *const c_char,
    pub lexicon: *const c_char,
    pub feat_scale: c_float,
    pub t_shift: c_float,
    pub target_rms: c_float,
    pub guidance_scale: c_float,
}

impl Default for SherpaOnnxOfflineTtsZipvoiceModelConfig {
    fn default() -> Self {
        Self {
            tokens: ptr::null(),
            encoder: ptr::null(),
            decoder: ptr::null(),
            vocoder: ptr::null(),
            data_dir: ptr::null(),
            lexicon: ptr::null(),
            feat_scale: 0.0,
            t_shift: 0.0,
            target_rms: 0.0,
            guidance_scale: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTtsModelConfig {
    pub vits: SherpaOnnxOfflineTtsVitsModelConfig,
    pub num_threads: c_int,
    pub debug: c_int,
    pub provider: *const c_char,
    pub matcha: SherpaOnnxOfflineTtsMatchaModelConfig,
    pub kokoro: SherpaOnnxOfflineTtsKokoroModelConfig,
    pub kitten: SherpaOnnxOfflineTtsKittenModelConfig,
    pub zipvoice: SherpaOnnxOfflineTtsZipvoiceModelConfig,
}

impl Default for SherpaOnnxOfflineTtsModelConfig {
    fn default() -> Self {
        Self {
            vits: SherpaOnnxOfflineTtsVitsModelConfig::default(),
            num_threads: 0,
            debug: 0,
            provider: ptr::null(),
            matcha: SherpaOnnxOfflineTtsMatchaModelConfig::default(),
            kokoro: SherpaOnnxOfflineTtsKokoroModelConfig::default(),
            kitten: SherpaOnnxOfflineTtsKittenModelConfig::default(),
            zipvoice: SherpaOnnxOfflineTtsZipvoiceModelConfig::default(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SherpaOnnxOfflineTtsConfig {
    pub model: SherpaOnnxOfflineTtsModelConfig,
    pub rule_fsts: *const c_char,
    pub max_num_sentences: c_int,
    pub rule_fars: *const c_char,
    pub silence_scale: c_float,
}

impl Default for SherpaOnnxOfflineTtsConfig {
    fn default() -> Self {
        Self {
            model: SherpaOnnxOfflineTtsModelConfig::default(),
            rule_fsts: ptr::null(),
            max_num_sentences: 0,
            rule_fars: ptr::null(),
            silence_scale: 0.0,
        }
    }
}

#[repr(C)]
pub struct SherpaOnnxGeneratedAudio {
    pub samples: *const c_float,
    pub n: c_int,
    pub sample_rate: c_int,
}

// ------------------------------------------------------------------ extern C functions

unsafe extern "C" {
    // Version query
    pub fn SherpaOnnxGetVersionStr() -> *const c_char;

    // Keyword spotter
    pub fn SherpaOnnxCreateKeywordSpotter(
        config: *const SherpaOnnxKeywordSpotterConfig,
    ) -> *const SherpaOnnxKeywordSpotter;
    pub fn SherpaOnnxDestroyKeywordSpotter(spotter: *const SherpaOnnxKeywordSpotter);
    pub fn SherpaOnnxCreateKeywordStream(spotter: *const SherpaOnnxKeywordSpotter) -> *const SherpaOnnxOnlineStream;
    pub fn SherpaOnnxDestroyOnlineStream(stream: *const SherpaOnnxOnlineStream);
    pub fn SherpaOnnxOnlineStreamAcceptWaveform(
        stream: *const SherpaOnnxOnlineStream,
        sample_rate: c_int,
        samples: *const c_float,
        n: c_int,
    );
    pub fn SherpaOnnxIsKeywordStreamReady(
        spotter: *const SherpaOnnxKeywordSpotter,
        stream: *const SherpaOnnxOnlineStream,
    ) -> c_int;
    pub fn SherpaOnnxDecodeKeywordStream(
        spotter: *const SherpaOnnxKeywordSpotter,
        stream: *const SherpaOnnxOnlineStream,
    );
    pub fn SherpaOnnxGetKeywordResult(
        spotter: *const SherpaOnnxKeywordSpotter,
        stream: *const SherpaOnnxOnlineStream,
    ) -> *const SherpaOnnxKeywordResult;
    pub fn SherpaOnnxDestroyKeywordResult(result: *const SherpaOnnxKeywordResult);
    pub fn SherpaOnnxResetKeywordStream(
        spotter: *const SherpaOnnxKeywordSpotter,
        stream: *const SherpaOnnxOnlineStream,
    );

    // Voice activity detector
    pub fn SherpaOnnxCreateVoiceActivityDetector(
        config: *const SherpaOnnxVadModelConfig,
        buffer_size_in_seconds: c_float,
    ) -> *const SherpaOnnxVoiceActivityDetector;
    pub fn SherpaOnnxDestroyVoiceActivityDetector(p: *const SherpaOnnxVoiceActivityDetector);
    pub fn SherpaOnnxVoiceActivityDetectorAcceptWaveform(
        p: *const SherpaOnnxVoiceActivityDetector,
        samples: *const c_float,
        n: c_int,
    );
    pub fn SherpaOnnxVoiceActivityDetectorEmpty(p: *const SherpaOnnxVoiceActivityDetector) -> c_int;
    pub fn SherpaOnnxVoiceActivityDetectorDetected(p: *const SherpaOnnxVoiceActivityDetector) -> c_int;
    pub fn SherpaOnnxVoiceActivityDetectorPop(p: *const SherpaOnnxVoiceActivityDetector);
    pub fn SherpaOnnxVoiceActivityDetectorFront(
        p: *const SherpaOnnxVoiceActivityDetector,
    ) -> *const SherpaOnnxSpeechSegment;
    pub fn SherpaOnnxDestroySpeechSegment(p: *const SherpaOnnxSpeechSegment);
    pub fn SherpaOnnxVoiceActivityDetectorFlush(p: *const SherpaOnnxVoiceActivityDetector);
    pub fn SherpaOnnxVoiceActivityDetectorReset(p: *const SherpaOnnxVoiceActivityDetector);

    // Offline recognizer (STT)
    pub fn SherpaOnnxCreateOfflineRecognizer(
        config: *const SherpaOnnxOfflineRecognizerConfig,
    ) -> *const SherpaOnnxOfflineRecognizer;
    pub fn SherpaOnnxDestroyOfflineRecognizer(recognizer: *const SherpaOnnxOfflineRecognizer);
    pub fn SherpaOnnxCreateOfflineStream(
        recognizer: *const SherpaOnnxOfflineRecognizer,
    ) -> *const SherpaOnnxOfflineStream;
    pub fn SherpaOnnxDestroyOfflineStream(stream: *const SherpaOnnxOfflineStream);
    pub fn SherpaOnnxAcceptWaveformOffline(
        stream: *const SherpaOnnxOfflineStream,
        sample_rate: c_int,
        samples: *const c_float,
        n: c_int,
    );
    pub fn SherpaOnnxDecodeOfflineStream(
        recognizer: *const SherpaOnnxOfflineRecognizer,
        stream: *const SherpaOnnxOfflineStream,
    );
    pub fn SherpaOnnxGetOfflineStreamResult(
        stream: *const SherpaOnnxOfflineStream,
    ) -> *const SherpaOnnxOfflineRecognizerResult;
    pub fn SherpaOnnxDestroyOfflineRecognizerResult(result: *const SherpaOnnxOfflineRecognizerResult);

    // Offline TTS
    pub fn SherpaOnnxCreateOfflineTts(config: *const SherpaOnnxOfflineTtsConfig) -> *const SherpaOnnxOfflineTts;
    pub fn SherpaOnnxDestroyOfflineTts(tts: *const SherpaOnnxOfflineTts);
    pub fn SherpaOnnxOfflineTtsGenerate(
        tts: *const SherpaOnnxOfflineTts,
        text: *const c_char,
        sid: c_int,
        speed: c_float,
    ) -> *const SherpaOnnxGeneratedAudio;
    pub fn SherpaOnnxDestroyOfflineTtsGeneratedAudio(p: *const SherpaOnnxGeneratedAudio);
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// Verified against `sherpa-onnx/c-api/c-api.h` at tag `v1.12.23` (`tests/c_layout_check.c`).
    #[test]
    fn c_api_v1_12_23_layouts_match_header() {
        assert_eq!(size_of::<SherpaOnnxKeywordResult>(), 56);
        assert_eq!(offset_of!(SherpaOnnxKeywordResult, keyword), 0);
        assert_eq!(offset_of!(SherpaOnnxKeywordResult, tokens), 8);
        assert_eq!(offset_of!(SherpaOnnxKeywordResult, tokens_arr), 16);
        assert_eq!(offset_of!(SherpaOnnxKeywordResult, count), 24);
        assert_eq!(offset_of!(SherpaOnnxKeywordResult, timestamps), 32);
        assert_eq!(offset_of!(SherpaOnnxKeywordResult, start_time), 40);
        assert_eq!(offset_of!(SherpaOnnxKeywordResult, json), 48);

        assert_eq!(size_of::<SherpaOnnxKeywordSpotterConfig>(), 184);
        assert_eq!(offset_of!(SherpaOnnxKeywordSpotterConfig, feat_config), 0);
        assert_eq!(offset_of!(SherpaOnnxKeywordSpotterConfig, model_config), 8);
        assert_eq!(offset_of!(SherpaOnnxKeywordSpotterConfig, max_active_paths), 144);
        assert_eq!(offset_of!(SherpaOnnxKeywordSpotterConfig, keywords_file), 160);
        assert_eq!(offset_of!(SherpaOnnxKeywordSpotterConfig, keywords_buf_size), 176);

        assert_eq!(size_of::<SherpaOnnxVadModelConfig>(), 88);
        assert_eq!(offset_of!(SherpaOnnxVadModelConfig, sample_rate), 32);
        assert_eq!(offset_of!(SherpaOnnxVadModelConfig, provider), 40);
        assert_eq!(offset_of!(SherpaOnnxVadModelConfig, ten_vad), 56);

        assert_eq!(size_of::<SherpaOnnxSpeechSegment>(), 24);
        assert_eq!(offset_of!(SherpaOnnxSpeechSegment, start), 0);
        assert_eq!(offset_of!(SherpaOnnxSpeechSegment, samples), 8);
        assert_eq!(offset_of!(SherpaOnnxSpeechSegment, n), 16);

        assert_eq!(size_of::<SherpaOnnxOfflineModelConfig>(), 360);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, transducer), 0);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, paraformer), 24);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, nemo_ctc), 32);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, whisper), 40);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, tdnn), 80);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, tokens), 88);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, provider), 104);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, sense_voice), 144);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, moonshine), 168);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, fire_red_asr), 200);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, canary), 232);
        assert_eq!(offset_of!(SherpaOnnxOfflineModelConfig, funasr_nano), 296);

        assert_eq!(size_of::<SherpaOnnxOfflineRecognizerConfig>(), 464);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerConfig, model_config), 8);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerConfig, lm_config), 368);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerConfig, decoding_method), 384);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerConfig, max_active_paths), 392);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerConfig, hotwords_file), 400);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerConfig, hr), 440);

        assert_eq!(size_of::<SherpaOnnxOfflineRecognizerResult>(), 88);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerResult, text), 0);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerResult, lang), 48);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerResult, durations), 72);
        assert_eq!(offset_of!(SherpaOnnxOfflineRecognizerResult, ys_log_probs), 80);

        assert_eq!(size_of::<SherpaOnnxOfflineTtsModelConfig>(), 296);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsModelConfig, num_threads), 56);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsModelConfig, provider), 64);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsModelConfig, matcha), 72);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsModelConfig, kokoro), 128);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsModelConfig, kitten), 192);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsModelConfig, zipvoice), 232);

        assert_eq!(size_of::<SherpaOnnxOfflineTtsConfig>(), 328);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsConfig, rule_fsts), 296);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsConfig, max_num_sentences), 304);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsConfig, rule_fars), 312);
        assert_eq!(offset_of!(SherpaOnnxOfflineTtsConfig, silence_scale), 320);

        assert_eq!(size_of::<SherpaOnnxGeneratedAudio>(), 16);
        assert_eq!(offset_of!(SherpaOnnxGeneratedAudio, samples), 0);
        assert_eq!(offset_of!(SherpaOnnxGeneratedAudio, n), 8);
        assert_eq!(offset_of!(SherpaOnnxGeneratedAudio, sample_rate), 12);
    }
}
