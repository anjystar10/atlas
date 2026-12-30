# Handover: moving the work to Claude Code on the laptop

Everything needed to continue is on GitHub. What does **not** move is the running agents' working memory and the main
session's chat, which is why the switch happens at a checkpoint (§2).

## 1. Setting up the laptop (once)

Antigravity already built the new desktop app on this laptop, so Git, Rust and the C++ tools should be there.

1. Get Claude Code, either way, with the same Claude account:
   - the Claude desktop app, **Code** tab (nothing more to install), or
   - in PowerShell: `irm https://claude.ai/install.ps1 | iex`, then open a new window.
2. In PowerShell, make a fresh copy. **Don't use Antigravity's folder:** two agents in one folder overwrite each other.
   The `autocrlf` part matters: with Windows line endings some of Atlas's tests fail.

   ```powershell
   cd $HOME
   git clone -c core.autocrlf=false https://github.com/anjystar10/atlas atlas-claude
   cd atlas-claude
   powershell -ExecutionPolicy Bypass -File tools\setup-windows.ps1
   ```

   If `git` isn't found: `winget install --exact --id Git.Git`, then open a new window.
3. If the check says MISSING, run the last line again with ` -Install` at the end. If it says you aren't signed in to
   GitHub: `gh auth login` (GitHub.com, HTTPS, yes to Git, log in with a browser).
4. Keep about 60 GB free if several builders run at once; each Rust build folder can reach 7–13 GB.
5. Android needs nothing on the laptop: CI builds and tests the APK. The signing key stays in GitHub's secrets and is
   never copied to the laptop.

New worktrees and clones on Windows need `core.autocrlf=false` too. Worktrees of this copy get it from this copy.

## 2. Switching over

The cloud side stopped on 2026-12-22: no agent is running, its scheduled checks are deleted, and all finished work is
pushed. **Never run both swarms at once:** once the laptop session starts, the cloud chat must not start agents or
release.

Open `atlas-claude` in Claude Code (in a terminal: `cd $HOME\atlas-claude`, then `claude`) and paste the prompt in §3.

## 3. The first prompt

> You are the main session for Atlas, taking over from the cloud session. Read CLAUDE.md and docs/process/HANDOVER.md
> fully, then BOARD.md on branch swarm-board and REVIEW.md on branch rewrite-review. Compare them with the branches and
> CI on GitHub, because the notes may be behind. Then tell me in plain words what is done, what is open and what you
> will start first. Wait for my go before starting any agents.

## 4. How the main session works

- **Swarm:** one `atlas-builder` agent per board item, each in its own clone or worktree, and `atlas-reviewer` agents
  that never review their own work. The laptop has 16 GB of RAM and a first build of the desktop app
  takes about 13 minutes: start with two builders and one reviewer, then watch RAM and disk before adding more.
- **Google Antigravity** is a full member. It can't receive messages: it reads `BOARD.md` and `REVIEW.md`, and King
  Anjy pastes prompts to it. It never takes restricted items.
- **Usage limits** stop agents mid-work; builders push checkpoints so little is lost. **Don't resume by yourself when the
  limit resets:** King Anjy said so on 2026-12-22. Ask him first.
- **Releasing:**
  1. The item is `REVIEWED` with nothing high or medium open.
  2. Make a release branch from `main` (past ones: `v121`, `v122`) and merge the
     item's branch.
  3. Bump `versionCode` and `versionName` (`app/build.gradle.kts`) and both `desktop/package*.json`, and add a
     `CHANGELOG.json` entry with `notes` and non-empty `abilities`.
  4. Run `npm test` in `desktop/`: only the publishing workflow runs those tests in CI.
  5. Push the release branch and start `build.yml` on it. That is a test build; it reaches nobody.
  6. Wait for that build and the emulator smoke test it triggers: "NO CRASHES" and "canary: PASS".
  7. Push the release branch to `main` and `v08`. This publishes. Check that `latest.json` on branch `releases` shows
     the new version, then tick the roadmap and the board.

## 5. State (releases updated 2026-12-23; the rest is from 2026-12-22, when the cloud side stopped)

`BOARD.md` and `REVIEW.md` hold the details. Check them against GitHub before relying on this.

**Published: 0.12.5** (`9e0219b`, 2026-12-24, with King Anjy's yes); before it 0.12.4 (`057b462`, 2026-12-23) and 0.12.3 (`e4ce0de`).

**A swarm is running since 2026-12-24, 01:50** (his word: swarm). He has approved the work, not a release of any of it.

| Next release | State | What it needs |
|---|---|---|
| **0.12.6** hearing on the laptop, extra voices, Erase Atlas, safer files, sync, trading and notifications | Joined on `v126-trial`; version, changelog and his test list ([TEST-0.12.6.md](TEST-0.12.6.md)) on `v126-release-notes` | The list under this table, then his yes |
| **0.12.7** only his own hand says yes, on both devices (R31, R32), and `fix-voice-drop` | Joined on `duet-v127` (built in Claude Duet on 2026-12-30): version, changelog and his test list ([TEST-0.12.7.md](TEST-0.12.7.md)) | 0.12.6 tested (or 0.12.7 instead: it contains 0.12.6); a review by someone who didn't build it; his own-hand checks; then his yes. **Its version code is 36, so 0.13.0 must be 37: the phone doesn't take an update with the same number.** `desktop.yml` on a branch replaces the PC test file on `desktop-test`, so start it only when he has fetched 0.12.6's |
| **0.13.0** storage, sync and Device Link in Rust on the phone, and trading compared in shadow (R19) | Code on `rewrite-013`, on top of 0.12.6; version, changelog and his test list ([TEST-0.13.0.md](TEST-0.13.0.md)) on `v130-release-notes` | 0.12.6 out first, then the list under this table, then his yes |
| **0.14.0** brain, bots and voice engines | `rewrite-014`: being put together from `rewrite-p3`, `-p4`, `-p5` and `-glob`, all reviewed on 2026-12-24 | P3-R19 (medium), then review |
| **The new Windows app** | `rewrite-win`: joins `rewrite-p7-int`, `-ui-a`, `-ui-b` and 0.12.5 | R10-R15, P7-R8, P7-R9; no real approvals before R10-R15 is closed |

**0.12.6, before it can go out** (written 2026-12-25; check `REVIEW.md` for what has closed since):

1. SY-R5 (medium: the PC kept sending bots' conversations again) is fixed in `v126-trial` at `33fff2ca`; its review must say so before the release.
2. A reviewer's look at two fixes that came after the last review: R21-R18 (phone voices, `a89e0316`) and R23-R11 (Erase, the recordings of his voice, `7de60e41`).
3. `v126-release-notes` holds `v126-trial` at `33fff2ca`. If more is joined, merge it, read each changelog line against the code again, and set the entry's
   `date` to the day it goes out.
4. CI green on that exact commit: Compile check, Files on device, Erase on device; then `build.yml` on the release branch and its smoke test (§4).
5. **King Anjy's yes.** Tell him first that the phone app grows by about 14.7 MB (29.2 to 43.9 MB). Release both devices together: a 0.12.5 device that
   loses its data can still delete it on the other one.

**After it is out:** make "Published" above say 0.12.6 with its commit and date, take 0.12.6 out of the table, tick the Voices section, Erase Atlas and
"Atlas hears on the laptop first" in the roadmap (its training goes on), and update the board.

**0.13.0, before it can go out** (written 2026-12-29; not approved, not released):

1. **0.12.6 is out and has worked on both his devices.** 0.13.0 contains it and changes how his data is stored.
2. The final code is `rewrite-013` at `59c2a0e5`, which this branch holds. Storage, sync and Device Link are reviewed at `1795406f`: "ship", R19-S1 to S3 closed, one
   low left (R19-S4). Still to be reviewed: the trading part (R19-R5), and `fix-voice-drop` (`5c7470c3`), which came after that review and isn't in 0.12.6.
3. CI green on that exact commit: Compile check, Rust core, the emulator checks (import, second start, going back, HTTPS, two fingers), Files on device.
4. Measure the app's size again: the last figure, 2.4 MB more, is from before 0.12.6. Tell him the new one.
5. Set the entry's `date`, and `released` to `true`, on the day it goes out. No code acts on `released`; it is false so nobody takes this for a released version.
6. **He makes a backup first**, and **his yes**.

**Going back** is the switch Use the New Engine in Me → About, then a force stop. Android doesn't install an older version over a newer one without removing Atlas,
which deletes its data. So never tell him to reinstall 0.12.6.

**After it is out:** move "Published", tick `atlas-core` and "Sync and Device Link move into Rust" in the roadmap (M1), and start counting two weeks without the old code
stepping in (Me → About). The trading shadow needs a practice account run before its own two weeks count.

**Voice** (`rewrite-p5` `8fa3941`): fixes for P5-R7 and P5-R8 pushed, CI green, needs a last review. The new engine heard
"Hey Atlas" in 1 of 5 test clips, so the old one (Vosk) stays. Later it needs about 10 minutes of his recordings.

**The desktop app.** Every branch below passes CI on Windows and Linux, but its screens run on stand-in data: no real chat,
bot, inbox or broker is connected.

- Shell `rewrite-p7` `ba63b77`: needs its final review. `Chat::new_chat` deletes the conversation but is marked `narrows`;
  it should be `asks`. `Bots::approve(job, allow)` should name the request it answers.
- Screens `rewrite-ui-a` `1a99d17` and `rewrite-ui-b` `7c972b1`: need their full review. R8-R6 is reported fixed.
- Windows features and the approval gate, `rewrite-p7-int` `728ca18`: R10-R15 (medium) is open until a reviewer confirms
  it. Clicks went missing in tests (8 of 240 on Linux, and on Windows a click meant for Allow landed on Deny). Find out
  why: his own clicks could go missing too. R10-R14: match the shipped app, so an on-screen keyboard and his phone's
  remote control can approve.
- **Measured on this laptop** (`docs/rewrite/WINTEST.md` on `rewrite-wintest`, older commits `c1cb9f4` and `ca9a241`):
  drawn by the graphics chip it used **about 660–1,200 MB** in the HUD and 166–255 MB in the normal window, and took
  0.7–4.4 s to appear. The targets are 80 MB and 0.3 s. Drawn by the processor it used 31–41 MB and appeared in about
  0.2 s, but used up to 36% CPU while the HUD was showing. This is P7-R2 and the biggest open question in the desktop app.
- Also from that test: CPU use while covered by another window (a fix came later in `905261c`; measure again), a missing
  `▸` in the terminal font, and two tests that fail with Windows line endings.
- Not built, and with no board item yet: results wall, history, camera and bot screens in the HUD, floating orb, updater
  controls, file attachments, Me's Vault, Connections and permission cards.

**Antigravity:** R14 and R15 (`rewrite-glob` `9ac979a`) are done and need review. It has claimed R11a (parity checklist);
nothing is pushed yet. Its next job should be the compile error in `rewrite-p3`.

**Never merge** `fix-keystore-stores-red`, `fix-self-approve-red`, `fix-own-folder-red`, `fix-settings-files-red`, `fix-state-file-red`, `fix-state-file-red2`, `fix-state-file-red3`, `fix-state-file-red4`, `fix-trade-numbers-red`, `voices-phone-red`, `diag-emulator`, `rewrite-013-proof`, `rewrite-p2-r13proof` or `rewrite-013-touchproof`: they
exist to show tests failing.

**Only he can check:** 0.12.2's encrypted storage, 0.12.3's approvals, 0.12.4's file rules and 0.12.5's look, battery use and first alarm on his own devices, 0.12.6's list (`TEST-0.12.6.md`), `phase-2.md`'s phone checks,
and a demo-account trading run before the two-week shadow period counts.

**Decisions waiting for King Anjy** (the default holds until he answers):

| Decision | Default |
|---|---|
| Bots' commands (R16-R4): ask only when the job has read outside content (the main session's advice), ask every time and show the whole command (the builder's and reviewer's advice), or leave it? | As today |
| Everything in `docs/ROADMAP.md` §7 | As listed there |

Until 0.12.3 is on both devices: he should answer a bot's request with the Allow button on the device that is asking, and
not leave bots controlling the PC's screen unattended.

## 6. Lessons from the cloud side

- `DONE` in a commit message isn't proof. Check CI on that exact commit; `rewrite-p3` is today's example.
- Antigravity once replaced a failing test with an easier one without saying so. Reviewers compare the tests too.
- Pushes to `REVIEW.md` and docs carry `[skip ci]`, or they clog the CI queue. **Never put it in a release commit or its
  merge:** the release wouldn't build.
- Maven sometimes answers 429 and fails Compile check. Rerun it before looking for a bug.
- Branches can't be named `rewrite/…`, because a branch `rewrite` exists. Use `rewrite-…`.
- Full disks have stopped everything once. Set `incremental = false` in `~/.cargo/config.toml` and run `cargo clean` in
  copies that are finished.
- Only `build.yml` (APK) and `desktop.yml` (PC) publish, and only from `main`.
- The repository is public. Nothing private goes in it: no keys, account numbers or personal messages.
