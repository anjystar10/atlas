# Brief for an outside agent (Google Antigravity) joining the rewrite swarm

King Anjy is adding Google Antigravity as a second builder on the Rust rewrite. Its quota is separate from his
Claude limits, so it adds real capacity. It takes **phase 3, the brain**. No Claude agent touches phase 3 while
Antigravity owns it.

## Read first, in full

1. `docs/process/REWRITE-SWARM.md`: the general part, then **section p3**. That is your brief; this file only adds
   what's different for an outside agent.
2. `docs/process/REWRITE.md`: environment, hard rules, commit trailer. Use your own tool's attribution instead of
   Claude's.
3. `docs/rewrite/ARCHITECTURE.md` §1, §2, §6 (phase 3), §7.
4. `docs/ROADMAP.md` §2: the rules that hold in every milestone.

## What's different for you

- **Branch:** `rewrite-p3`, which already exists with p2's `atlas-core` foundation merged. Pull it, work on it, and
  push to it. **Never** push to `main`, `v08` or anyone else's branch, and never start `build.yml` or `desktop.yml`.
- **The foundation keeps moving.** p2 is fixing review findings P2-R1..R5 in `atlas-core` on `rewrite-p2`. When p2
  pushes a fix you need, merge it from `origin/rewrite-p2` (only `rust/crates/atlas-core`). Never edit `atlas-core`
  yourself. If you need something there, write it under "Requests to p2" in `docs/rewrite/phase-3.md`, and keep a
  local stand-in in your own crate meanwhile.
- **You can't message the main Claude session.** Your status lives in `docs/rewrite/phase-3.md`, which you keep
  current and push with every checkpoint: what's done, proof, measurements, decisions, "Not done / Next", and
  questions. The main session reads it from your branch.
- **Review.** A Claude reviewer reviews your commits and writes findings under section p3 of `REVIEW.md`, on branch
  `rewrite-review`. Before every checkpoint, run `git fetch origin rewrite-review` and read it. Fix or rebut every
  high or medium finding, and reference its id in your commit message ("fixes P3-R2").
- **Building on Windows.** `cargo test -p atlas-brain` runs on the laptop. The Android library is built by CI (the
  Compile check and `rust.yml` run on every push to your branch). Watch them with `gh run list --branch rewrite-p3`.
- **Secrets.** The keys come only through `Secrets.kt` on the phone. Never print, log or commit a real key; tests use
  fake values. Never touch the live Supabase database.
- **Checkpoints.** Commit and push at least every 30–45 minutes.
- **Done.** Finish with a commit whose message starts with `DONE`, when every finding is answered and CI is green on
  that commit.

## The bar (unchanged from section p3)

- **Behaviour-preserving.** Today's `Providers.kt`, `KeyRouter.kt` and `Brain.kt` (and the PC's `renderer/brain.js`)
  are the oracle.
- **Proof:**
  - recorded provider responses, including the deep rig stand-in AI's 429 / 500 / 503 / HTML / malformed / empty /
    max-tokens cases;
  - fault injection showing a dead key never surfaces an error while another works;
  - a fuzzed SSE parser;
  - a per-provider switch back to Kotlin for one release, with counted fallbacks.
