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

- `atlas-brain` unit tests: **28 passed; 0 failed** (0.16 s), including full `KeyRouterTest.kt` parity cases (`causes`, retry/backoff sequences, `dontSwitch`, `529`/`408`, all 12 `hintsFromTheService` cases + `"500ms 12"` & `"1m30"`, daily reset in `Africa/Lagos`), SSE `proptest` fuzzing, tool classification, dialect adapters, HTTP stand-in tests, and `Session` streaming accumulators.
- `tests/recorded_responses.rs`: **3 passed; 0 failed** (0.09 s) — every `tools/deep/stub.py` mode (`ok`, `md`, `long`, `429`, `500`, `503`/`529`, `400key`, `403`, `html502`, `malformed`, `empty`, `maxtokens`, `tool`) across all 3 dialects, `tools/mock_gemini.py` multi-turn `thoughtSignature` round trip, and SSE streaming with mid-stream cancellation and `CancelGuard`.
- `tests/fault_injection.rs`: **4 passed; 0 failed** (0.38 s) — dead keys (`400`/`401`/`402`/`403`) fail over over real HTTP without surfacing an error, transient faults & daily quota 429 fail over properly, stalled body timeout triggers retry, and `FallbackTracker` switches per provider and counts.
- `tests/secret_canary.rs`: **2 passed; 0 failed** (0.02 s) — planted canary keys never leak in `Debug`, `CallFailure`, `KeyEntry.problem`, HTTP errors, or scrubbed tracing logs; includes all 6 review-R12 scrub vectors from `SecretsTest.kt`.
- `atlas-core` unit tests: **18 passed; 0 failed** (synced from `70d4301`, removing 16 duplicate crates including `rustls-platform-verifier 0.6.2` and `jni 0.21.1`).
- `atlas-rules` unit + fixture tests: all passed (16 unit + integration suites).
- `RustBrainTest.kt`: **passed in CI** (`Compile check` run `50887015437` on `7f2514d`) — executes against `libatlas_ffi` over a loopback `java.net.ServerSocket` with `0` unexpected fallbacks.
- `Rust core` CI: **passed** (run `50887015596` on `7f2514d`).
- `REVIEW.md` (`origin/rewrite-review`): 0 open p3 findings as of `7f2514d`.

## Measurements

- Toolchain: Rust `1.97.0-x86_64-pc-windows-gnu` (matching `rust/rust-toolchain.toml`).
- `cargo fmt --all --check`: **clean**.
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings`: **0 errors, 0 warnings**.
- `cargo test --workspace --offline --locked`: **100% passed across all 10 crates**.
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --offline --locked`: **clean (0 warnings)** after fixing `spawn_cancellable` -> `CancelGuard` doc link in `http.rs`.
- Android `libatlas_ffi.so` size delta: built and verified green in CI `Rust core` run `50887015596` (on `7f2514d`).

## Decisions (dated)

- **2026-12-21**: Adopted `70d4301`'s `rust/crates/atlas-core` on `rewrite-p3` (reviewed and kept by R2 on `swarm-board`). Refactored `atlas_brain::http` onto `atlas_core::http::{send_idle, next_chunk_idle, read_text_idle, read_error_body_scrubbed}`, closing all three local workaround requests to p2 (`P2-R1`, `P2-R2`, `P2-R4`) and removing 16 duplicate crates from `Cargo.lock`.
- **2026-12-21**: Store keys in `KeyEntry` as `atlas_core::Secret<String>` so `Debug`/`Display` always redact them and they cannot be accidentally serialized.
- **2026-12-21**: Mark tools as `ToolAccess::{Read, Write}` only (fail-closed to `Write`); permission-tier enforcement stays out of scope for this port wave (per `REWRITE-SWARM.md` §p3).
- **2026-12-21**: Rename `BrainError::CallFailed.message` -> `msg` so UniFFI's generated Kotlin exception does not clash with `Throwable.message`.
- **2026-12-21**: Separate `RustBrain.switchedByProvider` (intentional per-provider opt-out) from `RustBrain.fallbacks` / `RustCore.fallbacks` (unexpected errors) so explicit Kotlin switches never inflate error fallback counts or break `RustCoreTest`.
- **2026-12-21**: Propagate `BrainException.CallFailed` directly as `Gemini.Failure` without falling back to Kotlin HTTP, preventing double-sends on real 4xx/5xx/network errors.

## Requests to p2

- None open (`P2-R1`, `P2-R2`, `P2-R3`, `P2-R4`, `P2-R5` fixed in `70d4301`, adopted on `rewrite-p3`, and reviewed/kept by R2).

## New concepts (for CONCEPTS.md)

- **Bounded incremental SSE parsing**: feeding arbitrary network byte chunks into a finite-memory state machine with line/event caps and UTF-8 replacement.
- **Abort-on-drop cancellation guard**: cancelling in-flight provider HTTP streams immediately when a caller stops awaiting them.
- **Distinguishing domain errors from bridge fallbacks**: rethrowing real API errors (`CallFailed`) without triggering the legacy Kotlin HTTP fallback, while still falling back and counting unexpected bridge/input failures.

## Changelog notes

- Draft: Ported Atlas's provider catalog, KeyRouter key pool, SSE stream parser & accumulators, tool registry (with read/write markings), Gemini/OpenAI/Anthropic session adapters, and UniFFI/Kotlin bridge (`RustBrain.kt`) with per-provider fallback switches and counted fallbacks.
- Abilities (draft): Atlas's cloud AI brain logic now has a single Rust implementation shared across providers, with automatic key failover, daily-quota midnight Pacific detection, scrubbed errors, and per-provider Kotlin rollback switches.

## Status

**DONE (ready for review)** — both `Rust core` (`50887015596`) and `Compile check` (`50887015437`) are green on `7f2514d`, and `origin/rewrite-review:REVIEW.md` has 0 open p3 findings.

### Remaining / follow-ups (outside R3)

1. Reviewer pass on `origin/rewrite-p3` (`atlas-brain`, `atlas-ffi/src/p3.rs`, `RustBrain.kt`, `RustBrainTest.kt`).
2. `docs/rewrite/PROGRESS.md`, `CHANGELOG.json`, `CONCEPTS.md` updates by the release/main session using the drafts above.
