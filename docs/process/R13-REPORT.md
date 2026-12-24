# Report: R13, settings files are never written over after a read error

Branch `fix-settings-files`, from `main` 4081e30, with `origin/v125` (0.12.5: 0.12.3's approval rules, 0.12.4's own-folder
rules, the phone's new look) merged in. Nothing was pushed to `main` or `v08`, `build.yml` and `desktop.yml` were never
started, and no version or `CHANGELOG.json` was changed. Nothing here is approved for release.

The same rule as R12 (`R12-REPORT.md`), for files that aren't encrypted: **never write over what couldn't be read.**

## 1. The rule

| The file | Reads as | A save | Comes back |
|---|---|---|---|
| isn't there | nothing saved yet | writes it | |
| is there, can't be read | closed | refused, in plain words; nothing is written | by itself, at the next use |
| is damaged (cut off, empty, zeroed, not these settings) | closed; never used in part | the bytes are copied to `unopened/<name>.<time>` first; no copy, no write | the user sets it up again |

Every write goes to a temporary file, is flushed to disk, and is renamed into place. A change that couldn't be saved
doesn't hold in memory either (a higher limit, a bolder permission).

**Trading while closed:** no accounts, trading stopped, no order and no broker asked. That is stricter than any limit.
- A stop still takes hold. It's kept in `trading-stop.json` until it can go into the settings, also after a restart.
- After damage, new settings start **stopped**: the old limits and the stop switch are unknown. Only his tap lifts it.
- Being closed is not passed to the other device as a stop.

## 2. Why the PC half's CI was red

Not the PC code. `179b019` put the tests for both devices in first; the phone's fix wasn't written, so 7 phone tests failed in
the Compile check ([51222124095](https://github.com/anjystar10/atlas/actions/runs/51222124095)). The phone half is the fix.
The Compile check doesn't run the PC's `settingsfile.test.mjs` at all (only `desktop.yml` runs `npm test`): those results are local.

## 3. What was fixed

| File | Holds | Before | Now |
|---|---|---|---|
| `trading.json`, both | accounts, limits, counts, stop switch | read as empty, then written over | §1 |
| `connections.json`, phone | connections and what each may do | the same | §1 |
| `connections.json`, PC | the same, and sealed tokens | since R12 not written over, but needed a restart, and a damaged one could never be replaced | §1, tried again every 5 s too |
| `botx.json`, phone | what bots may do without asking, bots' budgets, routines | written over **at start** | closed: asks before everything, nothing syncs (so nothing reads as deleted on the PC), looks again each minute |
| `botx.json` and every other file the page keeps, PC | the same; also tasks, chat, settings | read as empty, then written over | the page waits for the file; after 2 s he is asked to Try Again or Quit. A damaged one is kept aside, and he is told |
| `email.json`, both | the email account | read as none; setting up again wrote over it | §1 |

A damaged `botx.json` starts again at Careful (asks before everything), and sync starts afresh so the other device isn't
told to delete its bots.

Found on the way and fixed, all in these files' saving:
- **An order that was sent could be reported as an error** when today's count couldn't be saved, which invites sending it
  twice. It's now reported as sent, and still counted in memory.
- Two connections saved at once on the PC, or an account and a limit at once on the phone, could lose one of the two.
- On the PC, `secrets.json` held by another program at start read as "no keys", and the next key saved would have replaced
  them all. It's now waited for like the page's files.
- On the phone, `exists()` also says no on an I/O error; the folder's own list decides now (this covers R12's stores too).

## 4. Other plain files with the same fault, not fixed

They hold no limits, accounts, permissions or connections.

- **Phone, worth a follow-up:** `atlas-state.json` (`Store.kt`, another agent's file now). A damaged one is kept aside, but
  after a read error the copy fails as well, and tasks, memories and settings are written over.
- Phone: `chat.json`, `bots.json` (bot jobs), `threads.json`, `triggers-state.json`, `bot-mirror.json`, `library.json`,
  `sync-state.json`, `sync-gone.json`, and `crew-usage.json` (today's use against bots' daily budgets: it would restart at 0).
- PC: the Library's `library.json`, a project's manifest, the local voice's `config.json`, `orb-pos.json`. A `prefs.json` that
  is damaged (not just held) still starts again without a copy: an old one may hold keys in plain text, so no copy is made.

## 5. Evidence

- **PC** (local, node): `settingsfile.test.mjs`, 32 tests. The same file against 0.12.5's own `trading.js`, `tradecore.js`,
  `mcp.js` and `mail.js`: **29 fail**. With the fix: 32 pass. (The 3 that pass on both: the stand-ins check, and the 2 on
  the page's files, which test code that didn't exist before, so they were never red.)
- Also passing: `sealedfile` 16, `trade` 14, `secrets` 21, `secrets-renderer` 6, `approvals` 10, `ownfolder` 13, `autonomy` 16,
  `packaging`, `uishape`, `pccore`, `pcmain3`, and the local end-to-end checks `mcp.e2e.js` 21/21 and `mail.e2e.js` 43/43.
- **Phone** (JVM, in the Compile check): `SettingsFilesTest`, the real `Trading`, `Connections`, `Email` and `BotExtras` on real
  files. A read error is a file the process may not read. The broker is a stand-in: no exchange is contacted.
- Red on purpose: branch `fix-settings-files-red` (never merge), the same tests on 0.12.5's own code: 15 of 20 fail (§7). The 5 that
  pass on both are the stand-ins check, "nothing saved yet", two on the new file itself, and two connections added at once. Three of
  the 15 (the folder, email, limits while unread) fail there because the old code says nothing at all.

Two existing tests were changed:
- `sealedfile.test.mjs`: the list that couldn't be read now comes back without a restart, so the test expects that.
- `OwnFilesTest` (0.12.4's list of who writes files): `Email.kt` goes from 1 direct write to 0. Its file now goes through
  `FilesDisk`, under one fixed name.

## 6. Not verified

- No real phone or emulator: a real I/O error, Android's own `AtomicFile`, and how the new lines look on screen.
- The PC app itself was not started: the Try Again / Quit question and the "was damaged" message in `main.js` were only read
  through; the code under them is tested.
- `logic.test.mjs` ends with an error on this PC because Electron isn't installed in this folder; its 45 tests pass.
- `npm test` as a whole was not run (it includes `selfapprove.win.test.mjs`, which is off limits here).
- Changes to bots made on the phone while `botx.json` can't be read are dropped when it comes back; the notice says so.

## 7. CI

Compile check (compiles the app, runs every phone unit test; its `pc-input` job runs the PC's own-window input tests):

| Commit | What | Run | Result |
|---|---|---|---|
| `179b019` | the first tests, on 0.12.3's code | [51221690267](https://github.com/anjystar10/atlas/actions/runs/51221690267) | red as intended |
| `fa6be15` (branch `fix-settings-files-red`) | all the tests, on 0.12.5's own code | [51479441649](https://github.com/anjystar10/atlas/actions/runs/51479441649) | **red as intended:** 493 tests, 16 failed: 15 of `SettingsFilesTest`'s 20, and `OwnFilesTest`'s changed count |
| `5a38ca8` | the fix | [51478871590](https://github.com/anjystar10/atlas/actions/runs/51478871590) | red: one test found a real slip in `botx.json`'s defaults |
| `031539a` | that slip fixed (last code commit) | [51479760942](https://github.com/anjystar10/atlas/actions/runs/51479760942) | green, both jobs |

The `DONE` commit after it changes only this report and merges v125's roadmap. Its own run is the one to check.

## 8. For the changelog

- "Your trading accounts, limits and stop switch can no longer be lost to a file that couldn't be read for a moment. Atlas
  leaves the file alone, places no order until it can read it, tells you, and carries on by itself once it can."
- "If that file is ever damaged, Atlas keeps the damaged copy and starts again with trading stopped, until you check your
  limits and turn it back on."
- "The same goes for your connections, your email account, and what your bots may do without asking. If Atlas can't read what
  your bots may do, it asks before everything."
- "Stop All Trading works even while the settings can't be read, and still holds after a restart."
- "If an order went out but today's count couldn't be saved, Atlas says it was sent, instead of showing an error."
- "On the PC, if another program is holding one of Atlas's files when it starts, Atlas waits and asks you, instead of starting
  empty."

## 9. `atlas-state.json` (branch `fix-state-file`)

Reminders, memories, the Log and settings, the first line of §4's list. Built on this branch at `f16f1caf`, **which the review
found not ready** (R13-R1 to R5): merge the final `fix-settings-files` before any release.

- **While the file can't be read** nothing is written: a change, a restore, a backup and sync are refused in plain words (an
  empty list would read as "all deleted" on the PC). Home, Me and the AI say so. Reminders are looked at again every minute. It
  comes back by itself.
- **A damaged file** is copied to `unopened/` first; no copy, no write. Sync starts afresh. He is told for a week, also after a
  restart.
- **A change that couldn't be saved** doesn't stay in memory, and tapping a switch then shows why instead of crashing.

Tests: `StateFileTest`, the real `Store` on real files. Branch `fix-state-file-red` (never merge) is 0.12.5's own reading and
writing with these tests. Not tested: the new lines on a screen, and the one-minute look at reminders (read through only).
