# Phase 3: Brain (`atlas-brain`)

Owner: Google Antigravity (`rewrite-p3`).

## What was built

- **`atlas-brain` crate (`rust/crates/atlas-brain`)**:
  - `catalog.rs`: All 15 built-in providers matching `Providers.kt` / `desktop/renderer/brain.js` order, IDs, URLs, and default models, plus `guess_provider`, `key_target`, and custom service helpers.
  - `pool.rs`: `KeyEntry` (keys stored as `atlas_core::Secret<String>`), `Pool` trait, `apply_rest` / `apply_worked` backoff rules, `key_problem`, `cause`, `retry_hint`, `daily_reset_ms` (midnight Pacific), `wait_for`, and async `route()` matching `KeyRouter.kt`.
  - `sse.rs`: Incremental, bounded Server-Sent Events parser (`SseParser`, `SseEvent`, `SseError`) handling split chunks, `\r\n` / `\r` / `\n`, comments, multi-line `data:`, `event:`, `id:` (NUL rejected), `retry:`, invalid UTF-8 replacement, and line/event size caps.
  - `tools.rs`: Provider-neutral `ToolRegistry` / `ToolDef` with `ToolAccess::{Read, Write}` marking (`classify_access`, fail-closed to `Write`), `from_gemini_declarations`, `default_phone_tools` (22 core phone tools), and conversions to Gemini, OpenAI, and Anthropic schemas.
  - `gemini.rs`: Request building (`gemini-3*` thinking config, `BLOCK_NONE` safety settings), `trim_screens`, `parse_response` (thought-signature preservation, `SAFETY`, `MAX_TOKENS`, `MALFORMED_FUNCTION_CALL`, empty replies), `explain` / `explain_in_zone` (scrubbed, daily quota reset formatted in user's zone), and loopback-only `endpoint()` guard.
  - `openai.rs`: Request building (`gpt-6*` `reasoning_effort: "none"`), `body_error` for HTTP-200 errors (OpenRouter), `parse_response` (malformed tool args tolerated), `trim_tool_screens`, and `tool_results`.
  - `anthropic.rs`: `normalize_leading_user`, `build_request` (`max_tokens: 4096`), `parse_response` (`text`/`tool_use` blocks), and `tool_results`.
  - `http.rs`: Pooled HTTP transport delegating directly to `70d4301`'s `atlas_core::http::{send_idle, next_chunk_idle, read_text_idle, read_error_body_scrubbed}` (`P2-R1` per-read idle timeout on headers and each chunk, default 120 s; `P2-R2` bounded 64 KiB scrubbed error body read for Gemini 400 key detection), plus `CancelGuard` alongside `atlas_core::rt::run`'s abort-on-drop (`P2-R4`).
  - `session.rs`: Unified multi-turn `Session` (Gemini/OpenAI/Anthropic, video rejection on non-Gemini), stateless `call_turn` (`TurnRequest`), `WireRequest` helper, and incremental SSE stream accumulators (`StreamChunk`, `StreamAccumulator`, `Session::call_stream`) with early cancellation.
  - `types.rs`: Shared `Turn`, `ToolCall`, `Media`, and `FallbackTracker` (per-provider switch back to Kotlin with counted fallbacks).
- **UniFFI boundary (`rust/crates/atlas-ffi/src/p3.rs`)**:
  - Exports typed functions and records (`BrainWait`, `BrainToolCall`, `BrainTurn`, `BrainCallFailure`, `BrainCallRequest`, `BrainError::{CallFailed, InvalidInput}`) for catalog, KeyRouter rules, dialect helpers, tool access classification, and `brain_call_turn`.
  - Verified generated Kotlin bindings via `uniffi-bindgen` (renamed `CallFailed.message` -> `msg` to avoid clashing with `Throwable.message`).
- **Kotlin glue (`app/src/main/java/com/anjy/atlas/`)**:
  - `RustBrain.kt`: Per-provider switch back to Kotlin (`setUseKotlin`), error fallback counters (`fallbacks`, `fallbacksByProvider`), and separate opt-out switch counter (`switchedByProvider`). Rethrows `BrainException.CallFailed` directly as `Gemini.Failure` without double-sending via Kotlin HTTP.
  - `KeyRouter.kt`, `Gemini.kt`, `Providers.kt`: Wired through `RustBrain`, keeping every original Kotlin implementation intact as `*Kt` fallbacks.
  - `app/src/test/java/com/anjy/atlas/RustBrainTest.kt`: Kotlin parity tests, per-provider switch verification, zero-fallback checks, and live loopback HTTP tests for `Gemini.call`.

## Proof

- `tools/make-brain-stub-fixtures.py --check`: **current** (`tools/brain-stub-fixtures.json`, 50,506 bytes generated directly from `tools/deep/stub.py`).
- `atlas-brain` unit tests: **31 passed; 0 failed** (including full `KeyRouterTest.kt` parity cases, SSE split-invariance & WHATWG reference-model `proptest` fuzzing, standalone `cargo-fuzz` target in `rust/crates/atlas-brain/fuzz/fuzz_targets/sse.rs`, tool classification, dialect adapters, HTTP stand-in tests, and `Session` streaming accumulators).
- `tests/recorded_responses.rs`: **4 passed; 0 failed** — all 13 `tools/brain-stub-fixtures.json` modes across all 3 dialects, `tools/mock_gemini.py` multi-turn `thoughtSignature` round trip, SSE streaming with H6 (`thoughtSignature` preserved), streamed daily-limit 429, H7 (early stream EOF returns `offline: true`), mid-stream cancellation, `CancelGuard`, and H4/H5/H11/H12/H13 regressions.
- `tests/fault_injection.rs`: **8 passed; 0 failed** — H1 (cleartext HTTP refused except `127.0.0.1`), H2 (307/308/302 cross-host redirects refused), H3 (malformed custom URLs `offline: false`), H10 (>64 KiB error body keeps prefix), dead keys (`400`/`401`/`402`/`403`) fail over over real HTTP without surfacing an error, transient faults & daily quota 429 fail over properly, stalled body timeout triggers retry, and `FallbackTracker` switches per provider and counts.
- `tests/secret_canary.rs`: **2 passed; 0 failed** — raw non-scrubbing tracing collector driving `post_json`, `post_sse`, and cleartext refusal paths; planted canary keys never leak in `Debug`, `CallFailure`, `KeyEntry.problem`, HTTP errors, or raw log events; includes all 6 review-R12 scrub vectors from `SecretsTest.kt`.
- `tests/sse_corpus.rs`: **1 passed; 0 failed** — committed SSE edge-case corpus verified split-invariant across chunk sizes `1..=8`.
- `atlas-core` unit tests: **22 passed; 0 failed** (with `b4746fd`'s `http.rs` pulled verbatim for HTTPS-only, loopback-bound requests, and same-origin redirects).
- `atlas-ffi` unit tests: **1 passed; 0 failed** (`p3::tests::brain_call_request_debug_redacts_api_key`).
- `RustBrainTest.kt`: **passed in CI** (`Compile check` run `50932255354` on `42b7024`) — full JSON equality, differential `Turn`/`Failure` parity across all 3 dialects × 13 modes, H4/H5/H11/H12/H13, `P3-R4` zero-`rustEntries` check, and `P3-R6` Kotlin `KeyRouter.run` failover parity test, all passing with `0` unexpected fallbacks.
- `Rust core` CI: **passed** (run `50932255446` on `42b7024`) — all 5 jobs green (`fmt + clippy`, `tests (ubuntu-latest)`, `tests (windows-latest)`, `fixtures + differential`, `Android cross-compile (arm64-v8a, x86_64)`).

## Measurements

- Toolchain: Rust `1.97.0-x86_64-pc-windows-gnu` (matching `rust/rust-toolchain.toml`).
- `cargo fmt --all --check`: **clean**.
- `cargo clippy -p atlas-core -p atlas-brain -p atlas-ffi --all-targets --offline --locked -- -D warnings`: **0 errors, 0 warnings**.
- `RUSTDOCFLAGS="-D warnings" cargo doc -p atlas-core -p atlas-brain -p atlas-ffi --no-deps --offline --locked`: **clean (0 warnings)**.
- **`P3-R10` single-hop Gemini attachment timing** (Rust-side release build, x86-64 desktop; 19,600,105-byte base64 payload representing a 14 MB inline attachment, excluding JVM `org.json` + JNA copies; Android emulator `dumpsys meminfo` measurement pending device access):
  - Before (3 hops: `trim_screens` 57.3 ms + `build_request` 57.3 ms + `call_turn` parse/trim/build 69.3 ms): **183.9 ms**
  - After (1 hop: single `call_turn` parse/trim/build): **69.3 ms** (**2.65× faster**, −114.6 ms Rust-side per turn)

## Review fixes (`P3-R1..P3-R16`, addressing `origin/rewrite-review:REVIEW.md` at `46238a4`)

- **`P3-R1` (high — HTTPS-only & redirects)**: Pulled `b4746fd`'s `rust/crates/atlas-core/src/http.rs` verbatim (HTTPS anywhere; plain HTTP only to exact host `127.0.0.1`; private loopback client; bound `RequestBuilder`; same-origin redirects only). `atlas_brain::http::validate_url` validates with `reqwest::Url` before any send and refuses non-`https` except exact `127.0.0.1` with `"Couldn't reach {service}: Cleartext HTTP traffic to {host} not permitted"` (`offline: true`); `post_json` and `post_sse` build via `atlas_core::http::post(url)`. Regressions: `cleartext_http_except_127_0_0_1_is_refused_h1`, `cross_host_redirects_never_carry_api_key_h2`.
- **`P3-R2` (medium — malformed custom URLs)**: `validate_url` rejects unparsable URLs, non-`http`/`https` schemes, and missing hosts with `"The address for {service} isn't valid: {url}"` (`offline: false`). `map_transport_failure` maps `Kind::Bug` to `offline: false`. Regression: `malformed_custom_urls_are_not_offline_h3`.
- **`P3-R3` (medium — OpenAI object tool arguments)**: `openai::parse_response` preserves `Value::Object` `arguments` as-is and parses string `arguments` (empty → `{}`). Regression in `recorded_responses.rs` and `RustBrainTest.kt`.
- **`P3-R4` (medium — persisted per-provider Kotlin switch & visibility)**: `RustBrain` persists `brain_kotlin_<id>` and `brain_kotlin_all` in `Store`, counts `rustEntries`, exposes `RustBrain.status()`, propagates `providerId` through `KeyRouter` and `Providers` helpers (`useKotlin = true` in `Providers.post` / `Gemini.callKt`), exposes `brain_kotlin` in `Self.kt`, and reports `RustCore.status()` + `RustBrain.status()` in `SelfAware.status()`. Regression: `perProviderSwitchCausesZeroRustEntriesAcrossWholePath` verifies 0 `rustEntries`.
- **`P3-R5` (medium — differential parity suite)**: Added `tools/make-brain-stub-fixtures.py` generating `tools/brain-stub-fixtures.json` directly from `tools/deep/stub.py` (`--check` supported). Both `recorded_responses.rs` and `RustBrainTest.kt` load that fixture and compare full JSON equality (`Gemini.request`, `openAiTools`, `anthropicTools`), full `Turn` equality (content, text, calls, finish), and full `Failure` equality (message, code, offline, retryAfterMs) across all 3 dialects × 13 modes.
- **`P3-R6` (medium — phone `KeyRouter.run` fault injection)**: Added `keyRouterRunFailoverMatchesKotlinForDeadAndDailyKeys_p3r6` in `RustBrainTest.kt` exercising `KeyRouter.run` + 2-key fake pool over loopback `ServerSocket` through `Providers.GeminiSession.call` for `400 API_KEY_INVALID`, `401`, `402`, `403`, and daily `429`, comparing Rust vs Kotlin side-by-side.
- **`P3-R7` (medium — Gemini streaming `thoughtSignature` & daily-limit 429)**: `StreamAccumulator` preserves every received Gemini part verbatim (`StreamChunk::GeminiRawPart`, including `thought` & `thoughtSignature`); `post_json` and `post_sse` share `handle_http_error(..., is_gemini, idle, now_ms, zone)`. Regressions in `recorded_responses.rs` (H6 + streamed daily 429).
- **`P3-R8` (medium — early stream EOF & unterminated SSE events)**: `StreamAccumulator::finish_with_cancel` requires the dialect end marker (OpenAI `[DONE]` or `finish_reason`, Anthropic `message_stop`, Gemini `finishReason`) unless cancelled via `on_text_delta`, else returns `"{service} stopped before finishing."` (`offline: true`). `SseParser::finish()` discards unterminated events per WHATWG EventSource spec. Regression: H7 in `recorded_responses.rs` and `sse_corpus.rs`.
- **`P3-R9` (medium — `BrainCallRequest` Debug redaction)**: Replaced `#[derive(Debug)]` on `BrainCallRequest` with a manual `Debug` printing `api_key: "[redacted]"`, plus unit test `brain_call_request_debug_redacts_api_key` in `atlas-ffi/src/p3.rs`.
- **`P3-R10` (medium — single-hop Gemini call)**: `GeminiSession.call` hands untrimmed `contents` directly to `RustBrain.callTurn` when Rust is active (1 JSON/JNA hop instead of 3). `trimScreensKt`/`requestKt` run only on the Kotlin fallback path.
- **`P3-R11` (low — UTF-16 trim boundary)**: `trim_screen_text` checks `s.encode_utf16().count() > 300` (matching Kotlin's `String.length`). Cyrillic boundary tested in Rust & Kotlin (H5).
- **`P3-R12` (low — tool access marks & duplicates)**: `atlas-brain` now depends on `atlas-rules`; `classify_access` delegates to `atlas_rules::bots::capability_of` (plus the 4 read-only `SelfAware` tools: `about_atlas`, `self_status`, `whats_around`, `check_updates`). Core bot tools (`"core"`) now return `ToolAccess::Write` (`"core"` means always allowed for bots, not read-only; matching `Bots.kt:829`), and unknown/MCP tools fail closed to `ToolAccess::Write`. `from_gemini_declarations` preserves duplicate names and order (H12) and converts `"parameters": null` to `{"type":"object","properties":{}}`. Unit tests in `tools.rs` and `RustBrainTest.kt` cover all 13 `CORE` bot tools, MCP tools, unknown tools, and read tools. Note for M2: `read_page` and `web_search` are `"read"` but can carry data out in a URL.
- **`P3-R13` (low — smaller wording/parsing parity)**: Transport `Kind::Offline` maps to `"No internet connection."` on connect (`body_phase == false`); OpenAI `message.content` array of parts extracts text (H11); `explain_common` checks `msg.trim().is_empty()`; `gemini::explain_in_zone` reads `error.message` only; `pool::retry_hint` and `daily_reset_ms` use `[ \t\r\n]` (H13); `openai::body_error` accepts string/float codes; `gemini::parse_response` skips non-object `functionCall`; `read_error_body_prefix_scrubbed` preserves the first 64 KiB prefix on oversized error bodies (H10).
- **`P3-R14` (low — SSE BOM, split-invariance, raw log canary)**: `SseParser` strips BOM only at stream start (`started: bool`), adds split-invariance `proptest`, adds committed `tests/sse_corpus.rs`, and `tests/secret_canary.rs` now uses a raw non-scrubbing tracing collector driving `post_json`, `post_sse`, and cleartext refusal paths.
- **`P3-R15` (low — no double-send on post-send errors & panic counting)**: Split `BrainError` into `CallFailed`, `NotSent`, and `Panicked`. `RustBrain.callTurn` falls back to Kotlin HTTP ONLY on pre-send `NotSent` / encode errors; `Panicked`, unknown FFI errors, and post-send `toTurn` decode errors call `recordFallback` and throw `Gemini.Failure` without re-sending.
- **`P3-R16` (low — empty-answer session history)**: Documented below under Decisions.
- **`P3-R17` (low — refused connection vs DNS failure)**: `atlas_brain::http` now inspects `Kind::Offline` failures before `body_phase`: IP literals immediately return `"Couldn't reach {service}."` (`offline: true`), domain hosts check `to_socket_addrs` (2 s timeout in `spawn_blocking`) so only DNS failures return `"No internet connection."` (`offline: true`) and refused connections / TLS errors return `"Couldn't reach {service}."` (`offline: true`). `atlas-core` is untouched. Regressions added in `http.rs`, `fault_injection.rs`, and `RustBrainTest.kt` (closed loopback port across Gemini/OpenAI/Anthropic + `nonexistent.invalid` DNS test).
- **`P3-R18` (low — missing tests, validation, and CI checks)**:
  - `P3-R15`: Added `RustBrain.callTurnWith` and `RustBrainTest.notSentPanickedAndPostSendFailuresNeverDoubleSend_p3r15_p3r18` proving single-send behavior on HTTP 200 malformed and HTTP 500, real UniFFI `NotSent` fallback (`unknown_dialect`), post-send `toTurn` decode failure (1 send, 0 Kotlin calls, 1 counted fallback), and `Panicked` handling (0 Kotlin calls, 1 counted fallback). Added `runtime_panic_maps_to_brain_error_panicked` in `atlas-ffi/src/p3.rs`.
  - `P3-R4`: `Self.kt` (`brain_kotlin`) now loads `Providers.load(ctx)` and refuses unknown service IDs (e.g. `"gemni"`) via `changeBrainKotlin` (`"Error: Unknown AI service ..."`). `RustBrain.syncFromPrefs` scans all `brain_kotlin_*` keys in `SharedPreferences` so custom user services (`c_...`) survive restart even before `Providers.load(ctx)`, and `clearOverrides(prefs)` clears custom keys too. Added `storeFlagPersistenceCustomProviderAndUnknownIdValidation_p3r4_p3r18` with an in-memory `FakeSharedPreferences`.
  - `P3-R5`: Added `python3 tools/make-brain-stub-fixtures.py --check` to `.github/workflows/rust.yml` (`lint` job).
  - `P3-R14`: Added `cargo build --manifest-path crates/atlas-brain/fuzz/Cargo.toml --locked` + `./crates/atlas-brain/fuzz/target/debug/sse -runs=0` to `.github/workflows/rust.yml` (`lint` job, Ubuntu) with committed `rust/crates/atlas-brain/fuzz/Cargo.lock`.

## Decisions (dated)

- **2026-12-22 (`P3-R3`)**: OpenAI tool `arguments` keep `Value::Object` as-is and parse `Value::String` with strict JSON (`serde_json`); lenient `org.json` syntax (single quotes, unquoted keys) is intentionally NOT accepted to avoid silently misparsing malformed model output.
- **2026-12-22 (`P3-R5`)**: `KeyRouter.scrubKeys` on the Rust path uses `atlas_core::scrub::scrub`, which intentionally masks a broader set of secrets (`Bearer …`, `x-api-key: …`, `?key=…`, JWTs) than Kotlin's original `KEY_SHAPED` regex.
- **2026-12-22 (`P3-R6`)**: `atlas_brain::pool::route()` is kept as the shared router for the desktop app (wave 2); on Android, `KeyRouter.run` remains the orchestrator calling Rust's HTTP turn and rule helpers.
- **2026-12-22 (`P3-R13`)**: OpenAI `finish_reason: null` maps to `""` in Rust instead of `org.json`'s `"null"` string quirk.
- **2026-12-22 (`P3-R16`)**: `OpenAiSession` and `AnthropicSession` intentionally do NOT append an assistant turn to `messages` when a call fails with "sent back an empty answer" (matching Rust's `Session::call` and avoiding corrupting conversation history).
- **2026-12-21**: Adopted `70d4301`'s `rust/crates/atlas-core` on `rewrite-p3` (reviewed and kept by R2 on `swarm-board`). Refactored `atlas_brain::http` onto `atlas_core::http::{send_idle, next_chunk_idle, read_text_idle, read_error_body_scrubbed}`, closing all three local workaround requests to p2 (`P2-R1`, `P2-R2`, `P2-R4`) and removing 16 duplicate crates from `Cargo.lock`.
- **2026-12-21**: Store keys in `KeyEntry` as `atlas_core::Secret<String>` so `Debug`/`Display` always redact them and they cannot be accidentally serialized.
- **2026-12-21**: Mark tools as `ToolAccess::{Read, Write}` only (fail-closed to `Write`); permission-tier enforcement stays out of scope for this port wave (per `REWRITE-SWARM.md` §p3).
- **2026-12-21**: Rename `BrainError::CallFailed.message` -> `msg` so UniFFI's generated Kotlin exception does not clash with `Throwable.message`.
- **2026-12-21**: Separate `RustBrain.switchedByProvider` (intentional per-provider opt-out) from `RustBrain.fallbacks` / `RustCore.fallbacks` (unexpected errors) so explicit Kotlin switches never inflate error fallback counts or break `RustCoreTest`.
- **2026-12-21**: Propagate `BrainException.CallFailed` directly as `Gemini.Failure` without falling back to Kotlin HTTP, preventing double-sends on real 4xx/5xx/network errors.

## Requests to p2

- None open (`P2-R1..R5` from `70d4301` and `P2-R11` / `P3-R1` HTTP redirect & loopback binding from `b4746fd` are both pulled verbatim into `rewrite-p3`).

## New concepts (for CONCEPTS.md)

- **Bounded incremental SSE parsing**: feeding arbitrary network byte chunks into a finite-memory state machine with line/event caps and UTF-8 replacement.
- **Abort-on-drop cancellation guard**: cancelling in-flight provider HTTP streams immediately when a caller stops awaiting them.
- **Distinguishing domain errors from bridge fallbacks**: rethrowing real API errors (`CallFailed`) without triggering the legacy Kotlin HTTP fallback, while still falling back and counting unexpected bridge/input failures.

## Changelog notes

- Draft: Ported Atlas's provider catalog, KeyRouter key pool, SSE stream parser & accumulators, tool registry (with read/write markings), Gemini/OpenAI/Anthropic session adapters, and UniFFI/Kotlin bridge (`RustBrain.kt`) with per-provider fallback switches and counted fallbacks.
- Abilities (draft): Atlas's cloud AI brain logic now has a single Rust implementation shared across providers, with automatic key failover, daily-quota midnight Pacific detection, scrubbed errors, and per-provider Kotlin rollback switches.

## Status

**DONE (ready for re-review)** — all 18 findings (`P3-R1..P3-R18`) from `origin/rewrite-review:REVIEW.md` are fixed on `rewrite-p3` (pending CI verification on this push for `P3-R12`, `P3-R17`, and `P3-R18`).

### Remaining / follow-ups (outside R3)

1. Reviewer pass on `origin/rewrite-p3` (`atlas-brain`, `atlas-ffi/src/p3.rs`, `RustBrain.kt`, `RustBrainTest.kt`).
2. `docs/rewrite/PROGRESS.md`, `CHANGELOG.json`, `CONCEPTS.md` updates by the release/main session using the drafts above.
