# Atlas as one: what really runs in Rust (branch `atlas-one`, board R38)

King Anjy, 2027-01-02: finish everything and fold the Rust rewrite into the rest, so Atlas works as one. This branch joins
0.12.7 (his own hand, quicker voice), 0.13.0 (store, sync), 0.14.0 (rules, AI calls, bots, voice helpers) and the new Windows app.

**In one line:** on the phone Rust keeps the data, syncs, talks to the PC and answers the shared rules; the AI calls can go through
Rust but are switched off until he turns them on; screens, voice playback, sending orders and the bots still run on the old code, but the check before every order is Rust. On the PC, the app
he uses asks Rust for the shared rules and does everything else in JavaScript, and the new Rust app shows made-up data.

Everything below was read from the code on this branch on 2027-01-02, not from plans.

## The phone

"Rust" means Rust answers and the old Kotlin code stands behind it, stepping in (and being counted in Me, About) if Rust can't.

| Part | What runs it | How it's decided |
|---|---|---|
| Shared rules: what counts as a yes, what bots may do, times and dates, triggers, group chats, e-mail text, attachments, templates, trading limits, updates, clean wording (149 rules asked, counted on `fe56aed1`) | **Rust** | on for everyone (`RustCore`). In the first moments after a start, a question from the screen is answered by Kotlin while Rust loads |
| What a reminder does: making, changing, answering and repeating it, when it rings and asks again, what the Log says (`core/Engine.kt`) | Kotlin | only when a repeating one comes next is asked of **Rust** |
| Reminders, memories, the Log, settings on the phone's disk | **Rust** (`atlas.db`) | "Use the New Engine", on by default. `atlas-state.json` is kept up to date behind it: that is the way back |
| The chat, bots' files, connections, vault, saved keys: keeping them | Kotlin | the keys go through Android's Keystore. **Rust** makes the tables and spreadsheets in bots' files (`BotFileRules`) and joins both devices' lists for Share My AI Keys (`KeyShare`) |
| Sync with the cloud: what's new, what wins, sending, encryption | **Rust** | same switch. Reading and applying each record is Kotlin |
| Device Link: messages between phone and PC | **Rust** carries them | same switch. What a message does, and approvals, are Kotlin |
| Calls to the AI services (Gemini, OpenAI-style, Claude) for the chat and bots | **Kotlin**, unless he turns on "New Engine for Thinking" | its own switch in Me, About, **off** by default. With it on: Rust, words as they're written |
| Choosing a key, waiting, moving to the next service | Kotlin | with that switch on, Rust answers the small questions inside it (how long to wait, whose fault it was) |
| Whose yes it is, what it can answer, what counts as seen or heard (`YesRules`) | **Rust, and nothing behind it** | without Rust the answer is no |
| Atlas's own settings: which it may change, and whether his own words asked for it (`SettingsRules`, `settings.rs`) | **Rust**, with Kotlin behind it | on for everyone. Reading and setting each one is Kotlin (`Self.kt`) |
| Tools Atlas uses, its instructions, deciding what may be said early (`InStep`, `Claims`, `Asks`) | Kotlin | no Rust |
| The model on the phone itself (offline) | C++ (llama.cpp) | never meant to be Rust |
| Web search, pictures, connections (MCP) | Kotlin | no Rust |
| E-mail, the bots' browser: fetching, sending, clicking | Kotlin | **Rust** reads, cleans and quotes e-mail text (`MailText`), and decides what in the browser must ask him and what is about money (`BrowserRules`) |
| Bots: missions, steps, approvals, triggers, budgets | **Kotlin** | the Rust runtime is in the app but its switch has **no button anywhere**, so it can't be on |
| Trading: the check before **every** order (his limits, hours, symbols, size rounding, whether he is asked, the order that may be sent), and whether a stop on the other device stops this one | **Rust** (`TradeRules.check`, `.stop…`, called from `Trading.kt`) | on for everyone, and for the check before an order **Kotlin is asked every time too: the stricter answer holds**, as on the PC (`TradeRules.settle`). Any difference refuses the order or asks him, and is counted in Me, About. Then a yes is looked at once more by itself: LIVE asks unless the plan or pre-approved limits it names exist and are valid, and symbol, side, closing, stop loss, target and limit are those asked for. **A change to these Rust rules changes real orders** |
| Trading: reading what the AI asked for, his plans, which order protects a position | Kotlin | Rust has the same rules, held to the same cases, but the phone doesn't ask it |
| Trading: talking to the exchange, sending, changing and cancelling orders, keys | **Kotlin** | the Rust trading *engine* only runs beside it and notes differences (shadow mode); it can't send anything |
| Cutting a reply into sentences and pieces to say, the sound finish on a finished recording, tidying what was heard, "stop" and "that's all" | **Rust** | "Use the New Engine", on |
| Starting to speak early: the speaking queue, the finish on sound that is still arriving, words in step, the times in Me, Voice | Kotlin | new in 0.12.7; no Rust yet |
| The voices (Gemini, ElevenLabs, OpenAI, the laptop's): asking them | Kotlin | **Rust** decides how long a key rests, words ElevenLabs' errors and reads the sound files (`RustVoice`). Its own callers for three of the voices aren't used |
| Fable, George and Daniel on the phone | Kotlin around ONNX Runtime (C++) | no Rust |
| Hearing (writing down what he says) | Kotlin; the laptop's hearing is Python | Rust reads the answers |
| When he has stopped talking, and learning his pace | Kotlin | Rust has a copy; only its "how loud is a voice" number is used |
| "Hey Atlas" | Vosk (C++), judged by **Rust** rules | the newer engine (sherpa-onnx) is written and tested in CI but **not in the app** |
| Every screen, the orb, the floating panel, notifications, alarms, phone control, his-own-hand checks | Kotlin | stays Kotlin by plan (Android's own side) |

## The PC

| Part | What runs it |
|---|---|
| **The app he uses** (Electron, `desktop/`): the shared rules (below) | **Rust**, with the JavaScript behind it, stepping in (and being counted) if Rust can't. For most of what approves, limits or moves money both answer and the stricter one holds; [pc-rules.md](pc-rules.md) lists what Rust answers alone |
| ...Atlas's own settings: which it may change, and whether his own words asked for it (`settingsrules.js`) | **Rust, and nothing behind it:** without Rust Atlas changes nothing and says where he can |
| ...what a reminder does (`store.js`) | **JavaScript**; no Rust in it |
| ...everything else in it: screens, chat, AI calls, voice, bots, sync and links themselves, storage, trading, email, files | **JavaScript.** The helper that tells whose hand pressed is C (`hand/hand.c`), other Windows helpers are C# and PowerShell, his own voice and hearing on the laptop are Python, and the downloaded voices run on ONNX Runtime (C++) |
| **The new Windows app** (`atlas-win`, a separate program, its own folder `Atlas Native`): window, HUD, orb, pages, tray, shortcut, notifications, single copy, start with Windows, updater | Rust, working |
| ...and what those pages show: chat, bots, trades, links, projects, e-mail, log, settings | **made-up data** (`mock.rs`). Of the other Rust parts it uses only the rules for the home page and for updates |

**The shared rules on the PC** (since R41; `desktop/rules.js`, `rust/crates/atlas-node`). "Both" means strict: both answer, the stricter holds.

| Rules | How |
|---|---|
| Whose yes it is, to what, what counts as seen or heard, how a request is shown in full (`yes.js`) | **Rust, and nothing behind it:** without Rust the answer is no |
| What his words say (yes, no, always), what may happen without asking, the kind of an action, permissions, expiry, which request a yes answers | both |
| What a bot may use, its budget and money, a new or changed bot's record | both |
| An order against his limits, what the AI asked for, plans, trading hours, sizes, which order protects a position, the stop across devices | both. Sending the order is JavaScript, as before |
| Whether a project command asks first, where a file may go, who an email goes to, which download may be installed, a message from the phone, remote clicks | both |
| How often a trigger may fire; a new bot made from a template | both |
| Schedules, triggers, group chats (and how long bots may go on answering each other), what a bot has used today, times in words, which template fits, a bot's plan as text | Rust |
| Clean wording, tidy cards, attachments, email text and search, updates (whether one is newer than his) and "what's new", what's around, the Mind's parts | Rust |
| Sync's small rules: what wins, what's new, in what portions, shared settings | Rust |

Not moved, though both have them: a record's fingerprint (`canonical`: once for every record at every sync, each a trip into Rust and back);
**sharing AI keys** and the mail server's error text (they're given keys and a password, which stay where they are); signing for the exchange;
the bots' browser and file rules (the Rust copies follow the phone's, never held against the PC's); the Mind's picture and two one-line helpers.
The voice's sentence rules are in `atlas-voice`, not in the shared rules, so the PC still cuts replies in JavaScript.

`self_status` (ask Atlas for its status) says which engine answered, how often, and whether the JavaScript had to step in.

The new app answers no real request. Its Allow buttons reach stand-ins only, and must stay so until R10-R15 in `REVIEW.md` is closed.

## Written, but not switched on

1. **AI calls in Rust** (phone): one tap in Me, About. It now speaks as early as the Kotlin way (below).
2. **The bots' runtime in Rust** (phone): no way to turn it on from the app.
3. **The trading engine in Rust:** shadow mode only, on purpose. (The rules before each order are on: above.)
4. **The sherpa-onnx wake word, pause finder and offline hearing:** not compiled into the app (`--features sherpa-onnx` is used in CI only).
5. **Rust's own voice and hearing callers, its "has he finished?" and pace code, its voice cache reader, full-text search of the
   store:** nothing calls them.
6. **Old copies nobody calls** in `atlas-voice` (`manner`, `fallback_note`, `british_male`): they say what 0.12.6 said. Bring them up to
   date before anything uses them, or delete them.

## No Rust yet

Phone: the chat store, vault and connections, instructions and tools, sending and fetching e-mail, web, pictures, MCP, driving the bots' browser, sending
orders, the speaking queue and what may be said early, phone control. PC: everything in the app he uses but the shared rules; for the new app, connecting any page to real data.

## What moves to Rust next, in this order

King Anjy, 2027-01-02: whatever a job touches is rewritten in Rust as part of that job. So this is the order when nothing else decides it: what he uses most and is
safest to move comes first. "One source" means one Rust rule that both apps ask; the platform's code only gathers the facts.
Every step keeps the old copy behind Rust, and for anything about consent a missing Rust answers **no**.

| # | Logic, and where it is now | What it takes |
|---|---|---|
| 1 | **Whose yes it is:** his hand on joined waiting messages, what counts as shown or heard, when something newer ends a yes | **Done on both** (`yes.rs`, `tools/yes-fixtures.json`). Reading the hand and the screen stays with each app |
| 2 | **Atlas's own settings** | **Done on both** (`settings.rs`). On the PC there is no copy behind it: without Rust he changes them by hand |
| 3 | **What may be said early, and when** (`InStep`, `Claims`, `Asks`, the speaking queue; `instep.js`, `asks.js`, `speech.js`) | Rules to `atlas-voice`, and that crate into the PC's part: it isn't there yet. Playing sound stays with each app |
| 4 | **When he has finished talking** (`Voice.kt`, `VoiceNumbers.kt`; `voice.js`) | Rust has a copy from 0.12.6: bring it up to date, compare both on recordings, then switch |
| 5 | **The PC's AI calls and reading them as they come** (`brain.js`, `streamread.js`) | `atlas-brain` does this for the phone. The PC's part needs answers that arrive in pieces; keys stay in the main process. First switch the phone's on by default, when he says so |
| 6 | **Atlas's instructions and the list of its tools** (`Brain.kt`, `Tools.kt`; `brain.js`) | Plain text building, but large, and the two apps' differ: settle one wording first |
| 7a | **What a reminder does, the Log and memories** (`core/Engine.kt`, `store.js`): the same rules written twice | Being built on `atlas-one-reminders`: one Rust source for both, the old copies behind it, because a reminder has to ring. The files stay as they are |
| 7b | **The chat's store; the PC's store and sync** (`Conversation.kt`, `store.js`, `sync.js`) | `atlas-core` and `atlas-sync` exist. The PC needs the phone's way back (the old file kept beside) and a trial on a copy of real-sized data |
| 8 | **Bots: missions, steps, triggers running** (`Bots.kt`, `BotExtras.kt`, `TrigRun.kt`; `bots.js`, `botx.js`) | The Rust runtime is written. It needs a switch, and real missions on the emulator |
| 9 | **E-mail, connections (MCP), the bots' browser, web: fetching and sending** | New Rust clients, one at a time; sending e-mail last, with its own review |
| 10 | **Order placing, keys and signing** (`Trading.kt`, `SecretStore.kt`; `tradecore.js`, `brokers.js`, `secrets.js`) | Last, **each with its own review**. Shadow mode has to show no differences first |

Staying with each platform: Android's screens, notifications, alarms and phone control, and the page of today's Windows app, which `atlas-win` replaces.

## Making it one: what had to change

0.12.7 and 0.14.0 each worked alone. Joined without care, these would have been lost without any error:

- **The quicker voice.** 0.14.0's Rust call returned only whole answers. With "New Engine for Thinking" on, Atlas would have gone back to
  silence until the whole answer was there. Now `atlas-brain/src/stream.rs` reads the answer as it's written and `brain_write_turn` tells
  the phone each new piece. Thinking is left out (`thinking.rs`), a spoken question asks for no thinking where the service allows it, a tool call
  that was cut short is refused, and Stop ends the connection.
- **Whole sentences.** Cutting a reply into pieces already ran in Rust, with 0.12.6's rules. 0.12.7's were in Kotlin only, behind Rust, so
  they would never have run. They're in Rust now (`pauses.rs`, `speech.rs`).
- **"Really?" and "Wait…"** sounding right: 0.12.7 changed the PC's rule and put the phone's change *around* the Rust rule, so the test that
  compares Rust with the PC's JavaScript would have failed. It's one rule again (`plain.rs`).
- **The speed of Gemini's streamed speech.** 0.12.7 tells raw sound from a WAV file by getting the same array back; Rust gave a copy, so sound with
  an unusual rate would have played at the wrong speed (caught by `SseTest`). Fixed in `RustVoice.wavData`.

The rule that remembers which model refuses to skip its thinking is one piece of Kotlin around both ways of sending, so they can't drift apart.
The old code stays behind everything as the fallback. If Rust can't connect, nothing was sent, and Kotlin asks at once, streaming too. If Rust
did send and then failed, nobody asks again by itself in secret: it's an ordinary failure with the ordinary retry.

**What a yes needs is untouched.** 0.12.7's rules (no mark means not his hand; joined waiting messages are his only if every part was; nothing newer
below the request, and all of it shown) come from `Conversation.kt`, `Aware.kt` and `RealHand.kt`, which gather the facts. They stand above
the AI call, so they can't tell which engine answered, and the emulator checks them both ways.
**Since 0.12.7's final commit (`c0e1d3ff`) the PC has the same rule:** a request counts as shown only when all of it was in view in Atlas's own focused window, or was said to its end.
**And the rules are one source now:** `rust/crates/atlas-rules/src/yes.rs` decides whose yes it is, what it can answer, what counts as seen or heard, and how joined messages count. The phone
(`YesRules.kt`) and the PC (`yes.js`) ask it and have no copy of their own: **without Rust nothing is a yes**, and he can still press Allow on a card.
A request is written into the chat whole, however long; if it can't be (over 20,000 letters, or cut before it came), a yes to it doesn't count (V127-R4).

**How a request is shown is one source too** (ONE-S1 to S5):
- `closing` says where in the reply the question begins: the first request the app added, or the reply's top when the AI asked in its own words. Neither app looks for it in the text, because a letter can hold the
  same words. From there on both apps draw the request as written, not as Markdown, so a link shows its whole address.
- `detail_of` gives all that the sentence leaves out, for every tool. Each app has to hand it over: on the phone it doesn't compile without it, on the PC it throws, and a test lists the places that ask.
- On a website he is shown what Atlas itself typed in this task, field by field, with the button and the address, and that other things on the page aren't shown (`rust/crates/atlas-rules/src/page.rs`, ONE-S6 to S10).
  **No value is read off the page for a request.** Each app keeps the record in memory, one for each task, in the chat and for a bot, and asks the page only what it calls a field. What went into fields for passwords,
  codes and cards is hidden, and that is said; a field goes by its name, so one with a misleading name isn't recognised. On a payment page, or when that can't be told, every value is hidden and only the
  names of the fields are shown, as in 0.12.7. Without a record, or when it grew past 200 fields or 20,000 letters, or when something was typed
  before Atlas was closed, the request says that it isn't sure, and a yes in the chat doesn't count. His own tap on a bot's card still does: the card says first of all, above its button, that Atlas can't show what will be sent (coordinator, 2027-01-02).
- A request the AI asks in its own words has no mark of the app's; then the whole reply has to reach him (ONE-S11).
- An action is listed under "Done without asking" only by the tool's own line (`autonomy::listed`). A tool that brings no line isn't listed, even if it worked.
- Without Rust one sentence says so, in the app's own words: in the reply, at `/approve`, for an answer to a bot, and when Atlas starts.

Also closed on the way: a bot's whole answer from Claude that ran out of room in the middle of an action is now refused (the rest of R35-R8).

## Proof

- `tools/voice-stream.json`, the shared cases, in Rust: `atlas-brain/tests/voice_stream.rs` (streams, thinking), `atlas-voice/tests/voice_stream.rs`
  (sentences, pieces, pauses), `atlas-rules/tests/voice_stream.rs` (how it sounds).
- On the phone's side `SseTest` runs every case twice, over real HTTP from a stand-in: through Kotlin and, as `SseRustTest`, through Rust.
  `RustVoiceTest` compares both copies of the cutting rules.
- On Android itself (`files-on-device.yml`, Android 13 and 14) the whole conversation test, with its voice, Stop, cutting in and every kind of yes, runs
  twice as well: as he has it now, and with the AI's answers read by Rust (`ConversationOnDevice.throughRust`).

- **Green on the joined code** (`fe56aed1`, with 0.12.7's final `c0e1d3ff`, self-settings and the PC's Rust rules): Compile check 53277233030, Rust core 53277232935, Voice engines 53277232936, Real hand 53277232952,
  Rust rules on the PC 53277232988, atlas-win 53277232927, Desktop integrations 53277232987, APK measure 53277233039, and on Android 13 and 14 Files on device 53277284925. Real hand on device 53275579743 ran on
  `8abd3a65`, whose Android code is the same.
- **Shown failing first:** branch `atlas-one-red` (never merge) is the same code joined without care: 15 tests of `SseRustTest`, 3 of `InStepTest` and one of
  `RustVoiceTest` fail, so does Rust's check on cut-off tool calls, and on the emulator 20 checks fail on the Rust way that pass on the Kotlin one. There the pretend service only
  streams, so a whole-answer call fails outright; against a real service it would only have been slow, which is the quiet loss described above.

## Decisions (2027-01-02)

- **The PC loads Rust as a native part (Node-API), not as WebAssembly.** WebAssembly is one file for every system and can't crash the app, but the
  page's security policy would have had to allow it (`wasm-unsafe-eval`), and the page is where most rules run. The native part needs no such
  change, the own-hand check already ships one the same way, and it's the phone's path: one function, JSON in and out. Cost: building the
  installer needs Rust (GitHub's Windows machines have it), and antivirus could take the file away; then the JavaScript answers, as it did before.

- **The words come back on the thread that asked**, not on Rust's network threads: the phone has only two, and drawing and speaking would hold them up.
- **Only new words cross from Rust to Kotlin**, not the whole answer each time: a long one comes in thousands of pieces.
- **The store, sync and link stay on by default, the AI calls off,** as 0.14.0 had it. Turning the AI calls on is his choice; this branch
  removes the reason not to.

## Not done / Next

1. The Kotlin path and the Rust path were compared against stand-ins. No real AI service was asked, and nobody has listened.
2. Port the live sound finish and the speaking queue to Rust only when the PC's new app needs them: today there would be one user.
3. Give the Rust bots a switch, then try them on the emulator with real missions.
4. Connect `atlas-win`'s chat page to `atlas-brain` first: it needs no approval. Bots, trading and links wait for R10-R15.
5. The version number still says 0.13.0 (from `duet-v130`): the release sets it.
