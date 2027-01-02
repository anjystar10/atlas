# The copy Atlas keeps, and whether he is told (branch `atlas-one-kept`)

`RustPartsTest.whatAnImportWouldDropIsKept` failed once on CI (commit `49c26cdc`, run 53278964971): no message where "Put Back What Was
Kept" should be. It was a real fault, not only the test's.

## What happened

1. `atlas-state.json` is damaged and the database can't be opened. The phone keeps the damaged file as `unopened/atlas-state.json.<time 1>`.
   Sync then brings a record, so that message is put away: `state-notes.json` notes "told: time 1".
2. At the next start the database opens again. The newer file lacks things, so the store first keeps its own copy,
   `atlas-state.store-<time 2>.json`, and takes the file in.
3. He is told about a copy only if its time is **later** than the one he was told about. Both times came from the clock. With time 2 the
   same as time 1, or earlier, there was no message.

The test had already checked that the copy was there, so the copy was kept and only the message was missing.

## On his phone

Nothing was lost in that case, and the button in Me still worked, but he wasn't told. It needs a clock that goes back between the two
copies. Reading the code for it showed three more faults with the same cause:

| Fault | Now |
|---|---|
| A copy made while the clock was far behind looked older than a week once the clock was right, so no message | The message stays until he taps it away, puts the copy back, or the records come back |
| After a restore, Put Back could offer an older copy from when the clock was ahead, not what the restore replaced | The newest copy is always the newest by name |
| The store wrote over a copy that had the same time in its name | It never uses a name that is taken |

## The rule

`rust/crates/atlas-rules/src/kept.rs`: a new copy's time is the clock's, or one more than the newest copy's, whichever is later. The store
(`kept_name` in `atlas-core/src/store.rs`) and the phone (`Store.keptTime`, rule `kept.time`) both ask it. One line of Kotlin stands in
while Rust can't answer.

## The PC

Today's PC app doesn't have this fault: it shows its message at the moment it keeps a copy, without comparing times, and it
doesn't write over a copy (`asideCopies` in `desktop/sealedfile.js`, `setAside` in `settingsfile.js`). It has no database copy and no Put Back yet.
When it gets the store, it gets the rule with it.

## Checked

| Run | Result |
|---|---|
| [53287773753](https://github.com/anjystar10/atlas/actions/runs/53287773753), branch `atlas-one-kept-red`: the new tests on the old code | All four fail. Without the clock being touched, 600 rounds of the old case gave gaps of 1 to 36 ms between the copies, half of them 1 ms, and a message every time |
| [53287773836](https://github.com/anjystar10/atlas/actions/runs/53287773836) Compile check, [53287773873](https://github.com/anjystar10/atlas/actions/runs/53287773873) Rust core: the fix | Green |

So two copies in the same millisecond are likely what happened on CI. A clock that was put right in that moment would look the same, and the run
kept nothing that tells them apart.

## KEPT-R1: sync and records that came from somewhere else (branch `atlas-one-kept2`)

Sync's place (`sync-state.json`) says which records this phone has. What is missing then reads as "he deleted it", and is deleted on every
device. The fault: the database can't be opened, he adds things to the file, they sync; then the file is damaged and the older database
opens again. It lacks what he added, so sync deleted that on the PC too.

**The rule** (`same_records` and `next_mark` in `atlas-rules/src/sync.rs`): the records and the place carry a mark. Before a place is saved, the
records get a higher mark, on the disk, if they changed (`Store.settle(ctx, place)`). Then the place is saved with it (`Sync.saveAll`). Records with a
lower mark than the place are older than it, or from somewhere else: `Sync.place` gives no place, and sync starts over. Both sync engines on the phone
get their place there. Deletions that were still waiting to be sent are kept first, as at every reset.

Neither has a mark (an older Atlas): as before. Only one has: start over. The phone asks Rust, and one line of Kotlin stands in.
The engine in `atlas-sync` doesn't check marks itself: whoever gives it a place must (`Host::place` says so).

**Every other way the records can change**

| Where | Before | Now |
|---|---|---|
| Phone: an older database opens again | **deleted on the PC** | starts over, and he is told |
| Phone: an older `atlas-state.json` put back by hand | **deleted on the PC** | starts over |
| Phone: `atlas-state.json` damaged, gone, or a restore | already safe (a new device id or a reset) | the same, and the mark as well |
| Phone: `threads.json` (conversations with bots) damaged or unreadable | **written over at once, then deleted on the PC** | kept aside, or left alone and tried again; sync starts over |
| Phone: `bot-mirror.json` (the other device's jobs, only shown) | read as empty; the views went and came back | left alone, or sync starts over |
| Phone: `botx.json`, the trading stop, shared keys | already safe | unchanged |
| PC: `state.json` damaged, set aside or gone | already safe (a new device id) | unchanged |
| PC: `botx.json`, `threads.json`, `chat.json` | already safe (reset) | unchanged |
| PC: `bot-mirror.json` | not reset; views only | reset |
| PC: an older `state.json` put back by hand | **would delete what is newer** | **still open**: the PC has no mark yet. Atlas never does this itself |

**0.12.6 and 0.12.7:** the database fault can't happen there, as they have no database. The `threads.json` one can: one damaged or
unreadable file on the phone is enough, and the conversations are then lost on both devices. An older file put back by hand does it too, on either device.

## From 0.12.7 (`v127-threads2`), and the same in the Rust engine

The phone's conversations, chat and bots' jobs follow one rule (`KeptFile` in `SettingsFile.kt`): read whole or not at all, kept when damaged, left alone when unread. What
sync does with them is now the same in the Kotlin engine, in `atlas-sync/src/engine.rs` and in `sync.js`:

- **Put together (V127-T1, T10).** A conversation with bots that was written in on both devices is joined by message, and the joined one goes up. It ends by itself: a
  device only sends a joined copy when it had unsent words of its own.
- **Nothing waits (V127-T4, T8).** Records whose file can't be read are put by, and what comes after them arrives. When the file reads again, what was in it counts by its own
  time, not as an edit made now.
- **A file that is gone (V127-T5)** though sync has sent records of it makes sync start over (`Sync.lostAltogether`; `SYNCED` in `main.js`).
- **Pictures (V127-T7).** While a damaged copy of the chat is kept, no picture older than it is deleted; none at all when a saved chat can't be read.
- **New Chat (V127-T9)** waits while the chat can't be read, and Your Devices counts only records that really need a newer Atlas.
- With New Engine for bots on, a `bots.json` that can't be read keeps the Kotlin runtime for that start, so it isn't taken for empty.

## KEPT-R2 to KEPT-R5

- **R2:** "told" is kept apart for damaged files and for database copies, and the message names every database copy he hasn't read about.
- **R3:** the first time this version looks, a damaged file's copy older than a week counts as told.
- **R4:** the newest copy is used again when it holds the same; a copy that failed half-way is removed; of copies he put back the newest 5 stay.
- **R5:** damage that comes again after a good save gets a new copy and a new message. Tests for a damaged file, Restore Anyway and the Kotlin stand-in.

## Not done / Next

- The mark on the PC (`state.json`), for a file put back by hand.
- Nobody has seen the message or the button on a real phone.
- `keep_aside` in `atlas-agents/src/host.rs` (damaged bots' files) names its copy by the clock alone. Two different damaged files in the same
  millisecond would share a name. Nothing compares those times.
