# Atlas in Rust: architecture (phase 0)

Status: proposed, 2026-12-01, branch `rewrite`. Scope: what the Rust rewrite is made of, why each choice wins against
the optimization target, how it replaces Atlas 0.11 piece by piece without ever leaving the user without a working
app, and what it will not improve. Baseline numbers for today's apps are in [BASELINE.md](BASELINE.md).

The target, as the user put it: maximum capability, intelligence and autonomy with minimum resource use, latency,
friction and unnecessary complexity. Every decision below is scored against the fourteen points of that target:
**perf**ormance, **res**ource use, **bat**tery, **resp**onsiveness, **rel**iability, **conc**urrency, **auto**nomy,
**intel**ligence, **cap**ability, **priv**acy/security, **sync**, **ext**ensibility, **UX**, **maint**ainability.
`+` helps, `−` costs, `0` neutral. A decision that only costs complexity and helps nothing was dropped.

---

## 0. Decisions at a glance

| # | Decision | Main wins | Main costs |
|---|---|---|---|
| D1 | One Rust implementation of every shared rule (`atlas-rules`), proven by the existing fixtures | maint, rel, sync, intel | a second language on Android forever |
| D2 | Ten crates, not more; `atlas-link` folded into `atlas-sync`; all C++ isolated in `atlas-engines` | maint, ext | — |
| D3 | tokio, 2 worker threads on the phone, event-driven, no polling; Kotlin owns *when* the process may work | bat, res, conc, resp | tokio's size (~0.5 MB) |
| D4 | reqwest + rustls (ring provider) + the OS trust store; one pooled client per process | perf, bat, resp, priv | ring carries C and assembly (builds with the NDK's clang alone) |
| D5 | SQLite (WAL, FTS5) via rusqlite, one row per record; non-destructive import of today's JSON files with a JSON mirror during the transition | bat, rel, perf, intel, priv | ~1.1 MB of bundled SQLite; mirror writes until cutover |
| D6 | JSON (serde) on every boundary; unknown fields always kept | sync, ext, rel | slower than a binary format (irrelevant at Atlas's sizes) |
| D7 | `tracing` with a `Secret<T>` type and a final scrubber; one user-truthful error type | priv, rel, UX, maint | — |
| D8 | Android: Kotlin = platform glue (UI, services, accessibility, overlay, alarms, notifications, mic); UniFFI over JNA; cargo-ndk from Gradle | maint, rel, cap | JNA call overhead (µs); Gradle + cargo builds |
| D9 | Background: JobScheduler for sync (as `SyncJob` today), AlarmManager for reminders, typed foreground services only while something user-visible runs | bat, auto, rel | Android decides the exact timing, not Atlas |
| D10 | Windows: Slint 1.19 (Skia renderer), pure Rust, no webview | res, resp, UX, perf | royalty-free licence requires visible attribution (AboutSlint or badge); less freedom than CSS |
| D11 | C++ only via bindings: llama.cpp (phone's offline model) and sherpa-onnx (wake word, VAD, offline STT, on-device TTS); the PC keeps using Ollama / LM Studio over HTTP | cap, priv, res, maint | ONNX Runtime is ~15 MB per ABI |
| D12 | Strangler migration in 8 phases, each shipping; wire and data compatibility with 0.11 enforced in CI | rel, sync, UX | dual paths (Kotlin fallback, JSON mirror) live for one release each |
| D13 | Tests: fixtures as oracle + property tests + differential tests against the JS + fuzzing + benchmarks + on-device measurement | rel, perf, maint | CI minutes |

Two things that are not the rewrite but should not wait for it (they are the main session's call):

- **The APK carries 187 MB of debug info.** `libllama.so` and `libllama-common.so` ship unstripped ("with debug_info,
  not stripped"): the native libraries are 220.5 MB uncompressed, 33.6 MB stripped; compressed, the APK's native part
  drops from 60.1 MB to 11.7 MB. Stripping them (and dropping the ggml CPU variants the Snapdragon 6 Gen 1 can't use)
  would take the APK from 74.8 MB to roughly 26 MB and cut the installed size by about 187 MB (the app uses
  `useLegacyPackaging`, so the libraries are also extracted on install). See BASELINE.md.
- The emulator runs (smoke, deep rig) execute the arm64-only APK on an x86_64 emulator through ARM translation
  (`libndk_translation.so`). That inflates emulator CPU/RAM numbers and is the most likely cause of the wake word
  engine's known SIGILL there. An x86_64 build for CI only removes it (D8).

---

## 1. Crates and boundaries

```
   Android app (Kotlin)                                      Windows app
          │ UniFFI over JNA                                       │
      atlas-ffi ────────────┐                    ┌─────────── atlas-win  (Slint UI, tray, hotkey,
                            ▼                    ▼                        toasts, UI Automation)
                      atlas-agents  (missions, bots, triggers, autonomy, approvals)
                            │
      ┌──────────────┬──────┴───────┬──────────────┐
      ▼              ▼              ▼              ▼
 atlas-brain    atlas-sync     atlas-voice    atlas-trade
 providers,     sync + link,   STT/TTS, DSP,  Bybit V5,
 KeyRouter,     AES-GCM        wake word      ProjectX
 tools
      │                             │
      └──── opt-in features ────────┴──► atlas-engines  (the only C++: llama.cpp, sherpa-onnx)

 every crate above ──► atlas-core   (types, SQLite store, events, errors, secret-safe logs)
                   └─► atlas-rules  (pure functions, no dependencies, proven by tools/*.json)
```

| Crate | Owns | Depends on | Phase | `unsafe` / C++ |
|---|---|---|---|---|
| `atlas-rules` | every rule the two apps share today (`tools/*.json`: ~2,800 recorded cases in 13 files) | `regex` only | 0–1 | no / no |
| `atlas-core` | record types, SQLite store, migrations from JSON, event bus, errors, logging | — | 2 | no / no (SQLite is C, via rusqlite's bundled build) |
| `atlas-sync` | `sync_push2`/`sync_pull`/`sync_claim`, Device Link relay, the link-code crypto | core, rules | 2 | no |
| `atlas-brain` | providers, KeyRouter, streaming, tool registry | core, rules, engines (phone's local model, opt-in) | 3 | no |
| `atlas-agents` | bots v2 runtime: missions, agents, triggers, budgets, approvals, autonomy | core, rules, brain, sync | 4 | no |
| `atlas-voice` | STT/TTS clients, DSP, wake-word pipeline | core, engines (feature) | 5 | no |
| `atlas-trade` | Bybit V5, ProjectX under the trade rules | core, rules | 6 | no |
| `atlas-engines` | llama.cpp and sherpa-onnx bindings, each behind a feature | — | 5 | **yes / yes** |
| `atlas-ffi` | UniFFI exports for Kotlin; the one `.so` in the APK | all | 0→ | yes (generated) |
| `atlas-win` | the Windows app: Slint UI, tray, hotkeys, toasts, UI Automation, installer glue | all but ffi | 7 | small, Win32 calls |

Changes to the suggested layout, and why:

1. **`atlas-link` is a module of `atlas-sync`, not a crate.** Link uses the same key, the same Supabase transport, the
   same retry/offline rules and the same failure modes as sync. Two crates would mean two places to keep the crypto
   and the wire format compatible with 0.11; one crate means one set of wire tests. (maint +, rel +)
2. **New `atlas-engines` holds every C++ binding.** It is the only crate allowed `unsafe` beyond the generated FFI,
   the only one that needs CMake and the NDK's C++ toolchain, and the only one with third-party native licences.
   Everything else builds and tests in seconds with `cargo test`, which keeps the edit-test loop fast for the agents
   doing the work. (maint +, rel +, ext +)
3. **`atlas-rules` depends on nothing** (not even `atlas-core`): pure functions over strings and JSON, so they also
   compile to WebAssembly and to a fuzz target unchanged.
4. **No separate "types" crate, no "utils" crate, no plugin system.** Extensibility comes from data (tools, providers
   and models described as data in `atlas-brain`, triggers as data in `atlas-agents`), not from dynamic loading.

Boundary rules (checked in review by the debugger agent): no cycles; Kotlin and the Windows UI never contain a rule
that decides something (they collect facts and render answers); a crate's public API takes and returns owned data,
never a lock or a raw pointer.

---

## 2. Runtime choices

### 2.1 Async runtime and threading (D3)

**tokio, multi-thread scheduler with 2 workers on the phone (4 on the PC), a blocking pool capped at 8 threads with a
10 s keep-alive, created once per process and owned by the FFI layer (Android) or `main` (Windows).**

- Idle must be near-zero CPU. tokio parks every worker in `epoll_wait`/IOCP when no task is ready and has no
  periodic tick of its own: an idle core costs 0 CPU and 0 wake-ups. The rule that makes that true is ours: **no
  polling loops anywhere.** Everything is a future woken by I/O, a channel, or a timer for a real deadline. Timers
  that don't need precision (sync debounce, budget resets) are rounded to the second so they coalesce. (bat +, res +)
- On Android the core never holds a wakelock and never schedules its own background wake-ups: while the process is
  frozen or the CPU is suspended, tokio timers simply don't fire. *When* Atlas may run in the background is decided in
  Kotlin with JobScheduler, AlarmManager and foreground services (D9), which call into the core and get a future that
  completes when the work is done. (bat +, auto +: Android's rules are respected instead of fought)
- Why not a single-threaded runtime: one CPU-heavy step (a 50 MB attachment encrypted for sync, a large JSON parse)
  would freeze every chat stream and bot for its duration. Two workers plus `spawn_blocking` for CPU-bound work keep
  streams responsive while costing only two parked threads. (conc +, resp +)
- Why not more workers: the phone's work is I/O-bound (model calls, sync). Many concurrent agents are many futures,
  not many threads; a future costs a few KB. (res +, conc +)
- Why not smol/async-std: the HTTP/TLS stack (hyper, reqwest, rustls) is tokio-native, and async-std is discontinued.

### 2.2 HTTP and TLS (D4)

**reqwest 0.13 (hyper 1, HTTP/2) with rustls, the `ring` crypto provider (`rustls-no-provider` + ring), and
`rustls-platform-verifier` for the OS trust store.**

- One `Client` per process with connection pooling (idle timeout 90 s): a follow-up chat turn or a sync shortly
  after another skips DNS + TCP + TLS, typically 1–3 round trips (100–600 ms on mobile data) and the radio time that
  goes with them. (resp +, bat +, perf +)
- rustls: memory-safe TLS, no OpenSSL to ship or patch. ring instead of aws-lc-rs because ring cross-compiles for
  Android with only the NDK's clang (aws-lc-rs wants CMake and more of the toolchain); ring's AES-GCM and SHA are
  hardware-accelerated on arm64 and x86_64. The same ring is reused for the sync crypto, so there is one crypto
  library in the app. (priv +, maint +)
- Platform verifier: Android's and Windows' own certificate stores (updates, revocation where the OS provides it),
  rather than a CA list frozen into the binary. On Android it needs its small Kotlin component (shipped inside the
  crate as a local Maven repository; Gradle points at it). (priv +, rel +)

### 2.3 Storage (D5)

**SQLite 3 in WAL mode (`journal_mode=WAL`, `synchronous=NORMAL`), via rusqlite with the bundled SQLite (FTS5 on).
One database file per device, one row per record.**

Today the phone keeps its state as whole JSON documents (`atlas-state.json`, `chat.json`, `bots.json`, `botx.json`,
`threads.json`, `library.json`, `trading.json`, …): `Store.edit()` loads the document, changes one thing and rewrites
the entire file, every time. The PC does the same through `host.write`. Cost grows with everything the user has ever
kept, on every tick of a checkbox; reading anything means holding all of it in memory.

| | JSON documents (today) | SQLite WAL (rewrite) |
|---|---|---|
| A one-field edit | rewrite the whole file (O(size)), fsync | one row, appended to the WAL |
| Crash mid-write | AtomicFile: last full write survives | WAL: last committed transaction survives |
| Read one record | parse everything | index lookup |
| Search memory / Log / chats | load all, scan in Kotlin/JS | FTS5 index, milliseconds, on device |
| Concurrent reader + writer | one lock around everything | readers never block the writer |

- FTS5 is also an intelligence feature: the brain can retrieve the five memories and Log entries relevant to a
  message locally, instead of sending a long brief to the model every turn. Fewer tokens is less network, lower
  latency and less of the user's data leaving the device. (intel +, priv +, resp +, res +)
- Rejected: redb / fjall (pure-Rust key-value stores: no query language, no full-text search, far less mileage on
  Android); Room (Kotlin-only, so not shared with Windows); keeping JSON.
- Secrets (API keys, broker keys, vault entries) are **not** in SQLite: they live in Android Keystore-wrapped storage
  and Windows DPAPI (`safeStorage` today), as the phone's broker keys, connections, email and vault already do. The
  phone's model key pool is the exception today (`keys_<service>` in plain app-private SharedPreferences, with backup
  off); the rewrite moves it under the Keystore too. (priv +) The database itself is in app-private storage, which
  Android encrypts per user.

**Schema sketch** (phase 2 writes it as numbered migrations, each in a transaction):
`records(kind, id, body JSON, updated_at, device, deleted, PRIMARY KEY(kind, id))`, `outbox(kind, id, at)` for
unsent edits, `chat_messages(chat_id, seq, body)`, `kv(key, value)` for preferences, `fts_*` external-content tables,
and `meta(schema_version, imported_from, imported_at, import_fingerprint)`.

**Migration with zero data loss:**

1. The first start of a core-backed version opens each legacy JSON file **read-only**. Nothing is renamed, moved or
   deleted.
2. It imports everything in one SQLite transaction, keeping every field it doesn't understand (bodies are JSON).
3. It re-reads what it wrote and compares, per kind, the count and every record's fingerprint (the same
   `canonical()` + SHA-1 that sync already uses). Any difference rolls the transaction back.
4. Only a verified import flips `meta.imported_from`. Until then the Kotlin store keeps running and the failure is
   shown and reported (never a silent fallback).
5. **During the transition the core mirrors every change back into the legacy JSON files** (debounced, atomic
   write), so installing the previous APK over the new one loses nothing. The mirror is removed one release after
   the cutover is declared final.
6. An unreadable legacy file is copied aside (today's `atlas-state.unreadable-*.json` behaviour) and never
   overwritten.
7. CI imports the deep rig's seed states (odd data included) and every fixture state, and checks the round trip.

### 2.4 Serialization (D6)

**serde + serde_json on every boundary**: the Supabase wire format, fixtures, record bodies in SQLite, and record
bodies across FFI. Typed structs for what the core reasons about, with a `#[serde(flatten)] rest: Map<String, Value>`
for the fields this version doesn't know, so a newer device's record passes through an older one untouched (today's
`normalizeBot` contract: "fields this version doesn't know are kept"). No binary format: JSON is already the wire
format, Atlas's records are small, and a second format would be a second thing to keep compatible. (sync +, ext +,
maint +; perf 0)

### 2.5 Logging that never leaks secrets (D7)

- `tracing` everywhere; sinks: logcat on Android, a size-capped rolling file (3 × 5 MB) in `%LOCALAPPDATA%\Atlas\logs`
  on Windows. Release builds log at `info`.
- Secrets are a type, not a convention: API keys, broker keys, the link code, OAuth tokens and vault entries are
  `Secret<String>`, whose `Debug`/`Display` print `[redacted]`; getting the value out is an explicit
  `expose_secret()` that review can find.
- The HTTP layer never logs headers or bodies. Model prompts and replies are never logged.
- A last-line scrubber masks key-shaped strings (`AIza…`, `sk-…`, `sk-ant-…`, `gsk_…`, `Bearer …`, `ATLS-XXXX-…`)
  before anything is written, in case a provider echoes a key in an error body.
- A CI "canary" test plants fake secrets, triggers every error path it can reach and fails if any log line, error
  message or `Debug` output contains them. (priv +, rel +)

### 2.6 Errors the user can trust (D7)

Each crate has its own `thiserror` enum; at the boundary everything becomes one
`atlas_core::Failure { kind, service, retry_after, id }` with `kind` one of: `Offline`, `TimedOut`, `RateLimited`,
`KeyRefused`, `ServiceDown`, `NeedsApproval`, `PermissionDenied(what)`, `NotFound`, `Conflict`, `TooBig`, `Bug`.

- The apps turn a `Failure` into words from one table, the same on both devices; there is no path that shows a raw
  error, JSON or a stack trace, and none that says "done" for something that failed. (UX +, rel +)
- `Bug` carries a short id that also appears in the log line, so "something went wrong (A7F3)" is findable.
- No `unwrap`/`expect` in shipped code (clippy), and the workspace keeps `panic = "unwind"` so UniFFI can turn a
  panic into a Kotlin exception instead of killing the app's process.

---

## 3. Android integration (D8, D9)

### 3.1 Bindings: UniFFI over JNA

UniFFI 0.33 with proc-macros (no UDL file): `#[uniffi::export]` on Rust functions and objects generates Kotlin in
package `com.anjy.atlas.rust`. Records, enums, `Option`, errors, callback interfaces (events from Rust to Kotlin) and
`async fn` (Kotlin `suspend`) are all supported.

- JNA is already in the APK (Vosk uses it), so this adds no new runtime.
- A call costs microseconds; the API is designed so that's irrelevant: one call per user action or per 20 ms audio
  chunk, never per character.
- Rejected: hand-written JNI with the `jni` crate. Faster calls, but every function is written twice by hand, which
  is exactly the drift the rewrite exists to remove.

### 3.2 Building: cargo-ndk from Gradle

Phase 0 (in this branch) wires the core into the **JVM unit tests only**, so the APK is unchanged:

| Gradle task | Runs | Output |
|---|---|---|
| `rustHostBuild` | `cargo build -p atlas-ffi --features bindgen` in `rust/` | `rust/target/debug/libatlas_ffi.so` (host) + `uniffi-bindgen` |
| `uniffiKotlin` | `rust/target/debug/uniffi-bindgen generate --library … --language kotlin` | `app/build/generated/uniffi/kotlin` (test source set) |
| `testDebugUnitTest` | JNA loads the host library (UniFFI's `uniffi.component.atlas_ffi.libraryOverride` property) | `RustCoreTest` runs every consent case through Rust **and** `Crew.kt` |

Phase 1 adds packaging (exact steps):

1. CI: `rustup target add aarch64-linux-android x86_64-linux-android` and `cargo install cargo-ndk --locked`
   (both already exercised by `.github/workflows/rust.yml`).
2. Gradle task `cargoNdk`: `cargo ndk -t arm64-v8a [-t x86_64] -P 33 -o app/build/rustJniLibs build --release
   -p atlas-ffi`; add `app/build/rustJniLibs` to `android.sourceSets.main.jniLibs`; make
   `merge*JniLibFolders` depend on it.
3. Move the generated Kotlin from the test source set to `main`.
4. ABIs: `arm64-v8a` always. `x86_64` only when built with `-Patlas.abis=arm64-v8a,x86_64` (the emulator jobs), so
   the user's APK doesn't grow and the emulator stops running ARM code through translation.
5. Keep the unstripped `.so` as a CI artefact (not in the APK) for symbolicating native crashes.

Today's cross-compile in `rust.yml` (runner NDK r30, API 33): `libatlas_ffi.so` is 1.6 MB for arm64-v8a with its
symbol table still in (consent rule, regex engine, UniFFI runtime). That is the floor the APK grows by in phase 1;
each later phase reports its own growth the same way.

### 3.3 How the Kotlin app calls the core

One `AtlasCore` Kotlin object (application-scoped) opens the Rust `Core` with the app's data directory and device id.
Kotlin calls it from coroutines (`suspend` functions, never on the main thread for I/O), and registers one callback
interface for events (`bot.updated`, `mission.updated`, `approval.needed`, …) that it re-emits as Kotlin `Flow`s for
the screens. The core keeps no state that isn't in SQLite, so process death (OPPO ColorOS kills background apps
aggressively) loses nothing; the outbox and every mission step are idempotent and resume on the next start. (rel +,
auto +)

### 3.4 Background work on Android 14–16

The app targets SDK 35 today (compile 36), so Android 15's rules apply in full and Android 16's quota rules apply to
everyone.

| Work | Mechanism | Why |
|---|---|---|
| "Hey Atlas" listening | foreground service, type `microphone` (as today) | the only way to hold the mic in the background; a microphone service started from the background gets no mic access (since Android 11), the type is mandatory (Android 14), and **Android 15 forbids starting it from `BOOT_COMPLETED`**, so after a reboot listening resumes when the user next opens Atlas or taps its notification |
| The orb overlay | foreground service, type `specialUse` (as today) | an always-on overlay is not any of the typed categories |
| A bot mission running now | foreground service `specialUse` with a visible "Ted is working…" notification, stopped when the mission ends | Android 16 applies job runtime quotas even to jobs running beside a foreground service, so long agent work can't hide in a job |
| Sync soon after an edit | JobScheduler expedited job (`setExpedited`), network constraint | short, quota-friendly; **not** a `dataSync` service (capped at 6 h per 24 h since Android 15 and not startable from boot) |
| Catch-up sync, trigger checks | JobScheduler periodic job (15 min floor; today's `SyncJob`), network constraint | batched with other apps' work by the OS: cheapest possible wake-ups. JobScheduler directly, not WorkManager: WorkManager would add a library and its own database for nothing Atlas needs |
| Reminders and alarms | AlarmManager exact alarms with `USE_EXACT_ALARM` (declared today) | exact time is the feature; the receiver calls `core.on_alarm(id)` inside `goAsync()` |
| Notification replies | `NotificationListenerService` (Kotlin) forwards text to the core | platform API |

Battery: a background job that finds nothing to do should return in under 100 ms of CPU; the deep rig measures it
(`dumpsys batterystats`, `dumpsys jobscheduler`) once phase 2 ships.

### 3.5 What stays Kotlin, and why

Kotlin stays for what only the platform can do, used through the platform's own APIs:

- **The UI** (Views/Activities, the Stoa glass design, the GL orb). Rewriting Android UI in Rust (Slint for Android
  exists) would lose platform accessibility, IME, system dialogs and the existing look, for no resource win: the
  measured app is ~60–90 MB PSS on the CI emulator, most of it ART, the Java heap, code and native allocations that a
  Rust UI would not remove.
- AccessibilityService (phone control), the overlay window, notification listener and replies, AlarmManager /
  JobScheduler / foreground-service lifecycles, permission flows, Intents / share / FileProvider, Android Keystore,
  AudioRecord capture (frames go to Rust), Contacts / Calendar / Location providers, the package installer (updates),
  biometric prompts.
- The rule: **Kotlin gathers facts and executes platform actions; Rust decides.** If a Kotlin function contains an
  `if` about what the user meant or whether something is allowed, it belongs in Rust.

---

## 4. Windows app (D10)

### 4.1 Requirements

A cinematic, voice-first HUD with the glass orb, plus a terminal-style chat view; fluid animation; small idle RAM
and CPU (it runs all day, often hidden in the tray); fast start (it starts with Windows); good text (Nigerian English,
Yoruba diacritics, emoji with skin tones and flags); accessibility (screen readers, keyboard); tray, global hotkey
(Ctrl+Shift+Space today), toast notifications, UI Automation to control the PC, start-with-Windows (`--hidden`),
single instance, installer and updater, code signing; a licence that allows a personal and possibly commercial app.

### 4.2 Candidates (current versions, December 2026)

| Toolkit | Version | Animation | Accessibility | Text / IME / emoji | Licence | Maturity | Windows integration |
|---|---|---|---|---|---|---|---|
| **Slint** | 1.19.1 (Nov 2026) | declarative animations, spring easing and path animation (1.18), animated images (1.19), honours reduced-motion on Windows (1.19) | AccessKit (UI Automation on Windows); screen readers read text inputs (1.18); embeddable MCP server exposes the accessibility tree to AI tools (1.17) | own text stack, IME through winit; colour emoji render with Skia and FemtoVG (spike), but Linux font fallback picked a monochrome font (see 4.3) | GPLv3, or royalty-free for desktop/mobile apps **with attribution** ("AboutSlint" or badge), or commercial | 1.x stable API since 2023, company-backed, releases every ~2–3 months | built-in `SystemTrayIcon` (1.17), frameless windows + `WindowMoveArea` (1.18), backdrop blur (1.19); Skia, FemtoVG, software and experimental Vello renderers |
| iced | 0.14.0 (Dec 2025) | `Animation` API new in 0.14; canvas has no radial gradients or blur: glow and glass need custom wgpu shaders | no AccessKit integration in the 0.14 release notes | cosmic-text: excellent fallback and colour emoji (spike), IME new in 0.14 | MIT | 0.x, breaking changes each release, no release since December 2025 | none built in (tray-icon etc. by hand) |
| egui / eframe | 0.37 | immediate mode: redraws everything each frame while animating | AccessKit | not tested here; its text stack is simpler than the others' | MIT/Apache | mature for tools | by hand |
| Dioxus native / Blitz | 0.8.0-alpha / 0.3.0-beta | CSS | AccessKit | Parley | MIT/Apache | beta, "many bugs and missing features" (README) | by hand |
| Makepad | 1.0 (May 2025) | shader-first, very fast | none found | own stack | MIT/Apache | one stable release, thin docs | by hand |
| GPUI (Zed) | 0.2.2 | good | no screen-reader support found | excellent text | Apache-2.0 | built for Zed, API churn, few general app docs | by hand |
| Xilem / Freya / Floem | 0.4 / 0.6-alpha / 0.2 | — | partial | Parley / Skia | permissive | alpha | by hand |

### 4.3 Spike: the orb in Slint and iced (Linux proxy)

Two ~100-line programs (`docs/rewrite/spike/slint-orb`, `docs/rewrite/spike/iced-orb`): a breathing glow orb, a line
of Nigerian English with Yoruba diacritics and emoji, a button and a text field. Release builds (thin LTO, stripped),
Xvfb 1280×800, measured with `/proc/<pid>/smaps_rollup` after 6 s and CPU over the next 10 s. **This machine has no
GPU: the GL rows run on Mesa's llvmpipe (a CPU rasteriser), whose LLVM JIT alone is ~38 MB PSS, so the software rows
are the fairer comparison of the toolkits themselves.** Windows numbers on the user's laptop are a phase-7 gate.

| Build | Binary | Renderer | Idle PSS / RSS | Idle CPU | Animating PSS | Animating CPU |
|---|---|---|---|---|---|---|
| Slint 1.19.1, FemtoVG only | 14.8 MB | FemtoVG on llvmpipe | 108 / 131 MB | 0.1 % | 121 MB | 81 % |
| Slint 1.19.1, + Skia + software | 24.8 MB | Skia on llvmpipe | 107 / 129 MB | 0.0 % | 197 MB | 27 % |
| (same binary) | | Skia, CPU raster | 21 / 24 MB | 0.0 % | 31 MB | 8.7 % |
| (same binary) | | Slint software renderer | 19 / 22 MB | 0.0 % | 18 MB | 9.5 % |
| iced 0.14.0 (wgpu + tiny-skia) | 9.4 MB | wgpu on GL/llvmpipe | 101 / 123 MB | 0.0 % | 101 MB | 183 % |
| (same binary) | | tiny-skia, CPU raster | 11 / 13 MB | 0.0 % | 11 MB | 96 % |

What the spike showed:

- **Both idle at zero CPU** when nothing animates (Slint's `animation-tick()` and iced's `window::frames()` only
  request frames while used). Atlas's always-visible orb must therefore pause when the window is hidden or occluded;
  both toolkits make that a one-line condition.
- **Animating, Slint redraws only what changed**: 8.7–9.5 % of one core in software for the same orb that costs
  iced 96 %. With a GPU both will be far lower, but the difference in work per frame stays.
- **Looks**: Slint drew the orb with a real radial gradient and a blurred drop-shadow glow in a few lines
  (screenshot `spike/slint-orb.png`); iced's canvas has only linear gradients, so the orb is stacked discs with visible
  banding (`spike/iced-orb.png`) until someone writes a wgpu shader.
- **Emoji**: iced's fallback found Noto Color Emoji for `👍🏾` on its own. Slint drew `👍🏾 ✅ 🔥 🇳🇬` in full colour
  (skin tone and flag included) with both Skia and FemtoVG when the emoji font was named, but its automatic fallback
  on Linux chose a monochrome font for emoji inside ordinary text. On Windows the fallback goes through DirectWrite
  (Segoe UI Emoji); that must be verified on the laptop in phase 7, and the fallback is known: wrap emoji runs in the
  emoji font (a small text-segmentation helper).
- **Size**: iced is smallest (9.4 MB); Slint with Skia is 24.8 MB on Linux (with three renderers, X11, Wayland and
  AT-SPI). A Windows build with Skia only should land around 15–20 MB, against today's 86 MB installer and ~260 MB
  Electron install.

### 4.4 Decision: Slint, Skia renderer

Slint wins on the points that matter most for this app: the HUD's visual language (radial gradients, glow, backdrop
blur, spring animations) is built in; partial redraws make the always-on orb cheap; AccessKit gives Windows screen
reader support and a machine-readable UI tree (useful for the debugger agent's UI tests); the tray, frameless windows
and reduced-motion are built in; it has a stable 1.x API with frequent releases. Skia rather than FemtoVG on Windows
for its text rendering, colour fonts and blur; Skia's CPU raster is the automatic fallback on machines without a
usable GPU.

Costs, stated plainly:

- **Licence**: the royalty-free licence is free for personal and commercial desktop apps **only with visible
  attribution** (the `AboutSlint` widget in About, or the badge). Without it, a commercial licence. GPLv3 is the
  alternative if Atlas is ever open-sourced. Releases already published keep their licence.
- The full GLSL orb shader (today's `orb.frag`) doesn't drop into Slint's element tree; it is drawn through Slint's
  OpenGL underlay or its wgpu texture integration (both documented, both with examples), or rebuilt from Slint
  primitives as in the spike. Phase 7 starts with this as its first prototype.
- iced would have been the choice if accessibility didn't matter and someone were ready to write the HUD effects as
  shaders. It may also return as an option if it ships AccessKit.

### 4.5 Windows integration

| Need | Choice | Note |
|---|---|---|
| Tray | Slint `SystemTrayIcon` | `tray-icon` crate as fallback |
| Global hotkey | `global-hotkey` 0.10 | Ctrl+Shift+Space, as today |
| Toasts with buttons | `tauri-winrt-notification` 0.8 | needs the AppUserModelID the installer's Start-menu shortcut registers |
| UI Automation (PC control) | `uiautomation` 0.25 + `windows` 0.101 (`SendInput`) | the PC equivalent of the phone's AccessibilityService; every write action goes through the same approval rules |
| Start with Windows | `HKCU\…\Run` value with `--hidden` (a few lines of `windows`) | same behaviour as today's `setLoginItemSettings` |
| Single instance | named mutex + named pipe to forward "show" | second launch focuses the first |
| Installer + updater | Velopack | per-user install (no admin), delta updates (smaller downloads); rollback = install the previous full package |
| Code signing | SignPath (free for open-source projects) or Azure Trusted Signing (now Artifact Signing) if the user's country is eligible | until then the installer stays unsigned and SmartScreen keeps warning: **the rewrite does not fix this by itself** |

---

## 5. C++ engines via bindings (D11)

C++ only where it is obviously better than anything in Rust, always through a binding, always behind a cargo feature
in `atlas-engines`.

| Job | Engine | Phone | PC | Why |
|---|---|---|---|---|
| Local LLM (offline backup) | llama.cpp via `llama-cpp-2` (or a thin `-sys` crate over the CMake build already used) | yes | **no**: Ollama / LM Studio over their OpenAI-compatible HTTP, as today (`localhost:11434`, `:1234`) | the PC's models and GPU drivers are the user's own servers; embedding CUDA builds would add hundreds of MB and a CUDA toolchain to CI for nothing |
| Wake word "Hey Atlas" | sherpa-onnx keyword spotting (open-vocabulary, ~3 MB model) | yes | yes | replaces Vosk (10 MB library + grammar model) **only after** `tools/hotword_eval` shows recall at least as good at no more false accepts per hour on the user's recordings |
| VAD, end of speech | sherpa-onnx (Silero VAD) | yes | yes | one runtime for all local speech |
| Offline speech-to-text | sherpa-onnx (Whisper / Moonshine / streaming zipformer ONNX models) | yes | yes | cloud STT stays first (accent robustness is the user's requirement); sherpa-onnx runs Whisper models too, so whisper.cpp would be a second engine for the same job |
| On-device TTS, the designed voice | sherpa-onnx TTS (Kokoro, Kitten, Piper/VITS, Matcha; ZipVoice and Pocket TTS speak in the voice of a reference clip) | yes | yes | the reference is `atlas-voice.wav`, an original designed voice (not a person), so a reference-voice model keeps Atlas's voice on device; quality judged in the voice lab first. **Qwen3-TTS (today's laptop engine, a Python server) is not among sherpa-onnx's supported models**; community ONNX exports of the 0.6B model exist and could run on the laptop through ONNX Runtime directly (the `ort` crate), replacing the Python server, which phase 5 evaluates. Until then the Python server stays |

Builds: sherpa-onnx publishes prebuilt Android (arm64-v8a, x86_64) and Windows (MSVC) libraries including ONNX
Runtime; we link those (pinned by version and SHA-256) instead of compiling ONNX Runtime. llama.cpp is built with
CMake through cargo-ndk's toolchain for Android, **stripped**, with only the CPU variants the target can run. On
Windows nothing C++ is built at all in the default configuration.

What it costs: ONNX Runtime is ~15 MB per ABI, so the APK does not get smaller from the speech switch alone (it
replaces Vosk's ~10 MB); the size win comes from stripping llama.cpp (section 0).

---

## 6. Migration: a strangler, every phase ships (D12)

Principles:

1. **Each phase ends with a release the user installs and uses.** No branch lives for months.
2. **Wire and data compatibility with 0.11 at all times.** Sync records, Device Link messages and the crypto are
   byte-compatible; new record fields are additive; unknown fields survive. CI proves it with cross-implementation
   vectors: records and ciphertexts written by Rust are read by the JS code (node) and vice versa.
3. **Rollback is a reinstall, never a data repair.** Every phase keeps the previous implementation one release long
   behind a switch, and storage keeps a JSON mirror until the cutover is final.
4. **Old and new versions interoperate.** A 0.11 PC with a Rust-core phone (or the reverse) must sync, link and
   approve exactly as two 0.11 devices do; that pairing is a CI job from phase 2 on (Electron app + Rust core
   against a local stand-in for the Supabase RPCs, never the live database).

| Phase | Ships | Proof | Rollback | Size |
|---|---|---|---|---|
| **0** (this) | architecture, workspace, consent rule end to end, CI, baselines | 91 + 19 consent fixture cases in Rust and through UniFFI in Kotlin (against `Crew.kt` too); 150,000 generated messages per CI run identical to crew.js | n/a (no user-facing change) | done |
| **1 Rules** | every fixture-backed rule in Rust; the phone calls Rust through UniFFI; `libatlas_ffi.so` in the APK | all ~2,800 fixture cases in Rust, Kotlin parity tests, a differential test that feeds generated inputs to both Rust and the PC's JS | Kotlin implementations kept one release behind `RustCore.enabled`; a library that fails to load falls back automatically and says so | M–L: ~6–8k lines of Rust incl. tests |
| **2 Storage + sync** | SQLite store, JSON import + mirror, sync and Device Link in Rust on the phone | `sync-fixtures.json`, crypto vectors both ways, import round trips of rig seed states, two-device CI job (0.11 PC JS ↔ Rust phone) | reinstall 0.11.x: its JSON files are current thanks to the mirror; wire format unchanged | L: ~5k |
| **3 Brain** | providers, KeyRouter, streaming, tools on the phone | recorded provider responses (the deep rig's stand-in AI already covers 429/500/503/HTML/malformed/empty/max-tokens), SSE parser fuzzed | per-provider switch back to the Kotlin path for one release | L: ~5–6k |
| **4 Agents** | bots v2 runtime, triggers, autonomy, approvals | `autonomy-fixtures` (1,936 cases), `trigger-fixtures`, `threads-fixtures`, approval canaries (only the user's own words/taps approve) | data format unchanged; switch back to Kotlin runtime | XL: ~7–8k |
| **5 Voice** | DSP, STT/TTS clients, sherpa-onnx wake word (after hotword_eval) | hotword_eval recall / false-accept numbers, end-of-speech tests on recorded audio | Vosk stays in the APK until the new engine wins | L: ~4k + bindings |
| **6 Trade** | Bybit V5, ProjectX in Rust | `trade-fixtures`, then **shadow mode**: Rust computes every decision while Kotlin executes, mismatches reported, for a period the user chooses before Rust executes; demo before LIVE | switch back; LIVE never moves without the user's tap | M: ~2.5k |
| **7 Windows** | the Slint app at feature parity, installed **side by side** with the Electron app; then the Electron updater's next "update" installs it | a feature-parity checklist from `desktop/` and the HUD screenshot suite; RAM/CPU/startup against BASELINE.md on the laptop | Electron app stays installable; data is imported read-only from its profile | XL: ~10–12k (.slint + Rust) |
| **8 Cleanup** | delete Kotlin copies of rules, the JSON mirror, the Electron app | a release with no fallbacks used for two weeks (the app reports fallback use) | previous release | S |

The Electron app keeps its JavaScript rules until phase 7. Drift between it and the phone during phases 1–6 is caught
by the differential test (generated inputs through both the Rust rules and the JS in CI), not by changing the PC app.
Compiling the rules to WebAssembly for Electron is possible (the crate is pure) but only worth it if that test still
lets drift through.

---

## 7. Testing strategy (D13)

| Layer | What | Where it runs |
|---|---|---|
| Fixtures as oracle | every case in `tools/*.json` through the Rust rule (`rust/crates/atlas-rules/tests/fixtures.rs`), reported all at once; the same files keep driving `desktop/test` and `app/src/test`, so three implementations agree | `rust.yml` (Linux, Windows), `check.yml` (Kotlin parity) |
| Fixtures are current | CI regenerates the fixtures from the JS (`node desktop/test/make-*-fixtures.mjs`) and fails if they differ from the committed files: the oracle can't silently go stale | `rust.yml` |
| Property tests | proptest: invariants that must hold for every input (consent: refusal-first messages are never a yes, nothing after the first line or inside quotes counts, `always` implies `yes`; sync: merge is order-independent and idempotent; crypto: decrypt(encrypt(x)) = x) | `cargo test` |
| Differential tests | generated inputs through Rust and the PC's JS (node), outputs compared, until the JS is retired (consent today: 3 × 50,000 generated messages per run, no difference) | `rust.yml` |
| Fuzzing | cargo-fuzz targets for everything that parses outside input: sync record JSON, `decrypt` (must fail, never panic, on any bytes), the SSE stream parser, plan and date parsers, Device Link messages | nightly job, corpus committed |
| Miri | `atlas-rules`, `atlas-core` and the hand-written `unsafe` in `atlas-engines` (pure-Rust parts) | nightly job |
| Lints | rustfmt, clippy "pedantic-lite" (pedantic minus the noisy lints, plus no `unwrap`, no `dbg!`, no `todo!`), `missing_docs`, `deny(unsafe_code)` outside the two FFI crates, all with `-D warnings` | `rust.yml` |
| Benchmarks | criterion (`cargo bench -p atlas-rules`): consent takes ~1 µs per ordinary message, and 0.65 ms for 24,000 characters of "not ok", which takes crew.js 525 ms (its backtracking regexes go quadratic; the `regex` crate is linear by construction). Budgets that fail CI once the numbers are stable | manual, then CI |
| Secret canary | planted secrets must not appear in any log, error or Debug output | `cargo test` from phase 2 |
| On-device measurement | the deep rig's `dumpsys meminfo` per phase, plus cold start (`am start -W`), `dumpsys batterystats` and `procstats` for the `:hotword` process; Windows: the same probe on the laptop | `deep.yml` / manual |

---

## 8. Trade-offs, risks, and what will NOT get better

**What will not get better (or not much):**

- **Chat latency is dominated by the model.** A Gemini or Claude reply takes seconds; Rust saves milliseconds around
  it. Connection reuse and local retrieval (smaller prompts) help at the edges, not at the core.
- **Phone RAM.** The Android app is ~70–85 MB PSS on the emulator, mostly ART, the Java heap, code and graphics. The
  Kotlin UI stays, so Rust replaces only the logic's share; the `.so` adds a few MB of code. Expect roughly the same
  RAM, with fewer GC pauses and less churn, not a smaller number.
- **Android UI smoothness** stays the Kotlin UI's: the rewrite doesn't touch the Views or the GL orb.
- **Network and Supabase round trips** are the same protocol, by design (compatibility).
- **APK size from engines and models**: ONNX Runtime replaces Vosk at a similar size. The big size win (stripping
  llama.cpp) is available today without Rust.
- **Wake-word battery** is dominated by keeping the microphone and a model running; a better engine helps a little.
- **SmartScreen warnings** on Windows stay until the installer is code-signed, which is a paperwork question.
- **Accessibility-driven phone control** is bounded by Android's AccessibilityService, not by the language.

**What will get better, and how much we expect (to be measured against BASELINE.md):**

- Maintainability and reliability: one implementation of every shared rule instead of two (most past bugs were
  phone ≠ PC drift; five of the seven items open in the current debug handoff are the two apps answering the same
  rule differently: Claude 529 handling, thinking-block 400s, the TIME regex, Markdown in values, the long-line guard).
- Windows: today's Electron app is 7 processes and ~395 MB PSS (~810 MB RSS) idle with its window open, ~371 MB with
  only the floating orb (`--hidden`, the start-with-Windows mode), and it never stops animating: 67 % of one core with
  the HUD open and 10–11 % hidden on the Linux proxy, where software GL inflates the GPU process's share (BASELINE.md).
  The native app is one process; the spike's whole window idles at 19–31 MB PSS and 0 % CPU on the same machine. The
  target for phase 7 on the laptop: under 80 MB, 0 % CPU when hidden or occluded, first frame under 300 ms (Electron
  shows its window after ~0.7 s and finishes loading after ~0.95 s here, before any key or chat is loaded).
- Storage I/O and battery: one-row writes instead of whole-file rewrites; search without loading everything.
- Robustness: linear-time regexes (no ReDoS-style freezes), no null/undefined classes of bugs, typed errors.

**Risks:**

| Risk | Mitigation |
|---|---|
| The rewrite takes long and features stall | phases ship independently; the user can stop after any phase and keep a better app |
| Two languages on Android forever, plus Gradle + cargo builds | the boundary rule (Kotlin = facts and platform actions) keeps it narrow; CI builds both on every push |
| UniFFI/JNA quirks on some devices | the phase-1 automatic fallback to Kotlin, reported; JNA has been in the APK since Vosk |
| Data loss during migration | read-only import, fingerprint verification, JSON mirror, reinstall-to-rollback |
| Sync incompatibility with 0.11 | byte-level vectors both ways and a two-version CI job from phase 2 |
| Slint licence or direction changes | published versions keep their licence; the UI layer is thin (all logic in shared crates), so a toolkit swap is the size of `atlas-win`, not of Atlas |
| Slint emoji fallback on Windows | verify first in phase 7; known workaround (explicit emoji font runs) |
| sherpa-onnx KWS worse than Vosk for this voice | switch only on hotword_eval numbers; Vosk stays until then |
| Agents write unsafe or panicking code | `unsafe` denied outside two crates, no `unwrap`, fuzzing, the debugger agent reviews every landing |

---

## 9. Open questions for the main session

1. Strip llama.cpp in the current APK now (independent of the rewrite)?
2. Attribution for Slint's royalty-free licence (an About-page line) acceptable, or GPLv3 (would require licensing
   the repo)?
3. Code signing route for Windows (SignPath OSS application vs Azure Artifact Signing eligibility).
4. Go-ahead to add a CI-only x86_64 ABI for emulator jobs (removes the ARM-translation distortion).
