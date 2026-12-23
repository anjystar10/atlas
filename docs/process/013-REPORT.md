# Report: the 0.13.0 candidate

Branch `rewrite-013`: 0.12.3 (`v123` `3faa513`), phase 2 (`rewrite-p2` `a7c7a3e`) and phase 6 (`rewrite-p6` `0d4fd00`), plus
the four changes below. Nothing was pushed to `main` or `v08`, no release build was started, the live database wasn't
touched, and no version or `CHANGELOG.json` was changed.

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

**Abilities (for Atlas):**

- "I keep your data in a database on your phone, and I still keep the old file as a safety copy."
- "In Me → About you can see which parts of me run on the new engine and how often the old code had to step in, and
  switch back to the old code. The switch counts from my next start."
- "I can tell you how the trading shadow is going: how many of my trading actions the new engine agreed with. It only
  watches, and it can't place orders."

## 3. King Anjy's checks on his own devices

Nothing here can be proven on an emulator. Do them in this order.

**Before installing:** Me → Backup → Copy Backup, and save it somewhere outside Atlas.

1. **Your data.** Install over 0.12.3 and open Atlas. Your chats, reminders, memories, Log and settings are all there.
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

- **The app is about 2.3 MB bigger than 0.12.1.** Phase 2 added 2.20 MB (main session's decision: accepted) and phase 6
  about 0.14 MB of compressed library. The candidate as a whole isn't
  measured in this report: [run 51220656082](https://github.com/anjystar10/atlas/actions/runs/51220656082) builds `0424021`
  and 0.12.3 to compare them (started 2026-12-23, not finished when this was written). Its summary holds the number.
- **The brain (phase 3) isn't in this candidate.** Its line for Me → About goes into `RustParts.lines`.
- **Shared rules used while the engine is still loading come from the old copy and aren't counted.** That is by design
  since phase 1: both copies give the same answer.
- **A Wi-Fi network that needs a proxy:** the new engine can't use it, so the old code does sync and Device Link there.
  Those times count.
- **Trading, unchanged:** when a prop firm refuses the stop and Atlas closes the position at once, that order isn't counted
  against today's limit (`docs/rewrite/phase-6.md`). Whether it should be is King Anjy's decision.
- **An old sync quirk, unchanged:** if the cloud refuses an edit because the other device's is newer, the refused edit is
  stamped again at the next sync and wins.
- **One crash in the random-touch test on Android 15**, at `b5a3818`: Android's own long-screenshot code
  (`ScrollCaptureConnection`, a null callback). There is no Atlas line in the crash and Atlas doesn't use that feature, so it
  looks like a bug in Android; its cause wasn't looked into further.

## 5. Proof (checked again from the logs, 2026-12-23)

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
