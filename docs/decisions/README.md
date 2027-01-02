# Decision log

Every real choice made while building Atlas: what was decided, why, what else was considered, and what it cost.
Newest first. Each entry is short on purpose; the linked files have the detail.

---

### 2027-01-02 · Records carry a mark, so sync never takes older ones for the newest (KEPT-R1)
- **Decision:** before sync notes which records the phone has, the records get a higher number on the disk, and the note gets the same. When the
  records here have a lower number than the note, sync starts over and deletes nothing. **Why:** every way the records could change under sync
  had to remember to reset it, and one didn't: an older database that opened again had what was newer deleted on the PC too. **Alternatives:** one more
  reset at that place, which leaves the next forgotten one; or only deleting what he was seen to delete, a change to the rules on both devices.
  **Cost:** one number in the file, and after going back to an older Atlas and forward again, one sync that takes everything in again. Detail: `docs/rewrite/kept.md`.

### 2027-01-02 · A kept copy is always the newest by name, and news until he has read it
- **Decision:** before Atlas replaces reminders and memories it keeps a copy with a time in its name. That time is now the clock's, or one
  more than the newest copy's, whichever is later. And the message about a copy no longer ends by itself after a week. **Why:** "was he told?"
  compares those times. With a clock that was set back, the copy was kept but he was never told. **Alternatives:** a list of the copies he was told about:
  it fixes the message, but not which copy is put back first, or a copy replaced by one with the same name. **Cost:** after a clock
  jump, a copy's name can show a later time than when it was made; a message he never taps away stays. Detail: `docs/rewrite/kept.md`.

### 2026-12-24 · Atlas hears on the laptop first, the cloud is the backup (R28)
- **Decision (King Anjy):** Qwen3-ASR on the laptop's graphics card goes first, then the cloud speech models, then Android's
  recogniser. Hausa, Yoruba and Igbo still go to the cloud. **Why:** it's free, most of what he says stays on his own devices, and it
  scores better than Whisper on public tests. **Alternatives:** cloud first, as before; a paid service, more accurate but
  not free. **Cost:** it uses the graphics card, and with the laptop off Atlas is back on the cloud. **Checked the same day** on
  fifty lines in his own voice: 11.8% of words wrong, against 13.7% for Whisper large-v3 (the numbers and their limits: ROADMAP M4). Its confidence
  score didn't tell right from wrong, so no approval rests on it. Detail: ROADMAP M4; `desktop/hear-server/README.md`.
- **Also decided the same day:** it is fine-tuned on his own voice, on his own laptop, and used only if it wins a test it was never trained on.

### 2026-12-24 · The voice is settled: Atlas's current voice stays
- **Decision (King Anjy):** keep the current voice, and no more voice work or fine-tuning unless he asks. This replaces
  "George, for now" (2026-12-23). **Backups:** K1, an original Qwen3-TTS design (`tools/voicelab` at `cfb8d98`, seed 2124),
  and Kokoro's Lewis. Heart, Bella and Nicole stay in the Voices list. **Why:** he listened to the new designs and
  is satisfied with the voice he has. **Cost:** K1 needs the graphics card that hearing uses, so Lewis, which runs on the
  processor, is the backup that always works. Detail: ROADMAP M4.

### 2026-12-24 · An unsure hearing approves nothing, and no words are lost (R22, steps 1 and 2)
- **Decision:** every spoken message carries how surely it was heard, and that is checked where approvals are decided,
  not only told to the AI. Heard surely: a yes counts as before. Heard badly: it never does; Atlas asks again and names
  what it's for. When the engine gives no score (Gemini, some phones), only a short plain "yes" counts, never a lone
  "okay", a yes inside a longer sentence, or "always". A no always counts. **Why:** a cough written down as "okay"
  could have allowed a payment. **Alternative:** refuse every yes from an engine without scores, which would leave
  Gemini users unable to approve by voice at all. **Cost:** Atlas sometimes asks once more.
- **Decision:** talk for up to 10 minutes, cut in the pauses into pieces of under a minute; a recording no service could
  write down is kept 30 minutes (encrypted on the phone, only in memory on the PC) and its words approve nothing.
  **Alternative:** one big upload, which passes a service's size limit or times out on a slow line.
  Code: `hearsure.js`, `hearlong.js`, `hearkept.js`; `HearSure.kt`, `HearLong.kt`, `HearKept.kt`. Notes:
  `docs/design/hearing/NOTES.md`.

### 2026-12-22 · A yes names the request it answers (for 0.12.3, R17)
- **Decision:** every request for your OK has a number and a fingerprint of what was shown; a yes must carry both, from
  every button, the other device and the chat. **Why:** a late yes could approve the bot's next request, even a payment.
  **Alternative:** only the time it was asked, which two requests can share, and which doesn't notice changed arguments.
  **Cost:** both devices must be updated to allow things for each other, and Atlas sometimes asks once more in the chat.
  Code: `approvalid.js`, `ApprovalId.kt`. Report: `docs/process/R17-REPORT.md`.

### 2026-12-22 · The AI's hands can't touch Atlas itself (for 0.12.3)
- **Decision:** the AI's clicks, keys and touches are refused when they'd land on Atlas's own windows, orb, dialogs or
  notification buttons, checked in the lowest layer right before each one; and Atlas's windows take no input while the
  AI is sending any. If the owner can't be told, it's refused. **Why:** only you approve things, and a misled bot could
  have pressed Approve. **Alternative:** a rule in the bot's instructions, which is what a hostile page attacks.
  **Cost:** a click of yours in Atlas in that same moment is dropped. **Not covered:** commands
  (`docs/process/R16-REPORT.md` §4). Code: `desktop/pcguard.js`, `desktop/inputshield.js`, `OwnScreen.kt`.

### 2026-12-21 · The other secure stores never replace their key nor write over what they can't open (0.12.2, R12)

- **The flaw** (0.12.1 review R1, fixed then only for the AI keys and the link code): on the phone, Email, Connections,
  Vault and Trading each looked their Keystore key up with `getEntry` and made a new one under the same alias whenever
  that said "none". On Android 12+ (keystore2) `getEntry` says "none" during any passing Keystore error, and making a
  key under an alias that exists replaces the old key. One bad moment, even a plain read, lost the saved email
  password, every connection token, every vault entry or every exchange key for good. A second flaw sat on top, on both
  devices: a store that couldn't open its file read it as empty, and its next save replaced the file.
- **Decision:**
  - Keys: each store's keys are a `KeyRing`, the rule Secrets.kt proved in 0.12.1 (`StoreKeys` in `SealedFile.kt`, one
    Keystore glue in `KeystoreKeys.kt` that Secrets.kt now shares). The store's old alias is asked for by name with
    `getKey`, never made; a new key gets a new alias (`<store>_v2_k<time>_<random>`) and is made only when no key exists
    at all; opening tries every key.
  - Files: never written over while they won't open (`SealedFile` on the phone, `sealedfile.js` on the PC). A write
    first copies the unreadable file aside byte for byte (`unopened/<name>.<time>`); every read tries those copies and
    merges back what opens, the main file winning; a copy is deleted only after its merge is on disk.
  - PC `mcp.js`, whose tokens are sealed one record at a time inside `connections.json`: an edit that gives no new
    token keeps the sealed one exactly as it is; a new token replaces it, but the old sealed text stays in the record
    (`held`) until it decrypts again; a list that couldn't be read at start is never written over.
- **Why keep the old alias instead of moving everything to a new key:** the files stay byte-for-byte what they were,
  with the same key, so nothing has to be migrated (nothing to crash halfway) and an earlier Atlas still opens them.
  Moving each store into `atlas_secrets.xml` was considered and rejected: the brief asked for the stores' formats to stay
  as they are, and a move is a crash-safety problem of its own (0.12.1 needed R2, R3 and R8 for its one move).
- **Why keep aside and merge instead of refusing to save:** refusing is simpler and loses nothing either, but when the
  file never opens again (the key truly gone, a phone transferred from another one) the user could never save a sign-in
  again. With a kept copy, saving works at once and nothing is lost if the error passes. Cost: a merge rule per store
  (by id for the vault, by name for tokens and keys: the main file wins, and a connection or account removed meanwhile
  stays removed), one extra write when a kept copy comes back, and a notice in Me while something stays locked.
- **Why a removed connection's or account's kept token is dropped at the merge:** the user removed it. It needs the
  list (connections.json, trading.json) to be readable; if it isn't, everything is kept.
- **Alternatives not taken:** one shared key for all stores (separate families keep each store's data tied to its own
  alias); trusting `getKey`'s "none" enough to make a key under the old alias (that is the R1 reviewer's minimum, but
  the new-alias rule is what 0.12.1 shipped and tested); deleting a copy that never opens after some time (never: a
  passing error must not destroy anything).
- **Detail:** `docs/process/R12-REPORT.md`.

### 2026-12-08 · AI keys and the sync code encrypted at rest on both devices (0.12.1, roadmap M1's first patch)

- **Decision:** every secret Atlas keeps on disk is encrypted. On the phone each one is its own AES-256-GCM envelope
  (`enc1:` + base64(IV ‖ ciphertext ‖ tag)) in `shared_prefs/atlas_secrets.xml`, sealed with a non-exportable Android
  Keystore key (`Secrets.kt`, `SecretStore.kt`). On the PC each one is a Windows-encrypted value (`safeStorage`, which
  is DPAPI) in `secrets.json`, owned by the main process (`desktop/secrets.js`). The page still reads and writes one
  `prefs.json`; the main process splits the secrets out on the way in and puts them back on the way out.
- **The audit** (what was found at rest before this patch, and what changed; the full table is in
  `docs/process/M1-SECRETS-REPORT.md`):
  - plain text before, encrypted now: the AI key pools, including ElevenLabs' (`keys_<id>` / `prefs.keys`); the sync
    code, which is also the Device Link code; Share My AI Keys' bookkeeping (`keyshare_meta`, `keyshare_inbox` /
    `keyshareMeta`, `keyshareInbox`), whose `added` and `seen` lists hold raw keys; and the phone's pre-pool single keys
    (`key_<id>`, `gemini_key`);
  - a piece of a key in plain text: remembered voices were named by the key's last 6 characters, and a phone log line
    printed a key's last 4. Both now use a fingerprint, `keyTag` (SHA-256, 12 hex characters);
  - already encrypted, unchanged: email, connections, trading, the vault;
  - no secrets: `sync-state.json`, `sync-gone.json` (fingerprints, positions, ciphertext rows), state, chat, bot files
    and logs (the model never sees a key), and the hotword crash note;
  - in memory only, never on disk: the PC voice server's per-run token.
- **Why per value, not one blob:** a passing Keystore error then only ever hides one value, and the user replacing one
  key never destroys the others. One blob would cost one Keystore call at start instead of N, but adding one key after
  such an error would replace every other secret too.
- **Crash-safe moves:** encrypt; write; read back and decrypt; compare; only then delete the plain copy. "Verified"
  means the envelope opens: GCM's tag proves it is exactly what was sealed.
- **Both copies found:**
  - The envelope won't open this run: neither copy is used or touched, and the next start tries again (review R3).
  - Phone: the encrypted copy wins (the brief's rule). `atlas_ui.xml` is never written after the move, so its copy can
    only be the same or older, and a release APK can't be downgraded without wiping the data.
  - PC (review R13): the same value (a crash during the move) → the plain copy goes. Different values → the plain one
    is newer, because only an older Atlas writes secrets to `prefs.json`: the user went back to 0.12.0 (the installer
    keeps the data) and came forward again. It is sealed in place of the envelope; a key pool keeps the keys of both.
    This refines the brief's literal rule, whose purpose is the crash case (equal values). Without it, the PC would
    silently go back to an old link code and stop syncing with the phone.
- **When encryption is refused:**
  - At the move, the value stays in plain text where it was. Atlas works as before, says why in Me → Brain, and tries
    again at the next start.
  - At a later write, the value is kept in the secrets file itself, in place of its envelope, in one atomic write (phone
    `raw1:` + the value; PC `raw:` + base64, the brief's `enc:`/`raw:` convention). A crash can then never leave an
    older envelope that wins (review R2, R6).
  - Considered: writing the plain copy back to the old file. Rejected: that takes two files, so there's a window where
    the older envelope wins.
- **The Keystore key (review R1):** a key is only ever made under a brand-new alias (`atlas_secrets_k<time>_<random>`).
  Keys are looked up with `getKey`, which is truthful about absence; on keystore2, `getEntry` and `containsAlias`
  answer "absent" on any error. A Keystore that wrongly reports no key can then only add a second key, never replace
  the one the envelopes need. Opening tries every key, newest first.
- **Unreadable values:**
  - Read as missing, reported plainly, and kept until that value is written again.
  - Share My AI Keys never observes a pool it couldn't unlock: it only looks empty, and observing it would mark every key
    removed and delete them on the other device too.
  - A share from the other device may fill such a pool ("share it from your other device").
  - Share My AI Keys' own bookkeeping counts as rebuildable: if it can't be unlocked it starts afresh, which can only add
    keys, never remove them.
- **Also decided:**
  - The phone excludes `atlas_secrets.xml` from cloud backup and device-to-device transfer: sealed with this phone's
    Keystore key, a copy could never be opened elsewhere.
  - The move deletes, instead of sealing, an empty pool and a pre-pool key whose pool exists (review R4, R5).
  - The PC unlocks at app `ready`, before the window exists, so the page never sees a half-loaded state.
- **Considered and not taken:**
  - Jetpack's EncryptedSharedPreferences: deprecated, a new Maven dependency, and its own master-key handling.
  - A Keystore-wrapped data key (one Keystore call per start): it keeps an exportable key in memory, and the brief asks
    for values sealed directly by a non-exportable key. Measured instead (the report).
- **Cost:**
  - Rolling back to 0.12.0 finds no plain keys or code. The user adds them again, or shares them from the other device.
    No plain copy is kept "for rollback".
  - Each cold start pays one Keystore open per kept secret, measured on the emulator.
  - The PC's crash-safety rests on atomic file renames and DPAPI; Windows wasn't run here (the node tests stand
    `safeStorage` in).

### 2026-12-08 · A roadmap that steers the work ([ROADMAP.md](../ROADMAP.md))

- **Decision:** one file holds the plan from 0.12.0 to the final Atlas:
  - milestones M0–M8, then P (polish), then U (the ultimate Atlas);
  - each milestone has items, measurable "done when" targets, what it needs from you, and its decisions, each with a
    default.

  I follow it in order without being prompted.
- **Why this order:**
  - Encrypting your AI keys and sync code comes first, because both sit in plain text on both devices today.
  - The store comes next, because memory, bots and files all sit on it.
  - Then the brain, with an eval set so intelligence is measured.
  - Then bots, then voice.
  - Shared files come before trading.
  - The Windows app comes last among the big pieces, because it needs every other crate in Rust.
  - Polish comes after the Windows app, so the PC is polished once, in its final toolkit.
- **Also decided:**
  - A Health page counts reliability, resource and speed numbers on your devices. It records counts only, never
    content.
  - The CI-only x86_64 build is for the deep rig's measurements only. The smoke test keeps installing your exact arm64
    APK.
  - Pushes that only change docs no longer rebuild the app.
- **Where the spec and your later word differ**, the later word wins. ROADMAP.md §9 lists each difference.

### 2026-12-08 · Your messages use the reading font (bug fix, 0.12.0)
- **Cause:** `MainActivity.text()` turns small headings (HEAD under 18sp) into Geist SemiBold. HEAD and READ are the
  *same* Newsreader typeface object, so the 17sp message text was mistaken for a heading.
- **Fix:** set READ explicitly on the message bubble. **Lesson:** comparing objects by identity (`===`) to infer intent
  breaks when two names share one object.

### 2026-12-02 · Trading fails closed on unreadable instrument data
- **Decision:** refuse opening orders whose point value, limits or size can't be read; still allow closing (LIVE closes
  always ask). **Why:** a broker sending bad data must never slip an order past your limits; but blocking closes could
  trap you in a position. **Where:** `rust/crates/atlas-rules/src/trade.rs`, `desktop/traderules.js`.

### 2026-12-01 · Rewrite in Rust (C++ only through existing engines)
- **Decision:** one Rust core for both devices; Kotlin only for Android's required glue; Windows app in Rust with
  Slint; C++ only via llama.cpp / sherpa-onnx / ONNX Runtime. **Why:** Rust is as fast as C++ but prevents memory-safety
  bugs; one core ends phone/PC drift (most past bugs). **Considered:** Kotlin on Windows (needs a JVM, ~150–300 MB
  more RAM), Tauri (lighter than Electron but still a web view). **Cost:** weeks of work; the Windows UI is rebuilt.
  **Detail:** `docs/rewrite/ARCHITECTURE.md`.

### 2026-12-01 · Slint for the Windows interface
- **Why:** in the same animated-orb test, Slint idled at 0% CPU and ~9% animating vs iced's ~96%; it has accessibility,
  a tray, blur and springs. **Cost:** its free licence needs a "Made with Slint" credit in About.
  **Detail:** `docs/rewrite/ARCHITECTURE.md`, `docs/rewrite/spike/`.

### 2026-12-01 · Strip native libraries (0.11.6)
- **Cause:** the app module named no NDK version, so Gradle couldn't strip llama.cpp's debug info. **Effect:** APK
  75 MB → 26 MB, ~187 MB less storage.

### 2026-11-25 · Trading stop switch syncs across devices (0.11.4)
- **Decision:** a stop on either device stops the other at the next sync; only your own tap re-enables. Open orders
  on the other device are *not* auto-cancelled (could cancel your protective stops) — Atlas offers to.

### 2026-11-18 · Autonomy levels instead of asking for everything (0.11.0)
- **Decision:** Careful / Balanced (default) / Autopilot; risk tiers; scoped grants; Undo instead of asking for
  reversible actions. **Why:** you were tapping approve too often. **Never weakened:** money, deleting, new recipients,
  security and installs always ask; only your own words or taps grant anything.

### 2026-11-17 · Repo made public (as `anjystar10/atlas`, clean history)
- **Why:** free GitHub Actions minutes. **How:** a fresh repo with history rewritten to remove the signing key and your
  email; the old `atlas-app` stays private as a backup; the signing key lives encrypted in the repo.

### 2026-11-12 · Bots v2: standing bots with agents and sub-agents
- **Detail:** `docs/BOTS_V2.md`, research in `docs/process/grok-bot-research.md`.
