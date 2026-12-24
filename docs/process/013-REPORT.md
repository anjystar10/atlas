# Report: the 0.13.0 candidate

Branch `rewrite-013`: 0.12.5 (`v125` `9e0219b`, the new look and 0.12.4), phase 2 (`rewrite-p2` `a7c7a3e`) and phase 6
(`rewrite-p6` `0d4fd00`), plus the changes in §1 and the answers to the review of `1e10912` in §1b. Nothing was pushed to `main` or `v08`, no release build was started, the live database wasn't
touched, and no version or `CHANGELOG.json` was changed.

> **Not ready for release.** Through `fix-state-file`, this branch holds R13 at `300ed5b` (`fix-settings-files`). Its second review
> left 5 findings open (R13-R9 to R11 medium, R12 and R13 low), and its builder is fixing them. Merge the final
> `fix-settings-files` here first (the trading shadow may have to follow it again). This branch also needs its own new review.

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

- **For 0.12.5's code alone:** branch `fix-state-file`, built on `fix-settings-files` (now `300ed5b`, R13), because it already has the
  rule and its `SettingsFile`. It can ship before 0.13.0, but only with or after R13.
- **Here:** that branch is merged, so this candidate now also contains R13 (see the top).
- **R13 changed trading, so the shadow follows it:** an order is counted before it goes out and taken back only if it certainly
  didn't go through (one that filled and was closed again counts), and the stop says first what it couldn't cancel. A run the
  phone itself stops (a count that couldn't be saved, a stop pressed meanwhile) isn't recorded. The Rust sync also stops when a
  file turns out damaged halfway, as the Kotlin one does.

| The file | What happens now |
|---|---|
| isn't there | Nothing saved yet |
| can't be read | Everything looks empty but nothing is written: every change, restore, backup and sync is refused in plain words. Home, Me and the AI say so. Reminders are looked at again every minute. It comes back by itself, from the new engine first, which may hold an edit the file never got |
| is damaged | Copied aside first; if that fails, nothing is written. He is told for a week, also after a restart. With the new engine on, its own copy of the data is used and nothing is lost |

One gap is left: if the database can't be opened **and** the old file is missing, Atlas starts empty. The sync's own check keeps
that from deleting anything on the PC.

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

1. **Your data.** Install over 0.12.5 and open Atlas. Your chats, reminders, memories, Log and settings are all there.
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
- **New, found by the trade engine's random test, older than this work and not fixed here:** if Bybit answered with an
  absurd holding (about 10^306 coins), an order that *closes* a position would be sized "Infinity" instead of refused. The
  rule (`floorTo` / `check`) is the same on the PC (`traderules.js`) and in the shared Rust rules. Bybit should
  refuse such an order, but money paths should fail closed before that. It needs its own item, because the fix changes live trading
  code on both devices. Until then `every_money_path_fails_closed` can turn CI red by chance (run 51479754147, Windows).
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

## 5. Proof (from the logs, 2026-12-23 and 24)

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

- Merge R13's final fixes (R13-R9 to R13; first into `fix-state-file`, then here) and run CI again.
- A new review of this branch.
- The "Infinity" rule in §4, as its own item.
- §3, on his own devices.
