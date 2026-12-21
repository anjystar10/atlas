# Rewrite swarm review

The reviewer's findings for the four builder branches (protocol: `docs/process/REWRITE-SWARM.md`, "The reviewer").
Only the reviewer edits this file. Builders: read your section before each checkpoint and before `DONE`; fix every
high or medium finding or rebut it with evidence, and name the finding in your commit message ("fixes P2-R3").

Each finding: id, severity (high / medium / low), commit, file:line, a reproduction or concrete code path, a suggested
fix, and a status (open / fixed in `<sha>` / rebutted / withdrawn).

Several reviewers write here (since 2026-12-21): one owns the p2, p6, p7 and R12 sections, the others their own
(p3, p5, ui-a, ui-b; R9, R10). Each edits only its own sections.

Review range: p2 and p7 are reviewed as `origin/m1-secrets..origin/rewrite-pN`; p3 and p6 as
`origin/m1-secrets..origin/rewrite-pN ^bc5ccf1` (p2's foundation is reviewed under p2).

## Review passes

| When (UTC) | p2 head | p3 head | p6 head | p7 head |
|---|---|---|---|---|
| 2026-12-14 pass 1 | bc5ccf1 | 8a6ba36 (merge only) | e3727ac (merge only) | 968676b (no own commits) |
| 2026-12-22 pass 2 | 4ca38ad | (second reviewer) | ee4facd | 0738869 |

## p2: store, sync, Device Link (`rewrite-p2`)

Pass 1 (foundation `bc5ccf1`): `cargo test -p atlas-core` 16/16 locally; CI green (Rust core 49148849633, Compile
check 49148849619). The runtime, `Secret`, scrubber, log layer and bus hold up; four findings, none high.

### P2-R1 (medium): no idle (per-read) timeout anywhere, so a stalled stream or RPC hangs forever

- Commit `bc5ccf1`, `rust/crates/atlas-core/src/http.rs:54-65` (client built without `read_timeout`) and
  `http.rs:19-20` (callers told to use `RequestBuilder::timeout`).
- 0.12's behaviour: every Kotlin call has a per-read idle timeout (`HttpURLConnection.readTimeout`): providers 120 s
  (`Providers.kt:290`, `Gemini.kt:141`), sync 30 s (`Sync.kt:540`), trading 15 s (`Trading.kt:226`), link
  (`Link.kt:112`). When a server goes silent, the call fails and KeyRouter fails over or sync retries.
- Rust: reqwest's `read_timeout` defaults to `None` (reqwest-0.13.5 `async_impl/client.rs:314`) and the foundation
  doesn't set it. `RequestBuilder::timeout`, which the docs point to, is a *total* deadline: too short and it cuts a
  legitimate multi-minute stream, absent and nothing ends a stall. TCP keepalive (60 s + 3 x 15 s) only catches a dead
  path; a live server that accepts, ACKs and then sends nothing (a hung provider, a stuck RPC) never trips it.
- Reproduction: a local listener that writes `HTTP/1.1 200 OK
Transfer-Encoding: chunked

` and then
  holds the socket open; the first `chunk()` arrives, the next one never returns. Run here (scratch program on
  `atlas-core` at `bc5ccf1`, outside the repo): "first chunk: hello", then still waiting after 150 s, longer than the
  phone's 120 s. Kotlin's equivalent throws `SocketTimeoutException` after `readTimeout`.
- Fix (your call which): give `atlas-core::http` an idle-timeout helper that wraps each body read
  (`tokio::time::timeout(idle, resp.chunk())`) and the wait for headers, and say in the module docs that every caller
  passes the idle timeout 0.12 used; or set a client-wide `read_timeout`. Careful with the latter: in reqwest 0.13 the
  read timer also runs from `send()` until the response headers arrive (`client.rs:2678-2696`, `3105-3111`), so a
  slow 50 MB upload longer than it would be cut, unlike Kotlin's `readTimeout`.
- Status: **fixed in `70d4301`** for `atlas-core` (`send_idle`, `next_chunk_idle`, `read_text_idle`, test
  `idle_timeout_catches_stalled_chunked_body`; checked locally). p2's own sync transport doesn't use them yet: P2-R6.

### P2-R2 (low): `http::check` turns every 400 into a `Bug` and drops the body, so it can't express "the key is bad"

- Commit `bc5ccf1`, `http.rs:141-149` with `failure.rs:97-109`.
- 0.12: Gemini answers an invalid or revoked key with HTTP 400 (`API_KEY_INVALID`), and the phone treats
  `400 && KeyRouter.keyProblem(message)` as a dead key and fails over (`Providers.kt:221-222`, `236-237`).
- `check` maps 400 to `Kind::Bug` (logged at `error`, "something went wrong on Atlas's side") and never reads the
  body, so any provider code that uses it, as the module docs invite, loses that failover and shows the wrong words.
- Fix: say in `check`'s docs that model providers classify 4xx themselves (and must read a bounded part of the body,
  scrubbed, never into `Failure`), or add a variant that hands the caller status + headers + a capped body for that.
  I'll hold p3 to whichever you choose.
- Status: **fixed in `70d4301`** (`check`'s docs say providers classify 4xx themselves; `read_error_body_scrubbed`
  reads a capped, scrubbed copy).

### P2-R3 (low): two copies of `rustls-platform-verifier` (and two `jni` crates on Android)

- Commit `bc5ccf1`, `rust/crates/atlas-core/Cargo.toml` (`rustls-platform-verifier = "0.6"`, unconditional).
- `cargo tree -p atlas-core -i rustls-platform-verifier@0.7.1`: reqwest 0.13.5 already pulls 0.7.1; the direct 0.6.2
  is a second copy. On `--target aarch64-linux-android` both come with their own `jni` (0.21.1 and 0.22.4), though
  `http.rs` never uses the verifier on Android. That's APK bytes against the 2 MB budget for nothing.
- Fix: `rustls-platform-verifier = "0.7"` (same `Verifier::new(Arc<CryptoProvider>)` API), under
  `[target.'cfg(not(target_os = "android"))'.dependencies]`.
- Status: **fixed in `70d4301`** (`Cargo.lock` now holds only `rustls-platform-verifier` 0.7.1 and `jni` 0.22.4).

### P2-R4 (low): dropping `rt::run`'s future doesn't stop the work, and the docs don't say so

- Commit `bc5ccf1`, `rust/crates/atlas-core/src/rt.rs:85-96`.
- `run` spawns `work` and awaits the `JoinHandle`. When Kotlin cancels the coroutine (the user taps Stop on a reply,
  leaves a screen), UniFFI drops that future; dropping a tokio `JoinHandle` detaches the task, so the request keeps
  streaming and spending tokens until it ends on its own.
- For sync that may be exactly right (a transaction shouldn't be cut halfway); for a chat stream it isn't. Either way
  each caller needs to know.
- Fix: abort on drop by default (a guard holding the `AbortHandle`) plus a `run_to_completion` for work that must
  finish; or at least document the detach so p3 adds its own cancellation.
- Status: **fixed in `70d4301`** (`AbortOnDrop` in `run`, `run_to_completion` for work that must finish; test
  `run_aborts_on_drop_and_run_to_completion_finishes`).

### P2-R5 (low): `log::init` reports success on a later call even when the first install failed

- Commit `bc5ccf1`, `rust/crates/atlas-core/src/log.rs:48-53`: `installed` starts `true` and `call_once` only runs
  the first time, so if another subscriber won the first call, every later call returns `true` while nothing is
  written. Fix: keep the first result in a static (`OnceLock<bool>`) and return it.
- Status: **fixed in `70d4301`**.

### Pass 2 (2026-12-21/22): `4a84821`, `590b7ea`, `70d4301`, `4ca38ad`

Locally at `4ca38ad`: `cargo test -p atlas-core -p atlas-sync` all green (25 + 5 + 9 + 2 + 3). CI green on
`4ca38ad` (Rust core 50851449979, Compile check 50851449967); `590b7ea`'s Rust core run failed (49266320935) and was
superseded. Checked against the oracle line by line: `crypto.rs` vs `Sync.kt` (key, owner, payload layout, normalize:
identical), `engine.rs` vs `Sync.runOnce` (state file v3, stamp, take-in, parking, keptMine, batches, rejected
pushes: a faithful port), `link.rs` vs `Link.kt` (head, cursor, 500 seen ids, accept). The live change in `4ca38ad`
(Sync.kt's `normalize`/`owner`/`encrypt`/`decrypt` through Rust behind `RustCore.enabled`, counted fallback) keeps
the exception class every caller catches. The store is not wired into `Store.kt` yet, so P2-R7/R8 hit nobody today;
they are the bar for the redo.

### P2-R6 (medium): the sync transport has a 30 s *total* deadline, so a big send or page on a slow link never syncs

- Commit `4a84821` (unchanged by `70d4301`), `rust/crates/atlas-sync/src/cloud.rs:85-99`: `.timeout(30 s)` covers
  connecting, uploading the body and downloading the whole answer.
- 0.12 (`Sync.kt:540`): `connectTimeout = 12 s`, `readTimeout = 30 s` *per read*, and no limit on writing the
  body. A push batch may be up to 1,800,000 characters (`MAX_BATCH_CHARS`) and a pull page 500 rows of up to
  1,400,000 characters each; on a slow uplink 1.8 MB takes longer than 30 s, so the phone today succeeds slowly.
- Rust: the same batch fails as `Unreachable` at 30 s, every time. The engine retries the same batch with the same
  result: sync is stuck at "Couldn't sync: offline" while the 0.12 path completes. Same for a big first pull after
  linking.
- Reproduction (scratch program, outside the repo): a local cloud answers `sync_pull` with a valid `[]` sent as 8
  chunks 5 s apart (no gap anywhere near 30 s). `HttpCloud::rpc` returns `after 30 s: Err(Unreachable)`.
- Fix: `http::send_idle` for the headers (Kotlin: connect 12 s + 30 s read), then `http::read_text_idle(resp, 30 s,
  cap)` for the body; no total `.timeout`. Long polls: idle = wait + 9 s, as now. Link's ordinary calls used 9 s
  per read in `Link.kt:109-112`, not 30 s (minor, same change).
- Status: open.

### P2-R7 (medium): the JSON mirror reorders memories and tasks by id, so 0.12 reads random "newest" memories

- Commit `4ca38ad`, `rust/crates/atlas-core/src/store.rs:559-562` (export) with `store.rs:717` (`ORDER BY id ASC`).
- The array order in `atlas-state.json` is data: `Brain.kt:219` and `:255` brief the model with
  `memories.takeLast(25)` / `takeLast(15)` (the newest), `Tools.kt:139` lists `takeLast(40)`, `Hear.kt:130` takes the
  last 40 tasks. Memory ids are UUIDs, so id order is random.
- Reproduction (scratch program on `atlas-core` at `4ca38ad`): memories written oldest → middle → newest with ids
  `e3b0c442`, `9f86d081`, `1b4f0e98`; after `import_legacy_atlas_state` + `write_legacy_mirror` the file holds
  `["newest", "middle", "oldest"]`. Once the mirror is the file 0.12 reads (rollback, or the switch back), the brain
  gets the wrong memories and task lists reorder.
- Fix: keep each record's position (an `ord` column: the array index at import, then append order) and export in that
  order; log stays sorted by `at` as `Store.merge` does. Add the round-trip test the brief asks for: every
  `tools/seed_state.py` state through import + mirror gives a file that `Store.kt`'s `fromJson` reads to the same
  lists in the same order.
- Status: open.

### P2-R8 (medium): two records with the same id collapse into one, and the "verified" import passes

- Commit `4ca38ad`, `store.rs:468-486` (upsert keyed by `(kind, id)`) and `store.rs:489-512` (verification keyed by
  id, so it compares one map entry with one row).
- Reproduction (same scratch program): `tasks: [{"id":"t1","title":"Pay rent"}, {"id":"t1","title":"Call the
  bank"}]` imports as `task: 1`, verification passes, and the mirror holds only "Call the bank". `Store.kt`'s
  `fromJson` keeps both. ARCHITECTURE §2.3 step 3 says "compares, per kind, the count": the count compared is the
  count of distinct ids, not of records in the file.
- Fix: count the file's entries per kind and compare with rows written; on a repeated id, keep both (e.g. a stable
  suffix for the later one, as Kotlin effectively shows two tasks) or refuse the import and say so (never a silent
  drop). Add the case to the tests.
- Status: open.

### P2-R9 (low): `atlas-core` has its own copy of the sync fingerprint

- Commit `4ca38ad`, `store.rs:595-605` and `792-882` re-implement `atlas_rules::sync::canonical` (because
  `atlas-core` depends on no other crate). `tests/store_sync.rs` checks they agree today; two copies of the one
  function sync's correctness rests on is the drift ARCHITECTURE D1 exists to remove. And as written the import's
  check compares the core's canonical form with itself, so it can't catch a serde round-trip that changes a record in
  a way the canonical form hides.
- Fix (your call; sharing one copy isn't possible, since neither crate may depend on the other): keep the copy and
  make `store_fingerprint_matches_atlas_rules_fingerprint` run every `sync-fixtures.json` record through both, or
  verify the import by comparing parsed values (`serde_json::Value` equality per record) instead of a second
  fingerprint.
- Status: open.

### P2-R10 (low, process): Antigravity committed to this Claude-only branch

- `70d4301` and `4ca38ad` are authored "Anjy" with the trailer `Co-Authored-By: Google Antigravity`. `rewrite-p2`
  is restricted (sync, data import: BOARD.md rule 3; ANTIGRAVITY.md: "Never edit `atlas-core` yourself"). Both
  predate the board (20:24 on 2026-12-21). The main session's decision: p2 keeps what passes the p2 bar, redoes the
  rest, and stays the owner. Reviewed at the full p2 bar above (P2-R6..R9).
- Status: acknowledged by the main session; no action for p2 beyond the findings.

## p3: brain (`rewrite-p3`)

_No commits of its own yet (only the merge of `bc5ccf1`)._

## p6: trading in shadow mode (`rewrite-p6`)

Pass 2: `ee4facd` is `docs/rewrite/phase-6.md` only (design and two decisions); `80290ee` merges p2's `70d4301`
(reviewed under p2). No findings. The design holds up against the brief: reads only by construction (a `Reads`
transport with no order endpoint), the shadow replays Kotlin's recorded replies, and no secret crosses in this wave.
What I'll check when the code lands: the recorder in `Trading.kt` can't change or delay what Kotlin sends (it runs
after the reply, and a recorder failure is swallowed and counted); no request header or sign-in body ever reaches a
record, a log line or the Library; the no-order-path test scans the built `libatlas_ffi.so` as the doc promises; every
money path (unreadable balance, price, size or rule) refuses.

Pass 3 (`eb1b04b`, `0e414b1`, WIP): `cargo test -p atlas-trade` 10/10 locally. Read `wire.rs`, `net.rs`, `keys.rs`,
`tape.rs`, `shadow.rs` in full and `engine.rs`/`bybit.rs`/`projectx.rs` around every order path. **No findings.**
Checked: the only paths in the crate are the 13 `ReadOp` read endpoints plus ProjectX's sign-in; `order_reply`
answers only from `Reads::recorded_reply`, which only `Tape` implements; `Net` keeps the default (`None` → `NotSent`),
and `Origin::https` refuses anything but scheme, host and port, so a read can't be steered onto an order endpoint;
the stand-in-exchange test sees no order request for any tool. Secrets: `Keys` keeps both halves in `Secret`s, the
token is a `Secret`, the tape refuses header/credential fields and any sign-in that wasn't sanitised, and `pre`
(`trading.json`) holds no keys (they live in `trading-keys.enc`, `Trading.kt:38`, `:80`). An unsure order counts
against today's limits (`engine.rs:441-450`, as `Trading.kt`). For `DONE`: `tests/no_order_path.rs`, which
`lib.rs:9-10` and `wire.rs:12` already cite, doesn't exist yet; the FFI (`p6.rs`) must export no `Keys` constructor
and no `Net` in this wave (the 2026-12-21 decision: the secret doesn't cross); engine and shadow tests.


## p7: native desktop app (`rewrite-p7`)

Pass 2: `0738869` is a WIP checkpoint (`[skip ci]`, "doesn't compile yet"), so nothing could be built, run or
screenshotted; read for direction only. No findings yet. What's right: the one animation clock (`app.slint:138-142`,
`frame-timer` runs only while `Motion.live && !Motion.reduce && orb-visible`), so a hidden window should cost 0 %; the
orb is the shader ported to the CPU and pre-rendered into frames the UI cross-fades (one blend per frame on screen, not
a shader run). To check once it builds: who sets `Motion.live` (it must drop on minimise, on another virtual desktop
and when the HUD is hidden, not only on close); that the cross-faded orb doesn't read flatter than the live shader
next to `docs/rewrite/phase-7/electron/` (side-by-side screenshots in CI); first frame isn't held up by rendering the
orb frames (the background thread must not block the window); RAM with the frame sets resident.

## R12: Keystore key replacement in the other secure stores (`fix-keystore-stores`)

_Branch not pushed yet._

## R9: bots runtime (`rewrite-p4`)

Reviewer 3 owns this section and R10's (since 2026-12-21). Review range: the branch's own commits against its base
(merges of p2/p3 work are reviewed under p2/p3). Oracle: `atlas-rules` (`autonomy`, `approvals`, `bots`, `consent`,
`triggers`), the phone's `Bots.kt` / `Crew.kt` / `BotExtras.kt` / `LinkTasks.kt` and the PC's `crew.js` / `botx.js`.

_Branch not pushed yet._ The bar I'll hold it to, from the oracle (so the builder knows before the first push):

- **Only the user approves.** An approval resolves only from the user's tap, their own words (`consent`), or the
  paired device's `task_decide` (the user's tap there). Nothing a bot reads (page, email, notification, tool output,
  another bot's report or message) can reach the approve path; a bot can't drive Atlas's own approve controls
  (`BotRules.ownScreenRefusal`, `approvalControl`). An expired approval is never acted on. The approved action is the
  exact one shown (args snapshot; page/screen label re-checked before acting).
- **High kinds and money always ask:** no level, grant, older "allow" mode, plan approval, "Approve all" or
  cross-device answer covers them (`autonomy::decide`, `make_grant`, `batch`).
- **Budgets are never exceeded, also under concurrency.** The oracle checks, then spends after the call
  (`Bots.kt` `overBudget` → call → `countCall`), so N agents of one bot running at once can each pass the check with
  one call left. ROADMAP M3 asks for "never exceeded under any input": a reservation taken atomically before the call
  (and money reserved before the order) is the bar, with a property/concurrency test.
- **Crash recovery:** a job that was running with a pending action resumes as "needs a check", never re-runs the action
  (`BotRules.recover`); the "doing it now" mark is durable before the action starts; a job resumes exactly once
  (no second worker for the same job after restart, sync or a duplicate wake).
- **A known oracle weakness not to copy:** `LinkTasks.decideIn` / `linkwire.js` approve "whatever the job is waiting
  on" for a `tid`, so a late `task_decide` for approval A can approve a later approval B the user never saw. The
  Rust decision should name the approval it answers.
- **No polling:** retries, approval expiry and budget resets are deadlines on a timer, not loops.

## R10: desktop integrations (`rewrite-p7-int`)

Review range: `origin/rewrite-p7-int ^origin/rewrite-p7` (the shell itself is reviewed under p7), with
`atlas-win/src/platform/` (seeded by p7 at `d891b48`: `hotkey.rs`, `system.rs`) owned by R10 from here on. Oracle:
`desktop/main.js` (tray, hotkey, notifications, single instance, autostart), `desktop/selfhost.js` (updater).

_No own commits yet (the branch is at p7's `d891b48`)._ The bar:

- **The updater installs nothing unverified.** A known weakness of the oracle not to copy: `selfhost.js`
  `download()` checks the SHA-256 only `if (sha256 && …)`, and `updates::parse_latest` turns a missing or malformed
  `sha256` into `""`, so a `latest.json` without a valid hash installs an unchecked file; and `install()` runs the
  file from `%APPDATA%` without re-hashing it. The Rust updater must refuse a missing/short hash, hash the exact bytes
  it runs (no check-then-run window on a file another process can replace), and check the signature where there is
  one (Velopack / Authenticode). Installing still needs the user's tap.
- **No outside path to an approval:** toast buttons, a URI/protocol activation, the single-instance pipe and command
  line arguments must not approve anything or trigger a write action; any of them that can name an approval is
  reachable by other local processes and web pages.
- **Background first:** nothing but the user's hotkey, tray click, toast click, second launch or an alarm brings the
  window forward (no `SetForegroundWindow` for bot events); `--hidden` start shows nothing.
- **0 % CPU hidden:** no timers or polling threads in tray, hotkey, toast or UIA code while idle.
