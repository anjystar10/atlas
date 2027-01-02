# Report: M1's first patch (0.12.1): AI keys and the sync code encrypted on both devices, plus M0's NDK pin

Branch `m1-secrets` (from `main` f6ab1c3). Brief: [M1-SECRETS.md](M1-SECRETS.md). Reviewer findings and their status:
`REVIEW.md` on `m1-secrets-review`. The main session releases this: nothing was pushed to `main` or `v08`, and
`build.yml` and `desktop.yml` were never dispatched.

## 1. The audit: every secret Atlas keeps at rest

Before is what 0.12.0 did. Now is what 0.12.1 does.

### Phone (`/data/user/0/com.anjy.atlas`)

| What | Where | Before | Now |
|---|---|---|---|
| AI key pools, every provider plus ElevenLabs | `shared_prefs/atlas_ui.xml` `keys_<id>` | **plain JSON** (the keys themselves) | one `enc1:` AES-256-GCM envelope per pool in `shared_prefs/atlas_secrets.xml`, sealed with a non-exportable Android Keystore key (`Secrets.kt`, `SecretStore.kt`). An empty pool (`[]`, which 0.12.0 saved for every service it looked at) is deleted instead |
| Pre-pool single keys | `atlas_ui.xml` `key_<id>`, `gemini_key` | **plain** (0.12.0 folded them into the pool but never deleted them) | deleted if the pool exists (already folded in); otherwise sealed, then folded into the pool and deleted at first use |
| Sync code, which is also the Device Link code (Link.kt uses `Sync.code`) | `atlas_ui.xml` `sync_code` | **plain** | sealed |
| Share My AI Keys bookkeeping | `atlas_ui.xml` `keyshare_meta` | **plain**. Its `added` map and `seen` list hold **raw keys**; `removed` holds only fingerprints | sealed |
| Share My AI Keys inbox (the other device's records, waiting while sharing is off) | `atlas_ui.xml` `keyshare_inbox` | **plain**, with the other device's **raw keys** in `added` | sealed |
| Remembered voices | `atlas_ui.xml` `atlas_voice_<kind>@<last 6 of key>`, and `eleven_voice` = `<last 6>\|id` | **6 characters of a key**, plain | named by `keyTag` = 12 hex of SHA-256("atlas-voice:" + key); existing entries renamed in place, so no voice is designed again |
| logcat | `Voice.kt` "Gemini voice: key …<last 4>" | **4 characters of a key** in a log line | the fingerprint |
| Email password, connection tokens, trading keys, vault | `email.json`, `connections.enc`, Trading, `vault.enc` | Keystore AES-GCM | unchanged (see the note in §7) |
| `sync-state.json`, `sync-gone.json` | `files/` | no secret: SHA-1 fingerprints of records, positions, presence, and parked rows still encrypted with the sync key | unchanged |
| State, chat, bot jobs and files, journal, Device Link queues (`link_out`, `link_tids`), `hotwordCrash` | `files/*.json`, `atlas_ui.xml` | user content and task text, plus an exception description. No key or code by design: keys only ever go into HTTP headers, and the model never sees one | unchanged |
| Crash and diagnostic dumps | none written by Atlas (tombstones and ANR traces belong to the OS, outside the app's data) | none | none |
| Supabase publishable key | a constant in `Sync.kt`/`Link.kt` | public by design (doesn't count) | unchanged |
| Masked keys in Me → Brain (first 4 + `••••` + last 4) | on screen only | not stored, not logged | unchanged |

`atlas_secrets.xml` is excluded from cloud backup and device-to-device transfer: a copy could never be opened on
another phone.

### PC (`%APPDATA%/Atlas`)

| What | Where | Before | Now |
|---|---|---|---|
| AI key pools | `prefs.json` `keys` | **plain JSON** | `secrets.json` (main process, `desktop/secrets.js`): one `enc:` value per service (`keys.<id>`), encrypted with `safeStorage`, which is DPAPI, for this Windows user |
| Sync code, which is also the Device Link code | `prefs.json` `syncCode` | **plain** | `secrets.json` `syncCode` |
| Share My AI Keys bookkeeping and inbox | `prefs.json` `keyshareMeta`, `keyshareInbox` | **plain, raw keys inside** | `secrets.json` |
| Remembered voices | `prefs.json` `atlasVoiceDesigned@<last 6>`, `elevenVoice` = `<last 6>\|id` | **6 characters of a key** | `voiceKeyTag` (the same fingerprint as the phone's); renamed in place |
| A leftover `prefs.json.tmp` from an interrupted 0.12.0 write | `%APPDATA%/Atlas` | could hold **plain keys** | deleted at the unlock |
| Email, connections, trading, vault | `email.json`, `connections.json`, `trading-keys.bin`, `vault.bin` | `safeStorage` (`enc:`/`raw:`) | unchanged |
| `sync-state.json`, `sync-gone.json` | | no secret | unchanged |
| State, chat, bot files, Device Link queues (`linkOut`, `linkRemoteJobs`, `linkTidsDone`) | | user content and task text, no key or code by design | unchanged |
| The Atlas voice server's token | memory only (passed to the local server on its command line) | regenerated every run, never on disk | unchanged |
| GitHub / Hugging Face / other tokens | | none stored (updates and model downloads are anonymous) | none |
| Crash and diagnostic dumps | none (`crashReporter` isn't started) | none | none |

## 2. What changed

Since the reviewer's R12, the audit also covers a service's own error text. Some services quote the key they turned
down, masked ("Your api key: ****abcd is invalid"). That text reached the chat, a bot job record or logcat.
`KeyRouter.scrubKeys` and `brain.js scrubKeys` now replace any key-shaped token with `[key]` in every `explain()`.

### Phone

**`Secrets.kt` (Android glue) and `SecretStore.kt` (the rules, no Android, so the JVM tests run them)**

- Every secret name goes through `Secrets.get`/`put`. `Store.getString`/`putString` send those names there too, so no
  caller can write one in plain text.
- `KeyRing` and `RingBox`: AES-256-GCM, with a fresh random 12-byte IV picked by the Keystore for every seal. Keys
  live under brand-new aliases (`atlas_secrets_k<time>_<random>`) and are looked up with `getKey`. A key is never
  made over an alias that exists, nor to open with (R1).
- The unlock opens every envelope once per process, into memory. `AtlasApp` starts it off the main thread, in the main
  process only. After that, reads come from memory and writes are sealed on Secrets' own thread.
- The move from `atlas_ui.xml` goes: seal everything → one commit of the envelopes → read each back and decrypt →
  compare → one commit deleting the verified plain copies and the obsolete ones (R8).
- A write the Keystore refuses is kept as `raw1:` + the value, replacing its envelope in one commit (R2). It's sealed
  at the next start, the same strict way: the new envelope waits in `<name>#next` until it's checked.
- An envelope that won't open (after a second try) reads as missing. It is reported, and kept until that value is
  written again.
- If 0.12.0's plain copy sits beside an envelope that won't open, neither copy is used or touched that run (R3).

**Call sites**

- `Providers`: `keysUnreadable(id)`. An empty pool is never saved over keys that couldn't be unlocked
  (`mayReplace`, R7). A key added in their place first tells Share My AI Keys to forget what it saw, outside the
  Providers lock, so the lock order stays KeyShare → Providers. Pre-pool copies are removed once the pool exists (R5).
- `Sync`: the link code goes through Secrets.
- `KeyShare`: its bookkeeping is sealed. A pool that couldn't be unlocked is never observed (`KeyShare.mine`), so
  keys that only look gone are never sent as removed. A share from the other device fills that pool.

**Around them**

- Me → Brain shows "Atlas couldn't unlock a saved key; add it again or share it from your other device." or "Keys
  aren't encrypted on this device: <reason>." Your Devices says the same for the link code.
- Voice and ElevenLabs name remembered voices by `keyTag`, renamed in place by `Voice.retagCaches`, which skips a pool
  that couldn't be unlocked (R9).
- `data_extraction_rules.xml` excludes `atlas_secrets.xml`.

### PC

**`desktop/secrets.js` (main process), behind `store:read`/`store:write` for `prefs.json`**

- The page still reads and writes one `prefs.json`, so `brain.keys(id)`, the save path and `sync.code()` don't change.
  `secrets.json` holds `{ v: 1, values: { name: "enc:…" | "raw:…" } }`.
- The unlock runs at app `ready`, before the window exists, so the page never sees a half-loaded state. It moves
  `prefs.json`'s secrets in the strict order: write `secrets.json`, read it back from disk, decrypt, compare, and only
  then rewrite `prefs.json`.
- A value Windows can't encrypt is kept as `raw:` in place of its envelope, in the same single write (R6). It's sealed
  at the next start through `<name>#next`.
- An unparseable `secrets.json` is moved aside, never deleted. The page can never read or write `secrets.json`.
- `main.js` wires it in, `preload.js` adds `atlasHost.secrets.status()` (names and reasons only), and `secrets.js` is
  in `build.files`.

**The page**

- `store.js` loads the secret status with the prefs.
- `brain.js` guards (R7) and `keyshare.js` guards, as on the phone (`mineOf`, `forgetSeen`).
- `app.js` shows the same Me notices.
- `voice.js`/`speech.js` use the key fingerprint (`voiceKeyTag`, `retagVoices`).

### M0: the NDK pin

`app/build.gradle.kts`:

- `cargoNdk` and `stripRustLibs` use one provider, `atlasNdkHome`: the pinned `android.ndkDirectory` (ndkVersion
  29.0.13113456), or an explicit `-Patlas.ndkHome=<dir>`. The runner's `ANDROID_NDK_HOME` no longer counts.
- `cargoNdk` sets `ANDROID_NDK_HOME` and `ANDROID_NDK_ROOT` for cargo-ndk itself, and fails clearly if the folder is
  missing.
- Both tasks print an `Atlas NDK:` line at `quiet` level, so it shows even with `-q`.

### Tools, docs, versions

- `tools/secret_canary.sh` (new), wired into `tools/smoke.sh`, and `.github/workflows/secrets-canary.yml` (new; a
  debug build of a branch, publishes nothing).
- The smoke and deep rigs' `prefs()` also reset `atlas_secrets.xml`.
- The smoke test reads its link code from Your Devices, since it's no longer in any file.
- `CHANGELOG.json` 0.12.1 (versionCode 30, `released: false`), with notes for the user and abilities for Atlas.
- Versions: `app/build.gradle.kts` 30 / 0.12.1; `desktop/package.json` 0.12.1.
- Docs: `docs/learn/CONCEPTS.md`, `docs/decisions/README.md`, `docs/rewrite/PROGRESS.md`, and the `docs/ROADMAP.md`
  status notes.

## 3. Measurements (emulator, from the canary run)

These come from the Secret canary workflow (`.github/workflows/secrets-canary.yml`): a debug APK (arm64 + x86_64) on
an x86_64 API 34 google_apis emulator. The numbers are Secrets' own log line ("unlocked: N envelopes opened in X
ms"), and `am start -W` TotalTime for the whole launch. The Secrets code was identical in all four runs (only the
canary script changed between them). The last row is the final, passing run.

| Run | Secrets planted | First start: the move | Cold starts 1 / 2 / 3: unlock | Cold-start TotalTime |
|---|---|---|---|---|
| [48172436435](https://github.com/anjystar10/atlas/actions/runs/48172436435) | 3 (no code: the network stayed up) | moved 3, deleted 2 obsolete: **135 ms** | 106 / 27 / 17 ms | 1751 / 1551 / 1591 ms |
| [48175756436](https://github.com/anjystar10/atlas/actions/runs/48175756436) | 4 (with the code) | moved 4, deleted 2: **192 ms** | 75 / 27 / 41 ms | 1720 / 1548 / 1547 ms |
| [49146719165](https://github.com/anjystar10/atlas/actions/runs/49146719165) | 4 | **110 ms** | 34 / 95 / 34 ms | 1611 / 1768 / 1642 ms |
| [49148671065](https://github.com/anjystar10/atlas/actions/runs/49148671065) | 4 | **135 ms** | 60 / 42 / 18 ms | 1722 / 1804 / 1651 ms |
| [49265687498](https://github.com/anjystar10/atlas/actions/runs/49265687498) (`66251d6`, **PASS**) | 4 | **324 ms** | 19 / 48 / 54 ms | 1862 / 1722 / 1802 ms |

So the first unlock, the move, takes about **110–320 ms** on this emulator. A later cold start opens 4 envelopes in
about **20–100 ms**, off the main thread.

- **The UI thread never waited** in any of these starts. `Secrets.waiting()` logs "the UI thread waited N ms" whenever
  the main thread has to wait for the first unlock, and no such line appeared. The unlock runs on AtlasApp's
  background thread and finished before the first screen asked.
- **Steady state:** after the unlock, reads are a `HashMap` lookup. `SecretsTest.afterTheUnlockReadsAndUnchanged
  WritesNeverTouchTheCipher` proves 4,000 reads and an unchanged write make no cipher call.
- **Caveat:** the emulator's Keystore is software, not a phone's TEE or StrongBox. On a real phone each Keystore
  operation costs a few milliseconds more, about 3 to 5 operations per start for a typical setup. Health (M0) will
  show the real number on the user's phone.
- The PC unlock wasn't measured on Windows (see §9). Its cost is one DPAPI call per secret, synchronous, before the
  window opens.

**Canary results across the runs (the Secrets code is the same throughout):**

- **Every run, every planted value:**
  - no file under `/data/user/0`, `/data/user_de/0` or `/sdcard/Android/data` held a planted value or a piece of one;
  - `atlas_secrets.xml` held only `enc1:` envelopes (no `raw1:`): `keys_gemini`, `keys_openai`, `keyshare_meta`, and
    `sync_code` when planted;
  - the empty pool and the folded pre-pool key were deleted, and the lone pre-pool key became the `keys_openai` pool;
  - `atlas_ui.xml` kept no secret name;
  - Me → Brain showed the planted key, masked.
- **Logcat:**
  - 48172436435 and the code-less phases of every later run: 0 hits.
  - 48175756436 found the code's two patterns but couldn't say where from, so logcat is now checked phase by phase,
    with each hit attributed.
  - 49146719165: **0 lines from Atlas in any phase**. The one hit was uiautomator's own `AccessibilityNodeInfoDumper`
    ("Skipping invisible child", which prints the node it skips) while the canary read Your Devices. That is the test
    tool showing the code to the OS. It's reported, not counted, and only in that phase and only from a non-Atlas
    process.
  - 49148671065: 0 hits anywhere.
  - 49265687498 (final): the same single uiautomator line in the code-on-screen phase, and 0 lines from Atlas.
- **The code read back on screen:** it passed in 48175756436, where it ran right after the key check. It missed in the
  two runs that ran it after the three cold starts. Its final place (§6) is right after the key check again, and a
  miss now prints what the last screen showed.
- **The cut-off held:** 5 to 17 failed sync attempts per run, and no request left the app.

**Final run, [49265687498](https://github.com/anjystar10/atlas/actions/runs/49265687498) on `66251d6`: PASS.**

- Airplane mode cut the network, so all four secrets were planted, the sync code included. Each one was moved into an
  `enc1:` envelope; the empty pool and the folded key were deleted.
- No planted value, nor any piece of one, was in any file.
- Me → Brain showed the planted key (masked), and Your Devices showed the planted link code.
- 14 sync attempts failed while Atlas was cut off.
- Logcat: 50,654 lines over 4 phases. 0 lines from Atlas, and only the uiautomator dumper line during the screen
  read, as above.

## 4. Test evidence

- **Phone, `SecretsTest.kt` (25 tests, JVM):**
  - the cipher is `RingBox` itself over software AES keys, standing in for the Keystore behind `KeyRing.Keys`;
  - the files are maps that crash before or after any operation;
  - cases: plain to encrypted; a crash at every step of the move, of a write (refused or not) and of sealing a raw1
    value; both copies; the Keystore refusing (at the move and mid-run); a failed check; envelopes that won't open (kept
    until replaced; a passing error destroys nothing); a Keystore that wrongly says "no key" (R1) or throws; an
    unexpected error in the unlock; the R8 resurrection case; Share My AI Keys never reading unreadable keys as removed;
    `Providers.mayReplace`; voice tags; error scrubbing;
  - no secret in any log line, problem or error, even when the cipher's errors quote data.

  They run in every Compile check, and with counts in the Secret canary workflow's summary. All 25 are new, so they
  fail before this patch (they don't compile). The R2, R3 and R8 cases were written to fail on the code they fixed.
- **PC, `desktop/test/secrets.test.mjs` (21) and `secrets-renderer.test.mjs` (6), node:**
  - a stand-in `safeStorage` (real AES-GCM; can be unavailable, refuse, fail to decrypt, quote data), and a file system
    that stops after any write;
  - the same cases as the phone, plus R6 and R13, a damaged `secrets.json`, the page never seeing a half-loaded state,
    a key added on the page landing sealed, and the keyshare/brain guards.

  Mutation checks: removing the keyshare `list()` guard, the `forgetSeen` call or the `brain.js` empty-pool guard
  fails these tests. Running the R2/R3 tests against the previous `secrets.js` fails them.
- **`npm test` in `desktop/`:** 284 pass, including `packaging.test.mjs` (`secrets.js` is in `build.files`) and the
  existing sync and keyshare tests and fixtures, unchanged.
- **Sync and KeyShare wire compatibility:**
  - the pool API, the sync record format and what KeyShare puts on the wire are unchanged;
  - `sync.e2e.mjs`, `logic.test.mjs`'s keyshare fixture cases, `SyncPlanTest` and `RustCoreAppRulesTest` pass
    unchanged;
  - a 0.12.0 device and a 0.12.1 device exchange exactly the same records.
- **Emulator, the secret canary:** §3 and §6. Final run
  [49265687498](https://github.com/anjystar10/atlas/actions/runs/49265687498): PASS.
- **CI on the final code (`66251d6`):**
  - Compile check: [49265687565](https://github.com/anjystar10/atlas/actions/runs/49265687565), green;
  - Secret canary: [49265687498](https://github.com/anjystar10/atlas/actions/runs/49265687498), green;
  - the DONE commit after it changes only this report.

## 5. Seeing the pinned NDK in a build log

The Compile check doesn't build the native library, so it can't show the NDK. Two places do:

1. **This branch, already:** the Secret canary workflow builds the debug APK with the core. Its run page summary has
   a "Which NDK built the Rust core" block, and the job fails unless the line names `ndk/29.0.13113456`.
   Run [48172436435](https://github.com/anjystar10/atlas/actions/runs/48172436435) printed:

   ```
   Atlas NDK: cargo-ndk builds libatlas_ffi.so with /usr/local/lib/android/sdk/ndk/29.0.13113456 (NDK 29.0.13113456-beta1; pinned 29.0.13113456)
   Atlas NDK: stripping libatlas_ffi.so with /usr/local/lib/android/sdk/ndk/29.0.13113456/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip
   ```

   The NDK's own `source.properties` names that package's revision `29.0.13113456-beta1`. That is the package the
   project pins (`ndkVersion = "29.0.13113456"`, installed as `ndk;29.0.13113456` by every workflow). The pin decides
   which folder is used; the line just reports what that folder says it is.
2. **The release build (main session):** after dispatching `build.yml` on `main`, run:

   ```
   gh run view <build run id> --log | grep "Atlas NDK:"
   ```

   Expect two lines from the "Build APK" step:

   ```
   Atlas NDK: cargo-ndk builds libatlas_ffi.so with /usr/local/lib/android/sdk/ndk/29.0.13113456 (NDK 29.0.13113456-beta1; pinned 29.0.13113456)
   Atlas NDK: stripping libatlas_ffi.so with /usr/local/lib/android/sdk/ndk/29.0.13113456/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip
   ```

   The step's environment still has the runner's `ANDROID_NDK_HOME` (r27d); the line proves it lost. The lines appear
   only when `cargoNdk` actually runs, which it does on CI's fresh checkout. If the build retries, the first attempt
   has them.
3. `rust.yml`'s own Android build check is a separate `cargo ndk` call outside Gradle. It deliberately uses the
   runner's NDK (`ANDROID_NDK_LATEST_HOME`) as a compile check and never ships. It's unchanged; pin it too if you want
   that check to match the APK exactly.

## 6. The secret canary on the release branch

`tools/smoke.sh` runs `tools/secret_canary.sh` at its end, so `smoke.yml` runs it on the exact APK users get, right
after `build.yml` on `main`. Where to look:

- the run's log ("== canary:" lines);
- the `smoke-results` branch: `results/canary.txt`, and "secret canary: pass/fail" in `results/steps.txt`.

A failed canary fails the smoke run (`RESULT: NO CRASHES, BUT THE SECRET CANARY FAILED`).

How logcat is judged: every buffer, saved phase by phase, and every hit printed with its phase, process and tag
(values masked). Any line from one of Atlas's processes fails, in any phase. The single exception: a line from
another process while uiautomator reads the planted code off Your Devices. On this emulator, that is uiautomator's own
`AccessibilityNodeInfoDumper` printing a node it skips. That is the test showing the code to the OS, not Atlas
logging it. It is reported, not counted.

**Corrected on 2027-01-02 (LIVE-R6):** this said that the published APK isn't debuggable. That was wrong: every published APK up to
0.12.6, and the test builds up to version code 36, were debug builds, so the canary always read the files with `run-as`. It
reads them as root (`adb root` on the google_apis emulator) on a release build, which `build.yml` and `secrets-canary.yml` make
since `phone-release-build` (`docs/process/PHONE-RELEASE-BUILD.md`).

The sync code is planted only once airplane mode is confirmed. The network returns only after Atlas is force-stopped
and everything planted is deleted (R10), so the canary never touches the live database. The canary deletes Atlas's
data, so it is the last thing the smoke test does with the app.

## 7. The rollback note, and what is left for later

- **Rollback cost (accepted):** after the move, reinstalling 0.12.0 finds no plain keys and no link code. That device
  needs its keys again (added, or shared from the other device by Share My AI Keys) and the link code entered again.
  No plain copy is kept "for rollback". This is in the changelog's notes and abilities.
- **Rollback then forward again (product decision, R13):** on the PC the installer keeps the data, so 0.12.0 can
  write keys and a link code to `prefs.json` after the move. 0.12.1 never writes a secret there, so a plain value
  that *differs* from its envelope can only be 0.12.0's, and is the newer one. It is sealed in place, and a key pool
  keeps the keys of both. Equal copies (a crash during the move) keep the brief's rule: the plain copy goes. This
  refines the brief's "the verified encrypted one wins": taken literally, it would silently put the PC back on an old
  link code, and it would stop syncing with the phone. On the phone the literal rule stands: a release APK can't be
  downgraded without wiping the data, and `atlas_ui.xml` is never written after the move.
- **Not this patch (reviewer's R1 note):** `Email.kt`, `Connections.kt`, `Vault.kt` and `Trading.kt` make a new
  Keystore key whenever `getEntry` returns null. On keystore2 that can happen during a passing error, so those stores
  carry the same risk R1 fixed here. Moving them onto `KeyRing` is a small follow-up.
- **The first unlock on a cold start can make the UI thread wait.** `MainActivity` touches Secrets within milliseconds
  of `AtlasApp` starting the unlock. It happens only before the first unlock of a process, never in steady state, and
  the wait is measured above.

## 8. Findings

All 13 of the debugger's findings are answered (REVIEW.md on `m1-secrets-review`, last reviewed `486d2d6`). None was
rebutted.

| Id | Severity | Finding | Answer |
|---|---|---|---|
| R1 | high | a passing keystore2 error could make Atlas replace the Keystore key (`getEntry`/`containsAlias` lie) | fixed in `eda8e7d` (`KeyRing`: `getKey`, new aliases only, open with every key) |
| R2 | medium | a crash inside the phone's refused-write fallback could let an older envelope win | fixed in `eda8e7d` (`raw1:` replaces the envelope in one commit) |
| R3 | low | one failed open at the move overwrote an envelope that may only have hiccupped | fixed in `eda8e7d` (neither copy used or touched that run) |
| R4 | low | the move sealed every empty pool (19 Keystore opens per start) | fixed in `eda8e7d`, and `2a9eccb` (2 commits at the move) |
| R5 | low | pre-pool key copies stayed forever | fixed in `eda8e7d` |
| R6 | medium | the PC's R2 | fixed in `ab1b111` (`raw:` in place in `secrets.json`) |
| R7 | low | the empty-pool guard wasn't tested | fixed in `f4cf688` (renderer test; `Providers.mayReplace` tested; the phone call site needs a Context, which the reviewer accepted) |
| R8 | low | a crash between two obsolete deletions could bring back a removed key | fixed in `2a9eccb` (one commit) |
| R9 | low | the voice retag deleted voices of a pool that only read empty | fixed in `2a9eccb` |
| R10 | medium | the canary turned the network back on while Atlas held the planted code | fixed in `2a9eccb` (stop, delete, check, then network), before any run reached an emulator. The first canary run was cancelled during its build when R10 came in |
| R11 | low | the 0.12.1 notes claimed too much and missed phone-to-phone transfer | fixed in `6ab3a96` |
| R12 | low, pre-existing | a service's "wrong key" text could echo part of the key into chat, sync and logs | fixed in `6ab3a96` (`scrubKeys` on both devices) |
| R13 | medium | PC rollback then forward dropped what 0.12.0 wrote and reverted the link code | fixed in `486d2d6` (a differing plain value is newer; pools keep both); a product decision, see §7 |

## 9. What I could not verify

- **Windows itself.** Nothing ran on Windows here: not DPAPI, not the NSIS installer, not the real Electron main
  process. The PC store's rules are tested in node with a stand-in `safeStorage`. `main.js`'s wiring (`store:read` /
  `store:write` / `secrets:status`, the unlock at `ready`) was checked by reading it and by `packaging.test.mjs`. The
  first real run will be the user's PC after release (or `desktop.yml` plus a manual install).
- **A real phone's Keystore.** Only the emulator's software Keystore ran. A TEE, StrongBox or OEM keystore quirk, and
  real keystore2 error behaviour (R1's lying lookups), weren't exercised on hardware: R1's fix is tested with
  stand-ins that lie and throw. The unlock time on a real phone isn't measured.
- **The release smoke run.** The canary in `smoke.sh` runs only after `build.yml`, which I may not dispatch. Its
  root-mode path hadn't run when this was written, and not after releases either, because the published APK was a debug
  build (corrected on 2027-01-02, LIVE-R6). It first ran on `phone-release-build`: `docs/process/PHONE-RELEASE-BUILD.md`.
  - The firewall fallback (an `iptables` rule on Atlas's user id, used when airplane mode leaves a network up) has
    never been needed: the emulator kept a network up only in the first run, before the fallback existed.
- **Real 0.12.0 → 0.12.1 upgrades.** The canary plants 0.12.0's layout by hand (`atlas_ui.xml` as 0.12.0 writes it)
  rather than installing 0.12.0 and upgrading. The PC's upgrade was simulated in node.
- **Two-device sync and KeyShare across versions on real devices.** Not run. The wire format is unchanged, and the
  existing e2e tests pass unchanged; that is the proof the brief asks for.
- **Secrets in the separate `:hotword` and `:brain` processes.** They never touch secrets, which I checked by
  reading the code, so the unlock is started only in the main process.
