# Report: R12, the other secure stores never replace their key nor write over what they can't open (for 0.12.2)

Branch `fix-keystore-stores` (from `main` b891710, with `origin/m1-secrets`, i.e. 0.12.1, merged in). Board row R12.
Reviewer findings: `REVIEW.md` on `rewrite-review`, section R12. Nothing was pushed to `main` or `v08`, `build.yml` and
`desktop.yml` were never dispatched, and no version or `CHANGELOG.json` was changed: the main session releases this.

## 1. What was broken, store by store

0.12.1's review (R1, `REVIEW.md` on `m1-secrets-review`) found that on Android 12+ (keystore2) `KeyStore.getEntry` and
`containsAlias` answer "no such key" during any passing Keystore error, and that making a key under an alias that
exists replaces the old key. 0.12.1 fixed that for the AI keys and the link code (`Secrets.kt`: `KeyRing`, keys only
under new aliases). The other stores still had it, and a second flaw on top of it, on both devices.

### Phone

| Store | File and format (unchanged) | Key | What was broken | Now |
|---|---|---|---|---|
| **Email** (`Email.kt`) | `files/email.json`, field `pass` = base64(IV ‖ ciphertext ‖ tag) | `atlas_email_v1` | `key()` = `getEntry`, else `generateKey` **on the same alias**, at every encrypt *and decrypt*. One passing error while Atlas read mail replaced the key, and the saved app password could never be opened again. A refused encrypt at setup threw out of `setup()` uncaught (a crash). A password that didn't open showed as "The mail server said: …" | `SealedText` over the store's `KeyRing`: the old key is looked up with `getKey` and never made; a key is only made under a new alias when none exists. A password that doesn't open says so ("couldn't unlock the saved app password just now (it's kept)") and is left as it is. Setup reports a refused encrypt instead of crashing |
| **Connections** (`Connections.kt`) | `files/connections.enc` = IV ‖ ciphertext ‖ tag of `{name: {header: value}}` | `atlas_connections_v1` | The same key flaw, at load and at every save. And: if `connections.enc` didn't open at load, the tokens read as none for the whole run, and **any** save rewrote the file from memory: adding, editing or removing a connection, changing a setting, even a successful connect (which saves the tool list). Every token was gone. The failure was logged with the exception itself (on Android a `JSONException` quotes the text it was reading). Not excluded from backup or phone-to-phone transfer | A `NamedBook` (`SealedFile.kt`). Same key rule. A file that won't open is never written over (§2). Tokens are written only when tokens change. A 401/403 while tokens are locked says so instead of "check the token". Log lines carry class names only. Excluded from backup and transfer |
| **Vault** (`Vault.kt`) | `files/vault.enc` = IV ‖ ciphertext ‖ tag of the JSON list of entries | `atlas_vault_v1` | The same key flaw, even on a plain read (opening Me → Vault). And: a vault that didn't open read as empty, and the next save or delete wrote the list from memory over it. Every sign-in was gone. Logged with the exception. Me → Vault's Delete wasn't guarded: a refused write crashed the app | A `VaultBook`. Same key rule, never written over (§2). Me → Vault says when some sign-ins couldn't be unlocked; Delete reports a refusal |
| **Trading** (`Trading.kt`) | `files/trading-keys.enc` = IV ‖ ciphertext ‖ tag of `{accountId: keys}` | `atlas_trading` | The same key flaw. And: keys that didn't open were cached as **none for the whole run**, so trading couldn't recover even when the error passed; saving or removing any account wrote that empty map plus the change over the file. Every other account's keys were gone. Orders failed with "the keys are missing; connect it again". Logged with the exception. Not excluded from backup or transfer | A `NamedBook`. Same key rule, never written over (§2), retried until it opens. Money fails closed: no keys that open, no order, with an honest reason. A removed account's keys stay removed. Excluded from backup and transfer |
| Secrets (0.12.1, `Secrets.kt`) | `shared_prefs/atlas_secrets.xml` | `atlas_secrets_k…` | (fixed in 0.12.1) | Unchanged behaviour; it now uses the same Keystore glue (`KeystoreKeys.kt`) as the four stores, so the `getKey`-never-`getEntry` rule lives in one place |

### PC (`%APPDATA%/Atlas`)

Windows' `safeStorage` (DPAPI) has no alias that Atlas could make a key over, so the key half of R1 doesn't exist on
the PC. The second half does:

| Store | File (unchanged) | What was broken | Now |
|---|---|---|---|
| **Vault** (`vault.js`) | `vault.bin` = `safeStorage.encryptString(JSON)` | `all()` returned `[]` when decryption failed (or encryption wasn't available, or the text didn't parse), and `save`/`remove` wrote that over the file. Every sign-in was gone | `sealedfile.js` (§2). Me → Vault shows a notice while some can't be unlocked (`vault:notice`). A refused remove is reported instead of being an unhandled rejection |
| **Trading** (`trading.js`) | `trading-keys.bin` | `secrets()` returned `{}` on failure; `save`/`remove` wrote that plus the change over the file. Every other account's keys were gone. Orders said the keys were missing | `sealedfile.js`. No keys that open, no order, and the reason says so. Me → Trading shows a notice (`list().notice`) |
| **Connections** (`mcp.js`, `main.js`) | `connections.json`, each record's `secret` = `enc:` + base64(`safeStorage`) (or `raw:`) | A secret that didn't decrypt read as `{}`. Editing that connection without typing the token again sealed `{}` over it: **the token was gone**. Connecting or calling the API went ahead without the token. And `main.js`'s loader turned any read error into "no file", so a `connections.json` that Windows or an antivirus held for a moment read as empty, and the next save wrote the empty list over every connection and its sealed token | An edit that gives no new token keeps the sealed text exactly as it is. One that gives a new token replaces it, and the old sealed text is still kept in the record (`held`, never used) until it decrypts again; then it goes, since the newer token stands. So nothing is deleted at the moment it fails to decrypt. A connect or API call with a token that won't decrypt stops and says so. The loader only treats "no such file" as empty; a list that couldn't be read is never written over that run. The page gets `locked: true` for such a record |
| Email (`mail.js`) | `email.json`, `pass` = `enc:`/`raw:` | Nothing to fix: the password is only replaced at setup (a new one) or deleted by Forget (the user's act). A password that won't decrypt fails the connection and is left as it is | Unchanged |
| Secrets (0.12.1, `secrets.js`) | `secrets.json` | Already never writes over what it can't open (0.12.1 R6, R13) | Unchanged |

Outside Atlas's control, and now harmless to the files: if Electron's own encryption key (kept by Chromium in
`Local State`, protected by DPAPI) were ever lost, every `safeStorage` value would stop opening. Before, the next save
of the vault, the trading keys or a connection would have replaced them; now they are kept.

## 2. How it's fixed

### The keys (phone): `StoreKeys` in `SealedFile.kt`, `AndroidKeys` in `KeystoreKeys.kt`

The same proven rule as `Secrets.kt`, the same `KeyRing` and `RingBox` code, one ring per store:

- Each store has a family: its old alias (`atlas_email_v1`, `atlas_connections_v1`, `atlas_vault_v1`, `atlas_trading`)
  and a prefix for any newer key (`atlas_email_v2_k`, `atlas_connections_v2_k`, `atlas_vault_v2_k`, `atlas_trading_v2_k`).
- The old alias is always asked for by name with `getKey`, which says "none" only when there is none and throws on any
  other error. It's asked for even when keystore2's alias list comes back empty (that list swallows errors). It is
  never made: `StoreKeys.Scoped.make` refuses any alias outside the new prefix.
- A key is made only when the store has no key at all, under a brand-new alias (`<prefix><13-digit ms>_<8 hex>`), which
  sorts after the old alias, so the newest key seals. Opening tries every key the store has, newest first.
- So for everyone who has saved anything, the store keeps sealing with the key it always had: the files stay
  byte-for-byte what they were, there's no migration, and an earlier Atlas can still open them. On a fresh install the
  first key gets a new alias.
- During a passing error the worst case is a second key under a new alias. The old one is never touched, and from the
  next start both open (tested with a stand-in that answers "no key" and *replaces* a key made over an existing alias,
  as keystore2 does).

### The files (both devices): `SealedFile` (phone) and `sealedfile.js` (PC)

The same rules on both devices:

1. **Read:** open the file, with a second try first in case the Keystore or Windows only hiccupped. If it won't open,
   the store shows what it can, says why (Me → Vault, Connections, Trading), and leaves the file exactly as it is.
2. **Write while it won't open:** first copy it aside, byte for byte, to `unopened/<name>.<ms>` (a "parked" copy),
   then write the new file. Saving keeps working and nothing is lost. If the copy can't be made, or the file couldn't
   even be read (an I/O error, so there are no bytes to keep), nothing is written. An identical copy is kept only once.
3. **Every read also tries the parked copies.** What opens is merged in by the store's rule: the vault by entry id,
   tokens and keys by name, and the main file always wins. A connection or an account the user removed meanwhile stays
   removed: its parked token or keys are dropped, unless the list itself (`connections.json`, `trading.json`) couldn't
   be read, in which case everything is kept.
4. **A parked copy is deleted only after a write has put its merge on disk.** That write merges and nothing else; the
   user's change is a second write. So a crash between them can't bring back something the change removed (the crash
   sweep in the tests checks every step).
5. **Every write is sealed, opened again in memory and compared** before anything on disk changes. A key that seals
   but can't open never replaces a working file.
6. Messages and log lines carry counts and exception class names only. Both Android's `JSONException` and V8's
   `JSON.parse` errors quote the text they were reading, and a test makes sure such a message never comes out.

Parked copies live in `files/unopened/` on the phone (excluded from backup and transfer) and `%APPDATA%/Atlas/unopened/`
on the PC. They're encrypted exactly as the original was and never leave the device. There's one per distinct file
that wouldn't open. A copy that never opens (its key truly gone) is kept: nothing a passing error touches is ever
deleted.

### Smaller changes on the way

- `data_extraction_rules.xml`: `connections.enc`, `trading-keys.enc` and `unopened/` are excluded from cloud backup
  and phone-to-phone transfer, like `vault.enc` and `email.json`. A copy could never be opened on another phone, and
  after this patch it would sit there as a permanent "couldn't be unlocked".
- Connections on the phone no longer rewrites `connections.enc` on every connect or setting change: there are fewer
  Keystore calls and fewer chances to fail.
- `desktop/package.json`: `sealedfile.js` is in `build.files` (checked by `packaging.test.mjs`), and the new test file
  is in `npm test`.

## 3. Evidence

### Phone: `SealedStoresTest.kt` (22 tests, JVM)

The approach is the one 0.12.1's `SecretsTest` used. The Keystore is software AES-256 keys behind `KeyRing.Keys`, so
`RingBox`'s real AES-GCM runs. That stand-in behaves as keystore2 does: during a passing error its list is empty and a
lookup says "no key", or it throws; and a key made over an existing alias replaces the old one (a counter records
that). The files are a map that can "crash" before or after any operation.

- **Red, then green.** The commit `60c806c` (+ `98ba150`, the same compile fix as on the branch) puts the four stores
  behind the same Android-free interfaces at **today's behaviour**: look the key up under the one alias and make it
  there when the lookup says none; a file that won't open reads as empty and the next save replaces it. It's on branch
  `fix-keystore-stores-red` only.
  - The Compile check there compiled and ran 403 tests; **12 failed, all `SealedStoresTest`**:
    [run 50912634360](https://github.com/anjystar10/atlas/actions/runs/50912634360).
  - Among them are the four "a passing Keystore error never replaces the key" cases, one per store (in the vault's
    case the old key was replaced 3 times in one run: by the read and twice by the save). The others are the
    never-write-over cases, the crash sweep, a file that can't be read, the fresh-install alias, and the alias rule.
  - The same tests pass on the fix: `8a41ce7` + `750730b`,
    [run 50912618822](https://github.com/anjystar10/atlas/actions/runs/50912618822). The format and old-data cases pass
    on both, as they should.
  - Since then: an empty keystore2 alias list while `getKey` works; a change error that quotes data; and a read that
    overlaps a write (a stale read must never be kept in memory, or a token saved meanwhile would be ignored until
    the next start; found while reviewing my own code, fixed with a write counter in `NamedBook`).
- **Old formats.**
  - A byte-exact `vault.enc` fixture (fixed key and IV, through the pre-0.12.2 seal) opens. So does an email password
    in the old base64, with or without line breaks.
  - After writes to all four stores while the old keys exist, the **pre-0.12.2 decrypt code** (reproduced in the
    test: `Cipher` with the one key, `GCMParameterSpec(128, raw, 0, 12)`) opens every file and the password. No new key
    is made and nothing is parked.
  - A fresh install makes its first key under a new alias, never the old one.
- **Mutation checks** (each run locally with kotlinc; each made the tests fail):
  - the merge and the change in one write (resurrection after a crash);
  - no parked copy before a write;
  - making a key on the old alias;
  - not asking for the old alias by name;
  - ignoring "still exists" at the merge;
  - no check after sealing;
  - an I/O read error read as "nothing saved";
  - a change's error message passed through unreduced;
  - keeping a read that overlapped a write.
- The rules run on the JVM. The stores' glue (Context, AtomicFile, the UI lines) is compiled by the Compile check and
  was reviewed by reading it.

### PC: `desktop/test/sealedfile.test.mjs` (16 tests, node)

- `vault.js` and `trading.js` are loaded **for real**, with Electron stood in for: a `safeStorage` whose values carry a
  "generation", so older values can fail to decrypt for a while and then open again, plus a temporary folder.
  `mcp.js` runs with stand-in load/save/encrypt/decrypt.
- **Red:** the same file run against the previous `vault.js`, `trading.js`, `mcp.js` and `main.js` fails 10 of 16:
  - the 5 flaw cases: the vault's save and remove, the trading save, the connection edit, and the unreadable
    `connections.json`;
  - the edit-keeps-its-id case (R12-R1), the no-check-after-encrypting case, and the kept (`held`) token;
  - 2 that differ only in wording ("nothing was changed", "couldn't unlock").
- **Format:** a `vault.bin` and a `trading-keys.bin` written by the previous code open, and what's written now opens
  with the previous code's `JSON.parse(safeStorage.decryptString(…))`.
- **Mutation checks** (each failed the tests):
  - the merge and the change in one write;
  - no parked copy;
  - ignoring "still exists";
  - no check after encrypting;
  - an I/O error read as "nothing saved";
  - a change's error passed through.
- **`npm test`:** 300/300 (284 before, plus these 16), with the existing secrets, sync, keyshare and packaging tests
  unchanged. (Only `desktop.yml` runs it in CI, and agents may not start that workflow, so it ran locally, with Electron
  stood in for. The reviewer also ran `sealedfile.test.mjs` in pass 1.)

## 4. For the changelog (0.12.2): notes and abilities

I didn't change any version or `CHANGELOG.json`. These are ready to paste.

**Notes**

- "Your saved email password, connection tokens, vault sign-ins and exchange keys can no longer be lost to a passing
  hiccup in the phone's secure storage. Before, one bad moment could make Atlas replace the key they were locked with,
  and they were gone for good. It's the same fix 0.12.1 made for your AI keys and link code."
- "If Atlas can't unlock one of them just now, nothing is thrown away. What it couldn't open is kept aside, untouched,
  and comes back by itself once it opens. Me → Vault, Connections or Trading tells you while that's the case, and you
  can keep saving meanwhile. The same goes on the PC for the vault, the trading keys and your connections: if Windows
  can't decrypt them for a moment, a save no longer replaces them, and editing a connection no longer drops its token."
- "No order goes out on an account whose keys Atlas can't unlock; it now tells you that, instead of saying the keys
  are missing."
- "Nothing to do: everything you saved opens exactly as before, from the same files."
- "Android's phone-to-phone transfer no longer copies your connection tokens and trading keys (they're locked to this
  phone, so the copies could never be opened). On a new phone, add them again."

**Abilities**

- "The user's email password, connection tokens, vault sign-ins and exchange keys are locked with Keystore keys that
  are never replaced, and on both devices nothing you can't unlock is ever written over: it's kept aside and comes back
  when it opens. If the user asks whether a glitch could wipe them, say no, plainly."
- "If Me → Vault, Connections or Trading says something couldn't be unlocked, it's kept, and you try again each time;
  the user can keep saving meanwhile. If it never comes back (say the phone's secure storage was reset), they add those
  sign-ins, tokens or keys again. The locked copies stay on the device, encrypted, and are never sent anywhere."
- "While an account's keys can't be unlocked, no trade goes out on it. Tell the user that's why, and that trying again
  in a moment usually works."
- "On a new phone set up by phone-to-phone transfer, connection tokens and trading keys don't come along (they're
  locked to the old phone): the user adds them again."

## 5. Noticed, not changed (outside this brief)

- **Plain settings files read as empty on a read error, then get written over:** the phone's `trading.json` and
  `connections.json`, and the PC's `trading.json`.
  - They're not secrets and not encrypted, so they're outside this class. The tokens and keys themselves are now safe:
    their merge keeps everything when the list couldn't be read.
  - The cost is losing accounts, limits or the connection list after an I/O error at start.
  - Trading still fails closed (no accounts, no orders).
  - Suggested follow-up: the same "don't write over what couldn't be read" rule for these files.
- **PC `raw:` fallback** (`main.js`): when `safeStorage` isn't available, the email password and MCP tokens are stored
  base64 (not encrypted), as `secrets.js` does with `raw:`. That's by design and unchanged. The vault and the trading
  keys refuse to save instead.
- **Keystore calls on the UI thread:** Me → Vault reads the vault on the UI thread, as before. Connections no longer
  decrypts at list load, only when a sheet asks for header names.
- `Email.kt` logs a failed setup with its exception. That's the mail server's text, not the password; unchanged.

## 6. What I could not verify

- **A real phone's Keystore.** Only the JVM stand-ins ran: no emulator, no TEE/StrongBox, no OEM keystore quirks.
  - keystore2's lying lookups are modelled from AOSP, as in 0.12.1's review; they weren't reproduced on hardware.
  - The emulator secret canary doesn't plant these stores' files.
- **Windows.** No DPAPI, no real Electron main process. `vault:notice`, the `trade:remove` wrapper and the page notices
  were checked by reading and by `npm test` (packaging), not by running the app.
- **The UI lines.** The notices in Me → Vault, Connections and Trading (both devices) were never seen rendered.
- **A real upgrade from 0.12.1.** The old format is proven with byte-exact fixtures and the old decrypt code, not by
  installing 0.12.1 and upgrading.
- **A store whose key the old flaw already replaced.** If that happened on the user's phone before this patch, that
  data is already gone, and no update can bring it back. Atlas now says so (the notice) instead of writing over it.

## 7. CI and findings

**Compile check** (compiles the app and runs every JVM unit test, `SealedStoresTest` included):

| Commit | What | Run | Result |
|---|---|---|---|
| `98ba150` (branch `fix-keystore-stores-red`) | today's behaviour behind the seam | [50912634360](https://github.com/anjystar10/atlas/actions/runs/50912634360) | **red as intended:** 403 tests, 12 failed, all `SealedStoresTest` |
| `750730b` | the fix | [50912618822](https://github.com/anjystar10/atlas/actions/runs/50912618822) | green |
| `584bcf0` | docs, report, two more tests | [50917637891](https://github.com/anjystar10/atlas/actions/runs/50917637891) | green |
| `e0acb67` | `NamedBook` overlapping read | [50918449958](https://github.com/anjystar10/atlas/actions/runs/50918449958) | green |
| `a19f3d1` | PC `held` token | [50918802957](https://github.com/anjystar10/atlas/actions/runs/50918802957) | green |
| `b606aa6` | fixes R12-R1 (last code commit) | [50919912362](https://github.com/anjystar10/atlas/actions/runs/50919912362) | green |

`8a41ce7`'s run failed to compile (`AtomicFile.exists()` isn't in the compile SDK), and so did the first red push,
`60c806c`; `750730b` and `98ba150` fix that. The `DONE` commit after `b606aa6` changes only this report.

**The reviewer's findings** (`REVIEW.md` on `rewrite-review`, section R12; passes 1 and 2):

| Id | Severity | Finding | Answer |
|---|---|---|---|
| R12-R1 | low | On the PC, editing a vault entry while `vault.bin` can't be decrypted saved it under a new id, so after the merge two entries matched and filling stopped working | fixed in `b606aa6`: the edit keeps the id the page had (validated), as on the phone; a new test fails without it |

None rebutted. Two more issues I found myself and fixed: a stale read kept in `NamedBook` (`e0acb67`), and an
undecryptable PC token dropped the moment the user replaced it (`a19f3d1`).
