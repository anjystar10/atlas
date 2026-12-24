# How Atlas is built — the whole process, in the open

This folder is for King Anjy: everything about *how* Atlas gets made, not just what it does. Nothing about the
process is hidden; if something here is unclear, ask and it gets explained (and this file gets better).

## 1. Where everything lives

The whole project is this one GitHub repository, **github.com/anjystar10/atlas** (public, and yours).

| Folder | What it is | Language |
|---|---|---|
| `app/` | The Android app. `app/src/main/java/com/anjy/atlas/` holds every screen and service (`MainActivity.kt` is the main screen, `Conversation.kt` the chat, `Bots.kt` the bots engine, `AvatarService.kt` the orb, `RustCore.kt` the bridge into Rust). | Kotlin |
| `desktop/` | The current Windows app (Electron). `main.js` is the background process, `renderer/` is everything you see (`app.js`, `hud.js`, `brain.js`…). | JavaScript |
| `rust/` | **The rewrite.** One core both devices will share. `crates/atlas-rules` holds every shared rule today; `atlas-ffi` is how Kotlin calls it. | Rust |
| `tools/` | Shared test cases (`*-fixtures.json`): the "answer key" both apps — and now Rust — must match exactly. Plus helpers (icons in `tools/brand`, smoke test script). | JSON, scripts |
| `docs/` | Design documents. Start with `docs/rewrite/ARCHITECTURE.md` (why the rewrite is shaped the way it is), `PROGRESS.md` (where it stands), `BASELINE.md` (today's speed/memory numbers to beat), `docs/BOTS_V2.md` (the bots design). | Markdown |
| `.github/workflows/` | The robots that build and test everything on GitHub's machines (see §3). | YAML |
| `CHANGELOG.json` | Every version: notes for you, and notes for Atlas itself about its new abilities. | JSON |

## 2. Branches — what each one means

- **`main`** — what you have installed. Every push to `main` builds a real APK and Windows installer and publishes the
  update your devices pick up.
- **`rewrite`** — the Rust rewrite in progress.
- **`v120`, `v115`, …** — a release being assembled: fixes merged together, checked, then fast-forwarded into `main`.
- **`fix-*`, `fix2-*`, `fix3-*`** — one reviewer's fixes for one area (the bug scans).
- **`apk-builds`, `releases`, `smoke-results`** — not code: built APKs, the `latest.json` your devices read for
  updates, and the emulator test results (screenshots, logs).

## 3. How a change gets from idea to your phone

1. **Brief.** I (the main session) write a brief: what's wrong or wanted, which files, the rules that must never be
   broken. The briefs used for the rewrite and the last bug scan are in this folder (`REWRITE.md`, `RULES3.md`).
2. **Work.** One or more agents (other Claude instances I start) each take an area, on their own branch, in their own
   copy of the repo. A separate **debugger** agent reviews every commit as it lands and attacks it with hostile inputs.
3. **Prove it.** Every bug fix needs a test that fails before and passes after. Shared rules must pass the fixtures in
   `tools/`, and Rust is compared case-by-case against the PC's JavaScript (hundreds of thousands of generated cases).
4. **Automatic checks** (GitHub → Actions tab, all free because the repo is public):
   - *Compile check* — builds the Android code and runs ~360 unit tests.
   - *Rust core* — formatting, a strict linter (clippy), tests on Linux and Windows, Android cross-compile, and the
     Rust-vs-JavaScript comparison.
   - *Build Atlas APK* / *Build Atlas for Windows* — the real app files.
   - *Emulator smoke test* — installs the APK on an Android emulator, taps through screens, takes screenshots, and
     fails on any crash or freeze.
5. **Ship.** I merge into a release branch, bump the version and changelog, watch every check go green, then push to
   `main`. Your phone and PC see the new `latest.json` and offer the update; you tap Install (never silent), and the
   app checks the download is signed with your key first.

## 4. How to watch it yourself

- **Commits:** github.com/anjystar10/atlas/commits/main (or any branch). Every commit message explains *why*.
- **Checks:** github.com/anjystar10/atlas/actions — green = passed, red = failed; click one to read its log.
- **Releases:** github.com/anjystar10/atlas/releases — every APK/installer ever built.
- **Emulator screenshots:** the `smoke-results` branch → `results/`.
- **The rewrite's numbers:** `docs/rewrite/PROGRESS.md`.

## 5. Words you'll see (quick glossary)

- **Commit** — one saved change with a message. **Branch** — a line of commits you can work on without touching others.
  **Merge** — combining two branches. **Fast-forward** — moving `main` to a branch that already contains it.
- **CI (continuous integration)** — the automatic checks in §3.4.
- **Fixture** — a recorded input with its correct answer; tests replay them.
- **Differential test** — run the same random inputs through two implementations and demand identical answers.
- **Property test / fuzzing** — throw thousands of random or hostile inputs at code to find crashes or broken rules.
- **FFI / UniFFI** — how Kotlin calls into the Rust library (`libatlas_ffi.so` inside the APK).
- **Strangler pattern** — replacing an old system piece by piece while it keeps running, instead of all at once.
- **Fail closed** — when unsure (bad data, error), refuse rather than allow. Every money path does this.

## 6. Where Atlas is going

- **[`docs/ROADMAP.md`](../ROADMAP.md)** is the plan from today to the final Atlas. It has milestones, a measurable
  "done when" for each one, what each needs from you, and the decisions that are yours. The work follows it in order,
  and the file is ticked off as releases ship.

## 7. Learning Atlas

- **`docs/learn/CONCEPTS.md`** — every concept Atlas uses (Git, Rust, FFI, encryption, sync, testing, GPU shaders…)
  mapped to the exact files where you can see it working. Come back to it whenever you learn something new.
- **`docs/decisions/README.md`** — every real choice made, why, what else was considered, and what it cost.

## 8. What's in this folder

- `README.md` — this guide.
- `REWRITE.md` — the brief every rewrite agent reads first (goals, your optimization target, the hard rules).
- `RULES3.md` — the brief for the deepest bug scan (method: read every line, prove before fixing).
- `M1-SECRETS.md` — the brief for encrypting your AI keys and sync code (roadmap M1, first patch).
- `REWRITE-SWARM.md` — the brief for the swarm finishing the Rust rewrite (phases 2–7, in parallel).
- `HANDOVER.md` — how to move the work to Claude Code on the laptop, and how the main session runs and releases.
- `ANTIGRAVITY.md` — what an outside agent (Google Antigravity) needs to join the swarm; it owns phase 3, the brain.
- `grok-bot-research.md` — the research on Grok Bot that shaped Atlas's bots.
