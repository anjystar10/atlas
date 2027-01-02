# Atlas — SCAN 3 (maximum depth). Read fully before anything else.

The user (King Anjy) said, before anything else proceeds:
"clean up atlas perfectly … I won't tell you where the bugs are … test every nook and cranny and every microscopic
condition … apply max effort, not just compute, actual skill … fix everything from zero to everything … perfect the
versions we have before we proceed … find any and everything wrong in both versions and fix it."

Two earlier scans already fixed ~60 bugs. Easy finds are gone. What's left hides in: error paths, empty/huge/odd
inputs, races, lifecycle (process death, rotation, background kill on OPPO ColorOS), Android 13–16 and Windows
differences, time zones (Africa/Lagos is UTC+1, no DST — but test DST zones too), non-ASCII text, offline/slow network,
permissions denied or revoked, two devices disagreeing, copy that tells the user something untrue, and phone/PC
behaving differently for the same shared rule. NO new features, NO redesigns: correctness, accuracy, seamlessness.

## The product
Atlas = personal AI assistant. Android app (Kotlin, minSdk 33, `app/src/main/java/com/anjy/atlas/`, ~32k lines) +
Windows Electron app (`desktop/`, ~17k lines JS). Phone and PC share rules through fixtures in `tools/*.json` (both
test suites run them). Sync = Supabase RPC (sync_push2/sync_pull/sync_claim, AES-256-GCM with the link code); Device
Link relay (link_* tables). Brain = cloud models via a key pool (KeyRouter), local fallback. Current release 0.11.4
(main = cb812d0). Real devices: OPPO Reno15 F (Android 15/16), MSI Windows 11 laptop with NVIDIA GPU.

## Ownership — you ONLY edit files you own
Your prompt lists your files. If you find a bug in a file you don't own, append ONE line to
`/home/claude/debug/handoff.md`:  `[owner-area] path:line — what's wrong — how you know — (from <your-area>)`
Before you finish, re-read handoff.md and handle every line addressed to your area (fix it or say why not).
Shared test files (desktop/package.json test list, tools/*.json fixtures, desktop/test/*) may be edited by anyone —
keep edits additive (append cases/tests; don't reorder or rewrite others' entries).

## Method (this is the "actual skill" part)
1. COVERAGE IS MANDATORY: read every line of every file you own, top to bottom. Not grep-and-sample. Your final report
   lists each owned file with "read fully" and its finding count. A file reported as read but not read is a failure.
2. For each function ask: what if the input is null/empty/blank/huge/non-ASCII/malformed JSON/negative/zero/NaN? what if
   the network fails halfway, times out, returns 429/500/HTML? what if it runs twice, concurrently, or after the screen
   or service is gone? what if the permission is denied or revoked mid-way? what if the other device sends an older or
   newer schema? does the user see the truth (no "done" when it failed, no stuck spinner, no raw error/JSON/stack)?
3. Check every external API call against its CURRENT official docs (WebFetch/WebSearch): endpoint, model ids, request
   and response shapes, error formats. Wrong shapes fail silently into fallbacks — that is how the voice stayed broken
   for weeks.
4. Check every Android API against the target/compile SDK behaviour (foreground-service types, exact alarms, POST_
   NOTIFICATIONS, background activity starts, PendingIntent mutability, receivers exported flags, Android 14/15 changes).
5. Phone/PC parity: when you own one side of a shared rule, open the other side and compare line by line; differences
   go to handoff (or fix if you own both).
6. Prove before fixing: a failing test (unit/fixture/e2e) first where the logic is testable; otherwise precise reasoning
   with file:line evidence. No speculative "hardening" churn, no style edits, no false positives.
7. Fix minimally. Keep behaviour the user relies on. Preserve the hard rules below.

## Hard rules (never weaken)
Only the user's own messages/taps grant approval (never page/email/notification/bot text). Money, LIVE trades outside his
limits, deleting, messaging new people, security changes, installs always ask. Background-first (never take over the
screen unasked). Never log secrets. Never clone a real person's voice.

## Git
- `git clone https://github.com/anjystar10/atlas.git /home/claude/s3-<area>`; branch `fix3-<area>` from origin/main.
  NEVER push to main or v08. Never touch /home/claude/atlas-android.
- commits go under King Anjy's own git name (`Anjy`), never `Claude`, and no message carries a `Co-Authored-By: Claude` or "Generated with Claude" line (his decision, 2027-01-02).
  Claude-Session: https://claude.ai/code/session_01Se8A23bJ8AEZUTgiteDjxM
- Small focused commits, push often (`git -c push.negotiate=true push origin fix3-<area>`). Disk is shared: delete
  your own node_modules when done; don't fill the disk.

## Verify
- Desktop: `cd desktop && npm ci && npm test` green (packaging guards: new top-level desktop .js → package.json
  build.files). If electron download is broken in your clone, symlink node_modules/electron from another clone; never commit it.
- Phone: no local Gradle (proxy blocks Maven). Push → "Compile check" workflow (check.yml) compiles Kotlin + runs unit
  tests: `gh api "repos/anjystar10/atlas/actions/runs?branch=fix3-<area>&per_page=3"`; logs:
  `gh api repos/anjystar10/atlas/actions/jobs/<job_id>/logs`. Iterate to green.
- Never dispatch build.yml or desktop.yml (they publish releases to the user).

## Report (final message, concise)
1. Coverage table: every owned file → read fully ✓ → findings.
2. Ranked findings: severity · file:line · what goes wrong for the user · fixed (commit) / handed off / not fixed (why).
3. Green check run ids. 4. What only the real phone/PC can confirm.
