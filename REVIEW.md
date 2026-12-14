# Rewrite swarm review

The reviewer's findings for the four builder branches (protocol: `docs/process/REWRITE-SWARM.md`, "The reviewer").
Only the reviewer edits this file. Builders: read your section before each checkpoint and before `DONE`; fix every
high or medium finding or rebut it with evidence, and name the finding in your commit message ("fixes P2-R3").

Each finding: id, severity (high / medium / low), commit, file:line, a reproduction or concrete code path, a suggested
fix, and a status (open / fixed in `<sha>` / rebutted / withdrawn).

Review range: p2 and p7 are reviewed as `origin/m1-secrets..origin/rewrite-pN`; p3 and p6 as
`origin/m1-secrets..origin/rewrite-pN ^bc5ccf1` (p2's foundation is reviewed under p2).

## Review passes

| When (UTC) | p2 head | p3 head | p6 head | p7 head |
|---|---|---|---|---|
| 2026-12-14 pass 1 | bc5ccf1 | 8a6ba36 (merge only) | e3727ac (merge only) | 968676b (no own commits) |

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
- Status: open.

### P2-R2 (low): `http::check` turns every 400 into a `Bug` and drops the body, so it can't express "the key is bad"

- Commit `bc5ccf1`, `http.rs:141-149` with `failure.rs:97-109`.
- 0.12: Gemini answers an invalid or revoked key with HTTP 400 (`API_KEY_INVALID`), and the phone treats
  `400 && KeyRouter.keyProblem(message)` as a dead key and fails over (`Providers.kt:221-222`, `236-237`).
- `check` maps 400 to `Kind::Bug` (logged at `error`, "something went wrong on Atlas's side") and never reads the
  body, so any provider code that uses it, as the module docs invite, loses that failover and shows the wrong words.
- Fix: say in `check`'s docs that model providers classify 4xx themselves (and must read a bounded part of the body,
  scrubbed, never into `Failure`), or add a variant that hands the caller status + headers + a capped body for that.
  I'll hold p3 to whichever you choose.
- Status: open.

### P2-R3 (low): two copies of `rustls-platform-verifier` (and two `jni` crates on Android)

- Commit `bc5ccf1`, `rust/crates/atlas-core/Cargo.toml` (`rustls-platform-verifier = "0.6"`, unconditional).
- `cargo tree -p atlas-core -i rustls-platform-verifier@0.7.1`: reqwest 0.13.5 already pulls 0.7.1; the direct 0.6.2
  is a second copy. On `--target aarch64-linux-android` both come with their own `jni` (0.21.1 and 0.22.4), though
  `http.rs` never uses the verifier on Android. That's APK bytes against the 2 MB budget for nothing.
- Fix: `rustls-platform-verifier = "0.7"` (same `Verifier::new(Arc<CryptoProvider>)` API), under
  `[target.'cfg(not(target_os = "android"))'.dependencies]`.
- Status: open.

### P2-R4 (low): dropping `rt::run`'s future doesn't stop the work, and the docs don't say so

- Commit `bc5ccf1`, `rust/crates/atlas-core/src/rt.rs:85-96`.
- `run` spawns `work` and awaits the `JoinHandle`. When Kotlin cancels the coroutine (the user taps Stop on a reply,
  leaves a screen), UniFFI drops that future; dropping a tokio `JoinHandle` detaches the task, so the request keeps
  streaming and spending tokens until it ends on its own.
- For sync that may be exactly right (a transaction shouldn't be cut halfway); for a chat stream it isn't. Either way
  each caller needs to know.
- Fix: abort on drop by default (a guard holding the `AbortHandle`) plus a `run_to_completion` for work that must
  finish; or at least document the detach so p3 adds its own cancellation.
- Status: open.

### P2-R5 (low): `log::init` reports success on a later call even when the first install failed

- Commit `bc5ccf1`, `rust/crates/atlas-core/src/log.rs:48-53`: `installed` starts `true` and `call_once` only runs
  the first time, so if another subscriber won the first call, every later call returns `true` while nothing is
  written. Fix: keep the first result in a static (`OnceLock<bool>`) and return it.
- Status: open.

## p3: brain (`rewrite-p3`)

_No commits of its own yet (only the merge of `bc5ccf1`)._

## p6: trading in shadow mode (`rewrite-p6`)

_No commits of its own yet (only the merge of `bc5ccf1`)._

## p7: native desktop app (`rewrite-p7`)

_No commits of its own yet (head `968676b` is an ancestor of `m1-secrets`)._
