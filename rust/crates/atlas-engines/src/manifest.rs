//! Pinned `sherpa-onnx` prebuilt library manifest and model bundle metadata (`ARCHITECTURE.md` §5).
//!
//! Prebuilt binaries are linked (never compiled from C++ inside Cargo) for Android arm64, Android x86_64 (CI),
//! Windows x64, and Linux x64/arm64. Every archive is pinned by version AND SHA-256 (`P5-R2`).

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
    /// Official release archive filename (verified against `k2-fsa/sherpa-onnx` `v1.12.23` release).
    pub archive_name: &'static str,
    /// Mandatory SHA-256 hex digest from the `v1.12.23` GitHub release (`P5-R2`).
    pub sha256: &'static str,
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
        archive_name: "sherpa-onnx-v1.12.23-android.tar.bz2",
        sha256: "74ed3079808f6fda2fe035bf52e22f90c7ff5fc2e7c3dbf4eecd7c9e4df2c07b",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: None,
        approx_lib_bytes: 20_288_760,
    },
    TargetSpec {
        abi: TargetAbi::AndroidX86_64,
        target_triple: "x86_64-linux-android",
        archive_name: "sherpa-onnx-v1.12.23-android.tar.bz2",
        sha256: "74ed3079808f6fda2fe035bf52e22f90c7ff5fc2e7c3dbf4eecd7c9e4df2c07b",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: None,
        approx_lib_bytes: 17_000_000,
    },
    TargetSpec {
        abi: TargetAbi::WindowsX64,
        target_triple: "x86_64-pc-windows-msvc",
        archive_name: "sherpa-onnx-v1.12.23-win-x64-shared.tar.bz2",
        sha256: "cff9ce91e5dde019d0dd37f7a2fa5b07ded7c920d9c7a78985ca3fa0ede69676",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: None,
        approx_lib_bytes: 20_000_000,
    },
    TargetSpec {
        abi: TargetAbi::WindowsX64,
        target_triple: "x86_64-pc-windows-gnu",
        archive_name: "sherpa-onnx-v1.12.23-win-x64-shared.tar.bz2",
        sha256: "cff9ce91e5dde019d0dd37f7a2fa5b07ded7c920d9c7a78985ca3fa0ede69676",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: None,
        approx_lib_bytes: 20_000_000,
    },
    TargetSpec {
        abi: TargetAbi::LinuxX64,
        target_triple: "x86_64-unknown-linux-gnu",
        archive_name: "sherpa-onnx-v1.12.23-linux-x64-shared.tar.bz2",
        sha256: "db01ace06659c1adb6706c8bf26d2e51d2af20b87a560d1368458bfdbe3989a9",
        link_libs: &["sherpa-onnx-c-api", "onnxruntime"],
        cpp_runtime: Some("stdc++"),
        approx_lib_bytes: 19_000_000,
    },
    TargetSpec {
        abi: TargetAbi::LinuxArm64,
        target_triple: "aarch64-unknown-linux-gnu",
        archive_name: "sherpa-onnx-v1.12.23-linux-aarch64-shared-cpu.tar.bz2",
        sha256: "6cfdc6d905cc2a3d972b433c103c937120f6d555c233f9660b71b63941456311",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_spec_has_valid_pinned_sha256_matching_fetch_script() {
        let script = include_str!("../scripts/fetch_sherpa_onnx.py");
        let build_rs = include_str!("../build.rs");
        assert!(
            build_rs.contains(&format!("EXPECTED_VERSION: &str = \"{SHERPA_ONNX_VERSION}\"")),
            "build.rs EXPECTED_VERSION out of sync with manifest.rs ({SHERPA_ONNX_VERSION})"
        );
        for spec in TARGET_SPECS {
            assert_eq!(spec.sha256.len(), 64, "bad sha256 length for {}", spec.target_triple);
            assert!(
                spec.sha256.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
                "sha256 must be lowercase hex for {}",
                spec.target_triple
            );
            assert!(
                script.contains(spec.archive_name),
                "fetch_sherpa_onnx.py missing archive {} for {}",
                spec.archive_name,
                spec.target_triple
            );
            assert!(
                script.contains(spec.sha256),
                "fetch_sherpa_onnx.py missing sha256 {} for {}",
                spec.sha256,
                spec.target_triple
            );
            assert!(
                build_rs.contains(spec.sha256),
                "build.rs missing sha256 {} for {}",
                spec.sha256,
                spec.target_triple
            );
        }
    }
}
