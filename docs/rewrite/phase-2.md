# Rewrite phase 2: store, sync and Device Link (branch `rewrite-p2`)

The brief is `docs/process/REWRITE-SWARM.md` (section p2); the design is ARCHITECTURE.md §2.1–2.6, §2.3 and §6's
phase-2 row; the milestone is ROADMAP M1.

## What was built

### 1. The `atlas-core` foundation (ARCHITECTURE §2.1–2.6)

What every service crate (sync, brain, trade, the desktop app) stands on, so there is exactly one of each per process:

| Module | What it gives | Why it matters to the user |
|---|---|---|
| `rt` | the one tokio runtime (2 workers on the phone, 4 on the PC, blocking pool ≤ 8, 10 s keep-alive); `run` (abort-on-drop) / `run_to_completion` / `blocking` / `block_on`; a panic becomes a `Failure` with a bug id | idle costs 0 CPU (no tick, no polling); one slow step can't freeze a chat stream |
| `http` | the one pooled `reqwest` client (rustls + ring, HTTP/2, 90 s idle pool, 15 s connect timeout); per-read idle helpers (`send_idle`, `next_chunk_idle`, `read_text_idle`, `read_error_body_scrubbed`); `check` / `retry_after` | a second request soon after the first skips DNS + TCP + TLS (100–600 ms on mobile data) |
| `failure` | `Failure { kind, service, retry_after, id }` and the one table of words both apps show | never a raw error, JSON or stack trace; "something went wrong (A7F3)" is findable in the log |
| `secret` | `Secret<T>`: prints `[redacted]`, no `Serialize`, zeroed on drop, `expose_secret()` is the only way out | a key can't reach a log line or a JSON body by accident |
| `scrub` | the last-line scrubber: AI key prefixes (as `KeyRouter.scrubKeys`), half-masked keys, Bearer tokens, key headers, `?key=` in URLs, JWTs, the sync code | a provider that echoes a key back can't put it in the log |
| `log` | `tracing` events → one line → scrubbed → a `Sink` (Kotlin's logcat callback on the phone, a file on the PC, `MemorySink` in tests); `init` caches first result in `OnceLock<bool>` | the only place events become text, so there's one place to get it right |
| `events` | `Event { topic, subject, body }` on a broadcast `Bus` (256 deep; a slow subscriber is told it lagged and re-reads the store); shared topic names | screens update when the core changes something, without polling |

### 2. The SQLite store (`atlas-core::store`, ARCHITECTURE §2.3)

- **WAL + FTS5 via bundled `rusqlite 0.34.0`** (`libsqlite3-sys 0.32.0`, cross-compiles with NDK clang):
  - `PRAGMA journal_mode = WAL`, `synchronous = NORMAL`, `foreign_keys = ON`, `busy_timeout = 5000`.
  - Numbered schema migration v1 in a transaction (`meta`, `records`, `idx_records_kind_updated`, `outbox`, `chat_messages`, `kv`, `fts_records` FTS5).
- **Secrets refused from SQLite:** `is_secret_key` matches `Secrets.isSecret` (`sync_code`, `gemini_key`, `keyshare_meta`, `keyshare_inbox`, `keys_*`, `key_*`) plus `vault_*`, `broker_*`, and `oauth_*`. `Store::kv_set` rejects them with `Kind::PermissionDenied`.
- **Canonical SHA-1 fingerprints:** `canonical_json` + `fingerprint` match `atlas_rules::sync::canonical` / `fingerprint` byte-for-byte (UTF-16 key ordering, JS number formatting, lowercase hex SHA-1).
- **Verified read-only legacy JSON import:** `import_legacy_atlas_state` opens `atlas-state.json` strictly read-only, imports everything inside one transaction preserving all unknown fields, re-reads every row per kind and verifies exact counts + SHA-1 fingerprints before commit (rolls back on any mismatch). Unreadable/corrupt legacy files are copied aside as `atlas-state.unreadable-<now_ms>.json` without modifying the original.
- **One-release atomic JSON mirror:** `write_legacy_mirror` writes `atlas-state.json` via `.tmp` + `sync_all()` + `rename`, plus `MirrorDebouncer` to coalesce bursts of edits.
- **Sanitized FTS5 search:** `search(query, kind, limit)` quotes/escapes user tokens so arbitrary punctuation or FTS operators (`OR`, `NOT`, `NEAR`, quotes) never trigger SQL errors.

### 3. Sync, Device Link, and two-device interop (`atlas-sync`)

- Already on branch from `590b7ea`: `crypto.rs` (AES-256-GCM, link-code normalization, owner hash), `cloud.rs` (`Cloud` trait, `HttpCloud`, `Pretend`), `engine.rs` (`run_once`, `sync-state.json` v3 compatible with Kotlin), `link.rs` (Device Link relay), `tools/rust-crypto-vectors.json`, and `desktop/test/rustvectors.test.mjs`.
- Added `tests/store_sync.rs`: proves `atlas_core::store::fingerprint` matches `atlas_rules::sync::fingerprint` and proves two `Store`-backed devices sync and mirror cleanly through `Pretend`.
- Added `examples/phone_sync_cli.rs` + `desktop/test/two-device-sync.test.mjs`: drives the **real 0.12 PC JavaScript** (`desktop/renderer/store.js` + `desktop/renderer/sync.js`) against the **real Rust SQLite phone core** (`atlas-core::store::Store` + `atlas-sync::engine::run_once` + `HttpCloud`) over a local HTTP RPC stand-in implementing `sync_time`, `sync_pull`, `sync_push2`, `sync_claim` (including **AT-08** disconnected edits on both sides, conflicting edits with newest-edit-wins, deletions, and legacy JSON mirror verification).
- Wired `phone_sync_cli` + `desktop/test/rustvectors.test.mjs` + `desktop/test/two-device-sync.test.mjs` into the `parity` job in `.github/workflows/rust.yml`.

### 4. UniFFI Phase 2 exports and Kotlin bridge

- `rust/crates/atlas-ffi/src/p2.rs` (`mod p2; pub use p2::*;` in `lib.rs`): path-cached `Arc<Store>` pool, `StoreError { Failed { why } }` (avoids Kotlin `Throwable.message` clash), `StoreImportSummary`, `StoreSearchHit`, `store_*` CRUD/FTS5/import/export/mirror exports, and `sync_*` code/owner/AES-GCM crypto exports.
- `app/src/main/java/com/anjy/atlas/RustStore.kt`: fallback switch (`forceKotlin`), counted `fallbacks`, non-`inline` `run` helper (propagates expected `StoreException.Failed` without incrementing fallbacks).
- `app/src/main/java/com/anjy/atlas/Sync.kt`: routes `normalize`, `owner`, `encrypt`, and `decrypt` through `RustStore`, keeping `*Kt` fallbacks.
- `app/src/test/java/com/anjy/atlas/RustStoreTest.kt`: verifies zero unexpected fallbacks, Kotlin/Rust cross-decryption, wrong-code refusal without fallback inflation, read-only legacy import, idempotency, FTS5 search, soft delete, and atomic mirror round-trip.

## Proof

- `cargo test -p atlas-core`: **25/25 passed** (foundation + WAL mode & idempotent migrations, secret-key refusal in `kv`, corrupt legacy JSON copied aside untouched, verified import & atomic mirror round-trip on dark and hud-alarm seed shapes preserving unknown fields, FTS5 search + operator sanitization + delete cleanup, chat ordering, debouncer coalescing, 10k FTS5 & WAL byte measurement).
- `cargo test -p atlas-sync`: **19/19 passed** (5 unit, 9 `engine` including AT-08, 2 `store_sync`, 3 `vectors`).
- `node --no-warnings --test desktop/test/rustvectors.test.mjs desktop/test/two-device-sync.test.mjs`: **4/4 passed** (762 ms) — crypto vectors both ways + initial bidirectional sync + AT-08 disconnected edits convergence & mirror verification.
- `app/src/test/java/com/anjy/atlas/RustStoreTest.kt` runs in CI `Compile check`.

## Measurements

- **FTS5 search over 10,000 records** (Windows dev build, `store::tests::measure_fts_10k_and_wal_vs_json_bytes`): **`544 µs` (0.54 ms)**.
- **Bytes written per single-field edit** (same 10,000-record database):
  - SQLite WAL delta: **`41,232` bytes (~40 KB)**
  - Full legacy JSON rewrite (`atlas-state.json`): **`850,088` bytes (~830 KB)**
  - **20.6× smaller write** per single-field edit.
- On-device emulator FTS5 measurement and APK size delta to be recorded from Android CI / emulator run.

## Decisions (dated)

- **2026-12-13: Android trusts the OS's CA files, not `rustls-platform-verifier`.** Reading `/apex/com.android.conscrypt/cacerts` (Android 14+) or `/system/etc/security/cacerts` (Android 13) gives the same roots the phone's own apps trust without JNI/Context glue. Desktops keep the platform verifier.
- **2026-12-13: keep `ring` although rustls 0.23.48 deprecated its provider.** Builds with NDK clang alone; switching to `aws-lc-rs` is one function and one Cargo feature later.
- **2026-12-13: event topics are strings with shared constants, not one closed enum.**
- **2026-12-21: Review findings `P2-R1..R5` fixed in `atlas-core`.** Added per-read idle HTTP helpers, documented `check()` for provider 4xx handling, moved `rustls-platform-verifier = "0.7"` to non-Android targets only (removing the duplicate 0.6 copy), made `rt::run` abort-on-drop with `rt::run_to_completion`, and cached `log::init`'s first result in `OnceLock<bool>`.
- **2026-12-21: Bundled `rusqlite 0.34.0` (`libsqlite3-sys 0.32.0`) chosen for `atlas-core::store`.** Verified compiling cleanly on Windows GNU and cross-compiling cleanly for Android; `canonical_json` + `fingerprint` live inside `atlas-core` so `atlas-core` keeps zero dependencies on other Atlas crates while matching `atlas_rules::sync` byte-for-byte.
- **2026-12-21: Expected `StoreException.Failed` errors propagate directly from `RustStore.run`.** Wrong decryption keys and corrupt legacy imports are domain errors, not native-bridge failures, so they never trigger Kotlin fallback or pollute fallback counters.

## New concepts (for CONCEPTS.md)

- **A secret type**: a wrapper whose printing shows `[redacted]`, so "don't log keys" is enforced by the compiler and by review (`expose_secret` is searchable), not by memory.
- **Connection pooling**: keeping a finished HTTPS connection open for a while so the next request skips the setup.
- **Broadcast bus and lag**: every listener gets every event; a listener too slow to keep up is told so and re-reads the source of truth instead of getting stale notifications.
- **Write-Ahead Logging (WAL) and FTS5**: appending only the changed database pages instead of rewriting the whole JSON file (20.6× fewer bytes per edit here), plus an on-device full-text index answering queries over 10,000 records in ~0.5 ms.
- **Verified read-only migration**: importing into one transaction, checking exact record counts and SHA-1 fingerprints before commit, and keeping a debounced JSON mirror so rollback stays lossless.

## Changelog notes

- (user) Sync link-code and payload encryption now run through the shared Rust core with Kotlin fallback; on-device SQLite WAL + FTS5 store, verified legacy import, and atomic JSON mirror are ready and proven against the 0.12 PC JS sync engine.
- (abilities) none yet (behaviour-preserving Phase 2 foundation).

## Not done / Next

1. Record Android `libatlas_ffi.so` release sizes from CI `Rust core` after pushing this checkpoint.
2. Wire `Store.kt` callers (beyond `Sync.kt` crypto) to `RustStore` behind a feature switch when ready for live cutover.
3. Verify CI green (`Rust core` + `Compile check`) and push `DONE` for Phase 2 once reviewed.
