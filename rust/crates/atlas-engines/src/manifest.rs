//! Pinned `sherpa-onnx` prebuilt library manifest and model bundle metadata (`ARCHITECTURE.md` §5).
//!
//! Prebuilt binaries are linked (never compiled from C++ inside Cargo) for Android arm64, Android x86_64 (CI),
//! Windows x64, and Linux x64/arm64.

/// Pinned `k2-fsa/sherpa-onnx` release version.
pub const SHERPA_ONNX_VERSION: &str = "1.12.23";

/// Base GitHub release URL prefix for official prebuilt archives.
pub const SHERPA_ONNX_RELEASE_BASE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/v1.12.23";

/// Supported target platforms for prebuilt `sherpa-onnx` libraries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetAbi {
    /// Android ARM64 (`aarch64-linux-android`, primary phone target).
    AndroidArm64,
    /// Android x86_64 (`x86_64-linux-android`, CI emulator target).
    AndroidX86_64,
    /// Windows x64 (`x86_64-pc-windows-msvc` / `x86_64-pc-windows-gnu`).
    WindowsX64,
    /// Linux x64 (`x86_64-unknown-linux-gnu`).
    LinuxX64,
    /// Linux ARM64 (`aarch64-unknown-linux-gnu`).
    LinuxArm64,
}

/// Platform-specific prebuilt archive and linker metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetSpec {
    /// Canonical target identifier.
    pub abi: TargetAbi,
    /// Rust target triple matched by `build.rs`.
    pub target_triple: &'static str,
    /// Official release archive filename.
    pub archive_name: &'static str,
    /// Native libraries linked in order.
    pub link_libs: &'static [&'static str],
    /// C++ standard runtime shared library, if required.
    pub cpp_runtime: Option<&'static str>,
    /// Approximate unpacked ONNX Runtime + sherpa-onnx library footprint (bytes).
    pub approx_lib_bytes: u64,
}

/// All pinned prebuilt targets required by Phase 5 (Android arm64, Windows x64, Linux, plus CI Android x86_64).
pub const TARGET_SPECS: &[TargetSpec] = &[
    TargetSpec {
        abi: TargetAbi::AndroidArm64,
        target_triple: "aarch64-linux-android",
        archive_name: "sherpa-onnx-v1.12.23-android-arm64-v8a-shared.tar.bz2",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: Some("c++_shared"),
        approx_lib_bytes: 16_000_000,
    },
    TargetSpec {
        abi: TargetAbi::AndroidX86_64,
        target_triple: "x86_64-linux-android",
        archive_name: "sherpa-onnx-v1.12.23-android-x86_64-shared.tar.bz2",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: Some("c++_shared"),
        approx_lib_bytes: 17_000_000,
    },
    TargetSpec {
        abi: TargetAbi::WindowsX64,
        target_triple: "x86_64-pc-windows-msvc",
        archive_name: "sherpa-onnx-v1.12.23-win-x64-shared.tar.bz2",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: None,
        approx_lib_bytes: 20_000_000,
    },
    TargetSpec {
        abi: TargetAbi::WindowsX64,
        target_triple: "x86_64-pc-windows-gnu",
        archive_name: "sherpa-onnx-v1.12.23-win-x64-shared.tar.bz2",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: None,
        approx_lib_bytes: 20_000_000,
    },
    TargetSpec {
        abi: TargetAbi::LinuxX64,
        target_triple: "x86_64-unknown-linux-gnu",
        archive_name: "sherpa-onnx-v1.12.23-linux-x64-shared.tar.bz2",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: Some("stdc++"),
        approx_lib_bytes: 19_000_000,
    },
    TargetSpec {
        abi: TargetAbi::LinuxArm64,
        target_triple: "aarch64-unknown-linux-gnu",
        archive_name: "sherpa-onnx-v1.12.23-linux-aarch64-shared.tar.bz2",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: Some("stdc++"),
        approx_lib_bytes: 18_000_000,
    },
];

/// Returns the prebuilt library spec for a Rust target triple, if supported.
pub fn spec_for_triple(triple: &str) -> Option<&'static TargetSpec> {
    TARGET_SPECS.iter().find(|s| s.target_triple == triple)
}

/// Role of a local speech model bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelKind {
    /// Open-vocabulary keyword spotting ("Hey Atlas").
    KeywordSpotter,
    /// Voice activity detection (Silero VAD).
    Vad,
    /// Offline speech-to-text (Whisper / Moonshine / Zipformer).
    OfflineStt,
    /// On-device text-to-speech (Piper / Kokoro / ZipVoice).
    OfflineTts,
}

/// Metadata describing a recommended local model bundle (downloaded separately, never committed to git).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelBundleSpec {
    /// Stable bundle identifier.
    pub id: &'static str,
    /// Model category.
    pub kind: ModelKind,
    /// Approximate download size in megabytes.
    pub approx_mb: u32,
    /// Human-readable description.
    pub summary: &'static str,
}

/// Recommended `sherpa-onnx` model bundles for Atlas (`ARCHITECTURE.md` §5).
pub const RECOMMENDED_MODELS: &[ModelBundleSpec] = &[
    ModelBundleSpec {
        id: "sherpa-onnx-kws-zipformer-gigaspeech-3.3M",
        kind: ModelKind::KeywordSpotter,
        approx_mb: 3,
        summary: "Open-vocabulary English keyword spotter for 'Hey Atlas' (replaces Vosk only after hotword_eval wins).",
    },
    ModelBundleSpec {
        id: "silero-vad-v5",
        kind: ModelKind::Vad,
        approx_mb: 1,
        summary: "Silero VAD ONNX model (~0.6 MB) for low-power speech gating and end-of-speech.",
    },
    ModelBundleSpec {
        id: "sherpa-onnx-whisper-tiny-en",
        kind: ModelKind::OfflineStt,
        approx_mb: 75,
        summary: "Offline Whisper tiny ONNX fallback when cloud STT is unreachable.",
    },
    ModelBundleSpec {
        id: "sherpa-onnx-zipvoice-en",
        kind: ModelKind::OfflineTts,
        approx_mb: 45,
        summary: "Reference-clip TTS for Atlas's designed voice on device (evaluated in voice lab first).",
    },
];
