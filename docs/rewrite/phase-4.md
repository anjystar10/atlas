# Phase 4: the bots runtime (`atlas-agents`)

Owner: R9 (`rewrite-p4`). Oracle: the phone's `Bots.kt`, `BotJournal.kt`, `TrigRun.kt`, `Autonomy.kt`; the PC's `bots.js`,
`botwire.js`, `trigrun.js`; and `atlas-rules`, which this crate uses and never re-decides.

## What was built

| File (`rust/crates/atlas-agents/src/`) | What it is |
|---|---|
| `job.rs` | One mission or agent as saved in `bots.json`: reads both apps' shapes, keeps fields it doesn't know |
| `states.rs` | The states, allowed moves, crash recovery, retry waits, limits |
| `engine.rs` | `Engine`: the journal, the workers, everything the user can do to a mission, the one timer |
| `work.rs` | The work loop: model, tools, plan, notes, agents, delegation, approvals, dry run, checker, report |
| `access.rs` | What a mission may use and spend, from its bot's record; the strictest when that can't be read |
| `usage.rs` | Budgets per bot per day (`crew-usage.json`), with calls reserved before they start |
| `autonomy.rs`, `guard.rs` | Policy in and out of the autonomy rules; which actions need an OK; Atlas's own screens refused |
| `trigrun.rs` | The trigger watcher, on real deadlines (`triggers-state.json`) |
| `crew.rs` | `Crew`: the API the rest of an app calls |
| `actions.rs` | The PC's audit trail (`crew-actions.json`, last 500) |
| `brain.rs` | `BrainModel`: thinking through `atlas-brain` (providers, key pool), for an app in Rust |
| `host.rs` | The traits an app implements: `Host`, `ModelSession`, `Disk`, `Clock` |
| `prompts.rs` | What the model sees, in each device's own words |

`atlas-ffi/src/p4.rs` exports `BotRuntime` and the `BotHost` callback interface. `RustBots.kt` is the phone's half.

### How it fits together

The app gathers facts and acts; Rust decides. The state sits behind one lock that is never held across a wait or a
call into the app. Each mission is one future; a mission waiting on the user, a retry or its agents holds no worker.
There is one timer, set for the earliest real deadline.

### The API for the desktop app (R5/R8)

```rust
let engine = Engine::with_bus(host, disk, clock, Config::pc("atlas"), rt.handle().clone(), atlas_core::events::bus().clone());
let triggers = Arc::new(TrigRun::new(Device::Pc, disk, clock, ""));
let crew = Crew::new(engine.clone(), Some(triggers.clone()));
engine.load()?;                // lists are full at once; nothing runs yet. Err: show it and try again later
engine.init().await?;          // interrupted missions carry on
rt.spawn(triggers.run(crew.clone(), watch, nudge_rx));   // send on nudge when a bot is edited or a watched file changes
```

- **Model:** keep the keys in your secure store, implement `brain::Keys`, and answer `Host::provider` and `open_session` from
  a `BrainModel`.
- **Implement** `Host` (model, tools, notifications, the synced bots and policy) and `trigrun::Watch` (mail, quotes,
  files, the cloud claim). Use `DirDisk::new(folder)` and `SystemClock`.
- **Read:** `crew.missions`, `tree`, `usage`, `actions`; `engine.visible`, `helpers`, `summary`.
- **Act:** `crew.start_mission`, `fire_trigger`, `give_more`; `engine.pause`, `resume`, `stop`, `steer`, `wrap_up`, `answer`,
  `hand_back`, `carry_on`, `remove`.
- **Approvals: call `engine.approve_seen(id, shown, …)`** with the token of the request your card *drew*
  (`askid::token_of(&approval)`, or `Pending::token`). Keep it with the button; never look it up at the moment of the tap.
  Only a user's tap handler may call it, or the chat after `atlas_rules::consent`. A yes without the right token does
  nothing and returns `false`: say that the request changed and show what is asked now. `engine.deny(id)` always counts.
- **Show all of it:** `approval.what` and `approval.detail`. Offer Allow in a small card only if `askid::fits` says so.
- **"Approve all":** pass the tokens the card showed.
- **An answer from the other device:** `engine.decide_from_link(id, &message)`. After `Unnamed` or `Changed` nothing was
  approved; send the request again.
- **Chat and voice:** end each reply with `askid::closing`, keep the `told` list it returns, and take the next plain yes only
  for `askid::answered(told, waiting)`. Something said aloud answers what had been asked when the user began to speak, so
  keep the list from then; a button passes only its own request. This holds for more budget too (token `budget.<mission>.<updatedAt>`).
- **`Host::approval_extra`:** for a call that only names a thing (an email draft), return the whole thing, so it is shown.
- **`Host::update_policy`:** run the given change on the current policy and store it, all under the policy's own lock. That
  way an edit the user makes at the same moment is never lost.
- **Screen control:** `Config::pc` takes a name for Atlas's own window. Return that name in `Look::front_app` whenever any
  Atlas window (this app, its HUD, the Electron one) is in front. The runtime then refuses to click, type or press keys
  there, both before asking and again just before an approved action. Check once more in `run_tool`: the front window can
  change in between, and only the app can see that (R10-R1).
- **Events** on the bus: `mission.updated`, `agent.updated`, `approval.needed`, `budget.exhausted`, `bots.changed`.

### The phone's switch

Off by default (`RustBots.setWanted`; no screen shows it yet). It is read once, when `Bots` starts, and holds until Atlas
restarts: two runtimes on one journal could do an action twice. If the Rust runtime can't start, Kotlin works for that
run and `RustBots.fallbacks` counts it. A later failed call is counted too, but never retried in Kotlin.

## Proof

- `tests/engine.rs`: the scenarios of `logic.test.mjs`, `bots2.e2e.test.mjs` and `BotJournalTest.kt`, plus late answers,
  expiry, whole-plan grants, access, and a damaged journal.
- `tests/strictest.rs`: records that are damaged, missing or made again, an agent whose mission is gone, a held bots file.
- `tests/budgets.rs`: property tests for calls and for time, with parallel agents, delegation, wrap-ups, stops and extra
  allowance. Both were checked by breaking the code on purpose: 0.12's "check, call, count" gives 13 calls on an
  allowance of 11, and ignoring how many agents share the time gives 60.6 s used of 60. Time runs on a virtual clock.
- `tests/brain.rs`: whole missions on the real `atlas-brain`, over HTTP to a stand-in on the same machine. A dead key is
  passed over; with a service's only key dead, the next service carries on.
- `atlas-brain` marks `spawn_agent`, `delegate`, `bot_forget` and similar tools as "read" (P3-R12). That marking is never used
  here. A test has the checker call each of them and shows none is offered or run.
- One test per review finding R9-R1 to R9-R9. R9-R7's is in `RustBotsTest.kt`.
- `tests/triggers.rs`: slots, baselines, de-duplication, the claim, paused bots, and the sleeping loop.
- `RustBotsTest.kt`: the real library with a Kotlin host. A journal Kotlin wrote is picked up; one Rust wrote is read by Kotlin.

**Not proven:** the phone app with the switch on, on an emulator or a phone. `RustBots.kt`'s Android half is only compiled.

## Measurements

From `rewrite-apk.yml` on `a8588b2` (run 50962259253), for the whole Rust core, phases 1 to 4 together:

| | |
|---|---|
| `libatlas_ffi.so` in the APK, arm64 | 8,141,792 bytes; 3,908,165 compressed |
| The whole APK | 32,445,351 bytes |
| The core's first call at start, emulator, 5 cold starts | 588 to 906 ms |

Phase 4's own share wasn't separated. Not measured: CPU with a mission waiting. By design one timer is set and nothing
else runs.

## Where the two devices differ

`host::Device` keeps each app's behaviour: the phone runs 2 missions at most, the PC 8; the phone's dry run also writes
down taps and typing; the phone suggests the laptop after 40 steps; the PC hands its browser over; wording, token
estimates and labels follow each app.

## Decisions (2026-12-21 and 22)

These change 0.12's behaviour, all towards safety:

1. **Calls are reserved, not counted afterwards.** In 0.12, agents working at once could each see "one call left".
2. **With the day's budget used up, no call is made to write the report.** After "stop and report", 0.12 made one more
   call. The report now comes from the notes.
3. **A model call is cut off when the day's time runs out,** however many agents share it. Time counts as it passes, the
   checker's included. An action already running is never cut off, so time can pass the limit by what is left of it.
4. **A decision names the ask it answers, and is checked and stored in one step.** 0.12 approves whatever is waiting, so a
   late tap could approve an ask you never saw. Each request has a number and a fingerprint of what was shown (R17's rule,
   `askid.rs`, held to the same `tools/link-fixtures.json` as both apps). A yes must carry both. Just before the action
   runs, the app's rules are asked again, and if the sentence, the detail or the arguments differ, nothing is done.
   Exceptions, as on the phone: a LIVE order is held to its ticket, and the "use your screen" heads-up isn't compared,
   because it names the app in front, which answering it can change. What a tap would press is still compared.
5. **An expired approval is refused on the PC too.**
6. **An action the app couldn't check is refused,** and so is one that changes things when its "doing it now" mark can't be
   saved (a full disk): after a crash it could otherwise be done twice.
7. **Pausing or stopping cuts a model call short, never a tool,** because a tool may be half-way through something real.
8. **Nothing is written before the journal is read,** and a damaged one is kept as `bots.unreadable-<time>.json`.
   A journal that can't be read right now stops the bots instead of counting as empty. If today's use can't be read, each
   bot counts as having used its day up, so you're asked instead of every budget starting again.
   The same goes for the bots and the permissions: when the app can't say, the mission waits and tries again, and every
   action that needs an OK asks. A mission whose bot isn't in the list, or whose own mission is gone from the journal, waits
   too, without a tool or an AI call, however long it takes; you're told once and can stop it (014-R3, R13-R1).
   **A record that is there but doesn't say what the bot may do** gives only the mission's own tools (plan, notes, asking
   you, the report), the smallest budget (1 AI call, 1 minute, no money), and tells you. It can't hand the work to another
   bot to get round that. A damaged budget is the smallest one too, not the usual 300 calls. An action you approved isn't
   done if by then its bot may not do it (`access.rs`, 014-R2). The rule for access is the apps' own (`bots::may_use`, 014-R4).
9. **The journal stays JSON.** Alternative: rows in p2's SQLite store. Kept because going back to the old runtime then
   needs no repair. Cost: the whole file is rewritten on each change, as today.
10. **The PC watcher's 15-second tick is gone.** Each trigger has its own next deadline. Mail, prices and folders are still
    looked at on their old intervals, because they offer no push.

## New concepts (for CONCEPTS.md)

- **Reservation.** Take from the budget before you spend, and give it back if nothing was bought. Checking first and
  counting later leaves a gap that two workers can both slip through.
- **Mutation check.** Break the code on purpose and see whether the test notices. A test that can't fail proves nothing.
- **Callback interface.** Rust calls Kotlin through a trait Kotlin implements, so the deciding code never needs Android.
- **Fail closed.** When a check gives no answer, treat it as a no.

## Changelog notes

For the user: nothing changes until the switch is turned on. With it on, a bot can't go over its daily AI calls even
with several agents working, and a late tap can't approve something newer.

Abilities for Atlas: none new.

## Not done / Next

1. Run the phone with the switch on in the deep rig, including a kill in the middle of a mission. Then put the switch
   and the fallback count on the Health screen.
2. On the phone the model still goes through Kotlin's `KeyRouter`, which calls `atlas-brain`. Moving it to `BrainModel` means
   moving the keys' store behind `Keys` first. Pictures a tool returns don't reach the model through `BrainModel` yet.
3. The phone's chat rule (what the last reply asked) runs in Kotlin (`Situation`), whichever runtime is on. The Rust copy
   (`askid::closing`, `answered`) is for the new Windows app, which doesn't call it yet.
4. Move the approval sentences still in Kotlin into `atlas-rules`: calendar, connections, email, messages, screen heads-up.
5. Standing bots, skills and routines stay in the app's store; group chats only start missions, as in 0.12's `postToThread`.
6. A money budget (`moneyPerDay`) isn't enforced, as in 0.12: every money action asks. `UsageBook::spend_money` is ready.
