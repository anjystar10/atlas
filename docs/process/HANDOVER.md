# Handover: moving the work to Claude Code on the laptop

Everything needed to continue is on GitHub. What does **not** move is the running agents' working memory and the main
session's chat, which is why the switch happens at a checkpoint (§2).

## 1. Setting up the laptop (once)

1. Install Claude Code from <https://code.claude.com/docs/en/overview> and sign in with the same Claude account.
2. Run `tools/setup-windows.ps1` in PowerShell. It lists which tools are missing; `-Install` installs them.
3. `gh auth login`, then `git clone https://github.com/anjystar10/atlas`. Use a folder of its own, **not** Antigravity's
   copy: two agents in one folder overwrite each other.
4. Keep about 60 GB free if several builders run at once; each Rust build folder can reach 7–13 GB.
5. Android needs nothing on the laptop: CI builds and tests the APK. The signing key stays in GitHub's secrets and is
   never copied to the laptop.

## 2. Switching over (do it once, at a checkpoint)

1. Tell the cloud session: "stop for the move". It has every agent push its work and update its notes, stops them,
   cancels its scheduled checks, and updates §5 here.
2. Check that no board row is being worked on by a cloud agent any more. **Never run both swarms at once.**
3. In the clone: `git pull`, then `claude`, then paste the prompt in §3.

## 3. The first prompt

> You are the main session for Atlas, taking over from the cloud session. Read CLAUDE.md and docs/process/HANDOVER.md
> fully, then BOARD.md on branch swarm-board and REVIEW.md on branch rewrite-review. Compare them with the branches and
> CI on GitHub, because the notes may be behind. Then tell me in plain words what is done, what is open and what you
> will start first. Wait for my go before starting any agents.

## 4. How the main session works

- **Swarm:** one `atlas-builder` agent per board item, each in its own clone or worktree, and `atlas-reviewer` agents
  that never review their own work. The number that fits depends on the laptop's memory: start with three builders and
  one reviewer, then watch RAM and disk before adding more.
- **Google Antigravity** is a full member. It can't receive messages: it reads `BOARD.md` and `REVIEW.md`, and King
  Anjy pastes prompts to it. It never takes restricted items.
- **Usage limits** stop agents mid-work. Resume them after the reset; builders push checkpoints so little is lost.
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

## 5. State at the last update (2026-12-22, 03:55 Lagos)

The board and `REVIEW.md` are more current than this section.

- **Released:** 0.12.1. **0.12.2** was pushed to `main` at 03:47; its final builds were running.
- **In progress:** R2 store and sync (top priority: brain, bots and trading depend on it), R4 trading, R5 desktop shell,
  R7 and R8 desktop screens, R9 bots (two high findings), R10 desktop integrations.
- **Waiting for re-review:** R3 brain (`5367efa`) and R6 voice engines (`3dba373`), both by Antigravity.
- **Ready or waiting:** R11a parity checklist (Antigravity), R13 settings files (after 0.12.2), R11 switch-over.
- **Known flaky test:** `any_glob_is_just_a_match_or_not` in `atlas-rules` has a 5 s limit and took 6.3 s on CI.
- **Never tested on real hardware:** the new secure storage on his phone and on Windows, and the new desktop app.
- **Branch that must not be merged:** `fix-keystore-stores-red` (deliberately failing tests).

**Decisions waiting for King Anjy** (the default holds until he answers):

| Decision | Default |
|---|---|
| Prop firm: if an entry fills but its stop is refused, does the trade count toward the daily limit? | No, as today |
| Everything in `docs/ROADMAP.md` §7 | As listed there |
