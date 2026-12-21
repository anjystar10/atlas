# REVIEW: roadmap M1 first patch (0.12.1), branch `m1-secrets`

Independent review by the debugger agent of the builder's work on `m1-secrets` against
`docs/process/M1-SECRETS.md`, `docs/process/REWRITE.md` and `docs/ROADMAP.md` §2.
Only the debugger edits this file.

Severity: **high** = loses a key/data, leaks a secret, crashes, breaks sync, or violates a ROADMAP §2 rule;
**medium** = wrong in a realistic case; **low** = style/clarity.

Status values: `open` / `fixed in <sha>` / `rebuttal accepted` / `rebuttal rejected: why`.

## Commits reviewed

- `e2af54f` M0 NDK pin (`app/build.gradle.kts`). No findings. Checked: AGP 8.13.2's NDK locator ignores
  `ANDROID_NDK_HOME`, so `android.ndkDirectory` is `$ANDROID_HOME/ndk/29.0.13113456`. cargo-ndk 4.1.2 (the version CI
  installs) takes the first of `ANDROID_NDK_HOME`, `ANDROID_NDK_ROOT`, `ANDROID_NDK_PATH`, `NDK_HOME`
  (`src/cli/mod.rs` `derive_ndk_path`), and the task now sets the first two explicitly. `highest_version_ndk_in_path`
  finds no semver-named children inside an NDK root, so it keeps the given path. `stripRustLibs` uses the same
  provider. The `Atlas NDK:` line only prints when `cargoNdk` actually runs (not when it is UP-TO-DATE). That's fine on
  CI's fresh checkout. The Compile check never runs `cargoNdk`, so only a dispatched build proves it.
- `31279cf` Phone: `Secrets.kt` / `SecretStore`, Store routing, backup rules. Findings R1–R4.
- `5998ce6` Phone: Providers, Sync and KeyShare use Secrets. Finding R5.
  Checked and fine:
  - the wire format is unchanged (KeyShare records, Sync payloads);
  - the lock order is KeyShare → Providers → SecretStore, with no reverse path;
  - garbage, empty, truncated and `enc2:` envelopes read as unreadable and are kept (my H5);
  - an empty `sync_code` from a 0.12.0 unlink moves (H6);
  - concurrent puts end with disk equal to memory (H3);
  - a crash after the writer's envelope write keeps the newest value (H7);
  - KeyShare never reads a lost pool as removed, and `take()` refills it from the other device;
  - the Keystore picks the IV (`c.iv`, randomized encryption required), so there's no caller-IV crash on a device;
  - only the main process unlocks.

  My hostile tests are in `/home/claude/work/m1-scratch/phone/Hostile.kt` (outside the repo). They compile the
  extracted `SecretStore` with kotlinc.
- `66ba758` PC: `secrets.js`, main.js routing, preload, `build.files`. Finding R6.
- `800747c` PC page: store/brain/keyshare guards, Me notices, renderer test. Finding R7.
  - `npm test` at `800747c`: **276/276 pass** locally (257 on main + 19 new).
  - `secrets.js` is in `build.files`. `store:read`/`store:write` refuse `secrets*`.
  - The unlock runs at `whenReady` before `createMain()`, and `readPrefs` unlocks if called first, so the page never
    sees a half-loaded prefs object: the `no keys` flash can't happen.
  - The only writer of `prefs.json` is `store.js` `savePrefs`. The wire format is unchanged. The existing sync and
    keyshare tests are unchanged.
  - My hostile tests in `/home/claude/work/m1-scratch/pc/hostile.mjs` pass for:
    - PCH2: unreadable envelopes survive unrelated writes;
    - PCH3: no plain copy in any file of the data folder after the move, including a leftover `prefs.json.tmp`.
  - The PC already retries an open before moving a plain copy over an envelope (cf. R3).
- `eda8e7d` Phone fixes for R1–R5 (`SecretStore.kt`, `KeyRing`, `RingBox`, raw1, `#next`, obsolete values). All five
  are fixed. My phone tests H1–H7 all pass. I also added keystore2-faithful tests:
  - N1: `aliases()` returns `[]` on an error, as `listBatch` swallows it (AOSP `AndroidKeyStoreSpi.java:1115-1123`).
    Envelopes are unreadable for that run and a write adds a second key; nothing is lost, and both generations open the
    next run.
  - N2: `getKey` throwing makes no key; the write becomes raw1 and is sealed at the next start.
  - N3 fails: see new finding R8.
- `ab1b111` PC fixes (`raw:` in place, `#next`, the stuck plain copy). R6 is fixed.
  - My crash sweep `/home/claude/work/m1-scratch/pc/hostile2.mjs` crashes before and after each fs step of a refused
    and of a normal page save (60 points). It asserts that whatever newer value reached the disk wins.
  - It fails 4/60 on `800747c` and passes 60/60 on `ab1b111`. `npm test` is 279/279.
- `4caa346` Voice caches named by a SHA-256 key fingerprint instead of the last 6 characters of the key; the Voice.kt
  log line no longer prints the last 4. This was a real leak the builder found; the fix is good. New finding R9.
- `f4cf688` Secret canary (`tools/secret_canary.sh`, `secrets-canary.yml`), rig resets, R7 tests.
  - R7 is fixed: deleting `brain.js`'s guard now fails a renderer test.
  - The workflow signs with a throwaway key, has `contents: read`, publishes nothing and uses no repository secrets.
  - New finding R10.
- `2a9eccb` Fixes for R8, R9, R10.
  - R8: one `putAll` and one `removeAll` at the move. My N3 now passes in both orders, and H2 counts 2 `commit()`s at
    the first start (it was 23).
  - R9: `retag` takes null for an unreadable pool.
  - R10: cleanup force-stops Atlas and deletes the planted state, and only then turns the network back on, and only if
    no `sync_code` is left. Logcat is collected before every clear.
  - All of my H1–H7 and N1–N3 tests pass.
- `c048662` 0.12.1 changelog, versions and docs.
  - Versions are consistent: `versionCode 30` / `0.12.1`, `desktop/package.json` and its lock at 0.12.1, and
    `released: false`.
  - `desktop/package.json` was only reformatted (semantically equal apart from `version`; checked).
  - The decision log and CONCEPTS entries match the code. New findings R11, R12.
- `6ab3a96` Fixes for R11 and R12, plus the first version of `docs/process/M1-SECRETS-REPORT.md`.
  - `scrubKeys` sanity-checked on the real DeepSeek, OpenAI and xAI wordings; `risk-free` and `press_keys` are left
    alone.
  - The report still has the placeholders MEASUREMENTS, TESTS, NDKLINK, FINDINGS and UNVERIFIED.
  - The Secret canary workflow hasn't completed a run yet: the runs for `f4cf688`, `2a9eccb` and `c048662` were
    cancelled by `cancel-in-progress` when the next commit landed.
  - New finding R13, from the report's §7.
- `486d2d6` R13 fix, plus unlock hardening on both devices.
  - My `r13.mjs` now prints `gemini = FAKE-NEW,FAKE-OLD | syncCode = ATLS-NEW0-…`.
  - The crash sweep PCH1b passes 60/60, my phone H1–H7 and N1–N3 all pass, and `npm test` is 284/284.
  - I checked that 0.12.1 can't itself create a plain copy that differs from an envelope that opens:
    - a stuck copy exists only beside an envelope that won't open, and any page write of that name removes it;
    - `readPrefs`' new `extra` covers only names this run holds nowhere else.
  - So "different means newer" holds. The pool union can bring back an old key that was revoked. That's harmless: it
    is marked bad on its first 401.

## Findings

### R1 (high): a passing keystore2 error can make Atlas replace the Keystore key, losing every saved key and the link code
- **Where:** `31279cf` `app/src/main/java/com/anjy/atlas/Secrets.kt:134-135` (`KeystoreBox.key`).
- **Reasoning:** the guard "never re-made over an existing alias" depends on `getEntry` and `containsAlias` telling the
  truth. On Android 12+ (keystore2; minSdk is 33) they don't:
  - `AndroidKeyStoreSpi.engineContainsAlias` is `getKeyMetadata(alias) != null`. `getKeyMetadata` catches **every**
    `android.security.KeyStoreException` and returns null, logging only when the code isn't `KEY_NOT_FOUND`. Source:
    AOSP `frameworks/base` `keystore/java/android/security/keystore2/AndroidKeyStoreSpi.java:161-177, 1132-1138`
    (mirror commit 1cdfff5).
  - `AndroidKeyStoreSpi` doesn't override `engineGetEntry`. The inherited `KeyStoreSpi.engineGetEntry` starts with
    `if (!engineContainsAlias(alias)) return null;` (OpenJDK `KeyStoreSpi.java:502`, kept in Android's ojluni copy).
  - So during a keystore2 error such as `SYSTEM_ERROR`, a busy backend or a database read failure, line 134 gets null
    and line 135's `containsAlias` gets false. With `create = true`, Atlas calls `generateKey()` on the same alias.
    keystore2 rebinds the alias to the new key, and the old one is garbage-collected.
  - Every envelope sealed before (all pools, `sync_code`, the KeyShare bookkeeping) is then permanently unreadable.
- **When it can happen:** any seal before `key` is cached in the process. That includes the migration at unlock, and
  the first automatic write after an unlock whose opens failed. For example, `KeyShare.list()` rewrites
  `keyshare_meta` on every sync. If the opens at that start failed for the same passing reason, `key` was never
  cached.
- **Severity:** high. This is the "transient Keystore error destroys keys" case the brief (§5) and the module doc say
  can't happen. I can't fault-inject keystore2 here; the path is read from AOSP source.
- **Fix:** look the key up with `ks.getKey(ALIAS, null)`, which is truthful.
  - `AndroidKeyStoreProvider.loadAndroidKeyStoreKeyFromKeystore` (`AndroidKeyStoreProvider.java:400-418`) returns null
    only for `KEY_NOT_FOUND`. `engineGetKey` maps that to null and rethrows every other error.
  - Create a key only on a real null. Treat a thrown error as "not available now" (fail the seal, keep plain, flag).
  - Better still, never `generateKey` on an alias that sealed existing envelopes. If the key is truly gone, make a new
    alias (`atlas_secrets_v2`…) and record which alias sealed each envelope, so nothing is ever overwritten.
  - Add a JVM test with a fake `Box`/key source whose lookup returns "absent" during an error. It should fail on the
    current logic.
- **Note for the main session (not this patch):** `Email.kt:141-148`, `Connections.kt:76-82`, `Vault.kt:52-58` and
  `Trading.kt` generate a new key whenever `getEntry` returns null, without even the `containsAlias` check. That's the
  same keystore2 behaviour, so it's a pre-existing risk to those stores.
- **Status:** fixed in `eda8e7d`. Lookups use `getKey`, keys are only ever made under a new alias, and opening tries every key. Verified with keystore2-like stand-ins (N1, N2).

### R2 (medium): a crash inside the write fallback loses the newest value (the older envelope wins)
- **Where:** `31279cf` `Secrets.kt:322` (`persist`, fallback branch: `plain.put(name, value); sealed.remove(name)`).
- **Reproduction:** my H1.
  - Migrate `keys_gemini=[OLD]`. The Keystore then refuses a seal, and `put("keys_gemini", "[OLD,NEW]")` takes the
    fallback.
  - Crash after `plain.put` and before `sealed.remove`. On disk: plain `[OLD,NEW]` plus the older envelope `[OLD]`.
  - At the next start, `moveOut` sees both copies, the envelope opens and wins, and the plain `[OLD,NEW]` is deleted.
    The key the user just added is gone.
  - The rule "both copies: the envelope wins" is only safe if the plain copy is never newer, and this branch makes it
    newer across two separate files.
- **Fix:** make the fallback one atomic write in one file.
  - Put the fallback value into `atlas_secrets.xml` itself, under the same name with a `raw1:` prefix (the PC's
    `enc:`/`raw:` convention). Then one `commit()` replaces the envelope.
  - The unlock treats `raw1:` as "kept in plain text" and reseals it.
  - Keep the raw value unencoded (not base64), so the secret canary still sees an honest plain copy.
  - `atlas_ui.xml` is then only ever read for the one-time move from 0.12.0.
  - Add H1 to SecretsTest: crash before and after each op of the writer path, not only the migration path.
- **Status:** fixed in `eda8e7d` (raw1 replaces the envelope in one commit; H1 passes).

### R3 (low): one failed open in `moveOut` overwrites an envelope that may only have hiccupped
- **Where:** `31279cf` `Secrets.kt:271` and `280`.
- **Reasoning:** when both copies exist, `moveOut` tries the envelope **once**. Step 2 tries twice for the same
  reason. If that one try fails, the plain value is sealed **over** the envelope.
  - Brief §5: "never delete the unreadable envelope silently … so a transient Keystore error can't destroy keys."
  - It loses data whenever the plain copy is stale. Reproduction (my H4): an envelope holds the newer
    `ATLS-NEW1-…`, and a plain `ATLS-OLD1-…` is left over because an earlier refusal's `plain.remove` didn't land.
    With one passing open error at the next start, the stale code overwrites the newer envelope.
  - This needs two earlier faults, hence low.
- **Fix:** retry the open as in step 2. If it still won't open, use the plain value in memory, keep it plain and
  flagged, and leave the envelope untouched until a later start. Overwriting is only safe once the open failure is
  known to be permanent (e.g. R1's "key truly gone").
- **Status:** fixed in `eda8e7d` (an envelope that won't open is never written over at the unlock; H4 passes).

### R4 (low): the migration seals 15 empty pools, so every start costs 19 Keystore opens and the UI thread waits for them
- **Where:** `31279cf` `Secrets.kt:252` (every plain secret name is moved, including `keys_<id>` = `"[]"`). The wait
  is in `waiting()` (`Secrets.kt:102-109`).
- **Reasoning:** 0.12.0's `Providers.keys()` saved `"[]"` for every service it looked at (`active()`, `fallbacks()`
  and `KeyShare.list()` look at all of them).
  - With a 0.12.0-shaped seed (15 built-in plus ElevenLabs pools, one with a key, plus `sync_code`, `keyshare_meta`
    and `keyshare_inbox`), my H2 counts:
    - the first start: 19 seals, 19 opens and 38 `commit()`s;
    - every later start: 19 Keystore opens.
  - `MainActivity.onCreate` → `render()`, and `onResume` → `Sync.syncSoon` → `linked` → `Secrets.get`, touch Secrets
    on the main thread within milliseconds of `AtlasApp` starting the warm-up. So the main thread waits on
    `SecretStore.lock` for the whole unlock at every cold start.
  - The emulator's software Keystore will understate this compared with a TEE phone.
- **Fix:**
  - At the move, don't seal a `keys_<id>` whose value is `"[]"`. Delete it **together with** that id's legacy names
    (`key_<id>`, `gemini_key`); otherwise a deleted pre-pool key would be folded back in by `keys()`, since `raw` is
    then null.
  - Optionally, cut the unlock to one Keystore operation: one envelope for the whole map, or a Keystore-wrapped data
    key.
  - Report the first-unlock and later-unlock times with a 0.12.0-shaped seed.
- **Status:** fixed in `eda8e7d` (empty pools and folded pre-pool keys are deleted, not sealed). H2 now counts 4 envelopes: 4 seals + 4 opens at the move and 4 opens per later start. What's left: the move still does 23 separate `commit()`s (each a full XML rewrite + fsync) at the first start; R8's fix covers that.

### R5 (low): pre-pool key copies stay forever on upgraded phones (the commit message says they're removed)
- **Where:** `5998ce6` `app/src/main/java/com/anjy/atlas/Providers.kt:162-166`.
- **Reasoning:** `key_<id>` and `gemini_key` are removed only when the pool doesn't exist (`raw == null`).
  - 0.12.0 folded them into `keys_<id>` and never deleted them. So on most upgraded phones both exist, the unlock
    moves `gemini_key` into its own envelope, and `raw != null` means it is never removed.
  - That includes after the user deletes that key from the pool. A deleted, maybe rotated or leaked, key then stays on
    disk (encrypted), in contrast to "its own copy removed" in the commit message.
- **Fix:** in `keys()`, when `raw != null`, remove any legacy names. The pool is authoritative and the legacy names are
  never read again, so this is safe.
- **Status:** fixed in `eda8e7d` (pre-pool names removed whenever the pool exists).

### R6 (medium): PC: a crash inside the refused-write fallback loses the newest value (the same bug as R2)
- **Where:** `66ba758` `desktop/secrets.js:208` then `:211` (`writePrefs`).
- **Reasoning:** when Windows refuses to encrypt, line 208 first renames a `prefs.json` holding the **newer** value in
  plain text. Only then does line 211 drop the older envelope from `secrets.json`. A crash between the two leaves both
  copies, and at the next start `unlock()` step 2 lets the envelope win (`if (mem.has(name)) drop`).
- **Reproduction:** `/home/claude/work/m1-scratch/pc/hostile.mjs` PCH1 (crash before `write secrets.json.tmp`). The
  pool `[OLD]` plus an added `NEW` comes back as `[OLD]` after a restart.
- **Fix:** keep the brief's `enc:`/`raw:` convention inside `secrets.json`. A refused value becomes `raw:` + base64 in
  `values`, replacing its envelope in the one atomic `secrets.json` write. Only then is it removed from `prefs.json`.
  The unlock treats `raw:` as "kept in plain text" (status, retry). One file means no window. Add PCH1 to
  `secrets.test.mjs`: a crash before and after each write of `writePrefs`, not only of the unlock.
- **Status:** fixed in `ab1b111` (crash sweep 60/60).

### R7 (low): the brain.js guard "an empty pool is never saved over one that couldn't be unlocked" isn't tested
- **Where:** `800747c` `desktop/renderer/brain.js:106`. There's no equivalent JVM test for the phone's
  `Providers.saveKeys` guard either (`5998ce6` `Providers.kt:171-172`).
- **Reproduction:** I deleted line 106 in a scratch worktree, and `test/secrets-renderer.test.mjs` still passed 5/5.
  Removing the keyshare `list()` guard fails 1 test, and forcing `lost = false` in `take()` fails 2. So those two are
  covered, and the commit message's "Removing either guard makes these tests fail" holds for them only.
  - The guard matters: PC `rest()` always calls `saveKeys(id, keys(id).map(...))`, even when the key isn't in the
    pool. Without the guard, any such call on an unreadable pool would replace its envelope with `[]` for good.
- **Fix:** add a test that calls `brain.removeKey`/`wakeKey` on a pool damaged with `damage('keys.gemini')`, and assert
  the envelope is unchanged. Add the same on the phone side if `Providers` can be reached from a JVM test (or state why
  not).
- **Status:** fixed in `f4cf688` (the renderer test fails without the guard; phone `Providers.mayReplace` is unit-tested, and its call site needs a Context, so I accept that explanation).

### R8 (low): a crash between two "obsolete" deletions at the move can bring back a key the user removed in 0.12.0
- **Where:** `eda8e7d` `app/src/main/java/com/anjy/atlas/SecretStore.kt:131-134`.
- **Reproduction:** my test N3 in `/home/claude/work/m1-scratch/phone/Ring.kt`.
  - 0.12.0 state: `keys_gemini = "[]"` (the user removed their Gemini key) and `gemini_key = "K"` (0.12.0 folded it
    into the pool long ago and never deleted it).
  - Each obsolete value is deleted with its own `plain.remove` (one `commit()` each), in `HashMap` order (that's what
    `SharedPreferences.getAll()` returns).
  - In the order `keys_gemini` then `gemini_key`, a crash after the first `commit()` leaves only `gemini_key` in
    `atlas_ui`. The next start sees no pool (`exists("keys_gemini")` is now false), so it **moves** `gemini_key`
    instead of deleting it. `Providers.keys("gemini")` then finds `raw == null` and folds K back into the pool.
  - N3 hits this in 1 of the 2 orders. The window is one `commit()` at the first start after the update, so this is
    unlikely, but the result is a removed (maybe leaked) key quietly back in use.
- **Fix:** delete all obsolete values in **one** `edit()…commit()`, or at least delete the pre-pool names before the
  pools. Doing them in one commit also cuts the 23 separate `commit()`s of the first start (R4's leftover) to a few.
- **Status:** fixed in `2a9eccb` (N3 passes in both orders; the first start now does 2 `commit()`s).

### R9 (low): the voice retag deletes the remembered voices when a pool only *reads* empty this run
- **Where:** `4caa346` `app/src/main/java/com/anjy/atlas/Voice.kt:432` (`retagCaches`) and
  `desktop/renderer/voice.js:255`.
- **Reasoning:** `retag` deletes every old-format voice entry whose key isn't in the pool passed in. Both callers pass
  `Providers.keys(...)` / `brain.keys(...)`, which return `[]` for a pool that couldn't be unlocked this run (R1's N1
  case, or a damaged value). That run deletes `atlas_voice_designed@…`, `atlas_voice_library@…` and `eleven_voice`
  (`atlasVoiceDesigned@…` and `elevenVoice` on the PC), although the keys come back at the next start.
  - Atlas then designs its voice again: an ElevenLabs Voice Design costs credits and produces a **different** voice.
  - Exposure is limited to the run in which old-format entries still exist, which is normally just the first start
    after the update, when pools are rarely unreadable. Hence low.
- **Fix:** skip the retag for a service whose pool is unreadable (`Providers.keysUnreadable(ctx, "gemini")`,
  `store.secretUnreadable('keys.gemini')`, and the same for `elevenlabs`). The next start will do it.
- **Status:** fixed in `2a9eccb`.

### R10 (medium): the canary turns the network back on while Atlas is running and linked with the planted code, so Atlas syncs it to the live database
- **Where:** `f4cf688` `tools/secret_canary.sh:29` (the `trap … airplane-mode disable … EXIT`) with the end of the
  script (lines 165-171 leave Atlas started after the last cold start). Also `tools/smoke.sh`, which keeps working
  for several seconds after the canary returns.
- **Reasoning:** the script says "the sync code only goes in when the network is really off … so Atlas can't reach the
  live sync database with it". Yet at exit the code is still in `atlas_secrets.xml` and Atlas is in the foreground:
  - Atlas's syncs failed while offline (`Sync.runOnce` → `post("sync_time")` → IOException → `failures++`).
  - `Sync.watchNetwork` is registered by `setForeground`.
  - When the trap disables airplane mode, `onAvailable` sees `failures > 0` and calls `syncSoon(1500)`. `runOnce`
    then calls the live `sync_time`, `sync_pull` and `sync_push2` with `p_owner` = the hash of the fake code, inserting
    rows (at least the device record).
  - In `smoke.sh`, the canary is followed by `ls/pull /data/anr`, `gfxinfo` and two logcat dumps, so the sync almost
    certainly lands.
  - In `secrets-canary.yml`, which runs on every push to `m1-secrets` with no main-session say-so, it depends on
    whether the emulator is killed before the 1.5 s delay plus the network's return. That's a race, not a guarantee of
    "never".
- **Why medium, not high:** the smoke test already links a fresh code against the live cloud by design. But the
  canary's own guarantee is false, and an agent-triggered workflow that may write to the live DB conflicts with
  ROADMAP §2 rule 7 and REWRITE.md.
- **Fix:** in the trap (and on every exit path), before turning the network back on:
  - `adb shell am force-stop com.anjy.atlas`, which also cancels its jobs and alarms;
  - delete the planted state: `rm -f shared_prefs/atlas_secrets.xml` and `shared_prefs/atlas_ui.xml`, as `app_sh`;
  - restore what `smoke.sh` had if it needs it afterwards.
  Only then disable airplane mode.
- **Also (same script, low):** logcat is checked once, after the first start (line 159). The three later cold starts
  each clear it (line 166) and are never checked, so a value logged when envelopes are opened at a later start would
  go unseen. Check logcat before each `adb logcat -c` (or collect it with `logcat -d` into a file each time).
- **Status:** fixed in `2a9eccb` (cleanup on every exit path; the network stays off if a `sync_code` survives; logcat is checked for every start).

### R11 (low): the 0.12.1 notes claim more than the code does and leave out one behaviour change
- **Where:** `c048662` `CHANGELOG.json`, 0.12.1 `notes`.
- **Reasoning:**
  1. "Nothing secret is left in plain text in Atlas's files any more" is absolute. But when the Keystore or Windows
     refuses, values are deliberately kept in plain text (`raw1:` / `raw:` / 0.12.0's copy, as the brief requires),
     and Me says so. See also R12. Suggest: "… except while the phone's Keystore (or Windows) can't encrypt; Me → Brain
     tells you if so".
  2. "If Atlas ever can't unlock a saved key (say after a phone reset)": a factory reset wipes Atlas's data, and
     `atlas_secrets.xml` is excluded from backup and transfer. So after a reset there is no saved key to fail to
     unlock. A realistic example: "say after a system update changes the phone's secure storage" (phone) or "after an
     administrator resets your Windows password" (PC; DPAPI).
  3. Missing: a new phone set up with Android's phone-to-phone transfer used to bring the keys and the link code with
     `atlas_ui.xml`. Since `atlas_secrets.xml` is now excluded from device transfer, it doesn't. Say so: "on a new
     phone, turn on Share My AI Keys and enter the link code again". The abilities could carry the same line.
- **Status:** fixed in `6ab3a96`.

### R12 (low, pre-existing): a provider's "wrong key" message can echo part of the key, and Atlas stores and syncs it verbatim
- **Where:** the wording is built at `app/src/main/java/com/anjy/atlas/Providers.kt:325`, `Gemini.kt:121`,
  `ElevenLabs.kt:113` and `desktop/renderer/brain.js:170`
  (`"$service turned the key down: ${msg…take(160)}"`). It travels from there to:
  - `KeyRouter.giveUp` (`base = f.message`), then `Conversation.kt:311` (`reply.text = f.message`): the chat, which is
    on disk in plain text and synced to the other device;
  - `Bots.kt:358` (`Log.e(TAG, "bot failed", e)` plus `fail(j, "Something went wrong: ${e.message}")`): logcat and the
    bot job record, which BotMirror shows on the other device;
  - the key's `problem` field: encrypted now, but shown in Me and sent in the self-status lines (`selfwire.js:157-163`,
    first 60 characters).
- **Reasoning:** OpenAI-compatible services quote the key masked:
  - DeepSeek: "Authentication Fails, Your api key: ****abcd is invalid";
  - OpenAI with a classic `sk-` key: "Incorrect API key provided: sk-ab12**…**wxyz";
  - both fit in 160 characters.

  This is a partial key in a log line, an exception message and a synced record. That's exactly what the brief's rule
  "not even partially" forbids. The decision log says bot files and logs hold no secrets. This predates the patch, but
  the patch's audit is where it belongs.
- **Fix:** in `explain()` on both devices, cut key-shaped tokens before storing or showing the provider's message, e.g.
  ``Regex("\\b(sk-|gsk_|xai-|AIza)[-\\w*]+|\\*{3,}[-\\w*]*")`` → `[key]` (the prefixes need their `-`/`_`, so words like "skip" are left alone). Or, for 401/403, keep only "not
  authorised" without the provider's text. Add the DeepSeek and OpenAI strings as test vectors. If out of scope for
  0.12.1, rebut and list it in the report's audit as a known gap.
- **Status:** fixed in `6ab3a96` (`KeyRouter.scrubKeys` / `brain.js` `scrubKeys` on every `explain()` and on ElevenLabs' errors; vectors tested on both devices).

### R13 (medium): PC, rollback then forward: keys and a link code entered under 0.12.0 are dropped, and the PC silently goes back to the old link code
- **Where:** `ab1b111` and later, `desktop/secrets.js` `unlock()` step 2 (`if (mem.has(name)) gone.push(name)`). The
  report's §7 describes this as an accepted cost.
- **Reasoning:** on the PC a rollback keeps the data. The NSIS installer installs 0.12.0 over 0.12.1 and leaves
  `%APPDATA%/Atlas`, including `secrets.json`, in place. The changelog tells the user what to do next: add the keys
  again and enter the link code again. 0.12.0 writes them to `prefs.json` in plain text. When 0.12.1 (or the next
  release) is installed again, the move finds both copies, and the old `secrets.json` value wins:
  - keys added under 0.12.0 vanish, and possibly-revoked old keys come back;
  - if the user re-linked with a **new** code under 0.12.0, the PC quietly reverts to the old code. It then syncs with
    the old link and no longer with the phone, while Me says "Linked".

  The rule "secrets.json is always newer" holds only for what 0.12.1 itself wrote:
  - since `ab1b111`, 0.12.1 never writes a secret to `prefs.json` except the stuck copy, which is 0.12.0's own value
    beside an envelope that won't open, and is dropped when that value is written;
  - so a plain value that **differs** from an envelope that opens can only have come from an older Atlas after the
    move, which makes it the newer one;
  - a crash during the move leaves two **equal** copies.
- **Reproduction:** `/home/claude/work/m1-scratch/pc/r13.mjs` against `6ab3a96`.
  - Steps: the move, then a `prefs.json` written by "0.12.0" with a new key and a new code, then the unlock.
  - It prints `gemini = FAKE-OLD | syncCode = ATLS-OLD0-…`: the new key and the new code are gone.
- **Fix:**
  - When both copies open and are **equal**, keep today's rule (drop the plain copy).
  - When they **differ**, treat the plain copy as newer: seal it in place of the envelope, then drop it. For pools, a
    union of both (by key) is also safe. Log it as "a newer plain value from an older Atlas was moved", with no value.
  - Add a test: move, then 0.12.0 writes new keys and a new code to `prefs.json`, then unlock. The new values must win.
  - The phone can't hit this: a release APK can't be downgraded without uninstalling, which wipes the data. The same
    rule would still be harmless there.
  - This refines the brief's "the verified encrypted one wins", whose purpose is the crash-during-move case where the
    values are equal. If the main session prefers the literal rule, rebut, and the report and the changelog should
    then warn that going back and forth on the PC resets the link code.
- **Status:** fixed in `486d2d6` (my reproduction now keeps the new code and both keys).

## Final pass (`origin/main..57d7a9e`)

- **Commits since `486d2d6`:**
  - `93bc661`..`66251d6` touch only `tools/secret_canary.sh`.
  - `57d7a9e` (DONE) touches only `docs/process/M1-SECRETS-REPORT.md`.
  - The code is the same as at `486d2d6`, where I last ran `npm test` (284/284) and my phone and PC hostile tests (all
    pass).
- **Canary changes:**
  - The fallback firewall rule on Atlas's uid comes off only in `cleanup`, after the force-stop, the deletion of the
    planted state, and the check that no `sync_code` is left. So R10 still holds.
  - The planted values are masked in every log hit.
  - The one tolerated logcat hit is uiautomator's own dumper, outside Atlas's process, during the on-screen code read.
    That's acceptable: it's the test instrument, not Atlas.
- **CI:** the Secret canary at `66251d6` is green (run 49265687498: no planted value in any file or in any Atlas log
  line, 4 envelopes, the move in 110–320 ms on the emulator, no UI-thread wait). The Compile check at `66251d6` is
  green.
- **Report:** complete (audit table, changes, measurements, tests, NDK log lines, rollback note, per-finding answers),
  and §9 states plainly what wasn't verified.
- **Findings:** all 13 are fixed, none rebutted, and each fix was re-tested by me.
- **Not verified by anyone yet** (honest gaps, not findings):
  - Windows/DPAPI and the real Electron main process;
  - a real phone's Keystore (TEE/StrongBox/OEM) and its unlock time;
  - the canary's root-mode path in the release smoke run;
  - a true 0.12.0 → 0.12.1 upgrade install.
- **Follow-up outside this patch:** `Email.kt`, `Connections.kt`, `Vault.kt` and `Trading.kt` still generate a new
  Keystore key whenever `getEntry` returns null (the R1 pattern). Move them onto `KeyRing`.

REVIEWED 57d7a9e: 0 open

