# Rewrite phase 2: store, sync and Device Link (branch `rewrite-p2`)

The brief is `docs/process/REWRITE-SWARM.md` (section p2); the design is ARCHITECTURE.md §2.1–2.6, §2.3 and §6's
phase-2 row; the milestone is ROADMAP M1.

## What was built

### 1. The atlas-core foundation (ARCHITECTURE §2.1–2.6)

What every service crate (sync, brain, trade, the desktop app) stands on, so there is exactly one of each per process:

| Module | What it gives | Why it matters to the user |
|---|---|---|
| `rt` | the one tokio runtime (2 workers on the phone, 4 on the PC, blocking pool ≤ 8, 10 s keep-alive); `run` / `blocking` / `block_on` bridge it to Kotlin's coroutines and to plain code; a panic becomes a `Failure` with a bug id | idle costs 0 CPU (no tick, no polling); one slow step can't freeze a chat stream |
| `http` | the one pooled `reqwest` client (rustls + ring, HTTP/2, 90 s idle pool, 15 s connect timeout); `check` turns a refused response into a `Failure` without reading its body; `retry_after` | a second request soon after the first skips DNS + TCP + TLS (100–600 ms on mobile data) |
| `failure` | `Failure { kind, service, retry_after, id }` and the one table of words both apps show | never a raw error, JSON or stack trace; "something went wrong (A7F3)" is findable in the log |
| `secret` | `Secret<T>`: prints `[redacted]`, no `Serialize`, zeroed on drop, `expose_secret()` is the only way out | a key can't reach a log line or a JSON body by accident |
| `scrub` | the last-line scrubber: AI key prefixes (as `KeyRouter.scrubKeys`), half-masked keys, Bearer tokens, key headers, `?key=` in URLs, JWTs, the sync code | a provider that echoes a key back can't put it in the log |
| `log` | `tracing` events → one line → scrubbed → a `Sink` (Kotlin's logcat callback on the phone, a file on the PC, `MemorySink` in tests) | the only place events become text, so there's one place to get it right |
| `events` | `Event { topic, subject, body }` on a broadcast `Bus` (256 deep; a slow subscriber is told it lagged and re-reads the store); shared topic names | screens update when the core changes something, without polling |

## Proof

- `cargo test -p atlas-core`: 16 tests (runtime is one per process and turns panics into bugs; the HTTP client is one
  per process, a local 429 with Retry-After becomes `RateLimited` with the right words and its key-echoing body is
  never read; a refused connection is `Offline`; the scrubber masks every shape in its table and leaves ordinary text
  untouched and uncopied; a planted key in a `Secret` and an echoed key in a message never reach a log line).

## Measurements

(to come: bytes written per change, FTS search over 10,000 records on the emulator, APK size growth)

## Decisions (dated)

- **2026-12-13: Android trusts the OS's CA files, not `rustls-platform-verifier`.** The platform verifier needs a JNI
  handle and an Android `Context` before first use and panics without them; the core is loaded through JNA, which
  provides neither, and wiring them would mean a hand-written JNI entry point plus the verifier's Kotlin component
  from a local Maven repository. Reading `/apex/com.android.conscrypt/cacerts` (Android 14+, updated by Google Play)
  or `/system/etc/security/cacerts` (Android 13) gives the same roots the phone's own apps trust, with no Kotlin and
  no frozen list in the binary. Cost: no revocation checks on Android (the platform verifier's Android path doesn't
  do them for most CAs either), and user-installed CAs aren't trusted (Android apps don't trust them by default).
  Desktops keep the platform verifier.
- **2026-12-13: keep `ring` although rustls 0.23.48 deprecated its provider** ("no post-quantum key exchange").
  ARCHITECTURE D4 chose ring for building with the NDK's clang alone. Moving to aws-lc-rs (X25519MLKEM768) is one
  function (`http::ring_provider`) and one Cargo feature; worth doing when the Android build can take CMake.
- **2026-12-13: event topics are strings with shared constants, not one closed enum,** so each phase's crate adds its
  own topics without editing `atlas-core` (the swarm's shared-file rule).
- **2026-12-21: Review findings `P2-R1..R5` fixed in `atlas-core`.** Added per-read idle HTTP helpers (`send_idle`, `next_chunk_idle`, `read_text_idle`, `read_error_body_scrubbed`), documented `check()` for provider 4xx handling, moved `rustls-platform-verifier = "0.7"` to non-Android targets only (removing the duplicate 0.6 copy), made `rt::run` abort-on-drop with `rt::run_to_completion` for writes/transactions, and cached `log::init`'s first result in `OnceLock<bool>`.

## New concepts (for CONCEPTS.md)

- **A secret type**: a wrapper whose printing shows `[redacted]`, so "don't log keys" is enforced by the compiler and
  by review (`expose_secret` is searchable), not by memory.
- **Connection pooling**: keeping a finished HTTPS connection open for a while so the next request skips the setup.
- **Broadcast bus and lag**: every listener gets every event; a listener too slow to keep up is told so and re-reads
  the source of truth instead of getting stale notifications.

## Changelog notes

- (user) Nothing visible yet: the foundation of the new core.
- (abilities) none yet.

## Not done / Next

1. The SQLite store (`atlas-core::store`): schema as numbered migrations, record types the phone uses, FTS5.
2. JSON import (read-only, fingerprint-verified, one transaction) + JSON mirror; round trips over every
   `tools/seed_state.py` state.
3. `atlas-sync`: crypto (AES-256-GCM, link-code key, owner hash), `sync_push2`/`sync_pull`/`sync_claim`, link relay;
   vectors both ways (Kotlin/JS ↔ Rust); `sync-fixtures.json`.
4. Two-device CI job (0.12 PC JS ↔ Rust phone core, local RPC stand-in, AT-08 disconnected edits).
5. Phone integration behind a switch (`RustStore.kt`), counted fallbacks; measurements.
