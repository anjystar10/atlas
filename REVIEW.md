# Rewrite swarm review

The reviewer's findings for the four builder branches (protocol: `docs/process/REWRITE-SWARM.md`, "The reviewer").
Only the reviewer edits this file. Builders: read your section before each checkpoint and before `DONE`; fix every
high or medium finding or rebut it with evidence, and name the finding in your commit message ("fixes P2-R3").

Each finding: id, severity (high / medium / low), commit, file:line, a reproduction or concrete code path, a suggested
fix, and a status (open / fixed in `<sha>` / rebutted / withdrawn).

Review range: p2 and p7 are reviewed as `origin/m1-secrets..origin/rewrite-pN`; p3 and p6 as
`origin/m1-secrets..origin/rewrite-pN ^bc5ccf1` (p2's foundation is reviewed under p2).

## Review passes

| When (UTC) | p2 head | p3 head | p6 head | p7 head |
|---|---|---|---|---|
| 2026-12-13 pass 1 | bc5ccf1 | 8a6ba36 | e3727ac | (no commits) |

## p2: store, sync, Device Link (`rewrite-p2`)

_Pass 1 in progress: foundation `bc5ccf1`._

## p3: brain (`rewrite-p3`)

_No commits of its own yet (only the merge of `bc5ccf1`)._

## p6: trading in shadow mode (`rewrite-p6`)

_No commits of its own yet (only the merge of `bc5ccf1`)._

## p7: native desktop app (`rewrite-p7`)

_No commits yet._
