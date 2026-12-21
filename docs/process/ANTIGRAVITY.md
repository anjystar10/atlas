# Brief for an outside agent (Google Antigravity) joining the rewrite swarm

King Anjy has made Google Antigravity a **full member** of the Rust rewrite swarm, a builder alongside the Claude
agents. Its quota is separate from his Claude limits, so it adds real capacity.

**Your work queue is the swarm board:** `BOARD.md` on branch `swarm-board`. Take the first item owned by
`antigravity` with status `ready`, in order: R3 (the brain), then R6 (voice engines), then R7 (desktop screens A).
When those are done, claim `open` items that aren't restricted, following the board's rules. Never claim sync, data
import, trading, keys or reviewing; those stay with Claude.

## Read first, in full

1. `docs/process/REWRITE-SWARM.md`: the general part, then the section for your current item (§p3 for R3; for R6 and
   R7, use the board row with ARCHITECTURE §5 and §4 respectively). This file only adds what's different for an
   outside agent.
2. `BOARD.md` on branch `swarm-board`: the rules at the top. Update your item's status there as you go.
3. `docs/process/REWRITE.md`: environment, hard rules, commit trailer. Use your own tool's attribution instead of
   Claude's.
4. `docs/rewrite/ARCHITECTURE.md` §1, §2, §6 (your phase), §7.
5. `docs/ROADMAP.md` §2: the rules that hold in every milestone.

## What's different for you

- **Branches:** each board item names its own branch. `rewrite-p3` already exists with p2's `atlas-core` foundation
  merged. Create the others from `origin/main`, merge `origin/rewrite-p2`'s `atlas-core` when you need it, and push
  only to your item's branch (and `swarm-board` for status). **Never** push to `main`, `v08` or anyone else's branch, and never start `build.yml` or `desktop.yml`.
- **The foundation keeps moving.** p2 is fixing review findings P2-R1..R5 in `atlas-core` on `rewrite-p2`. When p2
  pushes a fix you need, merge it from `origin/rewrite-p2` (only `rust/crates/atlas-core`). Never edit `atlas-core`
  yourself. If you need something there, write it under "Requests to p2" in `docs/rewrite/phase-3.md`, and keep a
  local stand-in in your own crate meanwhile.
- **You can't message the main Claude session.** Your status lives in two places: your item's row on the board, and
  a notes file on your branch (`docs/rewrite/phase-3.md` for R3, `phase-5.md` for R6, `ui-a.md` for R7). Keep it
  current with every checkpoint: what's done, proof, measurements, decisions, "Not done / Next", and questions. The
  main session reads both.
- **Review.** A Claude reviewer reviews your commits and writes findings under your item's section of `REVIEW.md` (p3, p5, ui-a…), on branch
  `rewrite-review`. Before every checkpoint, run `git fetch origin rewrite-review` and read it. Fix or rebut every
  high or medium finding, and reference its id in your commit message (e.g. "fixes P3-R2").
- **Building on Windows.** `cargo test -p <your crate>` runs on the laptop. The Android library is built by CI (the
  Compile check and `rust.yml` run on every push to your branch). Watch them with `gh run list --branch <your branch>`.
- **Secrets.** The keys come only through `Secrets.kt` on the phone. Never print, log or commit a real key; tests use
  fake values. Never touch the live Supabase database.
- **Checkpoints.** Commit and push at least every 30–45 minutes.
- **Done.** Finish each item with a commit whose message starts with `DONE`, when every finding is answered and CI is
  green on that commit. Set its board status to `review`, then go straight on to your next item.

## The bar for R3 (unchanged from section p3)

- **Behaviour-preserving.** Today's `Providers.kt`, `KeyRouter.kt` and `Brain.kt` (and the PC's `renderer/brain.js`)
  are the oracle.
- **Proof:**
  - recorded provider responses, including the deep rig stand-in AI's 429 / 500 / 503 / HTML / malformed / empty /
    max-tokens cases;
  - fault injection showing a dead key never surfaces an error while another works;
  - a fuzzed SSE parser;
  - a per-provider switch back to Kotlin for one release, with counted fallbacks.
