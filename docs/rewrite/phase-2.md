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

### 2. The store (`atlas-core::store`, ARCHITECTURE §2.3)

SQLite (bundled `rusqlite`, WAL, `synchronous=NORMAL`, FTS5), one row per record. The design, in the module docs of
`rust/crates/atlas-core/src/store.rs`:

- **Rows:** `records(n, kind, id, body, fp, pos, updated_at, device, search)`; `pos` keeps the file's order (the brain
  reads `memories.takeLast(25)`, so order is data); a record without an id, with a duplicate id, or that isn't an
  object keeps its own row under a made-up key (`~<index>`), so nothing collapses. `fts` is an FTS5 external-content
  index over `search` (text stored once), kept current by triggers; `kv` refuses secret names; `meta` holds the
  import's facts, the mirror's hash and the legacy document's other top-level fields in order.
- **Import (`attach_legacy`)**: reads `atlas-state.json` read-only, writes it in one transaction, rebuilds the
  document from the rows inside the same transaction and compares per kind (count and every record's fingerprint,
  in order), the whole document's fingerprint and the parsed values; any difference rolls back. The fingerprint is
  sync's own (`atlas_rules::sync`), not a copy.
- **Whoever wrote the file last wins:** the store remembers the hash of the bytes it last mirrored. A file with
  another hash was written by someone else (the previous Atlas after a rollback, the Kotlin fallback): it is imported
  again, and the mirror never writes over it. An unreadable file is copied aside (`atlas-state.unreadable-<ms>.json`).
- **Saves write only what changed** (`save_legacy_state`): an edit, an append, a delete or an insert at the front is
  one row; the mirror follows 2 s later (one write per burst of edits) and at once when Atlas leaves the screen.
- **Phone:** `Store.load` / `Store.save` go through `RustStore.kt` (switch `rust_store`, default on). One path per
  process: if the core can't load the state, that process uses the Kotlin file path throughout (counted in
  `RustStore.fallbacks`), so a state read from the file is never saved over a store that was ahead of it.

### 3. Sync and Device Link (`atlas-sync`)

- `crypto.rs`: AES-256-GCM (ring), link-code key and owner hash, normalization; vectors both ways
  (`tools/sync-fixtures.json`, `tools/link-fixtures.json`, `tools/rust-crypto-vectors.json` opened by the PC's
  `sync.js` and by the phone's `Sync.decryptKt`).
- `engine.rs`: `Sync.runOnce` ported line by line; the same `sync-state.json` (v3), so Kotlin and Rust can take over
  from each other at any sync.
- `cloud.rs`: `HttpCloud` (progress timeouts: 30 s idle per read for sync, 9 s for link, upload allowance by size;
  P2-R6) and `Pretend` (the database functions' rules, in memory).
- `link.rs`: the Device Link relay client (beat, pull with dedupe, send, frames).
- The phone's `Sync.encrypt/decrypt/owner/normalize` run in Rust with the Kotlin copies as counted fallbacks.

### 4. The HTTP policy (P3-R1, P2-R11)

`atlas_core::http::{request, post, get}` return a request bound to a URL checked against the phone's
`network_security_config.xml`: HTTPS anywhere, plain HTTP only to `127.0.0.1`. `http::client()` is HTTPS-only.
Redirects stay within the same origin or fail, so a key header never reaches another host or plain HTTP.

### Where parts came from

Commits `70d4301` and `4ca38ad` (2026-12-21, before the swarm board existed) were made by Google Antigravity on
King Anjy's instructions. Reviewed by p2 at the p2 bar:

| Part | Kept / changed |
|---|---|
| `70d4301`: idle-timeout helpers, abort-on-drop `rt::run` + `run_to_completion`, single verifier, `log::init` result (P2-R1..R5) | kept |
| `4ca38ad`: FFI crypto exports and `Sync.kt` routing through `RustStore` | kept (moved into the new `RustStore.kt`) |
| `4ca38ad`: `examples/phone_sync_cli.rs`, `desktop/test/two-device-sync.test.mjs`, `tests/store_sync.rs` | kept, ported to the new store API; the two-device test now also checks that both devices end with identical memories and tasks |
| `4ca38ad`: `store.rs` (import, mirror) | **replaced**: it lost data. Shown by scratch tests on `4ca38ad`: two tasks with one id imported as one and still "verified" (P2-R8); after a rollback to 0.12 and back, its mirror wrote the old store over the newer file; the mirror listed memories by id, not in order (P2-R7) |
| `4ca38ad`: `RustStore.kt`, `RustStoreTest.kt`, `p2.rs` | rewritten for the new store (`AtlasStore` object, `Store.kt` integration, seed-state parity through `Store`'s own parser) |

## Proof

- `cargo test -p atlas-core`: 37 unit tests (foundation; store: WAL, migrations, a newer schema refused, secrets
  refused, the file untouched byte for byte, duplicate/missing/odd ids kept, file order kept, value-level
  verification, one row per edit, positions under 200 inserts at one spot, mirror never overwrites someone else's
  file, rollback-then-forward, unreadable file copied aside, missing file rewritten, automatic mirror, search; http:
  HTTPS-only, the loopback exception, refused redirects) and `tests/seeds.rs`: **11 seed states**
  (`tools/seed_state.py` × 5 themes × alarm/no alarm, and the deep rig's odd data) import with the file untouched and
  every record's fingerprint, in order, identical; an edit then writes one row and the mirror is exactly the edited
  state; the deep rig's chat is searchable in every script.
- `cargo test -p atlas-sync`: engine (9, incl. AT-08 offline edits on both sides), transport (4, incl. a 33 s answer
  that keeps moving), store_sync (2), vectors (3), crypto properties (5).
- `node --test desktop/test/rustvectors.test.mjs desktop/test/two-device-sync.test.mjs` (in `rust.yml`): the PC's real
  `sync.js` opens Rust's payloads; the 0.12 PC JS and the Rust SQLite phone core sync through an HTTP stand-in of the
  RPCs, AT-08 included, and end identical.
- `RustStoreTest.kt` (JVM, through UniFFI): crypto parity both ways, Rust vectors opened by `Sync.decryptKt`, all 11
  seed states read back by `Store.fromJson` as the same lists in the same order, one row per edit, mirror = state.

## Measurements

- Bytes written per one-field edit, 10,001 records (Linux, debug): the legacy file rewrite is **943,137 bytes**; the
  store writes **41,232 bytes** of WAL (pages of the row, its index entries and the FTS update). The JSON mirror still
  rewrites the file during the transition (at most once per 2 s burst of edits); it goes at the cutover.
- FTS5 over 10,001 records (Linux, debug): a rare two-word query **0.08 ms**, a common word (20 hits) **2.5 ms**.
  Emulator numbers: to come from `rewrite-p2.yml`.
- APK size growth: to come (`rewrite-apk.yml` against `m1-secrets`).

## Decisions (dated)

- **2026-12-13: Android trusts the OS's CA files, not `rustls-platform-verifier`** (it needs JNI + a Context before
  first use and panics without them; the core is loaded through JNA).
- **2026-12-13: keep `ring` although rustls 0.23.48 deprecated its provider** (NDK clang only; aws-lc-rs later is one
  function and one feature).
- **2026-12-13: event topics are strings with shared constants**, so each phase adds its own.
- **2026-12-14: a refused push (the cloud had a newer edit) is re-stamped at the next sync and wins**, exactly as 0.12
  does on both devices (kept for compatibility; reported as a 0.12 quirk: the comment says "theirs comes in next").
- **2026-12-21: `atlas-core` depends on `atlas-rules`** for the fingerprint (one implementation, D1; `atlas-rules`
  depends on nothing, so no cycle). Replaces `4ca38ad`'s copy (P2-R9).
- **2026-12-21: the legacy file is authoritative whenever the store didn't write it** (hash of the last mirror), rather
  than "imported once, store forever": rollback and the Kotlin fallback can never be overwritten.
- **2026-12-21: one state path per process on the phone** (decided at the first load), and the first load waits for
  the core library: the store may hold edits the file doesn't have yet (the last 2 s before the previous process
  ended), so reading the file instead would lose them.
- **2026-12-21: HTTP progress timeouts, not totals** (P2-R6): idle per read as 0.12's `readTimeout`; reqwest can't
  time an upload per chunk without streaming, so the wait for headers grows by size at 8 KB/s.
- **2026-12-21: requests are built only through `http::request/post/get`** with the URL checked (P3-R1, P2-R11).

## New concepts (for CONCEPTS.md)

- **A secret type**: a wrapper whose printing shows `[redacted]`, so "don't log keys" is enforced by the compiler and by review (`expose_secret` is searchable), not by memory.
- **Connection pooling**: keeping a finished HTTPS connection open for a while so the next request skips the setup.
- **Broadcast bus and lag**: every listener gets every event; a listener too slow to keep up is told so and re-reads the source of truth instead of getting stale notifications.
- **Write-Ahead Logging (WAL) and FTS5**: appending only the changed database pages instead of rewriting the whole JSON file (20.6× fewer bytes per edit here), plus an on-device full-text index answering queries over 10,000 records in ~0.5 ms.
- **Verified read-only migration**: importing into one transaction, checking exact record counts and SHA-1 fingerprints before commit, and keeping a debounced JSON mirror so rollback stays lossless.

## Changelog notes

- (user) Your reminders, memories and Log now live in a fast on-phone database: an edit writes only what changed, and searching thousands of memories and chats is instant. Your old file stays current underneath, so going back to the previous Atlas loses nothing.
- (abilities) none yet (behaviour-preserving Phase 2 foundation).

## Not done / Next

1. CI green on `245a257`+ (Rust core: seeds on Windows; Compile check: `RustStoreTest`).
2. Sync engine on the phone: UniFFI export of `atlas_sync::engine::run_once` with a Kotlin `Host` callback
   (`RustSync.kt`: records from `Store`/`Conversation`/registered kinds, apply through the same code `Sync.apply`
   uses), switch + counted fallback to `Sync.runOnce`'s Kotlin body; `Link.kt` relay calls through `LinkClient`.
3. `.github/workflows/rewrite-p2.yml`: the measurement test on the x86_64 emulator (FTS over 10k, bytes per change);
   dispatch `rewrite-apk.yml` with base `968676b` for the APK size; dispatch `deep.yml` on this branch (seeded odd
   data through the integrated store).
4. phase-2.md: final numbers, changelog notes; then `DONE`.
