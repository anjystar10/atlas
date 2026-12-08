# Brief: M1, first patch: encrypt AI keys and the sync code on both devices (+ M0: pin the NDK)

Roadmap items: [ROADMAP.md](../ROADMAP.md) M1 ("AI keys and the sync code get encrypted on both devices", ships first
as its own patch) and M0 ("Pin cargo-ndk to NDK 29"). Target release: **0.12.1**. Read this whole file first, then
`docs/process/REWRITE.md` (environment, hard rules, commit trailer) and `docs/ROADMAP.md` §2 (rules).

## Why

On both devices, Atlas stores the user's AI keys (the key pool for every provider, ElevenLabs included) and the sync
code (the secret every synced record's encryption key comes from) in plain text:

- Phone: `Store.putString(ctx, "keys_$id", …)` in `Providers.kt` and `Store.putString(ctx, "sync_code", …)` in
  `Sync.kt`, both in the SharedPreferences file `atlas_ui` (`Store.kt`).
- PC: `setPref('keys', …)` in `desktop/renderer/brain.js` and `setPref('syncCode', …)` in `desktop/renderer/sync.js`,
  both in `prefs.json` (`desktop/renderer/store.js` → `host.write` → `main.js` `store:write`).

Everything else secret is already encrypted at rest: phone email, connections, trading and vault use AndroidKeyStore
AES (`Email.kt`, `Connections.kt`, `Trading.kt`, `Vault.kt`); PC email, connections, trading and vault use Electron
`safeStorage` (DPAPI on Windows) in `main.js`, `mcp.js`, `trading.js` and `vault.js`. Follow those patterns.

## Scope

1. **Audit first** (write the table into your final report and the decision log entry): every secret Atlas keeps at
   rest on each device: where, in what form, and whether it is encrypted. Start from the two above. Check at least
   these, and anything else you find:
   - KeyShare's `keyshare_inbox` and `keyshare_meta`: do they hold raw keys or only fingerprints?
   - Device Link codes.
   - Any token in prefs on either device (GitHub, Hugging Face, Supabase…). The Supabase publishable key is public
     by design and doesn't count.
   - Bot files and logs.
   - Crash or diagnostic dumps.
   - `sync-state.json` and the other state files.
2. **Phone:** move every plain-text secret from the audit into AndroidKeyStore-backed encryption.
   - Use AES-256-GCM with a non-exportable key under its own alias, and a random 12-byte IV per value.
   - Store values as a versioned envelope (e.g. `enc1:` + base64(iv‖ciphertext)).
   - Prefer one small helper (e.g. `Secrets.kt`) over a fourth copy of the Keystore code. Don't refactor the
     already-encrypted stores unless it is trivially safe; their data formats must keep working.
   - Keystore is Android platform glue, so it stays Kotlin. The Rust core never sees the master key.
3. **PC:** move the AI keys and the sync code out of `prefs.json` into an encrypted store in the **main process**,
   using `safeStorage` with the same `enc:`/`raw:` convention as `mail`/`conns`.
   - The renderer's APIs keep their shape (`brain.keys(id)`, the save path, `sync.code()`), so callers don't change.
   - `safeStorage` is only usable after the app's `ready` event, and the renderer must never see a half-loaded state
     (no "no keys" flash at startup that triggers a first-run hint or a key-share deletion).
4. **Migration (both devices):** idempotent and crash-safe, in this order for each secret:
   1. encrypt;
   2. write the encrypted copy;
   3. read it back and decrypt;
   4. compare with the original;
   5. only then delete the plain copy.

   - A crash between any two steps must leave the user with a working key. If both copies exist, the verified
     encrypted one wins and the plain one is removed.
   - If encryption isn't available (Keystore error, `safeStorage.isEncryptionAvailable()` false), keep working with
     the plain value, retry on the next start, and record it as a fact the Me screen can show ("Keys aren't
     encrypted on this device: <reason>"). Never let this crash the app or lose a key.
5. **Decrypt failures later** (Keystore key wiped by the OS, corrupted value): treat that key as missing, don't crash,
   and tell the user plainly in Me → Brain ("Atlas couldn't unlock a saved key; add it again or share it from your
   other device").
   - Never delete the unreadable envelope silently in the same moment. Keep it until the user replaces it, so a
     transient Keystore error can't destroy keys.
6. **Speed:** decrypt once per process into an in-memory cache. No Keystore call on the UI thread in steady state.
   Measure the first unlock on the emulator and report it.
7. **Sync and KeyShare must behave exactly as before**:
   - The pool API is unchanged, and so is what KeyShare puts on the wire.
   - The existing sync and keyshare tests and fixtures pass unchanged.
   - A 0.12.0 device and a 0.12.1 device keep syncing and sharing keys (the wire format doesn't change; prove it with
     the existing e2e tests).
8. **M0: pin the NDK.** In `app/build.gradle.kts`, `cargoNdk` (~line 112) and `stripRustLibs` (~line 140) only use
   `android.ndkDirectory` (the pinned `ndkVersion` 29.0.13113456) when `ANDROID_NDK_HOME` is empty. GitHub runners set
   it to their default NDK (r27d), so the pin is ignored.
   - Make the pinned NDK win. An explicit opt-in override (e.g. a Gradle property) is fine; an ambient environment
     variable is not.
   - Log which NDK path was used, so the build log proves it.

## Proof required

- **Kotlin unit tests**, with the cipher behind an interface so they run on the JVM. They cover:
  - plain → encrypted;
  - a crash after each step;
  - both copies present;
  - Keystore unavailable → plain kept and flagged;
  - decrypt failure → missing and flagged, with the envelope kept;
  - no secret in any log line or exception message.

  Each test fails before your change where that applies.
- **PC node tests** (`desktop/test/`), with a fake `safeStorage`: the same cases. `npm test` in `desktop/` stays
  green, including `packaging.test.mjs`, and every new file the main process `require`s must be in `build.files`.
- **Secret canary on the emulator** (extend `tools/smoke.sh` and/or `tools/seed_state.py`):
  - seed a recognisable fake key and sync code in the old plain locations;
  - start the app;
  - with `run-as`, grep every file under the app's data directory for the fake values: none found;
  - the app still has the key (shown in Me → Brain or checked through a debug-safe path);
  - `logcat` contains neither value.
- **NDK:** the Compile check doesn't build the native library. State in your report exactly how the main session can
  see the pinned NDK in a build log (the release build is dispatched by the main session, never by you).
- **CI:** the Compile check (runs on your branch) must be green, and the Rust core workflow if you touch `rust/`.

## Rules (in addition to REWRITE.md and ROADMAP.md §2)

- **Never log, print, toast or put in an exception message a key, a code or a decrypted value**, not even partially
  (no "first 4 chars"). Use fingerprints only if you must identify one.
- **Rollback cost.** After migration, reinstalling 0.12.0 finds no plain keys, so that device needs its keys again
  (re-added, or shared from the other device by KeyShare). That is the accepted cost of not keeping secrets in plain
  text. Say it in the changelog "abilities" note for Atlas, and in your report. Do not keep a plain copy "for
  rollback".
- **Changelog.** Add a 0.12.1 entry to `CHANGELOG.json`: versionCode 30, `"released": false`, notes for the user in
  plain words, abilities for Atlas, non-empty. Bump `app/build.gradle.kts` (versionCode 30, versionName "0.12.1") and
  `desktop/package.json` to 0.12.1. The main session releases it.
- **Docs.** Update `docs/learn/CONCEPTS.md` (at-rest encryption: Keystore, DPAPI/safeStorage, AES-GCM envelopes,
  crash-safe migration), add a decision-log entry, and put clear module docs at the top of any new file.
- **Git.** Work on branch `m1-secrets` from `main`, and push to `origin m1-secrets` after each meaningful commit so the
  debugger can review it. Never push to `main` or `v08`, and never dispatch `build.yml` or `desktop.yml`.

## The debugger

A separate reviewer agent watches `m1-secrets` and reviews every commit as it lands. Its findings go in `REVIEW.md` on
branch `m1-secrets-review`, which only the debugger pushes to. Each finding has:

- an id (R1, R2…);
- a severity (high / medium / low);
- the commit and file:line;
- a reproduction or reasoning;
- a status.

**Builder:**

- Fetch `m1-secrets-review` before each commit and when you think you are done.
- Fix every high or medium finding, or rebut it with evidence. Say which finding each commit addresses in its message
  (e.g. "fixes R3").
- Keep your report in `docs/process/M1-SECRETS-REPORT.md` on your branch. It holds the audit table, what changed,
  measurements, test evidence, how to see the NDK in a build log, the rollback note, and a line per finding (fixed in
  <sha> / rebutted: why).
- When every finding is answered and CI is green, push a final commit whose message starts with `DONE`, then stop.

**Debugger:**

- Keep reviewing until the builder's `DONE` commit.
- Then do one last full pass over the whole diff (`main..m1-secrets`) and the report.
- End `REVIEW.md` with `REVIEWED <sha>: <n> open`, then stop.
