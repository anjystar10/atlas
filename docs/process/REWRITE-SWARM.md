# Brief: finishing the Rust rewrite with a swarm of agents

The user's request (13 December 2026): "finish the rewrite and swarm it with subagents so everything's faster but
also be careful of usage limits".

This file is shared by every agent in the swarm. Read the **general part** in full, then **your section**. Then read:

- `docs/process/REWRITE.md`: environment facts, hard rules, the exact commit trailer.
- `docs/rewrite/ARCHITECTURE.md`: §1 boundaries, §2 runtime choices, §3 Android integration, §6 migration (your
  phase's row), §7 testing; plus §4 if you build the desktop app, or §5 for C++ engines.
- `docs/ROADMAP.md` §2: the rules that hold in every milestone.

## General part

### What "finish the rewrite" means

Port phases 2–7 of ARCHITECTURE §6 to Rust, behaviour-preserving, each phase shipping on its own. The roadmap's new
capabilities (eval set, awareness, beating Grok Bot, iroh, live voice…) come **after** their phase's port has landed;
don't build them now. Phase 8 (deleting the old code) is gated on two weeks with zero fallbacks, so it isn't part of
this swarm.

### The board, branches and ownership

The live list of who builds what is **`BOARD.md` on branch `swarm-board`**. Google Antigravity is a full member
alongside the Claude agents (`ANTIGRAVITY.md`). Update your item's status there. The table below is the wave-1
starting point.

Every builder works in its own clone (`/home/claude/work/<branch-name-with-dashes>`) on its own branch. Branch names
start with `rewrite-` (not `rewrite/`: a branch named `rewrite` already exists, so GitHub refuses `rewrite/…`), so
`rust.yml`'s `rewrite*` pattern runs on them; `check.yml` runs on every branch.

**Base:** start from `origin/m1-secrets`, which becomes 0.12.1 (your keys encrypted). Once `main` contains it, run
`git merge origin/main` from time to time.

| Branch | Phase | Owns (only this agent edits these) |
|---|---|---|
| `rewrite-p2` | 2: store, sync, Device Link | `rust/crates/atlas-core`, `rust/crates/atlas-sync`, the phone's `Store`/`Sync`/`Link*`/`KeyShare` call sites |
| `rewrite-p3` | 3: brain (Google Antigravity) | `rust/crates/atlas-brain`, the phone's `Providers`/`KeyRouter`/`Brain`/`Conversation` call sites |
| `rewrite-p6` | 6: trade (shadow) | `rust/crates/atlas-trade`, the phone's `Trading`/`TradeRules` call sites |
| `rewrite-p7` | 7: desktop app shell | `rust/crates/atlas-win`, its CI workflow, `desktop/` read-only (it's the reference) |
| `rewrite-review` | reviewer | `REVIEW.md` only |

**Shared files are where swarms break,** so:

- **`atlas-ffi`.** Put your exports in your own module, `rust/crates/atlas-ffi/src/<phase>.rs` (e.g. `p2.rs`), and
  add one `mod`/`pub use` line to `lib.rs`.
- **Kotlin glue.** Put it in your own file (`RustStore.kt`, `RustBrain.kt`, `RustTrade.kt`). Don't grow `RustCore.kt`
  beyond one line, if you need one at all.
- **Workspace `Cargo.toml`.** Only add a dependency to `[workspace.dependencies]` when two crates need it. For a
  conflict in `Cargo.lock`, take theirs and run `cargo update -w`. Never hand-merge it.
- **`atlas-core`'s foundation belongs to p2.** That is errors, secret-safe logging, the one tokio runtime, the one HTTP
  client, and event types (ARCHITECTURE §2.1–2.6).
  - p2 pushes the foundation **first**, then sends `main` a message: `FOUNDATION READY <sha>`.
  - p3 and p6 start after it lands, merge that commit, and use it.
  - If you need something in `atlas-core` that isn't there, ask p2 (SendMessage), or add it in your own crate and say
    so in your report. Never edit p2's files.
- **Don't touch these:** `CHANGELOG.json`, version numbers, `docs/rewrite/PROGRESS.md`, `docs/learn/CONCEPTS.md`,
  `docs/decisions/README.md`. The main session folds your notes in at release time. Write everything for the user and
  the docs into **your own file**, `docs/rewrite/phase-<N>.md`, with these sections:
  - What was built
  - Proof
  - Measurements
  - Decisions (dated)
  - New concepts (for CONCEPTS.md)
  - Changelog notes (plain words for the user, plus "abilities" for Atlas)
  - Not done / Next (keep this one current: if you are stopped, a fresh agent must be able to continue from it)

### Rules (from REWRITE.md and ROADMAP §2, restated because they matter most here)

- **Behaviour-preserving.** The old implementation is the oracle. Every switched call keeps its Kotlin (or JS) path
  for one release behind a switch, with an automatic fallback that is counted (Health will show it).
- **Wire and data compatibility.** A 0.12 device and a Rust-core device must sync, link and approve exactly as two
  0.12 devices do. Prove it with cross-implementation vectors (JS ↔ Rust, Kotlin ↔ Rust).
- **Never touch the live Supabase database.** Use local stand-ins, like the deep rig's.
- **Never push to `main` or `v08`, and never dispatch `build.yml` or `desktop.yml`.** You may dispatch `rust.yml`,
  `rewrite-apk.yml` and `deep.yml` (they publish nothing to the user).
- **Never log a secret** (ARCHITECTURE §2.5). Since 0.12.1, keys and the sync code come from `Secrets.kt` (phone) and
  `secrets.js` (PC); read them through those, never from prefs.
- **Boundaries** (ARCHITECTURE §1): no crate cycles; Kotlin and the desktop UI never decide anything (they collect
  facts and render answers); public APIs take and return owned data.
- **No polling loops in product code.** Everything is woken by I/O, a channel or a real deadline (ARCHITECTURE §2.1).
- **Comments say why**, in plain words, as in the existing code. Every new module starts with a doc comment a smart
  learner can follow.

### Usage rules (the user asked for care with usage limits)

- **Commit and push a checkpoint at least every 30–45 minutes of work**, and before any long step. A usage limit can
  stop you at any moment. You'll be resumed after the reset, and only pushed work is safe.
- **Waiting on CI:** don't loop with short sleeps. Use one long command:
  `gh run watch <id> --interval 60 --exit-status` (if it takes more than 10 minutes, a single `sleep 540` then check).
  Do something useful meanwhile when you can.
- **Read files in targeted ranges.** Don't dump whole large files or long logs; use `--log-failed` and `grep`.
- **No exploratory detours** outside your phase.
- **Keep messages to `main` short**: one or two lines, except your final report.

### The reviewer

One reviewer agent (`rewrite-review`) reviews every builder branch in batches.

**Reviewer:**

- Every ~10 minutes, run `git fetch` for all `rewrite-p*` branches and review every new commit since your last pass.
- Write findings into `REVIEW.md`, one section per branch, with ids `P2-R1`, `P3-R1`… Each finding has a severity
  (high / medium / low), the commit and file:line, a reproduction or reasoning, a suggested fix, and a status you keep
  current.

**Builders:**

- Before each checkpoint and before finishing, run `git fetch origin rewrite-review` and read your section of
  `REVIEW.md`.
- Fix every high or medium finding, or rebut it with evidence. Say which finding a commit addresses in its message
  ("fixes P2-R3").

**Finishing:**

- **Builder:** finish with a commit whose message starts with `DONE`, once every finding is answered and CI is green.
  Then send `main` your final report: the sha, CI links, the measurements, and anything not verified.
- **Reviewer:** after a builder's `DONE`, do one full pass over that branch's diff against its base. Add
  `REVIEWED <branch> <sha>: <n> open`, and send `main` a two-line verdict: ship / ship after X / don't ship.

---

## p2: store, sync and Device Link (ARCHITECTURE §2.3, §6 phase 2; ROADMAP M1)

**Model:** strongest. This is data and crypto; a mistake loses data.

1. **First: the `atlas-core` foundation** (§2.1–2.6). Push it, and send `FOUNDATION READY <sha>` to `main`.
2. **The SQLite store** (bundled rusqlite, WAL, FTS5) with the record types the phone uses today.
   - Import the phone's JSON state **without modifying the originals**, and keep a JSON mirror for one release.
   - Prove round trips on every seed state in `tools/seed_state.py`.
3. **Sync and Device Link in Rust on the phone** (`sync_push2` / `sync_pull` / `sync_claim`, the link relay, AES-GCM
   with the link-code crypto). They must be byte-compatible with 0.12: vectors in both directions, and the existing
   `sync-fixtures.json` passes.
4. **A two-device CI job.** The 0.12 PC JS code and the Rust phone core sync against a local stand-in for the
   Supabase RPCs, including disconnected edits on both sides (AT-08).
5. **Phone integration** behind a switch, with Kotlin fallback and counted fallbacks. The app starts, syncs and links
   as before.

The proof is ARCHITECTURE §6's phase-2 row. Measure: bytes written per change before and after, FTS search over
10,000 records on the emulator, and APK size growth (≤ 2 MB).

## p3: brain (ARCHITECTURE §6 phase 3; ROADMAP M2's port items)

**Model:** efficient. The old code and recorded responses are the oracle; the reviewer checks you closely.

Start after p2's `FOUNDATION READY` (the main session will tell you).

1. **Providers** exactly as the phone has them today (read `Providers.kt`, `KeyRouter.kt`, `Brain.kt` and the PC's
   `renderer/brain.js` for the shared semantics).
2. **The key pool (KeyRouter).** Same order, same cooldowns, same failover on 429/5xx/timeouts.
3. **SSE streaming**, with the parser fuzzed.
4. **The tool registry**, with tools as data and read/write marked (the marking only; enforcing the tiers is M2
   capability work, later).
5. **Proof:**
   - recorded provider responses, including the deep rig stand-in AI's 429 / 500 / 503 / HTML / malformed / empty /
     max-tokens cases;
   - fault injection showing a dead key never surfaces an error while another key works;
   - per-provider switch back to Kotlin for one release.
6. **The phone's local model (llama.cpp) stays as it is.** Engines are a later wave.

## p6: trading core in shadow mode (ARCHITECTURE §6 phase 6; ROADMAP M6)

**Model:** strongest. This is money.

Start after p2's `FOUNDATION READY`.

1. **The Bybit V5 and ProjectX clients in Rust**, under `atlas-rules::trade`, exactly as `Trading.kt` behaves today.
   Signing follows ARCHITECTURE: the exchange secret never goes into a JSON string. Decide how it crosses into Rust
   and record the decision.
2. **Shadow mode only.** Rust computes every decision (what would be sent, refused or sized) while today's Kotlin
   executes, and every mismatch is recorded and countable. **Rust never sends an order in this wave.** Make that
   impossible by construction (no order-sending path compiled into the shadow build), not just switched off.
3. **Proof:**
   - `trade-fixtures`;
   - property tests showing every money path fails closed;
   - recorded exchange responses (including errors, partial fills and garbage);
   - a test showing the shadow can't place an order.

## p7: the native desktop app shell (ARCHITECTURE §4; ROADMAP M7)

**Model:** strongest. Look and feel matter as much as code.

Start now; you don't need p2's foundation at first.

1. **`atlas-win`**: Slint 1.19 with the Skia renderer, building for Windows x64 **and Linux** (the user will
   dual-boot). Windows-only integrations go behind `cfg(windows)`, and the Linux side says plainly what's missing.
2. **The shell:**
   - the main window with today's look (glass, orb, glow; the Electron app in `desktop/renderer/` is the visual
     reference, so match it, never flatten it);
   - navigation for today's tabs;
   - the orb (start from the Slint spike in ARCHITECTURE §4.3);
   - a tray icon and the global hotkey;
   - the HUD frame;
   - the terminal pane (Ctrl+`).
3. **Every screen talks to services through traits**, with mock implementations for now. Wave 2 plugs in the real
   crates and builds the screens' contents.
4. **CI:** a new workflow builds and tests both targets, renders the screenshot suite headlessly (Skia software), and
   measures RAM, idle CPU when hidden, and first frame against BASELINE.md's numbers. Targets: < 80 MB, 0 % hidden,
   < 300 ms.
5. **"Made with Slint" in About.**

## Reviewer (`rewrite-review`)

**Model:** strongest.

Follow the reviewer protocol above. Attack especially:

- data loss or partial writes (p2);
- wire incompatibility with 0.12 (p2, p3);
- key leaks (all);
- fallbacks that aren't counted, or that silently change behaviour (all);
- any path where shadow trading could place an order, or a money path that fails open (p6);
- polling or busy loops (all);
- UI that's flatter or uglier than the Electron reference, and idle CPU above 0 % when hidden (p7).

Be concrete: a reproduction or a clear code path for every finding.
