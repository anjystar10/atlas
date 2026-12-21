# Phase 5: Voice engines (`atlas-engines` & `atlas-voice`)

Owner: Google Antigravity (`rewrite-p5`).

## What was built

- **`atlas-engines` crate (`rust/crates/atlas-engines`)** — the only C++ binding crate (`#![allow(unsafe_code)]`, zero external crate dependencies):
  - `Cargo.toml`: opt-in `sherpa-onnx` and `llama-cpp` features (`default = []` so the rest of the workspace compiles and tests with no C++ toolchain).
  - `build.rs`: cross-platform prebuilt linker plumbing for Android (`aarch64-linux-android`, `x86_64-linux-android`), Windows (`x86_64-pc-windows-msvc`, `x86_64-pc-windows-gnu`), and Linux (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`); supports `ATLAS_SHERPA_ONNX_NO_LINK=1` for CI compile/lint checks without the ~15 MB native binaries.
  - `manifest.rs`: pinned `sherpa-onnx` `v1.12.23` release specs (`TARGET_SPECS`) and recommended local model bundle descriptors (KWS zipformer 3.3M, Silero VAD v5, Whisper tiny ONNX, ZipVoice TTS).
  - `traits.rs`: safe engine-agnostic traits (`KeywordSpotterEngine`, `VadEngine`, `OfflineSttEngine`, `OfflineTtsEngine`), `EngineCapabilities`, and shared C-string/path/sample-rate validation.
  - `sherpa/ffi.rs` + `sherpa/mod.rs`: exact `#[repr(C)]` `sherpa-onnx` C-API declarations (using `std::ffi::c_char` everywhere for arm64/x86_64 signedness safety) and safe RAII wrappers (`SherpaKeywordSpotter`, `SherpaVad`, `SherpaOfflineStt`, `SherpaOfflineTts`) with explicit `// SAFETY:` comments on every `unsafe` block and stream-before-engine `Drop` order.
  - `mock.rs`: deterministic pure-Rust mock engines for unit/integration tests and Miri verification.
  - `scripts/fetch_sherpa_onnx.py`: download, SHA-256 verify, and extract pinned prebuilt `sherpa-onnx` bundles per target triple.
- **`atlas-voice` crate (`rust/crates/atlas-voice`)** — zero `unsafe` code:
  - `dsp.rs`: exact port of `AudioFinish.kt` (`FinishAmount`, `Biquad` HP/peak/high-shelf, exciter, chorus, soft-knee compressor, Schroeder room, 2 ms look-ahead limiter at `-1 dBFS`), RMS helpers, PCM16/f32 conversion, linear resampler, and RIFF/WAVE encode/parse (`wav_data`, `wav_pcm16_mono`).
  - `endpointer.rs`: exact port of `Speech.Endpointer`, `Speech.Pace`, `Speech.minVoiceFor`, plus `VadEndpointer` fusing adaptive energy end-of-speech with a `VadEngine`.
  - `wake.rs`: `WakeCoordinator` with cooldown debounce (resets engine on both `Detected` and `SuppressedCooldown`), automatic resampling to 16 kHz, bounded post-wake tail buffer, and `WakeBackendChoice::VoskLegacy` default until `hotword_eval` proves `sherpa-onnx` wins.
  - `speech.rs`: pure ports of `Speech.kt`, `Hotword.kt` JSON checks, and `LaptopVoice.kt` rules (no `\w`/`\s`/`\d`/`\b`/`\p{...}` regex escapes; explicit ASCII classes and Unicode char predicates).
  - `clients.rs`: cloud STT (Groq/OpenAI RFC 7578 multipart) and TTS (ElevenLabs voice design + PCM stream, OpenAI PCM, Gemini base64 PCM) over `atlas_core::http` and `atlas_core::Secret<String>`, with idle timeouts and bounded scrubbed error reads.
- **UniFFI boundary (`rust/crates/atlas-ffi/src/p5.rs`)**:
  - Exports typed voice records/functions (`VoiceError::InvalidInput { why }`, `VoiceTranscript`, `VoiceEndpointerResult`, `VoicePace`, `VoiceWavResult`, `VoiceEngineInfo`, `voice_*`), keeping `atlas-ffi` thin.
- **Kotlin glue (`app/src/main/java/com/anjy/atlas/`)**:
  - `RustVoice.kt`: non-inline `run()`, `forceKotlin` emergency switch, `useSherpaWakeWord = false` (Vosk stays active in APK), counted `fallbacks`.
  - Wired `AudioFinish.kt`, `Speech.kt`, `ElevenLabs.kt`, and `Hotword.kt` (keeping all original `*Kt` fallbacks and keeping Vosk intact).
  - `app/src/test/java/com/anjy/atlas/RustVoiceTest.kt`: Kotlin parity tests with `0` unexpected fallbacks (standard Android/JUnit APIs only).

## Proof

- `atlas-engines` unit tests: **4 passed; 0 failed** (0.00 s).
- `atlas-engines --features sherpa-onnx` (`ATLAS_SHERPA_ONNX_NO_LINK=1`): **clippy `-D warnings` clean** verifying all `#[repr(C)]` FFI struct layouts, `std::ffi::c_char` portability, `&raw const` pointers, and `// SAFETY:` invariants.
- `atlas-voice` integration suites:
  - `tests/dsp_and_endpointer.rs`: **4 passed; 0 failed** (0.47 s) — full `AudioFinishTest` Goertzel/SNR/loudness/correlation/PCM16 invariants, `SpeechTest`, `VoiceFixTest`, `LaptopVoiceTest`, `VoiceMemoTest`, `VadEndpointer`, `iso_name` for any valid ISO 639-1 tag, and `WakeCoordinator` cooldown + bounded tail + 48k→16k resampling.
  - `tests/clients_and_canary.rs`: **3 passed; 0 failed** — loopback TCP stand-in tests for Groq STT multipart, ElevenLabs two-step design + PCM, OpenAI PCM, Gemini base64 PCM, secret canary proving planted keys never appear in `Debug` or scrubbed error messages, and URL/cleartext guard (`http://localhost` refused before sending, malformed URLs return `offline = false`).
- `CI on 9eabd9f`: `Rust core` (**`50911726266`**, success) and `Compile check` (**`50911726129`**, success — ran `RustVoiceTest` with host `libatlas_ffi` and `0` unexpected fallbacks).
- `atlas-core` unit tests: **18 passed; 0 failed** (2.05 s; synced verbatim from `70d4301`).
- `atlas-ffi` (`--features bindgen`): built cleanly and generated Kotlin bindings audited via `uniffi-bindgen` (`VoiceException.InvalidInput.why`, `VoiceTranscript`, `VoiceEndpointerResult`, `VoicePace`, `VoiceWavResult`, `VoiceEngineInfo`, and all 22 `voice*` exports match `RustVoice.kt` exactly).
- `RustVoiceTest.kt`: executes in CI `Compile check` against host `libatlas_ffi` (including sample-by-sample `AudioFinish` PCM16 parity within `<= 2` LSBs and `0` unexpected fallbacks).

## Measurements

- Toolchain: Rust `1.97.0` (`1.97.0-x86_64-pc-windows-gnu`, matching `rust/rust-toolchain.toml`).
- `cargo fmt --all --check`: **clean**.
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings`: **0 errors, 0 warnings**.
- `ATLAS_SHERPA_ONNX_NO_LINK=1 cargo clippy -p atlas-engines --features sherpa-onnx --offline --locked -- -D warnings`: **0 errors, 0 warnings**.
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --offline --locked`: **clean (0 warnings)**.
- `cargo test -p atlas-core -p atlas-engines -p atlas-voice -p atlas-ffi --offline --locked`: **28 passed; 0 failed** (note: `atlas-rules::triggers::any_glob_is_just_a_match_or_not` ran in 5.44 s vs 5.0 s local Windows debug limit; untouched).
- Android `libatlas_ffi.so` size delta: reported by CI `Rust core` Android cross-compile job on this push.

## Decisions (dated)

- **2026-12-21**: Keep `sherpa-onnx` and `llama-cpp` behind opt-in cargo features in `atlas-engines` (`default = []`) so workspace builds, tests, and desktop dev need no C++ toolchain (`ARCHITECTURE.md` §5).
- **2026-12-21**: Keep `WakeBackendChoice::VoskLegacy` / `RustVoice.useSherpaWakeWord = false` and leave Vosk in `app/build.gradle.kts` and `Hotword.kt` until `tools/hotword_eval` demonstrates `sherpa-onnx` wins on recall and false accepts.
- **2026-12-21**: Use `std::ffi::c_char` everywhere in `sherpa/ffi.rs` so signedness stays correct across x86_64 (`i8`) and Android arm64 (`u8`).
- **2026-12-21**: Name `VoiceError::InvalidInput`'s field `why` (never `message`) to avoid clashing with Kotlin `Throwable.message`.
- **2026-12-21**: Synced `rust/crates/atlas-core` verbatim from `70d4301` (reviewed and kept by R2) without editing `atlas-core`.
- **2026-12-21**: Fixed two bugs caught by `dsp_and_endpointer.rs` on first run: `fix_heard` preserved trailing delimiter after `"hey at last …"` and `WakeCoordinator` now resets the underlying spotter during cooldown suppression so post-cooldown detections work cleanly.

- **2026-12-21**: Added `validate_voice_url` in `atlas-voice/src/clients.rs` (preempting `P3-R1` / `P3-R2`) to refuse non-HTTPS endpoints except exact `127.0.0.1` loopback and return `offline: false` on malformed addresses or `Kind::Bug` transport failures.

## Requests to p2

- Same request as `P3-R1`: configure a redirect policy on `atlas_core::http::client()` that refuses redirects of non-GET requests and any change of scheme or host (`Policy::none()` is simplest; no model/voice API redirects a POST). Until that lands, redirect stripping on the shared client stays open.

## New concepts (for CONCEPTS.md)

- **Feature-gated C++ engine boundaries**: isolating all `unsafe` FFI inside one crate (`atlas-engines`) behind opt-in features with pure-Rust mocks so the rest of the workspace compiles and tests without C++.
- **Adaptive endpointer + VAD fusion**: combining learned speaker pause statistics with optional neural VAD framing to avoid cutting off slow or soft speakers.
- **Bounded post-wake tail buffer**: capturing a fixed-length slice of audio immediately after wake detection so the start of the user's request is never lost.

## Changelog notes

- Draft: Added `atlas-engines` (feature-gated `sherpa-onnx` wake word, Silero VAD, offline STT, and offline TTS bindings with cross-platform build plumbing for Android arm64, Windows x64, and Linux) and `atlas-voice` (AudioFinish DSP, adaptive endpointer, wake coordinator, pure speech/hotword/laptop-voice rules, and cloud STT/TTS clients). Wired Kotlin voice helpers through `RustVoice.kt` with automatic fallbacks while keeping Vosk active until `hotword_eval` wins.
- Abilities (draft): Audio finish DSP, end-of-speech detection, speech chunking/tidying, WAV parsing, ElevenLabs error scrubbing, and hotword JSON checks now share one Rust implementation across Android, Windows, and Linux.

## Status

**DONE (ready for review)** — `Rust core` (`50911726266`) and `Compile check` (`50911726129`) passed on `9eabd9f`, and this commit adds the preemptive HTTPS-only / invalid-URL guard (`validate_voice_url`).

### Remaining / follow-ups (outside R6)

1. Reviewer pass on `origin/rewrite-p5` (`atlas-engines`, `atlas-voice`, `atlas-ffi/src/p5.rs`, `RustVoice.kt`, `RustVoiceTest.kt`).
2. `atlas_core::http::client()` redirect policy (see **Requests to p2** above).
3. Future (after `hotword_eval` runs with user recordings): switch `useSherpaWakeWord` on only if `sherpa-onnx` wins on recall and false accepts; remove Vosk only in Phase 8.
