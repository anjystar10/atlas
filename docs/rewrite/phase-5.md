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

- `atlas-engines` unit tests: verified locally (including `manifest::tests::every_target_spec_has_valid_pinned_sha256_matching_fetch_script`; `sherpa::ffi::tests::c_api_v1_12_23_layouts_match_header` runs when linked against the real `sherpa-onnx` library in CI `voice-engines.yml`).
- `tests/c_layout_check.c`: `_Static_assert(sizeof/offsetof)` verified locally with `gcc` against the real `sherpa-onnx` `v1.12.23` `c-api.h`, and run in CI (`voice-engines.yml`).
- `atlas-engines --features sherpa-onnx`: linked and run end-to-end on `ubuntu-latest` in `.github/workflows/voice-engines.yml` (`tests/live_sherpa.rs`: Silero VAD, Whisper-tiny STT on `atlas-voice.wav`, Piper VITS TTS → Whisper-tiny round-trip, deterministic KWS binding smoke check on bundled human clip `test_wavs/0.wav` (`"LIGHT UP"`) + negative `atlas-voice.wav`, plus a **non-blocking 5-clip `"Hey Atlas"` measurement** across Piper speeds `0.85..1.15`), plus Android `arm64-v8a` cross-link with exact APK size delta.
  - **Honesty note (`P5-R7`):** `"Hey Atlas"` is **not** shown to work with `sherpa-onnx` yet (it missed in 3 of 4 earlier CI runs on Piper `en_US-lessac-low`; see the table below). **Vosk remains the active default wake-word engine** (`RustVoice.useSherpaWakeWord = false`, `WakeBackendChoice::VoskLegacy`), and `tools/hotword_eval` on real human recordings stays the gate before switching.
- `atlas-voice` integration suites: `tests/dsp_and_endpointer.rs` (including Cyrillic 365-char UTF-16 `chunks`, Yoruba `memo_text`, `"Lisää muistutus"`, `"atlas's birthday"`, `"atlus atlus stop"`) and `tests/clients_and_canary.rs` (including `http://evil.com\@127.0.0.1/v1` cleartext refusal, cross-host 307 redirect refusal, and zero raw JSON in STT errors).
- `atlas-core` unit tests: **22 passed; 0 failed** (pulled `b4746fd`'s `http.rs` verbatim for HTTPS-only, loopback-bound requests, and same-origin redirects).
- `RustVoiceTest.kt`: updated with Cyrillic/French/Yoruba/emoji UTF-16 `chunks`, `"Lisää muistutus"`, `"atlas's birthday"`, `"atlus atlus stop"` parity cases, and `AudioFinish` `maxDiff <= 2` LSB bound.

## Review fixes (`P5-R1..P5-R6`, addressing `origin/rewrite-review:REVIEW.md` at `46238a4`)

- **`P5-R1` (high — `sherpa-onnx` v1.12.23 FFI struct layouts)**: Rebuilt `sherpa/ffi.rs` field-for-field against the real `v1.12.23` `c-api.h` (`SherpaOnnxKeywordResult`, `SherpaOnnxOfflineModelConfig` 360 B, `SherpaOnnxOfflineRecognizerConfig` 464 B, `SherpaOnnxOfflineRecognizerResult` 88 B, `SherpaOnnxOfflineTtsModelConfig` 296 B, `SherpaOnnxOfflineTtsConfig` 328 B, plus all missing sub-model structs with `Default` zero-init). Added matching `size_of`/`offset_of!` unit tests in `ffi.rs` and `_Static_assert` checks in `tests/c_layout_check.c` (both verified with `gcc` against the pinned `v1.12.23` header).
- **`P5-R2` (medium — mandatory SHA-256 pinning + real filenames)**: Fixed 3 archive filenames in `manifest.rs` and `fetch_sherpa_onnx.py` to match the real `v1.12.23` GitHub release (`android.tar.bz2`, `linux-aarch64-shared-cpu.tar.bz2`), pinned mandatory lowercase SHA-256 digests (removed optional `--sha256` flag), deleted mismatched archives on failure, wrote `.atlas-sherpa-verified` stamp, and enforced stamp + hash check inside `build.rs`. Added unit test ensuring `manifest.rs` and `fetch_sherpa_onnx.py` stay identical.
- **`P5-R3` (medium — CI links AND runs real engines)**: Added `sherpa-onnx` feature to `atlas-ffi`, added `tests/live_sherpa.rs` (Silero VAD, Whisper-tiny STT, Piper VITS TTS, KWS positive+negative), and added `.github/workflows/voice-engines.yml` (`sherpa-linux-x64` linking+running layout checks and all 4 live engines; `sherpa-android-arm64` cross-linking `libatlas_ffi.so` with and without `--features sherpa-onnx` and reporting exact native library sizes).
- **`P5-R4` (medium — UTF-16 lengths & `reqwest::Url` guard)**: Updated `speech.rs` (`chunks`, `split_long`, `memo_text`, `hint_of`) to measure and slice by UTF-16 code units matching Kotlin `String.length`. Replaced hand-split URL check in `clients.rs` with `reqwest::Url::parse` (blocking `http://evil.com\@127.0.0.1/v1`) and built every request through `b4746fd`'s `atlas_core::http::post(parsed.as_str())` (inheriting same-origin redirect blocking).
- **`P5-R5` (low — `AudioFinish` 2-LSB bound)**: Recorded as an intentional decision below (float order-of-operations rounding); test keeps `maxDiff <= 2` LSB bound.
- **`P5-R6` (low — non-consuming Unicode word boundaries & STT error formatting)**: Replaced consuming regex word boundaries in `drop_wake_leftover` and `fix_heard` with non-consuming Unicode `char::is_alphanumeric` boundary checks (`"Lisää muistutus"` unchanged, `"atlas's birthday"` → `"'s birthday"`, `"atlus atlus stop"` → `"Atlas Atlas stop"`). Added `explain_voice_http` so `transcribe_wav`, `synthesize_openai_pcm`, and `synthesize_gemini_pcm` never show raw JSON error bodies.
- **`P5-R7` (medium — `"Hey Atlas"` misses & test swap disclosure)**: Documented all 4 earlier CI runs on Piper `en_US-lessac-low`-synthesized `"Hey Atlas"` below, stated plainly that `5e24375` moved the blocking C-binding check to the bundled human sample `test_wavs/0.wav` (`"LIGHT UP"`) which proves the FFI wrapper rather than `"Hey Atlas"` recall, and restored a **non-blocking** 5-clip `"Hey Atlas"` measurement (Piper speeds `0.85, 0.92, 1.00, 1.08, 1.15`, `score=1.5, threshold=0.25, blanks=1`) in `tests/live_sherpa.rs`. Vosk remains the default.
- **`P5-R8` (low — pinning loose ends)**: Added SHA-256 verification for `sherpa-onnx-whisper-tiny.en.tar.bz2` (`2bd6cf96...`) and `sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01.tar.bz2` (`f170013b...`) in `.github/workflows/voice-engines.yml` so all 4 test model archives are hash-checked; extended `manifest::tests::every_target_spec_has_valid_pinned_sha256_matching_fetch_script` to also verify `build.rs` (`EXPECTED_VERSION` + every target's SHA-256); corrected `build.rs`'s `ATLAS_SHERPA_ONNX_NO_LINK=1` doc comment to clarify linking and tests require `ATLAS_SHERPA_ONNX_DIR`.

## Measurements

- Toolchain: Rust `1.97.0` (`1.97.0-x86_64-pc-windows-gnu`, matching `rust/rust-toolchain.toml`).
- `cargo fmt --all --check`: **clean**.
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings`: **0 errors, 0 warnings**.
- `ATLAS_SHERPA_ONNX_NO_LINK=1 cargo clippy -p atlas-engines --features sherpa-onnx --offline --locked -- -D warnings`: **0 errors, 0 warnings**.
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --offline --locked`: **clean (0 warnings)**.
- `cargo test -p atlas-core -p atlas-engines -p atlas-voice -p atlas-ffi --offline --locked`: **28 passed; 0 failed** (note: `atlas-rules::triggers::any_glob_is_just_a_match_or_not` ran in 5.44 s vs 5.0 s local Windows debug limit; untouched).
- Android `arm64-v8a` cross-link (`readelf -d` verified `DT_NEEDED: libsherpa-onnx-c-api.so`):
  - `libatlas_ffi.so` (default): `4,392,824` B
  - `libatlas_ffi.so` (`--features sherpa-onnx`): `4,394,952` B (**delta: `+2,128` B**)
  - Prebuilt `libonnxruntime.so` (`15,988,232` B) + `libsherpa-onnx-c-api.so` (`4,300,528` B) = `20,288,760` B (`libc++` statically linked; `cpp_runtime: None`)
- Live `sherpa-onnx` `v1.12.23` CI metrics (`linux-x64`, `Voice engines` `51049687280` on `811aabd`):
  - Silero VAD: `2 segments, 135680 samples`
  - Whisper-tiny STT: `"Good evening. I've cleared your inbox and moved the meeting to Thursday. Shall I start the trading bot, or would you prefer to look at the plan first?"` (exact match to `desktop/voice-server/atlas-voice.txt`)
  - Piper VITS TTS: `18688 samples @ 16000 Hz, rms=0.1399` → Whisper-tiny STT round-trip: `"Good morning, Atlas."`
  - Zipformer 3.3M KWS binding smoke check (`▁ L IGHT ▁UP`, `test_wavs/0.wav`, `score=1.0, threshold=0.25, blanks=1`): positive hit `KeywordHit { keyword: "LIGHT UP", tokens: [" ", "L", "IGHT", " UP"], timestamps: [3.04, 3.08, 3.12, 3.1999998] }`; negative hit on `atlas-voice.wav`: `None` (proves FFI binding only, not `"Hey Atlas"`).
  - Non-blocking 5-clip `"Hey Atlas"` CI measurement (`▁HE Y ▁AT LA S @hey_atlas`, Piper speeds `0.85..1.15`, `score=1.5, threshold=0.25, blanks=1`), run twice on the same code: **3 of 10, and it varies per run** (`P5-R9`). Run `51049687280`: 1 of 5 (`1.15` hit). Run `51051357938`: 2 of 5 (`1.00` hit this time too).
    What that is worth: it proves the engine *can* hear the phrase, nothing more. Piper adds random noise, so each run tests different audio; it is one synthetic American voice; Vosk wasn't run on the same clips; false alarms weren't counted; and the phrase's pieces were picked by longest match, not by the model's own tokenizer, which may lower the score by itself. Before any decision: real people's recordings, his included, through both engines, with false alarms per hour (`tools/hotword_eval`), and the model's tokenizer.
- Earlier `"Hey Atlas"` CI runs (`▁HE Y ▁AT LA S @hey_atlas`, Piper `en_US-lessac-low`, `P5-R7` — **3 misses / 4 runs**):
  | CI run | Commit | Piper settings / output | KWS settings | Result |
  |---|---|---|---|---|
  | `50938599969` | `e2c103a` | `noise_scale=0.667, noise_scale_w=0.8, speed=1.0` | `score=2.0, threshold=0.10, blanks=2` | **missed** (exit 101) |
  | `50939745123` | `7b64642` | `13,312` samples @ 16 kHz (`rms=0.1099`), `noise_scale=0.667, noise_scale_w=0.8, speed=1.0` | `score=1.5, threshold=0.25, blanks=1` | **hit** (`timestamps=[0.64, 0.76, 0.88, 1.12, 1.16]`) |
  | `50942626682` | `9831530` (same code as `7b64642`) | `14,336` samples @ 16 kHz (`rms=0.1101`) | `score=1.5, threshold=0.25, blanks=1` | **missed** (`None`) |
  | `50943492467` | `0131abe` | `13,824` samples @ 16 kHz (`rms=0.1096`), `noise_scale=0.1, noise_scale_w=0.1, speed=0.95` | `score=2.0, threshold=0.20, blanks=1` | **missed** (`None`) |
- Green CI runs on `811aabd`:
  - `Rust core` `51049687563` (success)
  - `Compile check` `51049687281` (success)
  - `Voice engines` `51049687280` (2/2 jobs green: `sherpa-linux-x64`, `sherpa-android-arm64`; all 4 model archives SHA-256 verified)

## Decisions (dated)

- **2026-12-22 (`P5-R5`)**: `AudioFinish` Rust DSP matches Kotlin `AudioFinish.applyKt` within `<= 2` LSBs per PCM16 sample on the test clip (caused by minor float/double rounding order differences; inaudible). The `maxDiff <= 2` assertion remains in `RustVoiceTest.kt` so parity cannot drift wider.
- **2026-12-22 (`P5-R1`, `P5-R2`)**: Pinned official `k2-fsa/sherpa-onnx` `v1.12.23` SHA-256 digests (`android`: `74ed3079...`, `win-x64-shared`: `cff9ce91...`, `linux-x64-shared`: `db01ace0...`, `linux-aarch64-shared-cpu`: `6cfdc6d9...`). Zero-initialize unused C config sub-structs with `Default::default()` (`ptr::null()`), matching `sherpa-onnx`'s own C examples.
- **2026-12-22 (`P5-R4`)**: Pulled `b4746fd`'s `rust/crates/atlas-core/src/http.rs` verbatim into `rewrite-p5` (HTTPS-only, loopback-bound requests, same-origin redirects only).
- **2026-12-21**: Keep `sherpa-onnx` and `llama-cpp` behind opt-in cargo features in `atlas-engines` (`default = []`) so workspace builds, tests, and desktop dev need no C++ toolchain (`ARCHITECTURE.md` §5).
- **2026-12-21**: Keep `WakeBackendChoice::VoskLegacy` / `RustVoice.useSherpaWakeWord = false` and leave Vosk in `app/build.gradle.kts` and `Hotword.kt` until `tools/hotword_eval` demonstrates `sherpa-onnx` wins on recall and false accepts.
- **2026-12-21**: Use `std::ffi::c_char` everywhere in `sherpa/ffi.rs` so signedness stays correct across x86_64 (`i8`) and Android arm64 (`u8`).
- **2026-12-21**: Name `VoiceError::InvalidInput`'s field `why` (never `message`) to avoid clashing with Kotlin `Throwable.message`.
- **2026-12-21**: Synced `rust/crates/atlas-core` verbatim from `70d4301` (reviewed and kept by R2) without editing `atlas-core`.
- **2026-12-21**: Fixed two bugs caught by `dsp_and_endpointer.rs` on first run: `fix_heard` preserved trailing delimiter after `"hey at last …"` and `WakeCoordinator` now resets the underlying spotter during cooldown suppression so post-cooldown detections work cleanly.

- **2026-12-21**: Added `validate_voice_url` in `atlas-voice/src/clients.rs` (preempting `P3-R1` / `P3-R2`) to refuse non-HTTPS endpoints except exact `127.0.0.1` loopback and return `offline: false` on malformed addresses or `Kind::Bug` transport failures.

## Requests to p2

- None open (`P2-R1..R5` from `70d4301` and `P2-R11`/`P3-R1` HTTP redirect & loopback binding from `b4746fd` are both pulled verbatim into `rewrite-p5`).

## New concepts (for CONCEPTS.md)

- **Feature-gated C++ engine boundaries**: isolating all `unsafe` FFI inside one crate (`atlas-engines`) behind opt-in features with pure-Rust mocks so the rest of the workspace compiles and tests without C++.
- **Adaptive endpointer + VAD fusion**: combining learned speaker pause statistics with optional neural VAD framing to avoid cutting off slow or soft speakers.
- **Bounded post-wake tail buffer**: capturing a fixed-length slice of audio immediately after wake detection so the start of the user's request is never lost.

## Changelog notes

- Draft: Added `atlas-engines` (feature-gated `sherpa-onnx` wake word, Silero VAD, offline STT, and offline TTS bindings with cross-platform build plumbing for Android arm64, Windows x64, and Linux) and `atlas-voice` (AudioFinish DSP, adaptive endpointer, wake coordinator, pure speech/hotword/laptop-voice rules, and cloud STT/TTS clients). Wired Kotlin voice helpers through `RustVoice.kt` with automatic fallbacks while keeping Vosk active until `hotword_eval` wins.
- Abilities (draft): Audio finish DSP, end-of-speech detection, speech chunking/tidying, WAV parsing, ElevenLabs error scrubbing, and hotword JSON checks now share one Rust implementation across Android, Windows, and Linux.

## Status

**DONE (ready for re-review)** — fixed `P5-R7` and `P5-R8` on top of `P5-R1..P5-R6`. All 3 CI workflows green on `811aabd` (`Rust core` `51049687563`, `Compile check` `51049687281`, `Voice engines` `51049687280`). Non-blocking `"Hey Atlas"` measurement: **3 of 10 over two runs of the same code, one synthetic voice** (`P5-R9`): not a result to decide on. Vosk remains the active default.

### Not done / remaining

1. **Wake-word phrase `"Hey Atlas"` is NOT shown to work with `sherpa-onnx` yet** (missed in 3/4 earlier CI runs on Piper-synthesized clips). Vosk remains the active default (`useSherpaWakeWord = false`, `WakeBackendChoice::VoskLegacy`).
2. `tools/hotword_eval` on real human recordings remains the gate before switching from Vosk to `sherpa-onnx`; remove Vosk only in Phase 8.
3. Re-review pass on `origin/rewrite-p5` after this `DONE`.
