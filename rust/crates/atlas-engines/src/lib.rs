//! # atlas-engines
//!
//! The only C++ in Atlas, used where it is obviously better than anything in Rust, through bindings. Phase 5.
//!
//! - **llama.cpp**: the phone's offline model (behind opt-in feature `llama-cpp`; the PC talks to Ollama / LM Studio
//!   over HTTP instead of embedding one).
//! - **sherpa-onnx** (ONNX Runtime): wake word (keyword spotting), Silero VAD, offline speech-to-text and on-device
//!   text-to-speech, behind opt-in feature `sherpa-onnx`.
//!
//! Every engine is behind a cargo feature, so the rest of the workspace builds and tests without a C++ toolchain.
//! `unsafe` is allowed in this crate only, wrapped in safe RAII APIs with the invariants written down.

// This crate wraps C++ libraries (sherpa-onnx / llama.cpp) via thin extern "C" bindings.
#![allow(unsafe_code)]

pub mod error;
pub mod manifest;
pub mod mock;
pub mod sherpa;
pub mod traits;

pub use error::EngineError;
pub use manifest::{
    ModelBundleSpec, ModelKind, RECOMMENDED_MODELS, SHERPA_ONNX_RELEASE_BASE, SHERPA_ONNX_VERSION, TARGET_SPECS,
    TargetAbi, TargetSpec, spec_for_triple,
};
pub use mock::{MockKeywordSpotter, MockOfflineStt, MockOfflineTts, MockVad};
pub use sherpa::{open_keyword_spotter, open_offline_stt, open_offline_tts, open_vad, sherpa_runtime_version};
pub use traits::{
    EngineCapabilities, GeneratedAudio, KeywordHit, KeywordSpotterEngine, KwsConfig, OfflineSttConfig,
    OfflineSttEngine, OfflineSttKind, OfflineTtsConfig, OfflineTtsEngine, SpeechSegment, SttResult, VadConfig,
    VadEngine, validate_c_str, validate_path_str, validate_sample_rate,
};

/// Returns the compiled engine capabilities and host/target triple.
pub fn capabilities() -> EngineCapabilities {
    let target_triple = if cfg!(all(target_os = "android", target_arch = "aarch64")) {
        "aarch64-linux-android"
    } else if cfg!(all(target_os = "android", target_arch = "x86_64")) {
        "x86_64-linux-android"
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "gnu")) {
        "x86_64-pc-windows-gnu"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "aarch64-unknown-linux-gnu"
    } else {
        "unknown"
    };
    EngineCapabilities::for_target(target_triple)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_covers_android_arm64_windows_x64_and_linux() {
        for triple in [
            "aarch64-linux-android",
            "x86_64-linux-android",
            "x86_64-pc-windows-msvc",
            "x86_64-pc-windows-gnu",
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu",
        ] {
            let spec = spec_for_triple(triple).expect("missing target spec");
            assert!(spec.archive_name.contains(SHERPA_ONNX_VERSION));
            assert!(spec.link_libs.contains(&"sherpa-onnx-c-api"));
            assert!(spec.link_libs.contains(&"onnxruntime"));
        }
        assert!(spec_for_triple("wasm32-unknown-unknown").is_none());
        assert!(RECOMMENDED_MODELS.iter().any(|m| m.kind == ModelKind::KeywordSpotter));
        assert!(RECOMMENDED_MODELS.iter().any(|m| m.kind == ModelKind::Vad));
        assert!(RECOMMENDED_MODELS.iter().any(|m| m.kind == ModelKind::OfflineStt));
        assert!(RECOMMENDED_MODELS.iter().any(|m| m.kind == ModelKind::OfflineTts));
    }

    #[test]
    fn validation_rejects_nul_empty_paths_and_bad_rates() {
        assert!(validate_c_str("bad\0str", "field").is_err());
        assert!(validate_path_str("   ", "model_path").is_err());
        assert!(validate_sample_rate(4_000).is_err());
        assert!(validate_sample_rate(96_000).is_err());
        assert!(validate_sample_rate(16_000).is_ok());
    }

    #[test]
    fn feature_disabled_stubs_validate_then_report_disabled() {
        let kws = KwsConfig {
            encoder_path: "enc.onnx".to_owned(),
            decoder_path: "dec.onnx".to_owned(),
            joiner_path: "join.onnx".to_owned(),
            tokens_path: "tokens.txt".to_owned(),
            keywords_file: "kw.txt".to_owned(),
            provider: "cpu".to_owned(),
            num_threads: 2,
            sample_rate: 16_000,
            feature_dim: 80,
            keywords_score: 1.5,
            keywords_threshold: 0.25,
            num_trailing_blanks: 4,
        };
        #[cfg(not(feature = "sherpa-onnx"))]
        assert_eq!(open_keyword_spotter(&kws).err(), Some(EngineError::FeatureDisabled("sherpa-onnx")));

        let mut bad = kws;
        bad.encoder_path.clear();
        assert!(matches!(open_keyword_spotter(&bad), Err(EngineError::InvalidConfig(_))));
    }

    #[test]
    fn mock_engines_exercise_full_lifecycle() {
        let mut kws = MockKeywordSpotter::new("hey atlas", 0.2);
        assert!(kws.feed_pcm_f32(&[0.01; 320], 16_000).expect("feed").is_none());
        let hit = kws.feed_pcm_f32(&[0.5; 320], 16_000).expect("feed").expect("expected hit");
        assert_eq!(hit.keyword, "hey atlas");
        // stays latched until reset
        assert!(kws.feed_pcm_f32(&[0.5; 320], 16_000).expect("feed").is_none());
        kws.reset().expect("reset");
        assert_eq!(kws.reset_count(), 1);
        assert!(kws.feed_pcm_f32(&[0.5; 320], 16_000).expect("feed").is_some());

        let mut vad = MockVad::new(0.1, 320);
        vad.accept_waveform(&[0.01; 160]).expect("quiet");
        assert!(!vad.is_speech_detected());
        vad.accept_waveform(&[0.3; 320]).expect("speech");
        assert!(vad.is_speech_detected());
        vad.accept_waveform(&[0.01; 320]).expect("silence");
        assert!(!vad.is_speech_detected());
        let seg = vad.pop_segment().expect("pop").expect("segment");
        assert_eq!(seg.start_sample, 160);
        assert_eq!(seg.samples.len(), 640);

        let mut stt = MockOfflineStt::new("set a reminder", Some("en".to_owned()));
        assert!(stt.transcribe(&[], 16_000).is_err());
        let res = stt.transcribe(&[0.1; 160], 16_000).expect("stt");
        assert_eq!(res.text, "set a reminder");
        assert_eq!(res.language.as_deref(), Some("en"));

        let mut tts = MockOfflineTts::new(24_000);
        assert!(tts.synthesize("   ", 0, 1.0).is_err());
        let audio = tts.synthesize("Hello there", 0, 1.0).expect("tts");
        assert_eq!(audio.sample_rate, 24_000);
        assert_ne!(audio.samples, [] as [f32; 0]);
    }
}
