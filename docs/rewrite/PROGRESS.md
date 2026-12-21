# Rewrite progress

Where the Rust rewrite stands, phase by phase (plan: ARCHITECTURE.md; baseline numbers: BASELINE.md).

## Phase 0: the workspace and the first rule (done, 113d2db)

`rust/` workspace, `atlas-ffi` (UniFFI), CI (`rust.yml`), consent ported with 150,000 differential cases.

## Phase 1: the shared rules (done)

Every rule the phone and the PC duplicate has one Rust implementation in `rust/crates/atlas-rules`, one module per
rule, ported from the PC's JavaScript and the phone's Kotlin as they were, bugs included. The real bugs found on the
way were fixed in every copy when the fix was small (list below).

How each rule is held to today's behaviour:

- **Fixtures**: the recorded cases in `tools/*-fixtures.json`, which the PC and the phone already had to pass. Rust
  passes every one (`cargo test -p atlas-rules`).
- **Differential**: `tests/js/rules-cases.mjs` generates seeded inputs (odd ones included: unreadable point values and
  limits, malformed schedules, Unicode edge cases), runs them through the PC's JavaScript, and
  `tests/differential_rules.rs` runs the same inputs through Rust (`dispatch::call`, the entry the phone uses) and
  compares. CI runs about 53,500 cases per seed in four zones (America/New_York, Africa/Lagos, Europe/London,
  Australia/Lord_Howe): about 214,000 a run. All agree.
- **Properties** (`tests/properties.rs`): consent; autonomy (high tiers and money never just happen, bots never
  bolder, grants never cover another kind); trade (`fail_closed_by_construction` over arbitrary JSON in the point
  value, every limit, sizes and prices; the stop switch; a record never lifts a stop); globs.
- **Phone**: `RustCoreTest`, `RustCoreRulesTest` and `RustCoreAppRulesTest` call every switched function (now Rust)
  and its old Kotlin copy (`…Kt`) over the fixtures and edge inputs the fixtures don't reach, compare them strictly
  (5 isn't 5.0) and fail if any call fell back to Kotlin. The app's own unit tests for these rules now run through
  Rust too.

| Rule | Rust module | Fixture cases | Differential / seed | Phone calls Rust |
|---|---|---:|---:|---|
| Consent ("yes", "go ahead") | `consent` | 110 | 150,000 (phase 0) | yes |
| Autonomy tiers and grants | `autonomy` | 1,949 | 5,400 | yes (all entry points) |
| Approval categories and modes | `approvals` | in autonomy | 1,000 | yes (BotExtras.Rules) |
| Bot schedules | `schedule` | in triggers | about 2,150 | yes (BotExtras.Rules) |
| Triggers (dedupe, claim keys, slot grid) | `triggers` | 155 | 6,200 | yes |
| Threads and group-chat order | `threads` | 38 | 2,994 | yes |
| Sync plan (kinds, merge, tombstones, untouched profile) | `sync` | 105 | 1,800 | yes |
| Key sharing | `sync` (keys) | | 100 | yes (KeyShare) |
| Trade rules (symbols, LIVE tickets, limits, daily loss, stop switch) | `trade` | 243 | 8,000 | yes |
| When, dates, reminder recurrence | `when` | 92 (with plain) | 8,000 | yes (incl. Engine.nextOcc) |
| Plain speech | `plain` | in when | 1,000 | yes |
| UI shape rows | `uishape` | small_rules | 600 | yes |
| Attachments | `attach` | 81 | 1,800 | yes |
| Browser rules | `browser` | 11 tests | none (no pure JS copy) | yes |
| Bot files | `bot_files` | 10 tests | none (no pure JS copy) | yes |
| Projects | `projects` | 5 tests | 1,800 | PC only |
| Mail text | `mail` | 50 | 3,000 | yes |
| Links | `link` | 16 | 600 | yes |
| Updates and versions | `updates` | 31 | 1,200 | yes |
| Around and the brief | `around` | 19 | 800 | yes (Around, Situation) |
| Bots v2 missions and budgets | `bots` | 248 | 6,400 | yes (Crew) |
| Bot templates | `templates` | 5 tests (bundled templates) | 400 | yes (instantiate) |

132 phone entry points ask the core first. Left in Kotlin on purpose:

- `TradeRules.hmacHex`: the exchange API secret stays out of JSON strings (javax.crypto signs it).
- `BotFileRules.freshName`: it asks the disk whether a name is taken; the core's takes a list.
- `BotFileRules.pageHtml`: it embeds the page spec as org.json writes it; the core would write the same data
  spelled differently (same meaning, other bytes).
- `MailText.friendlyError`: it reads Java exception chains; the PC reads Node error codes. Not one rule.
- `When.parseClock`, `ThreadRules.pairHops` and other helpers that only the switched functions' Kotlin copies use.

### How the phone calls Rust

`RustCore` (app) loads `libatlas_ffi.so` on a background thread at start and exposes `rules_call(rule, json)`, one
JSON entry point shaped like the JavaScript. Each switched Kotlin function asks Rust first and answers from its old
Kotlin copy (renamed `…Kt`) only if the core is missing or a call fails, counting and logging each fallback. Until the
core has loaded, a call on the main thread gets the Kotlin copy, so the UI never waits for the load. The Kotlin copies
stay until phase 8, per the rollback plan in ARCHITECTURE.md.

Packaging: Gradle's `cargoNdk` task builds the core with cargo-ndk for arm64-v8a (`-Patlas.abis=arm64-v8a,x86_64`
adds the emulator ABI). AGP's own strip (`--strip-unneeded`) leaves the symbol table in, so `stripRustLibs` strips it
fully with the NDK's `llvm-strip --strip-all` into `build/rustApkLibs`, which the APK packages. `build/rustJniLibs`
keeps the symbols, and `build.yml` keeps them as the `libatlas_ffi-symbols` artifact. On Android the core reads time
zones from the updatable tzdata APEX (`/apex/com.android.tzdata/etc/tz/tzdata`), as the phone's own `ZoneId` does;
the start-up log line says which file it used.

### Size and speed

Measured by `.github/workflows/rewrite-apk.yml` (run 46814105943, commit c3cca23): the debug APK built the way the
user's is (arm64-v8a), against the same APK from before the rewrite (113d2db), then cold starts on an x86_64 API 34
emulator.

| | bytes |
|---|---:|
| APK before the rewrite | 74,831,298 |
| APK with the core | 76,390,211 |
| **difference** | **+1,558,913 (1.49 MiB)** |
| `libatlas_ffi.so` in the APK (fully stripped) | 2,995,088 |
| the same, compressed in the APK | 1,433,305 |
| with its symbol table (CI artifact only) | 3,974,088 |

First call (JNA, loading the library, the first rule) at start, five cold starts: 190, 210, 142, 314 and 328 ms
(median 210 ms). It happens on the `atlas-core-load` background thread, not the main thread. After that a rule call
is a JNA call plus a JSON round trip; it hasn't been timed on a device yet (on the JVM the 102 comparison tests,
thousands of calls, run in about 2 s). Cold start to the first frame (`am start -W`, TotalTime): 3,489, 2,384, 1,930, 2,055 and 2,884 ms.
That is emulator timing, so treat it as a ceiling, not a phone figure.

### Bugs found and fixed (in every copy where they lived)

- **Trading, fail-open (main session's decision)**: an unreadable or non-positive instrument point value, or an
  account limit that isn't a number, switched that check off (NaN makes "is it over?" false), so an order could pass
  and be counted as covered by a plan. Now refused (`bad_instrument`, `bad_limits`, `unknown_size`) in
  `traderules.js`, `trade.rs` and `TradeRules.kt`; plans and pre-approved limits never cover a value that isn't finite
  and positive. A closing order with an unreadable point value still goes, but never without the user's tap on LIVE.
  17 new fixture cases.
- **Bot budget money gate, fail-open**: an unreadable amount counted as $0 and was allowed (crew.js). Now refused in
  all three.
- **Schedules**: a time without minutes ("7") never ran on the PC; a monthly day 0 crashed the phone's alarm code;
  descriptions showed "undefined"/"NaN". One rule in all three now.
- **Mail**: `&constructor;` decoded to a JavaScript function's source on the PC.
- **Bot files on Windows**: names like `con.csv` are device names. Fixed in all three.
- **Phone crash**: describing a schedule with a weekday outside 1-7 threw; the core answers.
- Found in the port itself (Rust only): float parsing lost the last bit; a glob could exhaust the regex engine; non-ASCII
  case folding; an unknown time zone read as UTC (now an error, so the phone falls back); numbers written as 5.0 for 5;
  the core read Android's frozen tzdata instead of the updatable one. Safety-relevant ones the review caught before
  they shipped: the phone's browser approval read a stringly `"submit": "true"` as false, so "type and submit" went
  without the OK the 0.11 rule asked for; `Number("--0.001")` read as 0.001, so a malformed order size was placed where
  the PC refuses it; approval expiry wrapped round in release builds on a corrupt time (an approval answerable forever);
  a synced record nested a few thousand deep overflowed the stack (an abort no fallback can catch); a stored schedule
  with an hour past any calendar panicked the scheduler on every tick.

Behaviour the phone takes from the PC now (the shared rule is the PC's; each is the stricter or more accurate side):
a tap with typed text but no label is categorised by its text; a risky word next to an accented letter ("épay") counts;
a blank duration is unreadable rather than missing. On input the app never writes (malformed usage records, negative
times, non-string ids) the core answers as JavaScript does; RustCoreRulesTest notes each.

The full list with evidence is in the findings file kept during the rewrite.

## Phase 2 (roadmap M1): store, sync and secrets (in progress)

- **First patch, 0.12.1: AI keys and the sync code encrypted at rest on both devices** (branch `m1-secrets`; brief
  `docs/process/M1-SECRETS.md`, report `docs/process/M1-SECRETS-REPORT.md`). It isn't Rust, by design: the Android
  Keystore and Windows DPAPI are platform APIs, so this is platform glue (`📱 Secrets.kt` + `SecretStore.kt`,
  `💻 secrets.js` in the main process). The Rust core never sees a Keystore key. When `atlas-core` (the SQLite store)
  arrives, it takes secrets through this glue rather than storing them itself. Also M0's NDK pin: the core is always
  built with NDK 29.0.13113456.
- **Follow-up, 0.12.2 (R12): the other secure stores** (branch `fix-keystore-stores`; report
  `docs/process/R12-REPORT.md`). Email, Connections, Vault and Trading on the phone could replace their Keystore key
  during a passing error (0.12.1 review R1) and wrote over files they couldn't open; the PC's vault, trading keys and
  connections could write over what Windows couldn't decrypt. Also platform glue, not Rust: one Keystore glue
  (`📱 KeystoreKeys.kt`, now shared with Secrets.kt) and the keep-aside-and-merge rules (`📱 SealedFile.kt`,
  `💻 sealedfile.js`). File formats unchanged, so the Rust store can import these files later as they are.
