# Atlas concept map

**What this is:** every computer-science / engineering concept Atlas uses, and exactly where in Atlas it lives. When you
learn a concept, find it here, open the files listed, and you'll see it working in a real system you use every day.
Kept up to date with every change (see "How this stays current" at the bottom).

Legend for where: 📱 phone (Kotlin, `app/src/main/java/com/anjy/atlas/`) · 💻 PC (JavaScript, `desktop/`) ·
🦀 Rust core (`rust/crates/`) · 🧪 tests (`app/src/test`, `desktop/test`, `rust/crates/*/tests`, `tools/*.json`)

---

## 1. Version control & shipping

| Concept | Where in Atlas | What to look at |
|---|---|---|
| Git: commits, branches, merges | the repo itself | `git log` on any branch; every commit message says *why*. Branch meanings: `docs/process/README.md` §2 |
| Semantic versions | `app/build.gradle.kts` (`versionName`, `versionCode`), `desktop/package.json`, `CHANGELOG.json` | why `versionCode` must always go up (Android refuses a lower one) |
| Continuous integration (CI) | `.github/workflows/check.yml` (compile + tests), `rust.yml`, `build.yml`, `desktop.yml`, `smoke.yml` | each file is a list of steps a GitHub machine runs on every push |
| Code signing | `signing/atlas.jks.enc`, `build.yml` "Unlock the signing key", `📱 Updater.kt` | why an update must be signed by the same key, and how the key stays secret (encrypted in the repo, password in a GitHub secret) |
| Self-updating apps | `📱 Updater.kt`, `💻 renderer/updates.js`, `selfhost.js`, `releases` branch `latest.json` | version compare, SHA-256 check, signature check before install |

## 2. Programming languages & how they connect

| Concept | Where | What to look at |
|---|---|---|
| Kotlin (Android's language) | everything under `📱` | `Conversation.kt` (the chat loop) is a good first read |
| JavaScript / Node.js / Electron | everything under `💻` | `main.js` = the "main process" (system access), `renderer/` = the window (UI) — Electron's two-process model |
| Rust | `🦀 atlas-rules/src/*.rs` | `consent.rs` is the smallest complete example: a rule, its docs, its tests |
| Ownership & borrowing (why Rust has no use-after-free) | any `🦀` function taking `&str` vs `String` | compare with Kotlin/JS, which use a garbage collector instead |
| FFI (calling one language from another) | `🦀 atlas-ffi/src/lib.rs` ⇄ `📱 RustCore.kt` | UniFFI generates the Kotlin side; `rules_call(rule, json)` is the single door; JSON crosses the boundary |
| The same Rust in the Windows app (a Node-API part) | `🦀 atlas-node/src/lib.rs` ⇄ `💻 desktop/rules.js`, `preload.js`, `renderer/rules.js` | Atlas on the PC is JavaScript, run by Node inside Electron. Node can load a file made by another language if it offers functions Node knows how to call: that's Node-API. Ours offers one: `call(rule, json)`. The page isn't allowed to load such files (a web page that could would be dangerous), so `preload.js`, which sits between page and app, hands it that one function and nothing else |
| Two copies, one decision | `💻 desktop/rules.js` (`rule`, `strict`) | Rust answers; if it can't, the old JavaScript does, and that is counted. For most of what approves, limits or moves money (every order, every yes, what a bot may use) both answer every time, and if they ever differ Atlas refuses or asks. So for those a broken Rust can make Atlas ask too often, never too little. A few limits are Rust's alone, such as how long bots may go on answering each other; `docs/rewrite/pc-rules.md` lists them |
| Native libraries (`.so`) & ABIs | `app/build.gradle.kts` (cargo-ndk, `arm64-v8a`), APK `lib/arm64-v8a/libatlas_ffi.so` | why the phone needs ARM machine code and the emulator x86_64 |
| Stripping / debug symbols | `app/build.gradle.kts` (`ndkVersion`, `StripRustLibs`) | 0.11.6 shrank the APK 75 → 26 MB by stripping debug info |

## 3. Data, storage & formats

| Concept | Where | What to look at |
|---|---|---|
| JSON | everywhere; stores, sync records, fixtures | `tools/*-fixtures.json` |
| Atomic writes (no half-saved files) | `📱 Store.kt` (AtomicFile), `SecretStore.kt` (one `commit()` replaces a value), `💻 renderer/store.js`, `secrets.js` | write to a temp file, then rename; a write either fully happens or not at all, so a crash can't leave an older copy that wins later |
| SQLite (coming in phase 2) | `docs/rewrite/ARCHITECTURE.md` storage section | why a database beats rewriting one JSON file per edit |
| Time zones, DST, Unix time | `🦀 when.rs`, `schedule.rs`; `📱 core/When.kt`; `💻 renderer/when.js` | Africa/Lagos has no DST; tests also run New York, London, Lord Howe to catch DST bugs |

## 4. Networking & the AI brain

| Concept | Where | What to look at |
|---|---|---|
| HTTP APIs, REST, JSON bodies | `📱 Providers.kt`, `Gemini.kt`; `💻 renderer/brain.js` | each AI provider's request and response shape |
| Streaming responses | `📱 Conversation.kt`, `💻 brain.js` | the reply arrives word by word; the UI redraws only the changed bubble |
| Rate limits & retries (429, backoff) | `📱 KeyRouter.kt`, `💻 brain.js callWithKeys` | a pool of keys; a key that hits its limit "rests" and the next one is used |
| LLM tool calling | `📱 Tools.kt`, `Aware.kt`; `💻 renderer/aware.js` | the model asks for a tool by name with JSON arguments; Atlas runs it and sends back the result |
| Prompt / context building | `📱 Aware.kt` (the "situation brief"), `SelfAware.kt` | what Atlas tells the model about you, your devices and itself on every turn |
| Prompt injection (security) | `🦀 consent.rs`, `autonomy.rs`; `💻 renderer/crew.js` | why text from web pages or emails can never approve anything — only your own message can |
| Local speech model, and why its confidence isn't proof | `desktop/hear-server/server.py` | a speech model turns sound into text; "local" means it runs on your own laptop's graphics card, so there is no fee, and the sound stays with you unless it isn't sure and a cloud service is asked too. It also gives a score for how sure it is, but in our tests wrong text scored as high as right text, and pure noise came back as the hint (the list of names we give the model to help it) with a high score. So the score never approves anything: Atlas must show or read back what it heard, and only your yes counts |
| Latency: where waiting comes from | `docs/rewrite/fast.md`; Me, Voice shows the parts of your last reply | The wait before a first word is a chain: knowing you've finished, writing it down, reaching the service, the service reading the request, its first word, the voice. You shorten a chain by measuring each link first, then doing links at the same time, ahead of time, or not at all |
| Round trips and keeping a line open | `💻 fastnet.js`, `📱 Fast.kt` (`prepare`), `🧪 tools/fastbench/` | From Lagos to NVIDIA and back takes about 0.2 s. A new secure line needs two or three such trips before the first word of the question leaves. A line that is already open needs none, so Atlas opens it while you're still speaking |
| Prompt caching: the same beginning | `🦀 atlas-rules/src/fast.rs` (`data`, `policy`, `window`) | A model reads from the front. If a service remembers a beginning it has just read, only what comes after the first changed letter is read again. So what never changes goes first and the clock goes last |
| Sending only what's needed, and repairing a wrong guess | `🦀 fast.rs` (`pick`, `wants`), `tools/fast-fixtures.json` | Choosing can go wrong, so the choice is generous, falls back to everything in doubt, and a wrong one mends itself in one step |

## 5. Security & cryptography

| Concept | Where | What to look at |
|---|---|---|
| Symmetric encryption (AES-256-GCM) | `📱 Sync.kt`, `💻 renderer/sync.js`, `🦀 atlas-sync` | sync records are encrypted with a key derived from your link code before they leave the device |
| Key derivation | same files | turning a human code into a strong key |
| Android Keystore / secure storage | `📱 KeystoreKeys.kt` (the one place that looks up and makes Keystore keys, since 0.12.2); `Secrets.kt`, `SecretStore.kt` (AI keys and the sync code, since 0.12.1); `SealedFile.kt` with `Vault.kt`, `Email.kt`, `Connections.kt`, `Trading.kt` | a key made *inside* the Keystore that can't be exported: Atlas can only ask the Keystore to encrypt or decrypt with it. Look a key up with `getKey` (it says "none" only when there is none); `getEntry` and `containsAlias` also say "none" during a passing error |
| Encryption at rest | `📱 Secrets.kt`; `💻 secrets.js`, `mail.js`, `vault.js`, `trading.js` | secrets on disk are scrambled, so a copied file (a backup, a stolen laptop's drive) shows nothing; the canary in `tools/secret_canary.sh` checks no planted key is left in any file |
| OS-protected keys: DPAPI / safeStorage | `💻 secrets.js`, `main.js` (store:read / store:write) | Windows encrypts with a key tied to your Windows account; Electron's `safeStorage` is the door to it and works only once the app is "ready" |
| Authenticated encryption (AES-GCM) and envelopes | `📱 SecretStore.kt` (`enc1:` + base64(IV ‖ ciphertext ‖ tag)), `💻 secrets.js` (`enc:` / `raw:`) | a fresh random 12-byte IV for every value (never reuse one with the same key); the 16-byte tag proves the value is exactly what was sealed, which is why "it decrypts" counts as "verified"; the `1` in `enc1` is a format version, so a later format can be read beside it |
| Key rotation / key aliases | `📱 SecretStore.kt` (`KeyRing`); `SealedFile.kt` (`StoreKeys`: each store's old alias plus new ones) | a key is only ever made under a brand-new name, never over an old one, so a Keystore that wrongly says "no key" (keystore2 does, during errors) can't destroy the key every envelope needs. A store that had one fixed alias keeps using it, asked for by name; a newer key is made only if no key exists at all, and opening tries every key |
| Never write over what you can't read | `📱 SealedFile.kt` (`SealedFile`); `💻 sealedfile.js`, `mcp.js` | "I couldn't open it" is not "it's empty". A file that won't open is copied aside byte for byte ("parked", in `unopened/`) before a write replaces it, tried again at every read, and merged back when it opens; the copy goes only after its merge is on disk. The merge write and the change are two writes, so a crash between them can't bring back something just deleted |
| Crash-safe migration | `📱 SecretStore.kt` (`moveOut`, `upgrade`), `💻 secrets.js` (`unlock`) | encrypt; write the new copy; read it back and decrypt; compare; only then delete the old copy. Tests crash the "process" before and after every file operation and check a working copy always survives |
| Secret hygiene (logs, fingerprints) | `📱 SecretStore.why`, `Speech.VoiceCache.keyTag`; `💻 secrets.js why`, `speech.js voiceKeyTag` | errors are reported by their class name, never their message; a key is named by a hash ("fingerprint"), never by a piece of itself |
| Hashing (SHA-256), signatures | `📱 Updater.kt`, `selfhost.js` | proving a download is genuine |
| Fail-closed design | `🦀 trade.rs` (module docs + property tests) | when data is unreadable, refuse — never allow |
| Confused deputy, and check-then-act races | `💻 pcguard.js`, `inputshield.js`; `📱 OwnScreen.kt` (0.12.3) | a trusted helper (Atlas's hands) tricked by outside text into using *your* authority. Check who owns the target right before acting, and also shut the receiving side, because things can change between the check and the act |
| Binding consent to what was seen (fingerprints, replay) | `💻 renderer/approvalid.js`; `📱 ApprovalId.kt` (0.12.3) | an answer carries a one-time number and a hash of exactly what was shown, so an old or repeated yes can't be used for something else |
| Confidence (log-probabilities), and failing safe on "I don't know" | `💻 renderer/hearsure.js`; `📱 HearSure.kt` (R22) | a speech engine scores each word it writes; the worst part decides whether a spoken yes may approve anything, and an engine that gives no score is not treated as sure |
| Envelope encryption | `📱 HearKept.kt` (`KeptFiles`, R22) | a big file gets a random key of its own, and only that small key is sealed by the slow, hardware-backed one |
| Least privilege / approvals | `🦀 autonomy.rs`; `docs/BOTS_V2.md` | risk tiers: free, undo-able, ask-once, always-ask |

## 6. Concurrency & mobile systems

| Concept | Where | What to look at |
|---|---|---|
| Threads, main/UI thread, ANRs | `📱 MainActivity.kt` (background work + `runOnUiThread`), `RustCore.kt` (loads off the main thread) | why touching the disk on the UI thread freezes the app |
| Coroutines / async | `📱` (Kotlin coroutines), `💻` (async/await), `🦀` (tokio, from phase 2) | |
| Android services & lifecycle | `📱 AvatarService.kt` (orb), `HotwordService.kt`, `BotService.kt`, `AndroidManifest.xml` | foreground services, START_STICKY, why OPPO kills background apps |
| Alarms, Doze, exact timing | `📱 Reminders.kt`, `AlarmActivity.kt`, `TrigRun.kt` | AlarmManager, the battery-saving rules every timer must respect |
| Accessibility services | `📱 PhoneControl.kt`, `ScreenGate.kt` | how Atlas reads and taps other apps — and the rules that keep it background-first |

## 7. Distributed systems (two devices, one Atlas)

| Concept | Where | What to look at |
|---|---|---|
| Sync & conflict resolution | `🦀 sync.rs`, `📱 SyncPlan.kt`, `💻 renderer/sync.js` | last-writer-wins, tombstones (deleted items stay deleted), clock skew |
| Idempotency & dedupe | `🦀 triggers.rs` (claim keys) | why a price trigger fires on one device, not both |
| Message relay | `📱 Link.kt`, `💻 renderer/linkwire.js` | Device Link: your phone asks your PC to do things through a cloud relay |

## 8. Testing & quality

| Concept | Where | What to look at |
|---|---|---|
| Unit tests | `app/src/test`, `desktop/test/*.test.mjs`, `rust/crates/*/tests` | |
| Fixtures (golden answers) | `tools/*-fixtures.json` | one set of answers every implementation must match |
| Differential testing | `rust/crates/atlas-rules/tests/differential_rules.rs` + `tests/js/rules-cases.mjs` | the same random inputs through Rust and JavaScript; any difference fails |
| Property testing | `rust/crates/atlas-rules/tests/*` (proptest) | "for ALL inputs, a money order with unreadable data is refused" |
| Fuzzing | debugger's harnesses (see PROGRESS.md) | millions of hostile inputs looking for crashes |
| End-to-end / smoke tests | `tools/smoke.sh`, `.github/workflows/smoke.yml` | a real emulator taps through the real app |
| Canary tests | `tools/secret_canary.sh`, `.github/workflows/secrets-canary.yml` | plant a recognisable fake secret, run the real app, then search every file and log for it: finding it anywhere means a leak |
| Fault injection (simulated crashes) | `📱 SecretsTest.kt`, `SealedStoresTest.kt`, `💻 test/secrets.test.mjs`, `test/sealedfile.test.mjs` | a stand-in file system that "dies" at step N, run for every N; a stand-in Keystore that behaves as keystore2 does during an error (says "no key", and replaces a key made over an existing alias) |
| Red, then green (a test that proves the bug) | `📱 SealedStoresTest.kt` (branch `fix-keystore-stores-red`); `💻 test/sealedfile.test.mjs` | write the test first and run it on the old code: it must fail there, for the reason you think. Only then is "it passes now" evidence that the fix fixed it |
| Linting | `cargo clippy` in `rust.yml` | a strict reviewer that never sleeps |

## 9. Interface & graphics

| Concept | Where | What to look at |
|---|---|---|
| Custom views & drawing | `📱 stoa_*.kt`, `OrbPainter.kt` | how the glass panels and the orb are drawn by hand |
| GPU shaders | `📱 OrbGl.kt`, `assets/orb.frag` | the orb's liquid look, computed per pixel on the GPU |
| Design tokens & themes | `📱 Design.kt`, `ThemeData.kt`; `tools/themes.json` | one set of colours/fonts feeding every screen; contrast checked |
| Typography | `📱 Design.kt` (`Type`) | Newsreader for reading, Geist for UI — and the 0.12.0 bug where the two got mixed up |
| GPU-rendered native UI (coming) | `docs/rewrite/spike/slint-orb` | the Slint test that chose the Windows UI toolkit |

---

## How this stays current

Every change to Atlas must update the docs it touches: this map (new concept or new place), `docs/decisions/` (any
real choice between options), and `docs/rewrite/PROGRESS.md` (rewrite work). This rule is in the brief every agent
reads (`docs/process/REWRITE.md`). If you ever find something here that's out of date, that's a bug — say so.
