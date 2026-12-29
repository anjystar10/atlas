# Report: the 0.13.0 candidate

Branch `rewrite-013`: 0.12.6 as joined on `v126-trial` (`c8aebb1`), phase 2 (`rewrite-p2`) and phase 6 (`rewrite-p6`), plus the
changes below. Nothing was pushed to `main` or `v08`, no release build was started, the live database wasn't touched.

> **Not ready for release.** This branch needs its own new, independent review: the sync engine and `Trading.kt` have changed a lot
> since the last one (`1e10912`). It can only follow 0.12.6.

**In one line:** the phone's storage, sync and Device Link now run on the new Rust engine, with the old code ready behind
each of them; trading is checked by the new engine, but the old code still does all of it.

## 1. What this branch adds to the merged work

| Change | Before | Now | Proof |
|---|---|---|---|
| Device Link on a network where connections hang (P2-R17) | It said "offline" after 9 s and never tried the old code | It gives up on connecting after 7 s, knows nothing was sent, and the old code tries | A server that accepts and never answers (`tests/transport.rs`) |
| How often the old code stepped in | Counted from zero at each start of Atlas | Kept across restarts, with the day counting began and the day it last happened, in Me → About. It covers shared rules, storage, sync and Device Link | `LinkPathTest.kt` |
| Trading's shadow | Not shown anywhere | Its counts are a line in Me → About | Read in the code (`RustParts.lines`); no picture of it is saved |
| Two fingers on a page while swiping sideways | Atlas crashed when the second finger lifted. The bug is older than this work | It doesn't | `TouchOnDevice.kt`, on Android 13 and 14: it crashes without the fix and passes with it (§5) |

The old code can be deleted (phase 8) after two weeks at zero. That can be read straight from Me → About.

## 1b. The review's findings (R19-R1 to R4), answered

| Finding | What was wrong | Now |
|---|---|---|
| R19-R1 (medium) | A power cut just after a sync could take the newest records off the phone while its note "I have these" stayed. The next sync then deleted them on the PC | Before each such note, the database **and** the old file are brought up to date and forced to the disk. If they can't be, the sync stops and notes nothing. The old Kotlin sync does the same |
| R19-R2 (low) | If one small write failed, Atlas took its own file for someone else's and undid an edit | The file's fingerprint is noted before the file is replaced. When the old code takes over, the new engine stops writing first. A phone whose file system can't sync a folder still works |
| R19-R3 (low) | "The old code hasn't had to step in" could be shown when it had | An engine that didn't load is counted, once per start, for sync, Device Link and the shared rules (storage already was). After a time on the old code, counting starts again. The trading line says "couldn't be checked", and shows the recorder's own problems |
| R19-R4 (low) | Switching back could start the old code from an older file, without a word | The switch stays on and says why |

Forcing the database to the disk was not enough by itself: with only that, the test still loses records when the old code
starts next, because the old file may be two seconds behind.

**Cost:** a sync that changed something writes the old file at once instead of within two seconds. Each saved change also
waits for the disk (§5 has the time).

## 1c. His reminders, memories and settings are never written over after a read error

Found by the R13 builder in 0.12.5's `Store.kt`: if `atlas-state.json` couldn't be read for a moment, Atlas started empty, and
the next change wrote that emptiness over everything. The new engine alone didn't close it: when it couldn't use the file, the
old code took over and did the same.

- The Kotlin half ships with 0.12.6 (`fix-state-file`). Here the Rust store follows the same rule.

| The file | What happens now |
|---|---|
| isn't there | Nothing saved yet |
| can't be read | Everything looks empty but nothing is written: every change, restore, backup and sync is refused in plain words. Home, Me and the AI say so. Reminders are looked at again every minute. It comes back by itself, from the new engine first, which may hold an edit the file never got |
| is damaged | Copied aside first; if that fails, nothing is written. He is told for a week, also after a restart. With the new engine on, its own copy of the data is used and nothing is lost |

## 1c-2. The database can't be opened and the old file is gone (R19-S1), and what goes with it

| What happens | Before | Now |
|---|---|---|
| The database doesn't open and there is no old file | Atlas started empty, said nothing, and the next change later replaced the good database | It counts as "can't be read": he is told, nothing is written, and everything comes back by itself when the database opens |
| The store takes in a newer file that lacks something it has | A copy was kept only while an edit waited to be mirrored | Always copied first. No room for the copy: nothing is taken in. He is told, and Me → **Put Back What Was Kept** adds what is missing, after asking |
| "Restore Anyway?" | Moved only the old file, and failed without one | Moves the database too, with `-wal` and `-shm`, to `unopened/`. Nothing is deleted. A move that was cut short is undone before the database is opened again |
| An ordinary restore (R27-R11) | What it replaced was gone | A copy is kept first. "Move it aside" is no longer a yes once the file reads again |
| The old file disappears while Atlas runs | Written again at the next edit or start | Written again at the next save of the mirror |
| Device Link after damage or a restore (R19-S3) | Used the old device id until the next start | Uses the new one at once and reads on from the same place |

Not solved: a database that is broken for good is not repaired. With the old file there, the old code does the storage and Me → About says
so; without it, Atlas stays closed until he restores a backup.

## 1d. On top of 0.12.6: what Rust had to follow

**Sync** (`engine.rs`), the same rules as `Sync.kt` and `sync.js`:
- A record this phone sent that is missing here is taken back in, never deleted, also when the first sync stops between two pages.
- Deletions that wait survive a reset of sync's place, and one that was sent without an answer still counts.
- What a page is about to bring in is noted first. If Atlas is killed there, it isn't sent back as his own edit.
- A bots' conversation goes without its `links`, and one that 0.12.5's PC noted with an empty `links` isn't an edit (SY-R5, SY-R8).
  The phone never needed this; the Rust desktop app will, when it takes over a PC's notes. Shared cases: `threadNotes`.
- His own edits go by the cloud's clock. Records that couldn't be taken in are kept until they are in.
- Both engines read and save sync's place through the same two functions on the phone, after the chat, the bots' files and the
  store are on the disk. If something is found damaged halfway, the sync stops and starts over.

**The store:** a state file with one of its four parts missing is damage, and is never imported.

**The trading shadow** (`atlas-trade`), R13 and R26:
- A broker's "I don't know" is never a no (`answer.rs`, held to the shared codes). Unreadable amounts are never 0.
- A list missing from an answer is an error. A close finds what he holds by its own name, and needs no price.
- `sendable` runs on the order right before it would be sent. That also refuses the "Infinity" order an earlier version of this report warned about.
- An order whose stop loss can't be attached isn't sent, and nothing is sent instead.
- A run the phone itself stops (a count that couldn't be saved, a stop pressed meanwhile) isn't recorded.

**Found on the way**
- **Unit tests could have reached the live cloud.** Rust has its own HTTPS client, which the tests' pretend cloud doesn't cover.
  Outside the real app, the Rust sync and Device Link now refuse the live address (`RustParts.inApp`).
- **R13-R18 was missing in Rust**, whose rule the phone uses: an old bot limited to "web" kept its file tools. Fixed in 0.12.6 too.

**Still written three times** (PC, phone, Rust): the sync engine, sync's encryption, Device Link, the trading checks, the trading
tools, the broker clients with what their errors mean, the damaged-file rules, and the shared rules (`atlas-rules`).

## 2. Changelog notes (for the main session)

**For King Anjy:**

- Your reminders, memories, Log and settings now live in a fast database on your phone. A change writes only what changed,
  not the whole file. Your old file is kept up to date underneath, so going back to the previous Atlas loses nothing.
- Syncing and Device Link on your phone now run on Atlas's new engine. They work with your PC exactly as before.
- If the new engine can't do something, the old code does it, and Atlas counts it. See Me → About, where you can also
  switch the new engine off.
- Trading has a second pair of eyes. Everything Atlas does in trading is also worked out by the new engine, which counts
  any difference. It can't place orders.
- Fixed: Atlas could crash if you touched the screen with a second finger while swiping between pages.

- If Atlas can't read your reminders and memories for a moment, it now says so and leaves them alone, instead of starting
  empty and saving over them.

**Abilities (for Atlas):**

- "I keep your data in a database on your phone, and I still keep the old file as a safety copy."
- "In Me → About you can see which parts of me run on the new engine and how often the old code had to step in, and
  switch back to the old code. The switch counts from my next start."
- "I can tell you how the trading shadow is going: how many of my trading actions the new engine agreed with. It only
  watches, and it can't place orders."

## 3. King Anjy's checks on his own devices

Nothing here can be proven on an emulator. Do them in this order.

**Before installing:** Me → Backup → Copy Backup, and save it somewhere outside Atlas.

1. **Your data.** Install over 0.12.6 and open Atlas. Your chats, reminders, memories, Log and settings are all there.
   Me → About says "Storage: new engine".
2. **Sync.** Add a memory on the phone and see it on the PC, then the other way round. Then switch both to airplane mode,
   change something different on each, and go back online. Both changes are on both devices.
3. **Device Link.** From the phone, give the PC a small job, approve something it asks, and look at its screen.
4. **In the background.** Leave Atlas closed for a few hours (OPPO likes to stop apps). Add something on the PC, then open
   Atlas on the phone: it's there, and a reminder in between rang on time.
5. **Speed.** Opening Atlas feels as quick as before.
6. **Trading, on a demo account only.** Check that the account says demo first. Ask Atlas, one at a time, to:
   - plan a trade
   - place a small order with a stop
   - place a limit order far from the price, then cancel it
   - close the position
   - press the trading stop

   Then open Me → About. The trading line should show each of these as matched, and 0 differed. If anything differed, don't
   change anything: the details are in the Library, in the file `trading-shadow.jsonl`, and Claude needs them.
7. **The way back.** In Me → About, switch "Use the New Engine" off, force stop Atlas in App Info and open it. Your data is
   there and sync works. Switch it on again and restart the same way.
8. **After two weeks**, look at Me → About again. If the old code never had to step in, it can be deleted.

If anything goes missing: switch the new engine off, don't clear Atlas's data, and tell Claude. The files needed to repair
it are still on the phone.

## 4. Known and not changed

- **The app is 2.4 MB bigger than 0.12.3**: 29,419,091 → 31,821,431 bytes, so 2,402,340 more, measured on `0424021` by
  [run 51220656082](https://github.com/anjystar10/atlas/actions/runs/51220656082). The new engine takes 3,608,163 bytes of
  the app. It is 0.4 MB over the 2 MB budget; the decision to accept 0.2 MB over was made for phase 2 alone. Not measured
  again after the merge with 0.12.5 (the changes since are small, and 0.12.5's own fonts and pictures aren't part of it).
- **The brain (phase 3) isn't in this candidate.** Its line for Me → About goes into `RustParts.lines`.
- **Shared rules used while the engine is still loading come from the old copy and aren't counted.** That is by design
  since phase 1: both copies give the same answer.
- **A Wi-Fi network that needs a proxy:** the new engine can't use it, so the old code does sync and Device Link there.
  Those times count.
- **An old sync quirk, unchanged:** if the cloud refuses an edit because the other device's is newer, the refused edit is
  stamped again at the next sync and wins.
- **One crash in the random-touch test on Android 15**, at `b5a3818`: Android's own long-screenshot code
  (`ScrollCaptureConnection`, a null callback). There is no Atlas line in the crash and Atlas doesn't use that feature, so it
  looks like a bug in Android; its cause wasn't looked into further.

## 5. Proof

**R19-S1 to S3 and R19-R5.** The tests were pushed before the fix, so CI shows them failing on this branch:

| Commit | What was missing | What failed |
|---|---|---|
| `8353f7a` ([phone](https://github.com/anjystar10/atlas/actions/runs/52419722880), [Rust](https://github.com/anjystar10/atlas/actions/runs/52419722873)) | The whole fix | Five `RustPartsTest` tests for the three parts of R19-S1 (killed at every step, a folder that can't be written); in `store.rs` the copy before an import, and the old file written again |
| `ec061f2` ([Rust](https://github.com/anjystar10/atlas/actions/runs/52420513089)) | The two sync rules of R19-S2 | Exactly its two new tests in `loss.rs` |
| `f747689` ([phone](https://github.com/anjystar10/atlas/actions/runs/52421035296), second attempt) | Only the line of part 1 | The four tests that need it, and the linked phone's (`SyncLostTest`) |

With everything in, they all pass ([Rust](https://github.com/anjystar10/atlas/actions/runs/52441163511) on `4f1d9e3`, the phone's on the `DONE` commit). The tests for Device Link's new id,
the full Log, a closed store and a restore's own copy came with the fix; they weren't run without it. The full disk is a
write that is refused, not a disk that is really full.


**On 0.12.6's joined code, `9e9265b`.** After it came only the PC's last fixes, the version, documents, and SY-R5 and SY-R8 in the Rust
sync. The `DONE` commit runs all of these again except files and taps:

| Check | Result |
|---|---|
| [Compile check](https://github.com/anjystar10/atlas/actions/runs/51681964215): the phone's unit tests and the PC's tests | green |
| [Rust core](https://github.com/anjystar10/atlas/actions/runs/51681964162) | green |
| [Emulators](https://github.com/anjystar10/atlas/actions/runs/51681964161), Android 13 and 14: import, second start, an edit after a rollback, HTTPS, two fingers | pass |
| [Files and taps](https://github.com/anjystar10/atlas/actions/runs/51685632906), Android 13 and 14, on `4627a49` | pass |

- **The loss tests run on three set-ups:** the Kotlin sync, the Rust sync, and the Rust sync with the Rust store (`SyncLostTest`). They
  kill Atlas at every use of a file, block files, and lose sync's place.
- **In Rust alone** (`tests/loss.rs`): the same cases, plus 60 random runs with two devices. Ten rules were taken out one at a time;
  each time a test failed.
- **SY-R5 and SY-R8 in Rust** have shared cases and a two-device test; they weren't run without the fix.
- **One Windows test failed twice by chance** ("another app coming to the front ends it"): its own second window didn't come to the front.
  It now tries its setup again, up to five times, and checks each time that no key went astray (`957dc75`).
- **The trading shadow** decides as the real `Trading.kt` in every run of `RustTradeShadowTest`. The recorded broker answers
  (`tools/trade-recorded.json`) were updated by hand and pass on both the Kotlin and the Rust clients.

**The older parts below were proven on earlier commits, as each says.**


**On `b0fbbc0`** (0.12.5, the state file and the older R13; the final code is below):

- [Compile check](https://github.com/anjystar10/atlas/actions/runs/51484114960): green on its second attempt. The first failed in one
  Windows test, "another app coming to the front ends it": its second window never came to the front, so the test stopped
  before checking anything. Nothing was changed between the two. It can fail by chance.
- [Rust core](https://github.com/anjystar10/atlas/actions/runs/51484115000): green.
- [Emulators](https://github.com/anjystar10/atlas/actions/runs/51484114908), Android 13 and 14: import, second start, an edit after a
  rollback, HTTPS and the two-finger swipe pass on both.
- [Files and taps](https://github.com/anjystar10/atlas/actions/runs/51488054180), Android 13 and 14: pass.

**On `6b9d3dc`**, the final code (`DONE` changes only this report): [Compile check](https://github.com/anjystar10/atlas/actions/runs/51583763281),
[Rust core](https://github.com/anjystar10/atlas/actions/runs/51583763168) and
[files and taps](https://github.com/anjystar10/atlas/actions/runs/51583816782) on Android 13 and 14: green. Storage, HTTPS and touch run on the
`DONE` commit itself.

**The state file.** With 0.12.5's own reading and writing, 4 of `StateFileTest`'s 5 tests fail
([51483667976](https://github.com/anjystar10/atlas/actions/runs/51483667976), red as it should be); on `fix-state-file` they pass
([51484052114](https://github.com/anjystar10/atlas/actions/runs/51484052114)). The fifth, "no file is just empty", passes on both.

**What forcing each save to the disk costs** (Android 14 emulator, two CI runs, 3 times 200 saves each way): 0.24 to 0.74 ms for a usual
save instead of 0.02 to 0.04, and up to 3.9 ms for the slowest 1 in 20. The app's files on Android do allow a folder to be synced.

**The findings.** Branch `rewrite-013-proof` is this code with the fixes taken out and their tests left in (never merge it).

| Finding | Fails without the fix | Passes with it |
|---|---|---|
| R19-R1 | The power is cut at every step of a sync (`store_sync.rs`): "old code true, cut at 6: a is gone on the PC". Without the fix the reviewer's case keeps 1 record of 7 | Every step, with the new engine and with the old code starting next |
| R19-R1, the phone's Kotlin | `RustPartsTest`: the file the old code reads lacks the new record when sync writes its note | The record is in it, for both syncs; a file that can't be written stops the note |
| R19-R2, folder sync | On Linux, a folder that refuses it: "couldn't save the sync state (Permission denied)", so no sync at all | It syncs, and an older mirror coming back loses nothing |
| R19-R3 | An engine that didn't load isn't in the saved counts; the first day stays after a time on the old code; a failed recording isn't kept | All three are |
| R19-R4 | The switch goes off although the file couldn't be written | It stays on and says why |

Without the fixes: [Compile check 51479720875](https://github.com/anjystar10/atlas/actions/runs/51479720875) and
[Rust core 51479754147](https://github.com/anjystar10/atlas/actions/runs/51479754147), red as they should be. With them, on
`d877963`: [Compile check](https://github.com/anjystar10/atlas/actions/runs/51479712882) and
[Rust core](https://github.com/anjystar10/atlas/actions/runs/51479713110), green. The other half of R19-R2 was run
without its fix on the PC only: after a failed write the store answers `Reimported` instead of `Current` (the reviewer's lost
edit), and a mirror is written after the old code took over.

**The two-finger crash.** `TouchOnDevice.kt` runs in the installed app on emulators. Branch `rewrite-013-touchproof` is this code
at `0424021` with only the fix's three lines taken out of `stoa_Views.kt` (never merge it).

| Code | Android 13 | Android 14 |
|---|---|---|
| Without the fix, [run 51032748802](https://github.com/anjystar10/atlas/actions/runs/51032748802) | `IllegalArgumentException: invalid pointerIndex -1` when the second finger lifts | the same |
| With it, `0424021`, [run 51032741716](https://github.com/anjystar10/atlas/actions/runs/51032741716) | OK, no crash | OK, no crash |

In the failing run the storage and HTTPS checks before it passed on both, so the crash is the only thing that failed. It is
the same exception the random-touch test found in 0.11.4. The test's first version passed without the fix as well
(run 51027106937); `0424021` corrected that.

**The rest of CI on `0424021`:** [Compile check](https://github.com/anjystar10/atlas/actions/runs/51032741625),
[Rust core](https://github.com/anjystar10/atlas/actions/runs/51032741647). The commits after it change only documents and
`tools/setup-windows.ps1`, so the emulator runs weren't repeated.

**The deep test** ([run 51022185996](https://github.com/anjystar10/atlas/actions/runs/51022185996)) ran on `b5a3818`, whose app
code is the same (later commits change only tests). On Android 14 and 15 its scripted walk found no crash; the random-touch
test found none on 14 and the one in §4 on 15.

## 6. Not done / Next

- The re-review of R19-S1 to S3 and R19-R5.
- Before Rust may send an order it needs the last look (R26-R8): on `phase-6.md`'s list as a condition.
- The button "Put Back What Was Kept" is new and nobody has seen it on a real phone.
- For later, low, in both apps and so in Rust too: SY-R3 in part, SY-R4, SY-R6, SY-R7 (`REVIEW.md`).
- The app's size after 0.12.6 hasn't been measured (§4 has the last figure).
- §3, on his own devices.
