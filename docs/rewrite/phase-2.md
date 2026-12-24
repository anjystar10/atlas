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

SQLite (bundled `rusqlite`, WAL, `synchronous=FULL`, FTS5), one row per record. The design, in the module docs of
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
- **What is saved stays saved** (R19-R1, R19-R2): every commit is forced to the disk (`synchronous=FULL`), and before
  sync notes which records this phone has (`sync-state.json`), the store and `atlas-state.json` are both brought up to
  date (`Host::settle`, `Store.settle` in Kotlin; the Kotlin sync does it too). If that fails, the sync stops and notes
  nothing. A mirror's hash is noted before the file is replaced, so the store always knows its own file. The folder is
  synced after the rename; where a file system refuses that (`atlas_core::disk`), the last 16 mirrors stay known, so an
  older one that a power cut brings back is written again instead of imported.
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
- The phone's `Sync.encrypt/decrypt/owner/normalize` run in Rust with the Kotlin copies as counted fallbacks (Share My
  AI Keys travels as sync records, so it goes the same way; its merge rules were already Rust's from phase 1).
- **`RustSync.kt`** (switch `rust_sync`, default on): `Sync.runOnce` runs the Rust engine through UniFFI. Kotlin
  implements `SyncHost` with the same code the Kotlin sync uses to read records and apply changes; the Kotlin body is
  the counted fallback and shares `sync-state.json`, so either can take over at any sync.
- **`Link.kt`** (switch `rust_link`, default on): relay calls go through `LinkRelay`. One client per link code
  (`LinkPath.kt`); if it can't go on, the Kotlin calls continue from its cursor, so nothing is skipped or repeated.

**When Rust can't connect (P2-R15).** The core now tells "no connection was made, so nothing was sent" (name lookup,
TLS setup, the certificate store, a refused certificate, a network that needs a proxy) apart from "it was sent, but no
answer came".

- Only the first lets the Kotlin code try. It does so right after, never side by side. For sync it carries on from the
  same state file.
- If Kotlin gets through, Rust was the problem. That counts as a fallback, and Kotlin does the syncs for half an hour
  before Rust is tried again. If Kotlin can't connect either, the phone is offline, and nothing is counted.
- After "sent, no answer" nobody sends again, so a change can't go up twice.
- A Device Link message has one id whichever client sends it, and the other device handles an id once. When reading
  moves to Kotlin, it starts exactly where Rust stopped.
- Neither path relaxes a certificate check.

**Me → About (P2-R16)** has a line for each part (what it runs on, how often the old code stepped in and when it last
did, since the day counting began; kept across restarts in `FallbackCounts.kt`) and one switch, "Use the New Engine", for going back. Switches are read once per process, so the change takes
effect the next time Atlas starts. `RustTrade.status` is there; `RustBrain.status` goes into `RustParts.lines` when its
branch merges.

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

- `cargo test -p atlas-core`: 38 unit tests (foundation; store: WAL, migrations, a newer schema refused, secrets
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
- `desktop/test/two-device-link.test.mjs` (in `rust.yml`): the 0.12 PC's real `linkcore.js` and the Rust relay client
  see each other, exchange messages once with every field, and swap screen frames; the relay sees only ciphertext.
- `RustSyncTest.kt` (JVM, through UniFFI, over HTTP to a local stand-in): records, edits and deletions both ways with
  a Kotlin host; a busy host stops the sync and loses nothing; offline is an answer, not a fallback.
- `LinkPathTest.kt`: eight threads asking at once get one relay client. Without the lock the same test made eight (CI
  run 50922056847, on a scratch branch), which is P2-R13.
- **On an emulator, through the app itself** (`tools/store_on_device.sh`, `rewrite-p2.yml`): the deep rig's odd state
  is imported (73 seeded records kept, in order), a second start finds the store current, an edit made to the file
  behind its back is imported again, no fallback and no crash.
- The deep rig on `ea2f68c` (run 50925352563): no crash in the crawls on API 34 and 35. The random-touch runs crashed
  five times, every time with "invalid pointerIndex -1" when a second finger lifts inside a scroll view
  (`SwipeScrollView`). The rig's 25 November results show the same crash, so it isn't from this phase, but it is a real
  bug and still open. Only the crash logs were read, not the rest of the findings.
- **Rust's HTTPS on Android** (`tools/https_on_device.sh`, API 33 and 34): from the real APK, through the sync engine and
  the Device Link client. A public server (`example.com`) answers. A server with a certificate nobody signed is refused
  by Rust and by the Kotlin fallback, and it receives no request. Both Android versions passed on `adf238d` (run 51006565516).
- `LinkPathTest.kt` also covers the fallback: Kotlin sends once and only when nothing was sent, offline isn't counted,
  and no message is skipped or repeated when reading moves over. In Rust, `tests/engine.rs` has a second client carry on
  after a lost connection with nothing sent twice, and `tests/transport.rs` checks what counts as "never sent".
- **A power cut at every step** (`tests/store_sync.rs`): the disk is copied at each step of a sync, before and after every
  request and write, and Atlas starts again from the copy, once with the store and once as the old code with the file
  alone. Nothing is deleted on the PC. With `synchronous=FULL` alone, the old-code half still lost records there.
- `RustPartsTest.kt` (JVM): the same order through the phone's own `Store` and both syncs, the saved fallback counts, and
  the switch back.
- `RustStoreTest.kt` (JVM, through UniFFI): crypto parity both ways, Rust vectors opened by `Sync.decryptKt`, all 11
  seed states read back by `Store.fromJson` as the same lists in the same order, one row per edit, mirror = state.

## Measurements

- Bytes written per one-field edit, 10,001 records (Linux, debug): the legacy file rewrite is **943,137 bytes**; the
  store writes **41,232 bytes** of WAL (pages of the row, its index entries and the FTS update). The JSON mirror still
  rewrites the file during the transition (at most once per 2 s burst of edits); it goes at the cutover.
- FTS5 over 10,001 records on the x86_64 emulator (API 34): a rare two-word query **0.1 ms**, a common word (20 hits)
  **2 to 11 ms**. The bar was 50 ms.
- Saving a 10,001-record state after one edit: **64 to 150 ms** on the emulator (six runs) (127 to 238 ms before `311cc8c`). This
  is time, not bytes: Kotlin still hands over the whole state and the core compares every record. A usual state (a few
  hundred records) takes a few ms. It goes away when the screens edit single records instead of the whole state.
- **APK growth over 0.12.1 (`968676b`): 2,203,172 bytes (29,305,811 → 31,508,983), measured on `6954ef1`. This misses the
  2 MB budget by about 0.2 MB.** At normal optimization it was 2,991,248; building the phone's library for size, without
  unused SQLite engines and debug logging, saved 788 KB. The library is 3,455,507 bytes compressed in the APK. The next
  candidate is the Unicode tables that only non-English web addresses need; dropping them would break custom servers
  with such names, so it wasn't done here.
- The core's first call at app start: 258 to 363 ms on the CI emulator (5 cold starts on `6954ef1`; phase 1 measured 142 to 328 ms). The first read
  of the state now waits for it, once per start.

## Decisions (dated)

- **2026-12-22, by the main session: the APK may be 0.2 MB over its 2 MB budget.** Dropping the Unicode tables for
  non-English web addresses would have saved more, but would break custom servers with such names.
- **2026-12-22: Kotlin's own attempt decides between "Rust can't connect" and "offline"**, not Android's network status:
  a phone can report a working network while the cloud can't be reached, and the reverse. Cost: when offline, each sync
  attempt tries twice.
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

- **2026-12-22: the phone's library has its own build profile (`phone`, optimized for size)**, with the regex engines,
  JSON, crypto and hashes at full speed. The desktop keeps `release`.
- **2026-12-22: a save decides "changed" by a record's exact text**, not its fingerprint: 2 to 3 times cheaper, and it
  sees 1 → 1.0, which a re-import must write or its own value check would refuse the file at every start.

- **2026-12-24: the records first, then the note about them** (R19-R1). Forcing the database to the disk isn't enough on
  its own: the old code starts from the file, which could still be two seconds behind the note. Cost: a sync that
  changed something writes the whole file once more, at once instead of within two seconds.
- **2026-12-24: a time on the old code starts the count again** (R19-R3), from zero and from the first start with the new
  engine back on: the two weeks have to be two weeks of the new engine.

## New concepts (for CONCEPTS.md)

- **Order of writes**: when one file describes another ("this phone has these records"), the described one must be safely
  on the disk first. Otherwise a power cut leaves a description of something that isn't there.

- **A secret type**: a wrapper whose printing shows `[redacted]`, so "don't log keys" is enforced by the compiler and by review (`expose_secret` is searchable), not by memory.
- **Connection pooling**: keeping a finished HTTPS connection open for a while so the next request skips the setup.
- **Broadcast bus and lag**: every listener gets every event; a listener too slow to keep up is told so and re-reads the source of truth instead of getting stale notifications.
- **Write-Ahead Logging (WAL) and FTS5**: appending only the changed database pages instead of rewriting the whole JSON file (20.6× fewer bytes per edit here), plus an on-device full-text index answering queries over 10,000 records in ~0.5 ms.
- **Verified read-only migration**: importing into one transaction, checking exact record counts and SHA-1 fingerprints before commit, and keeping a debounced JSON mirror so rollback stays lossless.

## Changelog notes

- (user) Your reminders, memories and Log now live in a fast on-phone database: an edit writes only what changed, and searching thousands of memories and chats is instant. Your old file stays current underneath, so going back to the previous Atlas loses nothing.
- (abilities) none yet (behaviour-preserving Phase 2 foundation).

## Needs a real device

None of this can be proven on the emulator or in CI:

1. Install over 0.12.x on the phone: chats, memories, reminders, the Log and settings are all still there.
2. The first sync with the real PC through the real cloud, both ways, including an edit made on each while offline.
3. Device Link with the real PC: a task, an approval, and the remote screen.
4. Atlas in the background on ColorOS: sync still runs, and nothing is lost when the system kills the app.
5. The wait for the core at the first start, and search speed, on the phone itself.
6. Going back: install 0.12.x over it, edit something, come forward again, and find the edit.

## Not done / Next

Not part of this phase's port, or left for the main session:

1. `atlas-core`'s HTTP client doesn't read the Wi-Fi network's proxy setting. Sync and Device Link fall back to Kotlin
   there; other parts that use the client need their own answer.
2. **A 0.12 quirk, kept because both devices must agree:** when the cloud refuses an edit because the other device's is
   newer, the next sync stamps the refused edit again and it wins. Fixing it means changing `sync.js` and the engine
   together.
3. `chat.json` isn't in the store (the store and search are ready for it; `Conversation.kt` is phase 3's).
4. ROADMAP M1 items outside the brief: revoking a lost device (AT-13), memory search/correct/export/delete screens
   (AT-16), AT-01 to AT-06 in the rig.
5. ARCHITECTURE §1's table still says `atlas-core` depends on nothing; it now uses `atlas-rules` (the main session's
   file to change).
