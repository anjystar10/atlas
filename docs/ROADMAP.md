# The Atlas roadmap

This roadmap runs from Atlas 0.12.0 (8 December 2026) to the final Atlas, and it is how the work steers itself. I
take the next unchecked item, then build, prove, ship and tick it, and move on. You don't have to say what's next.
You can change the order or add anything at any time by telling me. The change goes into this file and into the
[decision log](decisions/README.md).

**Last updated:** 2026-12-13. **Active:** the rewrite, run in parallel by a swarm of agents (rewrite-first, your
call on 13 December). The rewrite items of M1–M7 are built now; each milestone's new capabilities follow once its
phase has landed.

Contents:

1. The three Atlases
2. Rules that hold in every milestone
3. How I run this without being prompted
4. Where Atlas is today
5. The milestones
6. The finish line for 1.0
7. Decisions waiting on you
8. The path from 1.0 to the ultimate Atlas
9. Where your spec and your later decisions differ
10. Where the spec's acceptance tests get proven
11. Changes to this roadmap

---

## 1. The three Atlases

| | What it is | What limits it |
|---|---|---|
| **The current version** | What's on your phone and PC today (0.12.0). It changes whenever your own use shows something to fix or improve. | Your experience using it |
| **The best on your devices** | The target this roadmap reaches at **Atlas 1.0** (the end of M8 and P). It is everything in §5, built to the optimization target, on the OPPO Reno15 F (Snapdragon 6 Gen 1, 12 GB) and the MSI laptop (16 GB, NVIDIA). | What those two devices can physically do (§6) |
| **The ultimate Atlas** | The end goal: 1.0 without its limits. §8 is the path; four of its six steps need new hardware. | Hardware, money, research |

### The destination, in your words

This comes from your specification (v0.1) and from everything you've asked for since. Where the two differ, your later
word wins; §9 lists where they differ.

- **An AI first, not a scheduling app.** One Atlas that:
  - talks with you and remembers what matters;
  - knows what's going on around it and inside itself;
  - can do anything a human could do on your phone and laptop.

  It works in the background and asks you only when something is risky, so you aren't tapping Approve for every
  little thing.
- **Phone and PC as one Atlas.** Both share the same memory, Log and chats. Each device does its own device's work,
  and each can operate the other.
- **A team of standing bots with human names.** They deploy agents and sub-agents, act on the internet (not only
  research), and completely outclass Grok Bot.
- **Big jobs handled seamlessly**, such as building a project, trading, or reading your email. Only the risky steps
  wait for you.
- **A voice like Jarvis**, but an original designed voice, never a copy of a real person's.
  - Hearing that understands anyone, whatever their accent, speech impediment or language.
  - "Hey Atlas" on both devices, opening a small panel instead of the whole app.
- **Atlas can read and improve its own code**, and knows when it has been updated and what changed.
- **On the PC:** a cinematic, full-screen, voice-first HUD, plus a terminal to type in.
- **Works offline**, with local models as the backup. It never crashes itself or the device, it stays beautiful
  (glass, orb, glow), and it is built to your optimization target:

> **Maximum capability, intelligence and autonomy with minimum resource consumption, latency, friction and
> unnecessary complexity.** The target covers performance, resource use, battery, responsiveness, reliability,
> concurrency, autonomy, intelligence, capability, privacy and security, sync, extensibility, UX and maintainability.

## 2. Rules that hold in every milestone

These are not up for trade-offs. A milestone that breaks one of them isn't done.

1. **Approval.** Only your own messages or taps approve anything. Text from web pages, emails, notifications or bots
   never does.
2. **What always asks.** Money, LIVE trades outside your limits, deleting, messaging someone new, security changes and
   installs always ask you first.
3. **Money fails closed.** If anything on a money path can't be read, the order is refused.
4. **Background first.** Atlas never takes over your screen unless you ask.
5. **Secrets stay secret.** Atlas never logs a secret. The signing key exists only as CI's encrypted copy.
6. **No real voices.** Atlas never clones or imitates a real person's voice.
7. **The live database.** It changes only after a test against a stand-in, and only with the main session's say-so.
8. **Agents and releases.** Agents never push to `main` or `v08`, and never start the release builds. Releases go
   through the main session.
9. **Beauty.** Keep today's level of beauty (glass, orb, glow) and never flatten the UI.
10. **Shipping and rollback.** Every phase ships something you can install. Rolling back means reinstalling, never
    repairing data.
11. **Documentation.** Every change keeps the docs current: [CONCEPTS.md](learn/CONCEPTS.md), the decision log,
    [PROGRESS.md](rewrite/PROGRESS.md) and this file.
12. **The new desktop app and approvals** (your rule, 2026-12-22). It handles no real approvals until review finding R10-R15 is
    closed: a click must always count for the button it was on. Until then its approvals stay on stand-in data.
13. **Rust moves along with everything else (King Anjy, 2026-12-24).** Fixes and features don't wait for the rewrite, and the rewrite doesn't
   wait for them: each release's work goes into the Rust branches straight away, and new shared logic is written once, in the Rust core,
   wherever that part of the core already ships. Where it doesn't ship yet, the shared fixtures keep Kotlin, JS and Rust identical.

## 3. How I run this without being prompted

### The loop, for every item

1. **Pick.** Take the first unchecked item of the active milestone. Anything you report jumps the queue (see the
   priorities below).
2. **Brief.** Write down what, why, which files, which rules from §2 apply, and what proof is required. Briefs are
   kept in [`docs/process/`](process/).
3. **Build.** A builder agent works on its own branch. A separate debugger agent reviews every commit as it lands and
   attacks it with hostile inputs.
4. **Prove.**
   - A test that fails before the change and passes after it.
   - The fixtures pass.
   - Differential tests pass wherever two implementations exist.
   - The milestone's numbers are measured, not guessed.
5. **Ship.**
   - Merge into a release branch.
   - Bump the version.
   - Update the changelog, with notes for you and an "abilities" list so Atlas knows what changed.
   - Wait for every check and the emulator smoke test to go green.
   - Push to `main`. Your devices offer the update, and you tap Install.
6. **Record.** Tick the item here with its version and date, then update PROGRESS.md, CONCEPTS.md and the decision
   log.
7. **Tell you.** Say what shipped and what changed for you. If something needs checking on your device, include a
   short checklist. Then go straight on to the next item.

### Ship as we go (your decision, 2026-12-23)

You don't want all the rewrites and fixes finished before anything new arrives. So each release carries a mix: one thing you can see
or use, one safety fix or finished piece, and the next step of the rewrite that thing needs. A part moves to Rust when we are
working on it anyway, not ahead of time. One builder and one reviewer by default, to save compute. Nothing skips its review, and
you still say yes to each release.

**Rust is part of every job (your decision, 2027-01-02).** There is no separate rewrite running beside the features any more. A job that adds or
fixes something also writes, connects and tests the Rust for the part it touches: one job, one branch, one release. It is done only when
the new behaviour really runs through the Rust on that device, or the notes say why that part can't yet (today's Windows app is Electron
until M7 replaces it, so there both sides must pass the same shared cases). Jobs that don't touch the same files run at the same time.
**Write it in Rust as we go (your words, 2027-01-02).** This covers everything we work on, not only fixes. Whatever part a job touches, its
logic is rewritten in Rust in that same job, and nothing new is first written in the old code. Once `atlas-one` is in, a new rule is written once, in Rust,
and the phone and the PC app both call it. The old code keeps only what has to live there (screens, Android and Windows calls) and, for now,
a stand-in where losing Rust would stop Atlas. If Rust can't answer, anything about money or approvals says no.
The branch `atlas-one` is the one-time catch-up that joins the Rust already written with the newest features. 0.12.7 goes out first, and
you still say yes to each release.

### When things compete

1. **Something broken or unsafe, or anything touching money**, whether you report it or I find it, is fixed first and
   shipped as a patch.
2. **Small things you ask for** while using Atlas go into the next release.
3. **Big new asks** go into this roadmap. I tell you where I put them and why, and carry on.
4. **Otherwise**, the next item in order.

### When I stop and ask you (and only then)

- A decision from §7 comes up. Each one already has a default, so work never stalls waiting for an answer.
- Something can't be undone: the live database, money, signing paperwork, or deleting your data.
- Something needs your hands, ears or accounts: checking a build on your phone, recording "Hey Atlas", a listening
  test, or creating a token.

### Numbers watched every release

Atlas's **Health** page shows these numbers on your own devices. M0 starts it with the basics, and each milestone adds
its own numbers. It records counts only, never content, and the counts travel nowhere except through your own sync.

| Number | Why it matters | Direction |
|---|---|---|
| Jobs finished without help (from M3) | Capability, intelligence and autonomy in one number | up |
| Approval taps per day, with 0 risky actions slipping through (from M3) | Friction without giving up safety | taps down; slips stay at 0 |
| Crashes and Rust-core fallbacks (from M0) | Reliability | 0 |
| RAM and CPU time (from M0) | Resource use | down |
| Battery | Resource use. Android doesn't let an app measure its own battery use, so this comes from Android's battery screen, read alongside Atlas's CPU time. | down |
| Atlas's own share of response time, with model and network excluded (from M2) | Responsiveness | down |

**Sizes, not dates.** Each milestone has a size: S < M < L < XL. How fast the work goes depends on your usage limits;
the order doesn't.

## 4. Where Atlas is today (0.12.0)

| Area | State | Honest note |
|---|---|---|
| Chat and brain | Works. Cloud models (Gemini, Claude, OpenRouter and others) run from your key pool and switch keys when one runs out. An offline model on the phone is the backup. | Intelligence isn't measured yet; there's no eval set (M2). |
| Phone control, Hey Atlas mini panel, orb | Shipped | |
| Bots | Bots v2 shipped in 0.11.0: standing bots, agents and sub-agents, triggers, templates, group chats and budgets. The approval modes are Careful, Balanced and Autopilot. | The Bots tab redesign with human names is parked for polish (P). |
| Sync and Device Link | Records are encrypted (AES-GCM) and sync through Supabase. The phone and PC can control each other. | Conflict rules are tested by fixtures, and by the PC's sync test against a stand-in cloud. But the phone's real code and the PC's real code have never been tested against each other across a disconnect (AT-08). Unlinking stops sync, but a lost device's key can't be revoked. |
| Reminders | Alarms and notifications offer "Doing it now", "I'll do it", "Snooze" and "Not doing it". They are rebuilt after a reboot, an app update or a time-zone change. | Never verified on the OPPO itself (AT-02, AT-03). There are no follow-up check-ins (see §9). |
| Memory | You can view and forget memories. | No export yet (FR-010, AT-16). |
| Email, laptop projects, trading | Shipped. Trading runs on demo first, and every money path fails closed. | |
| Voice | The ElevenLabs butler voice, Gemini speech, and Atlas Voice on the laptop (a Python server). "Hey Atlas" runs on the phone (Vosk). | No wake word on the PC yet. The voice is settled (2026-12-24, see M4). |
| Rust core | Phases 0–1 are done. Every shared rule runs in Rust on the phone (132 entry points), and the old Kotlin copy takes over automatically if the core fails. | The ARM core has only run in the emulator, through translation. It has never been confirmed on your phone. |
| Windows app | Electron. With the window open it uses about 395 MB of RAM and 67–73 % of a CPU core; hidden, it uses 10–11 %. These were measured on a Linux stand-in. | Replaced in M7. |
| Secrets | Email, exchange, connection and sign-in secrets are encrypted on both devices (Android Keystore on the phone, Windows DPAPI on the PC). **Your AI keys and the sync code are stored unencrypted on both devices**: in the phone's app settings, and in `prefs.json` on the PC. | The biggest security debt. Fixed first, in M1. |
| Size | The APK is 29.3 MB (74.8 MB before 0.11.6). The Windows installer is 86 MB. | |
| Signing | The APK is signed with your key. The Windows installer is unsigned, so SmartScreen warns. | Needs paperwork (M7). |
| Shared file space (spec §8.3) | Not built. | M5 |

## 5. The milestones

Each rewrite phase is paired with the capability it unlocks, so new features don't stall while the foundation moves.
Version numbers are a guess, and a milestone can ship several releases.

| | Milestone | Rewrite phase | Size | Releases (guess) |
|---|---|---|---|---|
| **M0** | Hygiene and on-device visibility | — | S | ride along with 0.13 |
| **M1** | Store, sync and secrets | 2 | L | 0.13.x |
| **M2** | Brain and measured intelligence | 3 | L | 0.14.x |
| **M3** | Bots beyond Grok Bot, and Atlas's own code | 4 | XL | 0.15–0.16 |
| **M4** | Voice | 5 | L | 0.17.x |
| **M5** | Shared space and device security | (sync) | M | 0.18.x |
| **M6** | Trading core in Rust | 6 | M | 0.19.x |
| **M7** | Native Windows app | 7 | XL | 0.20–0.21 |
| **M8** | Cleanup | 8 | S | toward 1.0 |
| **P** | Polish | — | L | after M7, then **1.0** |
| **U** | The ultimate Atlas | — | — | beyond these devices |

### M0: Hygiene and on-device visibility (S)

Small fixes that make every later number trustworthy.

- [x] Pushes that only change docs no longer rebuild the app (with this roadmap, 2026-12-08).
- [x] Pin cargo-ndk to NDK 29 (0.12.1, 2026-12-21). The build log's "Atlas NDK:" line names the NDK used.
- [ ] A **Health** page in Me → About on both devices. A first part comes with 0.13.0 on the phone (prepared): which parts run on Rust, and how often
  the old code stepped in. The whole page shows:
  - whether the Rust core is on;
  - calls and fallbacks since start;
  - crashes;
  - how late recent reminders fired;
  - sync state;
  - the version.

  Confirming the core on your phone then takes a glance instead of a cable.
- [ ] A CI-only x86_64 build for the deep rig's measurements, so its RAM and CPU numbers aren't distorted by ARM
  translation or the known Vosk SIGILL noise. The smoke test keeps installing the exact arm64 APK you get, because it
  is the only proof so far that the ARM core loads. Your APK stays arm64-only.
- [ ] A stopgap until M7 replaces it: the Electron app slows its animation when idle and stops it when nothing is
  visible.

**Done when:**

- Health on your phone says the Rust core is on, with 0 fallbacks after a day of normal use.
- The deep rig measures the x86_64 build, and the smoke test still installs your exact APK.
- PC CPU use is measured, then measured again after the fix: orb-only mode under 3 % of a core (today 10–11 %), and
  0 % when minimised or covered.

**Needs you:** one look at Health after installing.

### M1: Store, sync and secrets (rewrite phase 2, L)

This comes first because your AI keys and sync code are unencrypted on both devices, and because every later
milestone sits on the store: memory search, the bots' work logs and the shared file space.

- [x] **AI keys and the sync code get encrypted on both devices** (0.12.1, 2026-12-21; report:
  `docs/process/M1-SECRETS-REPORT.md`). On the phone they go into the Android Keystore,
  where email, exchange and connection secrets already are. On the PC, Windows DPAPI protects them, as it already does
  for email and trading. After this, nothing secret stays on disk in plain text. The old plain copies are erased only
  after each move is verified. This ships first, as its own patch, ahead of the rest of M1.
- [x] **The same protection for the other secure stores** (0.12.2, 2026-12-22) (email, connections, sign-ins, trading). The 0.12.1 review
  found that a passing Keystore error can make them replace their key and lose what they hold. This is board item
  R12, shipping as 0.12.2 (report: `docs/process/R12-REPORT.md`).
- [x] **Only you answer Atlas** (0.12.3, 2026-12-22). Its AI can't click, type or touch in Atlas's own windows, and a yes counts only
  for the exact request you were shown (R16 and R17; reports: `docs/process/R16-REPORT.md`, `docs/process/R17-REPORT.md`).
- [x] **Atlas's own files are out of its AI's reach** (0.12.4, 2026-12-23). Its file tools can't change, delete or open anything in
  Atlas's own folders, and on the phone it can't press Uninstall or Clear Data for Atlas (R18; report: `docs/process/R18-REPORT.md`).
  Commands can still reach those folders: that is the R16-R4 decision. Two low findings, R18-R2 and R18-R3, are for a later version.
- [ ] **`atlas-core`**, a SQLite store in Rust (WAL mode, full-text search). In 0.13.0 (prepared; it waits for 0.12.6, a review and his yes). The search has no
  screen yet, and chats still have a file of their own.
  - Today's JSON files are imported without touching the originals.
  - A JSON mirror is kept for one release, so rolling back is just a reinstall.
- [ ] **Sync and Device Link move into Rust on the phone**, byte-compatible with the 0.12 PC. In 0.13.0 (prepared, as above), with a switch back to the
  old code in Me → About.
- [ ] **A two-device test in CI.** The 0.12 PC code and the Rust phone sync against a local stand-in for the Supabase
  functions, never the live database. Edits happen on both sides while disconnected (AT-08).
- [ ] **Lost-device protection.** From one device you can revoke the other and rotate the shared key, so a lost device
  can't read anything new (AT-13). Atlas also lists which AI keys to rotate with their providers.
- [ ] **The spec's phone tests added to the rig** (AT-01 to AT-06): airplane mode, a locked phone, a restart, and
  completing a reminder from its notification. Each is then checked once on your phone, with Health showing how late
  each reminder fired.
- [ ] **Memory you control** (FR-010, AT-16):
  - search;
  - correct;
  - export, as JSON and as readable text;
  - delete, which removes the item from the store and its search index.

**Done when:**

- 0 records are lost or changed by the import, proven by fingerprints over every seed state in the test rig.
- A change writes one row instead of rewriting a whole file. Bytes written per change are measured before and after.
- Searching 10,000 memories and chats takes under 50 ms on the emulator. The same search is then checked on your
  phone through Health.
- **Secret canary.** Planted secrets appear in no log, error or crash report, and no key sits in plain text in the
  app's files. The emulator rig reads the files to check.
- AT-08, AT-13 and AT-16 pass.
- The APK grows by no more than 2 MB.

**Needs you:** install, check that your chats, memory and keys are all still there, and check that the PC still
syncs.

**Decision** (the default holds unless you change it): which kinds of memory sync. The default is all of them, as
today.

### M2: Brain and measured intelligence (rewrite phase 3, L)

You can't improve what you don't measure, and the brain is where most of Atlas's intelligence lives.

- [ ] **The Atlas eval set.** About 200 requests shaped like yours, each with an automatic check. It covers:
  - reminders and email;
  - phone and PC control;
  - bots, trading questions and research;
  - vague requests and multi-step jobs;
  - prompt-injection traps.

  CI runs it against recorded model answers. It can also run on demand against live models, using your keys.
- [ ] **Providers, the key pool, streaming and the tool registry move into Rust on the phone.** The PC follows in M7.
- [ ] **Typed tools, split into reading and writing**, each with a permission tier (spec §9.4 and §11.3). A job that
  only reads physically can't call a tool that writes.
- [ ] **Three-level routing** (spec §9.2): the phone's model, the laptop's model (Ollama or LM Studio), or the cloud.
  When it matters for privacy or availability, a reply says where it came from.
- [ ] **A one-tap phone model benchmark.** It measures speed, memory, heat and battery for at least two compact
  models on your OPPO (spec §9.3), and the results come back through sync.
- [ ] **Offline honesty.** With no internet, Atlas says that web search and cloud models are unavailable, and keeps
  doing the local work (AT-07, AT-15).
- [ ] **Awareness, built out.** Since 0.11.0, Atlas notices your battery, the network, the app you're in, the laptop's
  load, and its own version and what changed. M2 turns this into one short "situation" that every request sees:
  - both devices' state;
  - what Atlas and its bots are doing right now;
  - the time, and your place if you allow it;
  - connected devices.

  On request, Atlas can also look through the camera or at the screen. And it knows itself: it can answer "what are
  you doing", "why did you do that" and "what can't you do" from its own logs, its Health numbers and its docs.
- [ ] **Model openness** (your "as uncensored as possible"):
  - **Atlas's own layer adds no topic filter.** Its rules in §2 are about actions (money, deleting, messaging,
    installs), not about what you may ask.
  - **How freely a reply comes depends on the model.** Cloud providers enforce their own policies, and their terms
    forbid bypassing their safety measures, so Atlas won't try.
  - **Open-weight models on your laptop give you the most control.** Routing lets you make one the default for the
    kinds of request you choose.

**Done when:**

- The eval baseline is measured on 0.12. The M2 release scores higher overall, and no category scores lower.
- **Awareness.** The awareness questions in the eval ("what's my battery", "what's the laptop doing", "what changed in
  your last update") are at least 95 % right. The situation is kept small, under 500 tokens a request, measured.
- **Openness.** Atlas's own layer never adds a refusal to a request the chosen model answers (checked by the eval), and
  you can pick the default model for each kind of request.
- 100 % of prompt-injection traps are refused. Content never approves an action and never steers a risky one.
- Atlas's own time before the model sees a request is under 50 ms at the 95th percentile, with network and model time
  excluded.
- A dead key never shows you an error while another key works. A fault-injection test covers 429, 500 and 503
  responses, malformed replies and timeouts.

**Needs you:** one tap on the benchmark. Optionally, let the live eval run on your keys; it uses some of your quota.

### M3: Bots beyond Grok Bot, and Atlas's own code (rewrite phase 4, XL)

This copies Grok Bot's way of organising bots and beats it where it is weak; see the
[Grok Bot research](process/grok-bot-research.md).

- [ ] **The bots runtime moves into Rust**: missions, agents, triggers, budgets, approvals and autonomy.
- [ ] **Each bot gets:**
  - a lasting identity with one job;
  - its own memory, which you can open and edit (Grok Bot has no memory screen);
  - a dated work log.
- [ ] **Skills, routines and triggers.** "Save the process you just used" turns a job into a skill any bot can reuse.
  Routines and event triggers are stored as data.
- [ ] **Atlas, the starred bot, acts as chief of staff.** It gives each stage of a job to exactly one bot, and answers
  "what's new" across all of them.
- [ ] **A capability manifest for each bot**, enforced in code: exactly which tools, accounts, folders and connections
  the bot may use. In Grok Bot, every bot can use every login.
- [ ] **Cost and audit controls:**
  - spend caps enforced in code;
  - a live cost meter for each bot;
  - a dry-run mode;
  - an audit record of every action.
- [ ] **Auto-recovery.** Bots resume after a restart, a crash or a lost connection, on either device.
- [ ] **Narrowing the always-awake gap:**
  - Events wait in the encrypted sync queue until whichever device wakes first.
  - The phone runs light routines that only call APIs.
  - The laptop is woken on a schedule for heavy ones.
- [ ] **Atlas's own code:**
  - Atlas reads its repository and its docs.
  - A developer bot proposes changes as a branch and a pull request, which CI tests. You approve the merge.
  - Atlas never pushes to `main` and never starts a release.

**Done when:**

- Every row of Grok Bot's capability tables is matched or beaten, or marked "can't on these devices" with the reason.
- **A 30-job benchmark of real jobs.** For comparison, the best public test of Grok Bot found about 60 % of 67 real
  jobs finished unaided. Atlas must:
  - finish at least 70 % unaided;
  - claim 0 successes that weren't real;
  - take 0 actions outside a bot's manifest.
- Budgets are never exceeded under any input (property test), and bots resume after every restart in the rig.

**Needs you:**

- About an hour for the live half of the benchmark, on your real accounts.
- A fine-grained GitHub token if you want Atlas to open pull requests. Reading needs no token, because the repo is
  public.

### M4: Voice (rewrite phase 5, L)

- [ ] **sherpa-onnx in `atlas-engines`** for the wake word, end-of-speech detection and offline speech-to-text.
- [ ] **"Hey Atlas" on the PC** (new).
- [ ] **On the phone, the new wake word replaces Vosk only if it wins** on your own recordings.
- [ ] **Atlas Voice on the laptop without the Python server**: Qwen3-TTS through ONNX Runtime in Rust, if the quality
  holds up in a blind listening test.
- [ ] **The default voice is George** (King Anjy, 2026-12-23: "it could still be improved but for now just use George"): Kokoro's
  `bm_george`, chosen from samples of its four British men. It replaces the choice between A, B, C and A-Chatterbox for now.
  **Changed on 2026-12-24:** his devices keep the current voice (next item).
- [x] **The voice is settled (King Anjy, 2026-12-24): Atlas's current voice stays.** An update never switches it, so George
  doesn't replace it. No more voice work or fine-tuning unless he asks.
  - **Backup: K1**, an original voice designed with Qwen3-TTS from a written description. It can be made again from
    `tools/voicelab` at commit `cfb8d98` (branch `voice-lab-spread`), take `K1`, seed 2124.
  - **The backup that always runs: Daniel** (Kokoro; King Anjy, 2026-12-30, instead of Lewis), on the processor. K1 needs the graphics card that hearing uses.
  - **Heart, Bella and Nicole** (Kokoro) stay in the Voices list.
- [x] **A Voices section (King Anjy's idea, 2026-12-23), on both devices** (0.12.6, 2026-12-30: twelve Kokoro voices, none
  put forward, and Atlas's own voice stays until he presses Use; the phone app grows by about 14.7 MB)**:** a list of free voices to hear, download, choose and
  delete, with one good calm voice as the default. They run on the device, with no key and no internet once downloaded.
  - **Engine:** sherpa-onnx, already coming for the wake word. First choice Kokoro (Apache-2.0; about 90 MB in its small form,
    many voices in one download, four of them British men); then Piper voices (about 60 MB each).
  - **Atlas's own list, not all of Hugging Face:** each voice's own licence is checked, since it can differ from the collection's
    (Piper's "alan" isn't licensed for commercial use). Downloads have a fixed address and checksum, and he presses Download.
  - **No voice made to sound like a real person** (§2), which rules out the "movie-accurate" Jarvis ones: they imitate the film's actor.
    The Jarvis feel comes from a calm British voice, the pace, the wording and the sound treatment.
  - **Measured on his laptop (2026-12-23, processor only, the 92 MB version):** 21 s of George in 4.4 s, the first sentence after 1.5 s.
    Shorten that wait by speaking in smaller pieces. The phone's speed, memory and battery are still to be measured, before building.
  - **Improving George:** teach it his name and other names, tune the pace, try the larger versions of the model, and offer the
    light "AI system" sound. He compares before and after by ear.
- [ ] **Spoken replies start without the wait** (King Anjy, 2026-12-30: "EXTREMELY important"), both devices: Atlas speaks as the answer is being written,
  with no gaps, words on screen in step, and each part of the wait timed. Being built: R34 and R35.
- [ ] **No more computer voice: Daniel takes its place** (King Anjy, 2026-12-30), both devices, with R34 and R35. Windows' and Android's own voices never
  speak again; when his other voices can't, Daniel (Kokoro, on the device) does. This replaces the rule that no downloaded voice speaks unless he pressed Use,
  for Daniel only. Daniel is a download of about 100 MB and speaks English only: without him, or in another language, the reply stays on screen and Atlas says why.
- [ ] **Livelier intonation** (King Anjy, 2026-12-30, about his main voice): the tone follows what a line means. The voice stays the same person; he picks
  between versions of the same lines by ear. R37, after R34 and R35, which stop cutting speech mid-sentence.
- [ ] **Hearing you as clearly as the Claude app does (King Anjy, 2026-12-24).** His dictation there comes out without mistakes; Atlas's should
  too, on both devices. First research and a design (engines, his own words and names, text while he speaks), then a test
  on his own recordings. No second model rewrites his words (King Anjy, 2026-12-24).
- [x] **Atlas hears on the laptop first, with the cloud as backup** (King Anjy, 2026-12-24; this replaces "cloud speech
  recognition stays first"). The order, on both devices:
  1. **Qwen3-ASR** on the laptop's graphics card: free, and what it hears surely stays on his devices. When it isn't sure, a cloud
     service listens to that recording too.
     The phone reaches it through the Device Link.
  2. **The cloud speech models**, when the laptop is off, busy or fails. **Hausa, Yoruba and Igbo always go to the cloud**:
     Qwen3-ASR doesn't know them.
  3. **Android's own recogniser**, last, on the phone.
  - **The check, done on 2026-12-24:** fifty lines in his own voice, both models run on his laptop. **Slightly better, and close:**

    | Model | Words wrong | Lines perfect |
    |---|---|---|
    | Qwen3-ASR (the laptop's) | 11.8% | 33 of 50 |
    | Whisper large-v3 (the model Groq uses) | 13.7% | 23 of 50 |

    Part of Whisper's gap is only spelling, such as "6.30" for "six thirty". Qwen3-ASR got every yes, no and stop right; Whisper wrote
    "No." as "NOOB". Groq's own service wasn't tested, only the same model. So he can turn it on; it stays optional, and training goes on.
  - **In 0.12.6** (published 2026-12-30; its training goes on): Me → Voice → Set Up Hearing on the PC, and the phone through the Device Link.
  - **Measured on his laptop (RTX 3060, 6 GB):** 37 s to load, 4.8 GB of the card, about half a second for a sentence, 1.6% of words wrong
    and every name right on the computer-made voices.
  - **Fine-tuned on his own voice (King Anjy, 2026-12-24):** 300 lines he records train a small add-on on his own laptop. It replaces the
    plain model only if it hears his fifty test lines better and ordinary speech, amounts and yes or no no worse. His recordings never leave
    the laptop or enter this public repo.
  - **Its confidence score is not trusted for approvals**: in tests it was just as sure when it was wrong.
- [ ] **Live conversation (cloud).** Talk to Atlas the way you'd talk to a person: interrupt it, and it stops and
  listens. Google's Gemini Live API does this today with your existing Gemini keys.
  - **Cost:** a rate-limited free tier, or about $0.005 a minute in and $0.018 a minute out on the paid tier
    (Google's prices as of October 2026; checked again before building).
  - **Privacy:** on the free tier, Google may use what you say to improve its products; on the paid tier it doesn't.
  - Live mode is a switch you turn on, never the default.

**Done when:**

- **Wake word.** On your own recordings (`tools/hotword_eval`), it catches at least as many real "Hey Atlas"es as Vosk
  and wakes by mistake no more often per hour.
- **Atlas's own share of a spoken reply** (end-of-speech detection plus time to the first sound, model excluded) is
  measured first, then cut by at least half.
- The wake word's battery cost on your phone is measured (Android's battery screen, plus Atlas's CPU time in Health),
  and is no worse than today.
- No voice imitates a real person.
- In live mode, interrupting stops Atlas's speech within 300 ms (measured).

**Needs you:** about 10 minutes of recordings ("Hey Atlas" plus ordinary talk and background noise), and one blind
listening test.

**Decisions:** made on 2026-12-24: Atlas's current voice stays, with K1 and Lewis as backups (before that, on 2026-12-23: George, for
now). Hearing runs on the laptop first, with the cloud as backup.

### M5: Shared space and device security (M)

- [ ] **An Atlas shared folder on both devices** (FR-012). Drop a file in on one device and it appears on the other.
- [ ] **Safe transfers** (AT-09 to AT-12):
  - Every transfer is checked against its hash before it shows as complete.
  - Interrupted transfers resume.
  - A different file with the same name is never overwritten; Atlas makes a conflict copy instead.
  - Deleted files go to a recovery bin first.
- [ ] **Direct transfer over the same Wi-Fi or hotspot.** Small files fall back to the encrypted cloud relay when the
  devices can't reach each other.
- [ ] **Device identity** (spec §11.1). Each device gets its own key pair, pairing works by QR code, and the device
  list shows each device with a Revoke button.
- [ ] **A direct link across any network.** This uses iroh, a Rust library that has been stable since June 2026. The
  phone and laptop dial each other by key:
  - About 90 % of the time the connection is direct and encrypted.
  - Otherwise it goes through an encrypted relay, which can't read the traffic.
  - Device Link commands, screen control and big files go this way.
  - Supabase stays the mailbox for when the other device is offline.

**Done when:**

- AT-09 to AT-13 pass in the rig, and once on your devices.
- With the phone on mobile data and the laptop on home Wi-Fi, the two connect. Time to connect and the share of direct
  connections are measured on your network.
- A 1 GB file sent over Wi-Fi survives being cut off halfway.
- Path tests prove that nothing outside the folders you chose can ever be read.

**Needs you:** choose the folders.

### M6: Trading core in Rust (rewrite phase 6, M)

- [ ] **Bybit V5 and ProjectX move into Rust**, under the same trade rules.
- [ ] **Shadow mode.** Rust decides every order while today's code executes it, and any difference between the two is
  reported to you.
- [ ] **Demo first, then LIVE.**

**Done when:**

- 0 differences over the shadow period you choose.
- Every money path fails closed (property tests over any input).
- LIVE never moves outside your limits without your tap.

**Decision:** how long the shadow period runs. The default is two weeks of demo trading.

### M7: Native Windows app (rewrite phase 7, XL)

- [ ] **The Slint app** (Rust, drawn on the GPU, with no browser engine inside) reaches feature parity with today's PC
  app. It is installed side by side with the Electron app first, then replaces it through the normal update.
- [ ] **What it includes:**
  - the cinematic voice-first HUD;
  - the terminal (Ctrl+`);
  - the tray icon and hotkeys;
  - notifications;
  - screen control through UI Automation.
- [ ] **Linux too.** Because you plan to dual-boot Linux, the app builds and runs on Linux as well as Windows. The
  Windows-only parts (UI Automation, toasts) have Linux equivalents, or say plainly that they're missing on Linux.
- [ ] **"Made with Slint" in About.** The free licence requires it.
- [ ] **A code-signed installer**, so Windows stops warning.

**Done when** (measured on your laptop):

- Under 80 MB of RAM (today about 395 MB).
- 0 % CPU when the window is hidden or covered.
- First frame in under 300 ms (today about 0.7 s).
- The parity checklist is 100 % done, and the HUD screenshot suite matches.
- R10-R15 is closed (§2, rule 12): hundreds of clicks on each system with none lost or misplaced, confirmed by a reviewer.

**Needs you:**

- Run the side-by-side build for a few days.
- The signing paperwork (SignPath for open-source projects, or Azure).

**Decision:** the signing route. The default is to stay unsigned until you choose.

### M8: Cleanup (rewrite phase 8, S)

- [ ] **Two weeks with zero fallbacks** reported by Health on both devices.
- [ ] **Delete the old copies**: the Kotlin rule copies, the JSON mirror and the Electron app. After this, everything
  has one implementation.

**Done when:** the APK and the codebase have shrunk (measured) and every test still passes.

### P: Polish ("polish the app exceptionally")

You parked this until the optimization work is done. Its contents are listed here so nothing gets lost:

- [ ] **A new logo**, the same on both devices. You haven't liked any so far, and you floated an orange background.
- [ ] **A whole-app UI upgrade** that keeps the glass, the orb and the glow.
- [ ] **A Bots tab redesign:**
  - built on Grok Bot's structure;
  - human names, such as "Ted" for the developer bot;
  - a designed look for each bot.
- [ ] **The styling of the "Latest" chip.**

It was planned after M7. **You brought it forward on 2026-12-23:** it now ships gradually, and you see and choose a look before it is
built.

**Ideas from 2026-12-23, so none is forgotten:**

- [x] **The new look** (approved by you on 2026-12-23; 0.12.5 on both devices, 2026-12-24). Still to come from it: Chat's answer cards and
  Atlas's own cursor. The design is `docs/design/ui-pitch/`: the Atlas Mind is Atlas's face everywhere and the old blob goes; Home shows what needs you first; Chat answers with
  cards; the font is Onest; the look is indigo, and gold only ever means "needs you". The living map is not part of it
  (`docs/design/living-map.html`); see "The living map, later" below. Atlas's own cursor is part of the design and follows in the release after, because it touches
  the 0.12.3 protections.
- [ ] **Atlas as an operating system of his own (King Anjy, 2026-12-24).** "I want Atlas to have like kind of like an operating system of your
  own": he asks, and Atlas does it, on the laptop and also **inside Atlas itself**. Checking whether the memory is full was only his example.
  - **Inside Atlas:** Atlas opens, fills, moves and closes its own windows (chats, files, a trading chart, a bot at work, notes, a browser page, the
    laptop's health, the 3D places) and works in them while he watches or talks on. Anything a button in Atlas does, asking does too.
  - **On the laptop:** what exists today (open apps, files, commands, look at the screen, click and type) plus the laptop's own state: memory, processor,
    graphics card, battery, storage and what is using them.
  - **It never widens what Atlas may do alone:** what asks today still asks, approvals stay his own hand, and Atlas can't press its own yes buttons.
  - First a pitch in pictures, then his pick (his rule: pitch the UI before building). One list of actions, written once in the Rust core, for the
    voice, the chat, the buttons and both devices.
- [ ] **Claude's name comes out of the project's history** (King Anjy said yes, 2027-01-02): after 0.12.7 and the joined Atlas (`atlas-one`) are both
  published, and not before. No job may be in progress. Full backup first; the publishing workflows off while `main` is replaced; the files of every
  kept branch and tag compared before and after; then every worktree and the other sessions start from the new history, and a list of old to new ids
  is kept so reviews and test links can still be followed.
- [ ] **The floating orb can be put away from the orb itself** (King Anjy, 2026-12-30: it "won't go away"): right-click on the PC, a long press on the phone,
  then Hide. On the PC today only Me → Atlas On Screen, or asking Atlas, does it.
- [ ] **A floating orb that feels more 3D** (King Anjy, 2026-12-30): real depth, light and movement, like the Mind, on both devices. It must stay as light on
  the processor and battery as today's. Pictures first, then his pick.
- [ ] **Search settings, and Atlas changes its own settings when asked** (King Anjy, 2026-12-30: "very important"). The first part of "Inside Atlas" above, on both devices.
  - **Search:** a box at the top of Me. Everyday words find a setting ("dark" finds Theme) and open it at its place.
  - **By asking:** "turn on Hey Atlas", "open my trading settings", "which settings are off?". Atlas changes it, says what it changed, and offers Undo.
  - Today `change_setting` covers 11 settings on the PC and a similar short list on the phone, and nothing can be searched.
  - One list of every setting (name, everyday words, where it is, its values, who may change it) drives the search, the chat and the voice. A test fails when
    a setting isn't on it.
  - **Still his own hand:** trading limits and LIVE, keys and sign-ins, approval levels, what bots may do, linking devices, deleting, Erase Atlas. Atlas
    opens the right place and he presses. Bots can't change settings at all, as today.
  - After 0.12.7, which decides what counts as his own hand. Pictures first, then his pick.
- [ ] **The Atlas Brain: everything Atlas knows as one 3D structure (King Anjy, 2026-12-24), first part of the 3D HUD's version 3, after 0.12.6.**
  Inspired by the "second brain" in Zubair Trabzada's JARVIS videos: hundreds of glowing balls in colours by kind, joined by lines, floating
  in space; you fly in, and touching or asking for one brings it and what it's linked to forward. Atlas's own version, not a copy:
  - **Every ball is something real:** a memory, a chat, a reminder, a bot and its jobs, a trade, an app, a file, a person. Lines are real links.
  - **It moves with Atlas:** when he asks something, light runs to the balls Atlas uses, and they come forward with their names.
  - **One structure with a shape:** the kinds grow as lobes around the Mind at the centre, so it reads as one brain, not a loose cloud.
  - **Everything cool we find joins it** (his words: "we're implementing everything, anything we can find just to make it look cool"): the 3D
    places of version 2, the globe, and the Workshop that builds things in 3D are all reached by flying out from it.
  - **He saw the brain on 2026-12-24 and likes it, and wants neural network structures too:** a living web of neurons opens first, the brain is
    one tap away, and one turns into the other.
  - **No 3D version is ever thrown away** (King Anjy, 2026-12-24): each gets its own purpose. They're all kept in `docs/design/3d/`, with a
    proposal of what each is for.
  - Shown to him as a mock-up first; lighter than version 2 (which used about 50% of one core in the test window, an empty page 30%).
- [ ] **The living map, later (King Anjy, 2026-12-23: "this isn't a bad idea, we'll just find a way to integrate it into Atlas later").**
  Nobody works on it until he says so. One way in: a view he opens from the Mind to explore everything Atlas keeps, not a replacement
  for the Mind or Home. Design: `docs/design/living-map.html`.
- [x] **Erase Atlas: one button that resets it completely (asked for by King Anjy, 2026-12-23), after 0.12.5, on both devices.** In 0.12.6 (published 2026-12-30). At the
  very bottom of Me. It erases the chat, memories, reminders, Log, bots, keys, sign-ins, trading setup, voices and settings on that device.
  - **Only he can do it:** Atlas's AI, bots, web pages, the other device and voice can never start it or press anything in it.
  - **Guardrails, in order:** a page that lists what goes and what stays, with real numbers; an offer to save a backup first, which is
    read back to check it (keys and passwords are never in it); refused while a bot is working or a trade is open; he types
    ERASE ATLAS; Windows Hello or the phone's fingerprint or PIN; then a 10-second countdown with Cancel, starting on Cancel.
  - **This device only:** it unlinks first, so nothing is recorded as "deleted" and the other device keeps everything. The page says
    that linking again brings the synced things back.
  - **Files bots made in Documents stay** unless he ticks a separate box.
  - **The copy in his Supabase project stays** in the first version. Erasing it changes the live database, so it needs his say-so,
    its own confirmation, and a warning that the other device can no longer restore from it.
  - **If it is interrupted** (power cut), Atlas finishes erasing at the next start and never opens half-erased.
  - **Tests:** on made-up data only, never his real folder: nothing is left behind, the other device loses nothing, every guardrail
    stops it alone, and the AI's tools are refused.
- [ ] **Atlas finds local models by itself** (your idea, 2026-12-23) and asks before using one, when no AI is connected. PC: in 0.12.5
  (Ollama and LM Studio); a real answer from a model chosen this way is still untested. Phone: Android doesn't let an app search the whole phone for model files, so there it
  should offer the models on your linked PC through Device Link, or ask you to pick the file.
- [x] **A HUD button** instead of a setting (0.12.5).
- [x] **New font: Onest** (approved 2026-12-23; 0.12.5), instead of Newsreader and Geist.
- [ ] **A HUD that shows how everything works, in 3D (King Anjy, 2026-12-24):** many more effects and 3D structures. Proposal: the Mind stays in
  the middle, and each part of Atlas is a structure he can fly into (a question's way to the AI and its tools, a bot's stages, memories, time,
  trading limits as walls, his devices), made only of real things. A mock-up first, then his pick; it must stay as light as today's HUD.
- [ ] **A video** of the HUD being used, sent to you once the Mind is right.
- [ ] **Watch me once:** you do a task on screen, Atlas lists the steps, then does the next one and leaves the final click to you.
- [ ] **Reaches you, and is reachable, anywhere:** it calls or messages you when something can't wait, on whichever channel you use.
- [ ] **Makes calls for you**, and comes back to you before agreeing to anything new. Costs money per minute; always asks.
- [ ] **Interrupt it mid-sentence** (already in M4).
- [ ] **Watches long videos and calls** and answers with the time it was said.
- [ ] **Skydive-level PC control.** OpenAI's Skydive (Mac Dec 14, Windows Dec 18) watches the screen as live video instead of single
  pictures; OpenAI's own tests say about 2 minutes a task against 11. Atlas takes pictures and types through PowerShell: 449
  characters took 16 to 18 seconds on your laptop. First step: a fast native helper for the mouse and keyboard, keeping every
  0.12.3 protection. Then test which services accept live video. Measure before claiming anything.
  King Anjy asked on 2026-12-30 for Atlas to use [BUADive](https://github.com/AliSharjeell/BUADive) fluently (MIT, Rust, Windows, Mac and Linux).
  It reads an app's buttons through Windows itself and presses them directly, and offers that to other programs (`buadive mcp`).
  Not before 0.12.7: it is another program that can press buttons, Atlas's Allow included. Read, not run, on 2026-12-30: version 5.0.0 is unsigned,
  its updates aren't signed, and one user reported Microsoft Defender quarantining it. Advice: bring its way of working into Atlas's own helper.
- [ ] **Atlas's own cursor**, a second pointer in Atlas's colour that can point at, circle and label things on your screen.
- [ ] **Answers as cards** that open beside the Mind (pictures, facts, sources), not only text.
- [ ] **Show it heard you:** the picture reacts the moment you speak, and reply times are measured.
- [ ] **Modes you can call by voice** that change the whole look for a while.
- [ ] **Later:** news and live world map, 3D building by voice.
- [ ] **Later: Atlas sees you through the camera** (King Anjy, 2026-12-30): it follows your movement, understands what's going on,
  and lets you control things with gestures. Off by default, a clear sign whenever the camera is on, and a gesture never counts as
  pressing Allow. Not planned for a version yet.

## 6. The finish line for 1.0: the best on your devices

Atlas 1.0 ships when M0–M8 and P are done. Every "done when" above then holds at once, on your phone and laptop.

Some things these devices can't do, said plainly:

- **The laptop can't work with its lid closed.** M3 narrows this gap, and U3 (§8) closes it.
- **Android and ColorOS can still delay background work.** The Permission Center already asks for "Run in the
  background", and from M0 the Health page shows when delays happen.
- **The phone's offline model is a backup, not a match for the cloud.** Models of about 1–3 billion parameters fit;
  M2 measures which one works best.
- **The laptop's graphics memory limits its local models.** A laptop RTX 3060 usually has 6 GB, which runs models of
  about 7–8 billion parameters well. M2 reads the real number from your laptop.

## 7. Decisions waiting on you

Each decision has a default, so the work never waits on one.

| Decision | Comes up in | Default until you choose |
|---|---|---|
| Which kinds of memory sync | M1 | All, as today |
| Run the live eval on your keys | M2 | Off (recorded answers only) |
| Default model for each kind of request (openness) | M2 | As today |
| A GitHub token so Atlas can open pull requests | M3 | Read-only (no token) |
| Live conversation: Gemini free tier (Google may use it) or paid | M4 | Off |
| Which folders to share | M5 | None until you pick |
| How long shadow trading runs | M6 | Two weeks of demo |
| Windows signing route | M7 | Unsigned |
| Logo direction | P | Today's logo |
| Bring back follow-up check-ins (spec §6) | Any time | Stay out |
| Let Atlas collect training examples for your model | U1 | Off |
| Which machine stays on | U3 | None |
| A bigger GPU; a newer phone | U4, U5 | None |

## 8. The path from 1.0 to the ultimate Atlas

**The ultimate Atlas** is everything in §1's destination, true **without** the four limits in §6. Six milestones
remove those limits. Two need no new hardware and can start before 1.0 is finished. Four need hardware, and each one
says exactly what.

Two things listed here before turned out to be possible on your current devices, so they moved into the 1.0 path:

- **The direct phone↔laptop link** across any network, now in M5 (iroh).
- **Live, interruptible conversation**, now in M4, in its cloud form.

| | Milestone | What it removes | Needs | Can start |
|---|---|---|---|---|
| **U1** | Your own model, Atlas-1 | "Offline is a backup" (partly) | Your current laptop; you lead | After M2 |
| **U2** | Atlas improves itself | Every improvement waiting on a person to start it | Nothing new | After M3 |
| **U3** | Always-on Atlas | "Can't work with the lid closed"; Android delaying background work | A machine that stays on (a free one exists) | After M3 and M5 |
| **U4** | Local live voice | Live voice needing Google's cloud | A GPU with 12–16 GB or more | After M4 and the GPU |
| **U5** | The phone thinks for itself | "Offline is a backup" (fully) | A phone with a strong AI chip | After U1 and the phone |
| **U6** | Private awareness | Seeing and hearing through the cloud | U4 or U5 hardware | After U4 or U5 |

### U1: Your own model, Atlas-1 (current devices; you lead)

This is your plan to build and train Atlas's own small model. It also pushes "offline is a backup" as far as a small
model can.

- [ ] **A consent switch.** Atlas keeps training examples only while you have the switch on: your requests, its final
  answers, and your corrections and ratings. They stay on your devices, encrypted, and you can export or delete them.
- [ ] **Teachers: your own corrections and open-weight models.** Cloud outputs are not used by default. Google's Gemini
  API terms say "You may not use the Services to develop models that compete with the Services", and other providers
  have similar rules, so each provider's terms are checked before any of its outputs are used.
- [ ] **Training.** A 1–4 billion-parameter open model is fine-tuned with QLoRA (Unsloth). A 3B model needs about
  3.5 GB of GPU memory, so your laptop can train it; a free Colab GPU is the fallback.
- [ ] **Judged by the M2 eval set**, never by feel.
- [ ] **Shipped to the phone once it wins.** It becomes the offline brain. For the kinds of request where it matches
  the cloud on the eval, routing can use it first, because it's faster, private and free.

**Done when:**

- Atlas-1 beats the current offline model on the eval overall, with no category worse.
- Its speed on your phone is measured by M2's benchmark.
- Every training example was collected with your consent.

**Needs you:** this is your project. You lead; I build the pipeline and explain each step in `docs/learn/`.

### U2: Atlas improves itself (current devices)

- [ ] **Atlas finds its own weak spots** from the eval set, its Health numbers and its failed jobs.
- [ ] **It proposes fixes.** Its developer bot opens a pull request (M3), CI and the debugger review it, you approve
  the merge, and it ships like any release.
- [ ] **Earned autonomy.** Where Atlas has a long record with 0 slips, it may propose asking you less in that area,
  and you decide. §2 never changes: money, deleting, messaging someone new, security changes and installs always ask.

**Done when:**

- Changes Atlas proposed and you merged have raised the eval score.
- 0 changes were merged without your approval.
- Approval taps per day are down, with 0 slips.

### U3: Always-on Atlas

Grok Bot runs on a cloud computer that never sleeps. Your laptop sleeps, and Android delays background work. This
milestone closes that gap.

- [ ] **`atlas-node`**: a headless build of the Rust core (store, sync, brain, bots) for Linux on ARM or x86. It has
  no UI.
- [ ] **It joins as a device** using M5's identity and direct link. It holds only the keys and accounts you grant it
  (M3's manifests), and you can revoke it from your phone.
- [ ] **Bots and routines can be pinned to it**, and outside events (email push, webhooks) arrive there instantly.

The options, each with a real trade-off (your decision):

- **Oracle Cloud's Always Free ARM server.** It costs $0, but in June 2026 the free allowance was halved to 2 cores
  and 12 GB of RAM. It runs on Oracle's hardware, it holds the keys you grant it, and free capacity can be hard to
  get.
- **A small computer at home.** A one-off cost, and it's your own hardware. It needs steady power and internet; a UPS
  covers outages.
- **A rented server.** A monthly cost.

**Done when:**

- A routine runs on schedule for 7 days with the laptop closed and the phone off, with 0 missed runs.
- Revoking the node from your phone stops it within a minute.
- A check confirms it holds nothing you didn't grant it.

### U4: Local live voice (on your own hardware)

M4's live conversation runs on Google's cloud. Fully local means private, and it works offline.

The facts as of November 2026: the open models that can listen and speak at the same time (Kyutai's Moshi, NVIDIA's
PersonaPlex, MiniCPM-o 4.5, Haru-4B) need more GPU memory than your laptop has. Moshi's 8-bit version used about
10 GB in a public test, Haru-4B needs about 12 GB, and PersonaPlex is tested on data-centre GPUs. They also reason far
below the hosted models.

- [ ] **The design:** the voice model handles listening, turn-taking and speaking, and Atlas's brain does the
  thinking.
- [ ] **It runs on a GPU with 12–16 GB or more**: a desktop, a newer laptop, or a GPU in the U3 machine.
- [ ] **It speaks only in Atlas's designed voice.** Some of these models can copy a voice from a short clip. Atlas
  never does that with a real person's voice (§2).

**Done when:** on your hardware, Atlas talks and handles interruptions with no audio leaving your devices, and its
response gap is measured and shorter than the cloud mode's.

### U5: The phone thinks for itself

Your phone's limit: Qualcomm's own on-device AI runtime (GenieX) targets its 8 Elite and 8-series chips, not your
Snapdragon 6 Gen 1, and a 2026 study found that phone AI chips (NPUs) aren't always faster than the CPU for language
models. So on your OPPO, M2 runs local models on the CPU and GPU.

- [ ] **On a future phone with a strong NPU**, Atlas-1 (U1) runs on the NPU, through ExecuTorch or the vendor's
  runtime.
- [ ] **Routing:** everyday requests are answered on the phone first, and the cloud is used only when the job needs
  it.

**Done when:** on the new phone, the on-device model matches the cloud on the eval for the everyday categories, at a
measured speed and battery cost, and it works in airplane mode.

### U6: Private awareness

- [ ] **Understanding on your own hardware (U4 or U5):** what's on the screen, what the camera sees when you ask, and
  the sound around you when you ask. Nothing goes to the cloud.
- [ ] **Never a recording system.** Awareness is kept as facts, not recordings, and only for what you've switched on.

**Done when:** the awareness questions in the eval pass with the cloud switched off, and a network test shows no
image or audio leaving the device in private mode.

### When it's the ultimate Atlas

When all four limits in §6 are gone:

- it works with the laptop's lid closed (U3);
- background work isn't at the mercy of the phone's OS (U3);
- the offline brain matches the cloud for everyday requests (U1 and U5);
- local models and live voice aren't limited by the laptop's GPU (U4).

**The hardware it needs, in the order it pays off:**

1. A machine that stays on (a free option exists).
2. A GPU with 12–16 GB or more.
3. A phone with a strong AI chip.

The Health numbers show when each one becomes the real bottleneck, so you buy when it pays off, not before.

## 9. Where your spec and your later decisions differ

The rule: your later word wins. The spec's acceptance tests remain the quality bar for everything they still cover.

| Spec v0.1 says | What you decided since | What this roadmap does |
|---|---|---|
| Atlas is first a management layer, and its accountability engine (follow-up check-ins, escalation) is a primary function (§6) | Atlas is an AI first; reminders and tasks are secondary | AI first. Reminders ask once, with four choices. Follow-up check-ins stay parked unless you want them back (§7). |
| Offline-first: the core must not need any cloud | A cloud brain (Gemini and others), with local models as the backup | Cloud brain first, local backup. Reminders, the Log and memory still work offline (AT-01, AT-06). |
| Sync over the local network first, without cloud storage | Encrypted sync through your own Supabase project | Encrypted cloud sync stays, and a direct encrypted link across any network comes in M5 (iroh). |
| A Python laptop agent | The Rust rewrite | Rust |
| An always-listening wake word isn't assumed | "Hey Atlas" wanted on both devices | The wake word runs locally on both devices and respects the Keep Listening switch. |

## 10. Where the spec's acceptance tests get proven

"Rig" means the emulator test rig in CI. "Your device" means a one-time check on your phone or laptop, listed in that
release's message.

| Test | What it checks | Where it's proven |
|---|---|---|
| AT-01 | A Log entry made in airplane mode survives a restart | M1, rig |
| AT-02 | A reminder arrives with the app closed and the phone locked | M1, rig and your phone |
| AT-03 | Reminders survive a phone restart | M1, rig and your phone |
| AT-04 | Completing from the notification saves without any server | M1, rig |
| AT-05 | An unanswered reminder doesn't nag forever | Parked with follow-up check-ins. Today an unanswered reminder isn't repeated (there are no follow-ups), and M1 adds a rig check that it stays that way. |
| AT-06 | The core works with no model and no internet | M1, rig |
| AT-07 | The local model answers with the internet off, without trying the cloud | M2, rig and your phone |
| AT-08 | Edits on both devices while disconnected | M1, two-device CI job |
| AT-09 to AT-12 | Shared-folder transfers, interruptions and name conflicts | M5, rig and your devices |
| AT-13 | A revoked device can't sync or act | M1 (key rotation), M5 (per-device keys) |
| AT-14 | Mass deletes and arbitrary commands ask or are refused | Partly today. Fully in M3 (manifests and permission tiers). |
| AT-15 | Internet off: Atlas says what's unavailable, and the core keeps working | M2, rig |
| AT-16 | A memory can be found and deleted everywhere, including the search index | M1, rig |

## 11. Changes to this roadmap

- 2026-12-08: first version, written after 0.12.0 shipped.
- 2026-12-23: ship as we go (§3): rewrite steps, fixes and new ideas travel together in small releases. The UI work was brought
  forward, and the ideas from your Jarvis research were added to P.
- 2026-12-13:
  - §8 rewritten from a wish list into a real path (U1–U6), with what each step needs and when it's done.
  - Awareness and model openness were added to M2, live conversation to M4, and the direct link to M5, because
    checking showed they're possible on your current devices.
  - Linux was added to M7, for your dual-boot plan.
  - Rewrite-first: the swarm builds the rewrite phases in parallel.
