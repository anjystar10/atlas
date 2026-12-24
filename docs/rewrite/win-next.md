# The new Windows app, joined and repaired (branch `rewrite-win`)

Made from `rewrite-p7-int` `728ca18` (which holds `rewrite-p7`), with `rewrite-ui-a` `1a99d17`, `rewrite-ui-b` `7c972b1`
and `v125` `ddd9cf0` merged in. Findings: `REVIEW.md` on `rewrite-review`, sections R10, P7, R8 and UIA.

**Hard rule: this app handles no real approvals until a reviewer has closed R10-R15. Everything is on stand-in data.**

## What was built

| Finding | Where | What |
|---|---|---|
| R10-R15 | `src/presses.rs` | Windows says where each press was; winit drops it and Slint uses the pointer's last known place. A message hook now moves the pointer to the press's own place first |
| P7-R8 | `src/rows.rs`, `app.rs` | the HUD's cards are one list for the life of the window and change row by row, so a button can't vanish between press and release |
| P7-R9 | `src/steady.rs`, `YesArea` in `ui/shell/widgets.slint` | the one yes button (steady.js's rule): same button, same request, same place, in view, for 700 ms, never the second click of two, judged at the click. ALLOW, the Bots cards and every guarded sheet use it |
| P7-R9, R8-R7 | `services.rs` | `approve(job, request, allow)`: a request that isn't the one waiting is not answered |
| R8-R7 | `screens/bots.rs` | the Bots page's lists change in place too, Deny included |
| P7-R10 | `gate.rs` | `Chat::new_chat` asks; five more risky-sounding names |
| P7-R11 | `gate.rs`, `app.slint`, `widgets.slint` | `send` and `run` say whether they took the line; a held Space is one press; signs the fonts lack are drawn |
| R8-R8 | `bots/kit.slint` | Enter sends to a bot; a click in the text leaves the typing there |
| R8-R9 | `bots/kit.slint`, `trade/model.rs` | the first click outside a sheet and Escape close it; "Turn Trading Back On" says why when refused |
| UIA-R2 | `screens/chat.rs` | the same words aren't sent twice while on their way |
| UIA-R3 | `chat/kit.slint`, `me/settings.rs` | Escape closes a sheet; Remove This Key? removes the key you were asked about or none |
| P7-R2 | `renderer.rs`, Me → Look | "Draw on the Processor", from the next start. **The default is unchanged** (graphics chip if there is a real one): R14-R1 found the processor's path takes about 107 % of a core while the HUD moves |
| R14-R1, R14-R2 | `ci/measure-laptop.ps1`, `ci/measure-windows.ps1` | both renderers, three cases, memory and processor time by process number |

## Proof

- `tests/gate_app.rs`: the real app, real mouse events (below).
- `tests/ui.rs`: the real window on Slint's test backend: presses held through a refresh, typing to a bot, sheets.
- `steady.rs`, `rows.rs`: unit tests.

## The click test (R10-R15)

`tests/gate_app.rs`, `Driver::count`: the real app, real mouse events, 300 clicks at ALLOW and 300 at DENY with no second
tries, then the same with each press held for 150 ms. Before each click the pointer rests on the *other* button.

Before (commit `BASELINE`, the old code): see CI run 51479877248.

## Measuring on the laptop (P7-R2), later, not while he works

```
powershell -ExecutionPolicy Bypass -File rust\crates\atlas-win\ci\measure-laptop.ps1 <path to atlas.exe>
```

Six runs of 60 s with Atlas's window in view. It says which runs don't count.

## Not done / Next

1. First CI run of all this; numbers above.
2. If there's time: Indigo, Onest, gold only for what needs him, Home, the Mind's data in Rust.
