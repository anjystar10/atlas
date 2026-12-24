# Report: R13, settings files are never written over after a read error

Branch `fix-settings-files`, from `main` 4081e30, with `origin/main` (0.12.5 as published, plus docs) merged in. Reviewed at
`f16f1caf` (`REVIEW.md` on `rewrite-review`, section R13: 8 findings, all answered in §9). Nothing was pushed to `main` or `v08`, `build.yml` and `desktop.yml` were never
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
The PC's own tests do run in CI on every branch push: `check.yml`'s `pc-input` job ends with `npm test`, `settingsfile.test.mjs`
among them. (An earlier version of this report said they didn't. That was wrong.)

## 3. What was fixed

| File | Holds | Before | Now |
|---|---|---|---|
| `trading.json`, both | accounts, limits, counts, stop switch | read as empty, then written over | §1 |
| `connections.json`, phone | connections and what each may do | the same | §1 |
| `connections.json`, PC | the same, and sealed tokens | since R12 not written over, but needed a restart, and a damaged one could never be replaced | §1, tried again every 5 s too |
| `botx.json`, phone | what bots may do without asking, bots' budgets, routines | written over **at start** | closed: asks before everything, nothing syncs (so nothing reads as deleted on the PC), looks again each minute |
| `botx.json` and every other file the page keeps, PC | the same; also tasks, chat, settings | read as empty, then written over | the page waits for the file; after 2 s he is asked, and Atlas keeps trying behind the question (§9, R5). A damaged one is kept aside, and he is told |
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

- **PC, after the review** (on `f16f1ca`'s own code, then on the fix): `botgate.test.mjs` (R1, R4, and R2's first half; new) 9 of 11
  fail, then pass; `heldsync.test.mjs` (R2, with the real `sync.js`, `botwire.js` and `threads.js`; new) fails with his bots sent as deleted,
  then passes; `settingsfile.test.mjs` is now 41 tests, 14 of which fail there. The flush test passes on both: the flush was there, only untested.
- **PC, first round** (local, node): `settingsfile.test.mjs`, then 32 tests. The same file against 0.12.5's own `trading.js`, `tradecore.js`,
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
- `npm test` as a whole ran only in CI. Here every file in it ran by itself, except `selfapprove.win.test.mjs`, which is off limits.
- Changes to bots made on the phone while `botx.json` can't be read are dropped when it comes back; the notice says so.

## 9. The review's findings

| Id | Answer |
|---|---|
| **R13-R1** (high) | A job whose bot's record isn't there gets no tools, asks no AI and waits, saying why. It carries on by itself within a minute once the record is back. Checked before an approved action, at every step, for the tools offered, and for each tool used. On the PC `botx.json` is read before any job starts, and Atlas is at Careful until then |
| **R13-R2** (medium) | Skills, bots, routines, permissions, threads and the view of this PC's jobs answer null until read, so sync leaves them alone. Nothing unread is saved either |
| **R13-R3** (medium) | What a stop couldn't do is shown in all four places: a sheet in Me → Trading (both), and the notification for the tray and the phone's button. A stop that had to wait looks again every 5 s; when it goes in, the open orders are cancelled, once, and the result is shown |
| **R13-R4** (medium) | The strict choices are dated when they're made, so an older copy loses and they go to the other device. A looser copy that is newer is only offered ("Allow the Same Here"). His tap there, or picking a level, ends it. Kept over a restart |
| **R13-R5** (medium) | Atlas keeps trying each second behind the question, which closes once the file reads. "Set It Aside and Start" moves the file to `unopened/`, for all but `secrets.json`. Esc and a closing question only mean Try Again; Atlas's own clicks and keys don't answer it (`guardDialogs`) |
| **R13-R6** (low) | Hours need start and end as H:MM and days as a list of 1 to 7. Anything else is damage: no order |
| **R13-R7** (low) | The order is counted on disk first; if that fails, nothing is sent. A clear refusal takes it back. No answer, or "filled, then closed", stays counted. A stop, or the day's last trade, that comes in meanwhile stops the order |
| **R13-R8** (low) | Forget writes over nothing it couldn't read. Errors carry a class name, never a path. Turn Trading Back On says why it didn't. "Kept aside" notices survive a restart until seen. A sync under way when a file turns out lost starts over. Comment corrected; the flush has a test |

| **R13-R9** (medium) | After damage the four built-in bots come back marked `remade`: every kind of tool off, and their jobs wait as if there were no record. Changing what one may do on its page ends that, for that bot. Picking a level, a new name or a budget doesn't. Their real settings from the other device win, whatever the dates; ones never edited there don't |
| **R13-R10** (medium) | Only codes Bybit and ProjectX document as a clear no are refusals. Their timeouts and faults, a code that isn't listed, HTTP 5xx and 408, and an answer that breaks off count as "Not sure, don't send it again", and stay counted. `tools/order-answer-fixtures.json` holds both devices to it (§10) |
| **R13-R11** (medium) | The offer is a list, one plain line for each thing that would become allowed (`allowsMore`, `tools/offer-fixtures.json`). The tap takes only the offer that was drawn; a changed one allows nothing and says so. `data-yes` on the PC, `AllowTap` on the phone |
| **R13-R12** (low) | A stop found waiting after a restart starts the 5 s clock. It cancels orders placed up to when he pressed it, by the broker's own time; later ones stay, and he's told. The mark stays until it's done, so closing Atlas halfway loses nothing |
| **R13-R13** (low) | A reset is noted first, in memory and in a file beside it. Until it's written, `sync-state.json` reads as empty, also after a restart. On the PC a sync already under way starts over (the phone's did) |
| **R13-R14** (medium) | Decided in `allows` on both devices, by `accessOf`. Access that is text, a number or a list, or that is missing in a record that isn't clearly an old one with tool groups: everything off, from the file or from sync. An agent needs its bot's access as well as its own. Point 3 is its own commit (`4542e23`): a bot whose access is `null` (the built-in ones) places no orders until he turns Trading on for it, and says "Trading is off for this bot. Turn it on in Bots." (§11) |
| **R13-R15** (low) | A synced record with any access turned on isn't `remade` |
| **R13-R16** (low) | 110030 counts as "not sure", on both devices and in the fixtures |
| sync's place (found by R27's builder) | On the phone, damage found between the check and the write of `sync-state.json` could bring the old place back. Both now happen under one lock, and the check is made again after the write |
| **R27-R7** (high), sync's half | §12 |
| **R13-R17** (high) | An unescaped apostrophe in `crewui.js` kept the PC page from loading. Fixed in `9a10d20`. `npm test` now checks that every script parses and that every import exists (`parses.test.mjs`), and CI opens the real page in the real Electron until Home is drawn (`page.e2e.js`) |
| **R13-R18, R13-R19** (low) | Files start at off without the old device group; the changelog and §11 name bots made with New Specialist too |
| **SY-R1** (high), **SY-R2** (medium), **SY-R3** (low, partly) | §14. SY-R4 is left for later |
| the two missing tests | `botgate.test.mjs` runs the first lines of `app.js`'s own `main()`; `settingsfile.test.mjs` fails only the save that counts the order. Each fails when its protection is removed |

**How plain jobs are told apart from a bot's:** by the job itself. Atlas writes the bot's id into a job when it starts it. A job counts
as plain only if neither it nor any job that started it names a bot (or names `atlas`, the general one). If the job that started it
is gone, that can't be known, so it gets nothing. Asking for a bot by a name Atlas doesn't have is now an error; before, it
started a plain job with every tool.

**Also changed:** a job of a bot he has removed now waits, where before it carried on without limits.

**Not covered**
- For `secrets.json` and `prefs.json` the question comes before the window and tray exist, so there is no Stop button until it's answered or the file reads.
- After damage the strict choices reach the other device too, and replace what it allowed. That is what "until he chooses again" asks for.
- The Rust rewrite has the same "no record means every tool" rule in its bots code. It isn't touched here; it needs the same fix.

## 10. Broker answers (R13-R10)

Read on 2026-12-24: Bybit's error list (`bybit-exchange.github.io/docs/v5/error`, from its docs repository) and ProjectX's "Place an Order".
- **Bybit, the order may exist:** 10000 server timeout, 10014 duplicate request, 10016 server error, 110072 and 170141 (this order's own id is
  already there), 110079 being processed, 170001 internal error, 170007 no answer from its backend, 170032 network error, 170035 submitted,
  170139 filled, 170146 creation timeout, 170234 system error. The reviewer's four from memory were all right.
- **ProjectX:** 6 (still being processed) and 7 (unknown). Closing a position has no documented codes, so any error there is "not sure".
- Found on the way: on a prop firm account that takes no attached stop loss, a stop order that wasn't confirmed was reported as "Atlas closed the
  position", also when closing failed. It now says when that couldn't be confirmed, and that there may be no stop loss.

**Not covered in this round**
- When an order was placed is compared with this device's clock. Bybit's answers correct a wrong clock; ProjectX's don't.
- An order whose broker gives no time is cancelled by the first try, and left alone (and named) by a second one.
- ProjectX's documentation says `customTag` must be unique, and that an order refused for its brackets is still recorded. Atlas sends the second
  try with the same tag, so it may be refused. Nothing would be placed, so it is safe, but the fallback may not work. Not changed here.
- The lists on screen, on either device, haven't been seen by anyone.

## 11. What a bot's access means (R13-R14)

- The cases are in `tools/bots2-fixtures.json`, `accessOf` (21 kinds of record) and `startAccess`; the PC and the phone both run them.
  **Rust's `bots.rs` needs them too** (`fix-trade-numbers`). Until then the phone decides before it asks the Rust core.
- An empty **access** list means no tools. Nothing in either app writes one. An empty list of tool **groups** still means "everything": the page
  says so ("none ticked: everything"), and Developer Bot is made that way.
- Changing one kind on an old-style bot's page used to give it every other kind as well. It now starts from the groups it had; a bot
  without the device group starts without Files too, because the file tools were in that group (R13-R18).
- **He may notice:** the four built-in bots, and any bot he made with New Specialist, no longer place PAPER orders until he sets Trading to Act for them.
- By design (R13-R9): after damage on one device, built-in bots he never edited turn off on the other one too, until he chooses.

## 12. Data lost here is never deleted elsewhere (R27-R7)

Sync passed over every cloud record this device had sent itself, and noted it as sent. After a loss with the same id, those records were
missing here, so the next sync deleted them in the cloud and on the other device. On both devices now:
- A live record from this device that isn't here, with no deletion waiting, is taken in. It's never noted as sent unless it really is here.
- While catching up from nothing (also when the first pull stops between two pages), a record that is here is compared with this device's own
  cloud copy by time. Before, an older backup went up over the newer copy.
- A real deletion still goes through and doesn't come back: also one in a backup, one noted before the place was lost, and one of a record
  that was sent but whose answer never came (`up` in `sync-state.json`).
- Chat messages and Log entries that are here are left as they are: the cloud's copy of a huge message is cut short.

Tests run the real sync against a pretend cloud: `synclost.test.mjs` (PC, 7) and `SyncLostTest` (phone, 5; the cloud is R27's `PretendCloud`).
The restore side (`Store.kt`) is on `fix-state-file`.

**Not covered**
- Something deleted while the devices were unlinked comes back when they're linked again; the Unlink question now says so. Before, a reminder,
  memory or bot was then deleted everywhere. That can't be told from a loss.
- A change with no edit time of its own (a setting such as quiet hours), made here and not yet synced when the place is lost, gives way to the cloud's copy.
  (Deletions not sent yet are kept: §14.)
- The rewrite's sync (`rust/crates/atlas-sync`) isn't written yet. When it is, it needs these rules and these tests.

## 13. Is a stop ever lost while the settings come back?

A test of the stop switch failed once in CI, on R27's branch: the answer to Stop didn't say "couldn't be cancelled". The switch itself had held.
- **Why the test failed:** its pretend restart only cleared memory. A thread of the "Atlas before it" could still be running (it finishes
  the open orders after a waiting stop) and load the settings back a moment later. A real restart ends the process, so this can't happen on his phone.
  The test now ends those threads first.
- **Can a stop be lost or undone?** No. Every read and write of the switch is under one lock, and settings that were read stay in memory. Tried
  for every point at which the file can become readable while he presses Stop (PC 12, phone 14): it holds each time, also after a restart.
- **What did go wrong in that window,** on both devices: each open order could be cancelled twice, with "NOT cancelled" for the second try. And if he
  turned trading back on while the orders were still being cancelled, Atlas said "Trading stays stopped" afterwards. Both are fixed: who cancels
  is decided in the same step that puts the stop in.
- Not covered: an order already on its way to the broker at the moment he presses Stop.

## 14. Data first, then sync's place (SY-R1 to SY-R4)

Sync's place (`sync-state.json`) says "I have these". On the PC it was written up to 0.4 s before the records themselves; on the phone the bots' file
had the same fault when a save failed. A kill in between read as "he deleted them", and deleted them everywhere.
- **SY-R1, both devices:** before the place is saved, every file it speaks of is written: `state.json` (reminders, memories, the Log, settings),
  `chat.json`, `botx.json`, `threads.json`, and shared keys. If one can't be written, the sync stops, the old place stays, and it's tried again.
  The place also notes what a page is *about* to bring in (`taking`), so after a kill the next sync knows those came from the cloud. Without
  it, they'd look like edits made here and beat a newer edit from the other device.
- **SY-R2, both devices:** a reset first moves the deletions not sent yet to `sync-gone.json`; if the old place can't be read, it isn't dropped until
  it can. Deleting a reminder, memory, skill, bot, routine or conversation is also noted there, once it's saved here:
  one that couldn't be saved would be back here after a restart, and gone from the other device. The same now holds for New Chat.
- **SY-R3:** a reminder this device edited is compared by the cloud's clock. Memories and bots don't say which device edited them, so with a wrong
  clock those can still lose to the wrong copy. Run on the PC; the phone has the same code, not run.
- **SY-R4, not done:** after New Chat and then a loss, messages older than the synced part come back. The other device still has them and sends them
  again, so it needs a "cleared up to" time that both devices know. For a later release.

**Tests.** `synckill.test.mjs` (PC, `npm run test:sync`, a step of its own in CI) keeps the reviewer's simulator (`fixtures/syncsim`): whole PCs
in threads, killed before and after every write and every call to the cloud, each file held by another program, and 16 random mixes with fixed seeds that cover
reminders, memories, skills, routines, chat, the Log and settings (seeds 17 to 70 also passed once). With the place written first, 6 of 11 of these fail.
Phone: `SyncLostTest`, killed at every use of a file, files that can't be written, and deletions not sent yet. The phone's chat isn't in there: a JVM test has no main thread.

## 7. CI

Compile check (compiles the app, runs every phone unit test; its `pc-input` job runs the PC's own-window input tests):

| Commit | What | Run | Result |
|---|---|---|---|
| `179b019` | the first tests, on 0.12.3's code | [51221690267](https://github.com/anjystar10/atlas/actions/runs/51221690267) | red as intended |
| `fa6be15` (branch `fix-settings-files-red`) | all the tests, on 0.12.5's own code | [51479441649](https://github.com/anjystar10/atlas/actions/runs/51479441649) | **red as intended:** 493 tests, 16 failed: 15 of `SettingsFilesTest`'s 20, and `OwnFilesTest`'s changed count |
| `5a38ca8` | the fix | [51478871590](https://github.com/anjystar10/atlas/actions/runs/51478871590) | red: one test found a real slip in `botx.json`'s defaults |
| `031539a` | that slip fixed (last code commit) | [51479760942](https://github.com/anjystar10/atlas/actions/runs/51479760942) | green, both jobs |

The first `DONE` commit, `f16f1ca`, was green on both jobs ([51480821772](https://github.com/anjystar10/atlas/actions/runs/51480821772)).

Second round, after the review:

| Commit | What | Run | Result |
|---|---|---|---|
| `2f3610a` (branch `fix-settings-files-red`) | the new phone tests on `f16f1ca`'s own code | [51486623679](https://github.com/anjystar10/atlas/actions/runs/51486623679) | **red as intended:** 498 tests, 10 failed, all `SettingsFilesTest`: R1, R3, R4 (2), R6, R7 (3) and R8 (2) |
| `6c12f83` | the PC half | [51485016812](https://github.com/anjystar10/atlas/actions/runs/51485016812) | green |
| `2bf3140` | both halves (last code commit) | [51486617481](https://github.com/anjystar10/atlas/actions/runs/51486617481) | green, both jobs |

The `DONE` commit after it changes only this report and merges main's docs.

Third round, R13-R9 to R13-R13:

| Commit | What | Run | Result |
|---|---|---|---|
| `d798fa1` | the PC half. On `300ed5b`'s own code 15 of its new or changed tests fail (locally) | [51586215331](https://github.com/anjystar10/atlas/actions/runs/51586215331) | green, both jobs |
| `1e7eed2` | the phone's tests, on the old code | [51592379439](https://github.com/anjystar10/atlas/actions/runs/51592379439) | **red as intended:** 507 tests, 9 failed: `SettingsFilesTest` (6), `TradingBrokersTest` (2), `AutonomyTest` (1). Three small stand-ins let it compile |
| `3526ae7` | both halves (last code commit) | [51594897322](https://github.com/anjystar10/atlas/actions/runs/51594897322) | green, both jobs |

Fourth round, R13-R14 to R13-R16, sync's place and R27-R7:

| Commit | What | Run | Result |
|---|---|---|---|
| `ab83bf3` | the phone's new tests on `d6b0acf`'s code. The PC's: 5 fail there (locally) | [51628783170](https://github.com/anjystar10/atlas/actions/runs/51628783170) | **red as intended:** 510 tests, 6 failed |
| `4c65d70` | R13-R14 to R13-R16 and sync's place | [51628791498](https://github.com/anjystar10/atlas/actions/runs/51628791498) | green, both jobs |
| `cacb27b` | `SyncLostTest` without the fix. The PC's: 6 of 7 fail without it (locally) | [51630468908](https://github.com/anjystar10/atlas/actions/runs/51630468908) | **red as intended:** 515 tests, 5 failed: all of `SyncLostTest` |
| `5b96859` | everything (last code commit) | [51630478362](https://github.com/anjystar10/atlas/actions/runs/51630478362) | green, both jobs |

Fifth round, R13-R17 to R13-R19, the stop, and SY-R1 to SY-R3:

| Commit | What | Run | Result |
|---|---|---|---|
| `6d0130c` | the phone's stop tests on the old code | [51634101412](https://github.com/anjystar10/atlas/actions/runs/51634101412) | **red as intended:** 2 failed |
| `1e637e4` | the apostrophe put back | [51635712775](https://github.com/anjystar10/atlas/actions/runs/51635712775) | **red as intended:** "Home was never drawn" |
| `348d6f5` | the phone's SY tests on the code before them | in the branch's runs | red as intended |
| the `DONE` commit | everything | in the branch's runs | |

## 8. For the changelog

- "Your trading accounts, limits and stop switch can no longer be lost to a file that couldn't be read for a moment. Atlas
  leaves the file alone, places no order until it can read it, tells you, and carries on by itself once it can."
- "If that file is ever damaged, Atlas keeps the damaged copy and starts again with trading stopped, until you check your
  limits and turn it back on."
- "If your bots' permissions file is ever damaged, Atlas asks before everything until you choose again on that device."
- "The same goes for your connections, your email account, and what your bots may do without asking. If Atlas can't read what
  your bots may do, it asks before everything."
- "Stop All Trading works even while the settings can't be read, and still holds after a restart."
- "Every order is counted before it's sent, so your trades-a-day limit holds even if Atlas closes at the wrong moment."
- "If a stop couldn't cancel your open orders, Atlas tells you wherever you pressed it, and cancels them as soon as it can."
- "A bot whose settings are missing does nothing and waits, the built-in ones too. Before, it could use every tool."
- "If a broker's answer to an order isn't clear, Atlas says it isn't sure and tells you not to send it again. Before, some of these read as a
  plain error."
- "Allow the Same Here now lists exactly what you'd be allowing."
- "Research, Planner, Developer and Finance Bot, and any bot you made with New Specialist, place no orders, practice ones included, until you turn Trading on for them in Bots."
- "If one device loses its data, everything it had synced comes back from the cloud. Before, the next sync could delete it on your other device too."
- "If Atlas is closed, or your computer switches off, in the middle of a sync, nothing it was bringing in can be deleted by mistake any more."
- "On the PC, if another program is holding one of Atlas's files when it starts, Atlas waits, and goes on by
  itself once the file is free. If it never is, you can set the file aside and start."

## 15. `atlas-state.json` (branch `fix-state-file`)

Reminders, memories, the Log and settings, the first line of §4's list. Built on this branch, now at
`11c144fe` (R13-R1 to R13-R19 and SY-R1 to SY-R3 answered; its re-review is still to come).

- **While the file can't be read** nothing is written: a change, a restore, a backup and sync are refused in plain words (an
  empty list would read as "all deleted" on the PC). Home, Me and the AI say so. It comes back by itself. The settings last
  known hold meanwhile (`state-notes.json`), so the orb doesn't appear for someone who turned it off.
- **A damaged file** is copied to `unopened/` first; no copy, no write. A file with one of its four parts missing counts as
  damaged too. Sync starts afresh, and the phone is a new device to it. He is told until he puts the message away or the records are back (a
  restore, or a sync), for a week at most.
- **A change that couldn't be saved** doesn't stay in memory, and tapping a switch then shows why instead of crashing.

### The review's findings (R27-R1 to R27-R6)

| Finding | Answer |
|---|---|
| R1: the phone woken every minute, for good | The looks wait 1, 2, 5, 15, then 60 minutes, and start again at 1 once it reads, when he opens Atlas, or when a reminder's own alarm goes off. They are no alarm clock, so Android doesn't show one. The count travels in the alarm itself: it holds when Android closes Atlas in between. |
| R2: "not known" for a week, also when all is back | `Store.notice` is only for a file that can't be used now. `Store.damage` is the message about damage, and it ends as above. A search that finds nothing says so. |
| R3: one failed save ended the chain of alarms | `Reminders.round`: what is due rings whether or not it could be saved, and only once (what rang is remembered, also in the alarm). The next one's alarm is set in any case. A sound or notification that fails stops nothing else. A daily reminder rings every day, even if nothing can be saved for days. |
| R4: a missing part wasn't seen as damage | All four parts are required, with the right types. A backup may still be older or the web build's. |
| R5: a new device after damage | **Taken back (R27-R7).** The phone gets a new id after damage, on purpose. While the file only can't be read, the known id still holds. |
| R6: smaller things | An answer that wasn't saved is said, and the pop-up or notification stays; no celebration. The last settings hold. A damaged file that can't be copied has its own words. Restore offers to move a file that can't be used aside, after he confirms. The tests now cover the looks, and check first for the overwriting. |
| **R7 (high): after damage, or a restore, sync deleted his records on the PC** | Sync takes a record that carries this phone's own id for one the phone has, so with the kept id everything lost here read as deleted. Now damage gives a new id, and so does every restore on a linked phone, which also resets sync's place. `SyncAfterDamageTest` runs the real `Sync.runOnce` against a pretend cloud (`PretendCloud`). |
| **R8: a reminder that couldn't be saved rang again each time Atlas started** | What rang is also noted in `reminders-rung.txt`: 4 KB, made while there's space, then written in place. Without that note, only an alarm rings in full again; opening Atlas shows the reminder quietly. |

Limit: while the file can't be read, Atlas can't know what is due, so after the first tries a reminder can come up to an hour
late. An alarm set before the trouble still goes off, and starts the looks at one minute again.

Tests: `StateFileTest` and `RemindersTest`, the real `Store` and `Reminders.round` on real files. Branches `fix-state-file-red`
and `fix-state-file-red2` (never merge) are the old logic with these tests. Not tested on a phone: the alarms as Android runs
them, the pop-up, the notification and the messages on screen, a storage that is really full, and a sync between two devices
after damage.

| Commit | What | Run | Result |
|---|---|---|---|
| `184d0584` (branch `fix-state-file-red2`) | the new tests on `9d584f9f`'s own logic | [51595963307](https://github.com/anjystar10/atlas/actions/runs/51595963307) | **red as intended:** 516 tests, 11 failed (5 of `RemindersTest`, 6 of `StateFileTest`) |
| `d5523da3` (branch `fix-state-file-red3`) | R7's and R8's tests on `7b3d90fa`'s own code | [51631243568](https://github.com/anjystar10/atlas/actions/runs/51631243568) | **red as intended:** 535 tests, 11 failed: 5 of `SyncAfterDamageTest`, 3 of `RemindersTest`, 2 of `StateFileTest`; and one of R13's trading tests (`aStopPressedWhile…`), seen only this once and not explained for certain |
| `b2332fe9` | the fix of R7 and R8, on `Sync.kt` as it was, so the branch is safe without sync's half | [51631232888](https://github.com/anjystar10/atlas/actions/runs/51631232888) | green, both jobs |
| `5c81abe4` (branch `fix-state-file-red4`) | R9's and R10's tests on `2f333d59`'s own code | [51637076887](https://github.com/anjystar10/atlas/actions/runs/51637076887) | **red as intended:** 547 tests, 4 failed, all `SyncAfterDamageTest` |
| `b6f52c3d` | the question before a restore, and the unlinked phone's id | [51637067082](https://github.com/anjystar10/atlas/actions/runs/51637067082) | green, both jobs |
| `580d95c9` | the first round's fix | [51595801046](https://github.com/anjystar10/atlas/actions/runs/51595801046) | green, both jobs |

The new test that passes on both is `ifSyncsPlaceCantBeDeleted…`: it guards what the old code already did (a new id).
On the old logic the look test fails at its first check because the old code used the reminder's own alarm for its looks, not
because it never looked.

Costs of the new id, both only after damage or a restore on a linked phone:

- The PC lists a second phone, and a routine made on the phone counts as another device's. (A phone that isn't linked keeps its
  id, so its routines go on: R27-R10.)
- A restore joins the backup with what the cloud has, and the newest edit of each record wins. So something he deleted since the
  backup stays deleted. Every restore now asks first and says so (R27-R9), with how many things the Log here knows of. A phone
  that isn't linked is told what is true there: newer things go, deleted ones come back. Before, the restore deleted everything newer than the backup, on the PC too.
