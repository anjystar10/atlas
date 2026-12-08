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

MEASUREMENTS

## 4. Test evidence

TESTS

## 5. Seeing the pinned NDK in a build log

The Compile check doesn't build the native library, so it can't show the NDK. Two places do:

1. **This branch, already:** the Secret canary workflow builds the debug APK with the core. Its run page summary has
   a "Which NDK built the Rust core" block, and the job fails unless the line names `ndk/29.0.13113456`.
   NDKLINK
2. **The release build (main session):** after dispatching `build.yml` on `main`, run:

   ```
   gh run view <build run id> --log | grep "Atlas NDK:"
   ```

   Expect two lines from the "Build APK" step:

   ```
   Atlas NDK: cargo-ndk builds libatlas_ffi.so with /usr/local/lib/android/sdk/ndk/29.0.13113456 (NDK 29.0.13113456; pinned 29.0.13113456)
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

The release APK isn't debuggable, so the canary reads files as root (`adb root` on the google_apis emulator), not with
`run-as`. On a debuggable APK it uses `run-as`, as in `secrets-canary.yml`.

The sync code is planted only once airplane mode is confirmed. The network returns only after Atlas is force-stopped
and everything planted is deleted (R10), so the canary never touches the live database. The canary deletes Atlas's
data, so it is the last thing the smoke test does with the app.

## 7. The rollback note, and what is left for later

- **Rollback cost (accepted):** after the move, reinstalling 0.12.0 finds no plain keys and no link code. That device
  needs its keys again (added, or shared from the other device by Share My AI Keys) and the link code entered again.
  No plain copy is kept "for rollback". This is in the changelog's notes and abilities.
- **Rollback then forward again:** if the user re-adds keys under 0.12.0 and then reinstalls 0.12.1, the move finds
  both copies. The encrypted one wins (the brief's rule), so keys added only under 0.12.0 are dropped, and a link code
  entered under 0.12.0 is replaced by the older encrypted one.
- **Not this patch (reviewer's R1 note):** `Email.kt`, `Connections.kt`, `Vault.kt` and `Trading.kt` make a new
  Keystore key whenever `getEntry` returns null. On keystore2 that can happen during a passing error, so those stores
  carry the same risk R1 fixed here. Moving them onto `KeyRing` is a small follow-up.
- **The first unlock on a cold start can make the UI thread wait.** `MainActivity` touches Secrets within milliseconds
  of `AtlasApp` starting the unlock. It happens only before the first unlock of a process, never in steady state, and
  the wait is measured above.

## 8. Findings

FINDINGS

## 9. What I could not verify

UNVERIFIED
