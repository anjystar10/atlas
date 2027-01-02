# The shared Rust rules inside today's Windows app (board R41, `atlas-one-pc`)

What runs where is in [one.md](one.md). This file is for whoever reviews or changes it.

`rust/crates/atlas-node` is `atlas_rules::dispatch::call_json` behind Node-API. `desktop/scripts/build-rules.js` builds it in `npm ci`.
`desktop/rules.js` loads it for the main process; `preload.js` gives the page that one function; `desktop/renderer/rules.js` is the page's half.
Both halves hold the same code between `>>> core` and `<<< core`, and a test compares them.

## Where "the stricter one wins" is decided

In one function, `strict(name, args, js, safer, read)`, in both halves:

1. The JavaScript copy is always asked, first. If it throws, the throw goes on as before: nothing is allowed.
2. Rust is asked. No Rust, an error, or an answer that isn't JSON: the JavaScript's answer stands, and the fallback is counted.
3. The same answer (`same`; missing and null are equal): that is it.
4. Different: counted as `differed`, and `safer(rust, own)` chooses. If `safer` itself fails on a nonsense answer, the JavaScript's stands.

So Rust can make Atlas refuse or ask more, never less. Each rule's `safer` stands at its call, at the end of its file:

| File | Rule | When the two differ |
|---|---|---|
| `desktop/traderules.js` | `check` | either no is a no. Both yes: he is asked if either asks, a plan or standing limits cover it only if both say so, and a different order means nothing is sent |
| | `askedOrder`, `planOf` | an error if either has one, otherwise an error that says so |
| | `floorTo`, `roundTo` | no number, which the check refuses |
| | `symbolAllowed`, `inHours` | no |
| | `unknownArgs` | the one that found something |
| | `guardOf`, `protectsPosition` | the order is left alone: yes, then unsure, then no |
| | `stopIdOf`, `stopRecord`, `stopFromOther` | a stop either one sees counts |
| | `rollDay` | the higher starting equity (the larger loss) and the higher number of orders; no number if either has none |
| | `heldMatch` | none is matched |
| `renderer/crew.js` | `consent`, `userSaid`, `refused` | yes only if both; a no from either is a no |
| | `allows`, `moneyAllowed`, `dryRunSkips` | not allowed; skipped |
| | `budgetCheck`, `cleanBudget`, `agentSlice`, `narrowAccess`, `normalizeBot`, `capabilityOf` | the smaller budget, the smaller access, writing over reading |
| `renderer/autonomy.js` | `decide`, `kindFor`, `effectiveLevel` | deny before ask before undo before go; the riskier kind; the more careful level |
| | `makeGrant`, `canChangeLevel`, `expired`, `planKindsOf` | an error, no, expired, only the kinds both found |
| `renderer/botx.js` | `modeFor`, the kind of an action | deny if either, else ask; the riskier kind |
| `renderer/aware.js` | `pick`: which request a yes answers | none |
| `renderer/linkcore.js` | `accept`, `inputPlan` | the message or click is dropped |
| `renderer/updates.js` | `parseLatest`: what may be installed | nothing |
| `renderer/trigrules.js` | `rateAllow` | not now |
| `renderer/bottemplates.js` | `instantiate` | the smaller access |
| `desktop/projectrules.js` | `checkCommand`, `relPath` | he is asked; no path |
| `desktop/mailtext.js` | `splitAddresses` | no address |

Four more are strict only to be counted, and keep the JavaScript's answer: `money`, `planText`, `home.items`, and `addStop`, whose own list always holds the stop. Everything else uses `rule()`: Rust's answer,
the JavaScript only when there is none.

**What Rust is asked matters as much as what it answers.** JSON has no NaN. In an order NaN means "not given", so it goes as null; but a contract's size that
couldn't be read is NaN too, and there null means 1. The first full run of the tests found that (two orders; the JavaScript refused them and the stricter answer held). It now goes
as "unreadable", as on the phone (`Trading.kt`), and `tradenumbers.test.mjs` puts NaN in every field of an order.

## What has no JavaScript copy

`only(name, args, no, read)`: Rust alone answers; when it can't, `no()` does, which never allows anything. The rules of a yes are asked this way (`renderer/yes.js`,
`rust/crates/atlas-rules/src/yes.rs`), and `test/yes.test.mjs` runs them without Rust, with a broken one and with nonsense. Every further rule written in Rust first is asked this way too
if it allows something.

## Proof

- `desktop/test/rustrules.test.mjs`: a pretend Rust that allows everything, refuses everything, breaks, or answers nonsense, against 25 things that may
  allow something; then the real one on 8,427 generated cases.
- `npm test` loads `test/rust.mjs` first, so on Windows in CI the whole suite gets its answers from Rust, and a file fails if the two ever differ.
- `.github/workflows/pc-rules.yml`: the packed app itself, main process and page. Every run also takes the part away and breaks it, and the check must notice.
- `atlas-one-pc-red` (never merge): the packed app that can't find the part.

Measured on GitHub's Windows machine (run 53249356070): 3.32 MB, loaded in 1 to 2 ms, about 70 microseconds an answer.

## Not done / Next

1. An independent review, above all of the table above.
2. His own laptop: whether an antivirus minds the new file. If it takes it away, the JavaScript answers, and `self_status` says so.
