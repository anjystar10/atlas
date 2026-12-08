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
- **Status:** open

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
- **Status:** open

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
- **Status:** open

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
- **Status:** open

### R5 (low): pre-pool key copies stay forever on upgraded phones (the commit message says they're removed)
- **Where:** `5998ce6` `app/src/main/java/com/anjy/atlas/Providers.kt:162-166`.
- **Reasoning:** `key_<id>` and `gemini_key` are removed only when the pool doesn't exist (`raw == null`).
  - 0.12.0 folded them into `keys_<id>` and never deleted them. So on most upgraded phones both exist, the unlock
    moves `gemini_key` into its own envelope, and `raw != null` means it is never removed.
  - That includes after the user deletes that key from the pool. A deleted, maybe rotated or leaked, key then stays on
    disk (encrypted), in contrast to "its own copy removed" in the commit message.
- **Fix:** in `keys()`, when `raw != null`, remove any legacy names. The pool is authoritative and the legacy names are
  never read again, so this is safe.
- **Status:** open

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
- **Status:** open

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
- **Status:** open

