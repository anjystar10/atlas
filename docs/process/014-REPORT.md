# Report: the 0.14.0 candidate

Branch `rewrite-014`: 0.13.0's candidate (`rewrite-013` `b0fbbc0c`), phase 3 (`rewrite-p3` `2e69431`, the brain), phase 5
(`rewrite-p5` `8fa3941`, the voice helpers), phase 4 (`rewrite-p4` `7c1ec12`, the bots runtime), the faster `glob_match`
(`9ac979a`) and `fix-key-echo` (P3-R20 in the shipped apps). Nothing was pushed to `main` or `v08`, no release build was
started, the live database wasn't touched, and no version or `CHANGELOG.json` was changed.

**In one line:** the voice helpers around speech run on the new engine; the calls to the AI services can too, behind a
switch that is **off until King Anjy turns it on**; the bots runtime is in the app but stays off.

## 1. The review's findings, answered

| Finding | What was wrong | Now | Proof |
|---|---|---|---|
| P3-R19 (medium) | If the new engine couldn't connect (a certificate it refuses, a Wi-Fi that needs the phone's proxy), the brain stopped and blamed the network | When no connection was made, nothing was sent, and the old code tries at once. It's counted when the old code gets an answer. For ten minutes after that the old code goes first, so a wait isn't sat out on every message. Anything that may have arrived is never sent again | `only_a_request_that_never_left_is_marked_not_sent_p3r19`; `RustBrainTest` (`…_p3r19`); `HttpsOnDevice.kt` on Android 13 and 14 (run 51486590086: example.com answered the brain 405; a bad certificate sent Kotlin once and the server saw nothing) |
| P3-R20 (low) | A key with no known prefix was shown whole when a service quoted it | The exact key that was sent is taken out, whole or in pieces, in Rust, Kotlin and the PC app | `tools/key-echo-fixtures.json`, the same cases for all three |
| R24-R1 to R24-R7 (`fix-key-echo`, second round) | Ordinary words in an address taken for a key; forms and pieces of a key that got through; no limit on hostile text | Merged, and the same rules in Rust (`atlas-core/src/echo.rs`) | The shared cases; `an_error_is_cut_but_never_through_a_key` |
| P3-R21 (low while nothing streams) | A finished streamed answer could be thrown away; Stop could leave a tool call with its arguments missing; a retry repeated words already shown | It stops reading at the end; a stopped or cut-off call is never run; once words were shown a failure is final | `…_p3r21` (four cases) |
| P3-R22 (low) | A raw line break inside a tool's text emptied the whole call | It's read as Android reads it. Arguments Rust still can't read go to Android's reader as they came | `a_raw_line_break_in_a_tools_text_arrives_p3r22` |
| P5-R9 (low) | "1 of 5" was written as a result | "3 of 10 over two runs, one synthetic voice", and what that is worth | `docs/rewrite/phase-5.md` |
| P5-R10 (low) | No way back to the old voice helpers | "Use the New Engine" covers the voice too; the brain has its own switch, "New Engine for Thinking", off. Both have a line in Me → About | `theVoiceAndTheBrainHaveTheirWayBack` |

Every Rust test above fails with its fix undone (tried, all at once).

### The review at `d821189d` (2026-12-24)

| Finding | Now | Proof |
|---|---|---|
| 014-R1 (high) | **Open.** Waits for `rewrite-013` on top of 0.12.6 | |
| 014-R2 (medium) | A bot whose record doesn't say what it may do gets only its own bookkeeping tools and the smallest budget, and he's told. A damaged budget is the smallest. An agent whose mission is gone waits | `atlas-agents/tests/strictest.rs` |
| 014-R3 (medium) | While `botx.json` can't be read the phone answers "I can't say", after trying it again. A bot's job waits, for as long as it takes, and carries on by itself | `strictest.rs`, `RustBotsTest.whileTheBotsFileIsHeldHisBotsJobsWait` |
| 014-R4 (medium) | R26's `bots.rs` (`8f8bbe86`) with its shared cases, and `crew.js`, `Crew.kt` and their two call sites, because the phone asks the same Rust rule: `bots.rs` alone would have taken every tool from the general Atlas Bot in the app as it runs today. `atlas-agents` calls `may_use` and `record_missing` | the 21 tests, unchanged; `bots2-fixtures.json` on all three |
| 014-R5 (low) | At the length limit, a last call with nothing written for its arguments is refused. The end marker and a key quoted in a stream's error have tests that can fail | `…_014r5` (three) |
| 014-R6 (low) | What is secret in an address is masked like a key in a header, also in "that address isn't valid" | `…_014r6`, `what_in_an_address_is_secret` |
| 014-R7 (low) | One failed connection counts once, and Rust is tried again ten minutes after it. A core that doesn't load counts for the voice. Me → About says that Hey Atlas isn't counted | `RustBrainTest`, `RustPartsTest.aVoiceWithoutTheCoreIsCountedOncePerStart` |

**What this changes for him now, with every switch as it is:** a bot that goes by its old tool groups (the four built-in ones)
can't place orders, PAPER ones included, until he turns Trading on for it. That is R13-R14's rule, which ships with 0.12.6 anyway.

## 2. How it was put together

- `atlas-core` and the workspace `Cargo.toml` are `rewrite-013`'s. One file is new in `atlas-core`: `echo.rs` (P3-R20).
- `atlas-ffi` has every phase's lines; cargo added to 013's lock file.
- `Bots.kt` (phase 4 against 0.12.4's file guard): the pictures a bot makes are written through `OwnFiles` in both runtimes.

- The trading shadow (`RustTrade.kt`) masks a quoted key as `[key]`, as the chat now does. **Whoever merges `fix-key-echo` into
  `rewrite-013` needs that change too** (and the one line in `RustTradeShadowTest.kt`), or the shadow counts a difference that isn't one.

## 3. Changelog notes (for the main session)

**For King Anjy:**

- If an AI service, a broker or your mail server repeats your key or password in an error message, Atlas now takes it out
  before showing or saving the message. Before, that only worked for keys with a known beginning, like Gemini's.
- Splitting replies for speech, tidying up what was heard and finishing the sound now run on Atlas's new engine on your phone.
- You can let Atlas think through its new engine: Me → About → New Engine for Thinking. It's off until you turn it on.
  If it can't connect, the old code steps in at once, and Me → About counts it.

**Abilities (for Atlas):**

- "In Me → About you can switch my thinking to the new engine, or back. It's off unless you turned it on, and it changes
  the next time I start."

## 4. Not checked

- The brain on the new engine with a real key and a real service. The emulator check uses a made-up key and example.com.
- A Wi-Fi that needs a proxy, for real. The tests break the TLS handshake instead.
- How spoken replies sound on his phone: one listen.
- The bots runtime on a device. Its switch stays off.
- With no internet at all, both ways are tried, so a connection that hangs (rather than being refused) takes up to twice as long to be called offline.

## 4b. Before the hearing work (`hearing`) comes in on top of this

`hearing` changes rules in `Speech.kt` that this branch answers in Rust: what a transcript says about how sure it was
(`heardFrom`, which there also decides whether a spoken yes may approve anything), `fixHeard`, and `dropWakeLeftover`. Rust has
the old rules. A merge that compiles would quietly keep them. Until Rust has the new ones, those three must be answered by
Kotlin (take the `RustVoice` call out of them in `Speech.kt`), and `RustVoiceTest` needs `hearing`'s own cases.

## 5. Not done / Next

1. Merge `rewrite-013` again when it moves, and `main` after 0.13.0 is out.
2. King Anjy turns "New Engine for Thinking" on for a few days, then reads the count in Me → About.
3. Phase 4: the bots runtime in the deep rig with its switch on (`docs/rewrite/phase-4.md`, Not done).
4. Streaming isn't wired to the phone yet. P3-R21 is ready for whoever does it.
