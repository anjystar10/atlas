# Phase 3: Brain (`atlas-brain`)

Owner: Google Antigravity (`rewrite-p3`).

## What was built

- `catalog.rs`: All 15 built-in providers matching `Providers.kt` / `desktop/renderer/brain.js` order, IDs, URLs, and default models, plus `guess_provider`, `key_target`, and custom service helpers.
- `pool.rs`: `KeyEntry` (keys stored as `atlas_core::Secret<String>`), `Pool` trait, `apply_rest` / `apply_worked` backoff rules, `key_problem`, `cause`, `retry_hint`, `daily_reset_ms` (midnight Pacific), `wait_for`, and async `route()` matching `KeyRouter.kt`.
- `sse.rs`: Incremental, bounded Server-Sent Events parser (`SseParser`, `SseEvent`, `SseError`) handling split chunks, `\r\n` / `\r` / `\n`, comments, multi-line `data:`, `event:`, `id:` (NUL rejected), `retry:`, invalid UTF-8 replacement, and line/event size caps.
- `tools.rs`: Provider-neutral `ToolRegistry` / `ToolDef` with `ToolAccess::{Read, Write}` marking and conversions to Gemini, OpenAI, and Anthropic schemas.
- `gemini.rs`: Request building (`gemini-3*` thinking config, `BLOCK_NONE` safety settings), `trim_screens`, `parse_response` (thought-signature preservation, `SAFETY`, `MAX_TOKENS`, `MALFORMED_FUNCTION_CALL`, empty replies), `explain` (scrubbed, daily quota aware), and loopback-only `endpoint()` guard.
- `openai.rs`: Request building (`gpt-6*` `reasoning_effort: "none"`), `body_error` for HTTP-200 errors (OpenRouter), `parse_response` (malformed tool args tolerated), `trim_tool_screens`, and `tool_results`.
- `anthropic.rs`: `normalize_leading_user`, `build_request` (`max_tokens: 4096`), `parse_response` (`text`/`tool_use` blocks), and `tool_results`.
- `http.rs`: Pooled HTTP transport on `atlas_core::http::client()` with local mitigations for `P2-R1` (per-read idle timeout on headers and each chunk), `P2-R2` (bounded 64 KiB error body read + scrubbing for Gemini 400 key detection), and `P2-R4` (`CancelGuard` abort-on-drop).
- `types.rs`: Shared `Turn`, `ToolCall`, `Media`, and `FallbackTracker` (per-provider switch back to Kotlin with counted fallbacks).

## Proof

- Unit tests in `atlas-brain` covering catalog parity, key pool & KeyRouter fault injection (dead key never surfaces an error when another works), retry hints & daily reset, SSE split-chunk/limit/UTF-8 parsing + `proptest` fuzzing, tool registry dialect conversion, Gemini/OpenAI/Anthropic request/response edge cases, HTTP stand-in tests for stalled bodies, 429/500/503/HTML/malformed/400-bad-key, and SSE streaming.

## Measurements

- `cargo test --offline -p atlas-brain` (Rust `1.97.0-x86_64-pc-windows-gnu`): **22 passed; 0 failed** in 0.16 s.
- `cargo clippy --offline -p atlas-brain --all-targets -- -D warnings`: **clean (0 errors, 0 warnings)**.
- `cargo fmt -p atlas-brain`: formatted to `rust/rustfmt.toml`.

## Decisions (dated)

- **2026-12-21**: Keep `atlas-core` untouched (per `ANTIGRAVITY.md`); implement per-read idle timeout (`P2-R1`), bounded 4xx body reading (`P2-R2`), and abort-on-drop `CancelGuard` (`P2-R4`) locally in `atlas_brain::http`.
- **2026-12-21**: Store keys in `KeyEntry` as `atlas_core::Secret<String>` so `Debug`/`Display` always redact them.
- **2026-12-21**: Mark tools as `ToolAccess::{Read, Write}` only; permission-tier enforcement stays out of scope for this port wave (per `REWRITE-SWARM.md` §p3).

## Requests to p2

- `P2-R1`: Per-read idle timeout helper in `atlas-core::http` (local workaround in `atlas_brain::http` meanwhile).
- `P2-R2`: Clarify or expose bounded error body reading in `atlas-core::http::check` for provider 400 key errors (local workaround in `atlas_brain::http` meanwhile).
- `P2-R4`: Document or make `atlas-core::rt::run` abort on drop (local `CancelGuard` in `atlas_brain::http` meanwhile).

## New concepts (for CONCEPTS.md)

- **Bounded incremental SSE parsing**: feeding arbitrary network byte chunks into a finite-memory state machine with line/event caps and UTF-8 replacement.
- **Abort-on-drop cancellation guard**: cancelling in-flight provider HTTP streams immediately when a caller stops awaiting them.

## Changelog notes

- Draft: Ported Atlas's provider catalog, KeyRouter key pool, SSE stream parser, tool registry, and Gemini/OpenAI/Anthropic adapters to Rust (`atlas-brain`).

## Not done / Next

1. Add recorded provider response fixtures mirroring `tools/mock_gemini.py` (multi-turn tool call + thought-signature round trip).
2. Wire UniFFI exports (`rust/crates/atlas-ffi/src/p3.rs`) and Kotlin glue (`RustBrain.kt`) behind per-provider switch with counted fallbacks.
3. Monitor CI (`rust.yml` and Compile check) on `rewrite-p3`.
