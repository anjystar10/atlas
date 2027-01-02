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

So for these rules Rust can make Atlas refuse or ask more, never less than the JavaScript alone. Each rule's `safer` stands at its call, at the end of its file:

| File | Rule | When the two differ |
|---|---|---|
| `desktop/traderules.js` | `check` | either no is a no, and a different or unreadable order means nothing is sent. Both yes, but **anything at all** differs, is missing or is new (what covers it, its value, its words): he is asked. If it closes a position he is asked in every case, with the JavaScript's order, so that he is never left in it (PC-R12). It counts against his plan if either says the plan covers it. There is no list of fields to keep up to date (PC-R1) |
| | `askedOrder`, `planOf` | an error if either has one, otherwise an error that says so |
| | `floorTo`, `roundTo` | no number, which the check refuses |
| | `symbolAllowed`, `inHours` | no |
| | `unknownArgs` | the one that found something |
| | `guardOf`, `protectsPosition` | the order is left alone: yes, then unsure, then no |
| | `stopIdOf`, `stopRecord`, `stopFromOther` | a stop either one sees counts |
| | `rollDay` | the higher starting equity (the larger loss) and the higher number of orders; no number if either has none |
| | `heldMatch` | "couldn't tell which position he means; it may still be open", never "none" (LIVE-R5) |
| | `room`: one more position, counting the orders still on their way | no |
| `renderer/crew.js` | `consent`, `userSaid`, `refused` | yes only if both; a no from either is a no |
| | `allows`, `moneyAllowed`, `dryRunSkips` | not allowed; skipped |
| | `budgetCheck`, `cleanBudget`, `agentSlice` | the smaller budget; for `budgetCheck` and `agentSlice`, what isn't a number above 0 leaves the JavaScript's |
| | `narrowAccess`, `normalizeBot` | the smaller access. The rest of a bot's record, its budget included, is the JavaScript's |
| | `capabilityOf` | the JavaScript's kind (Rust's only for a tool the JavaScript calls harmless), and writing if either says so |
| `renderer/autonomy.js` | `decide`, `kindFor`, `effectiveLevel` | deny before ask before undo before go; the riskier kind; the more careful level |
| | `makeGrant`, `expired`, `planKindsOf` | an error, expired, only the kinds both found |
| | `canChangeLevel` | no to a bolder level; a more careful one needs only the JavaScript's yes (PC-R8) |
| | `recipientsIn`: whom he has written to, from then on | only the addresses both found (PC-R6) |
| `renderer/botx.js` | `modeFor`, the kind of an action | deny if either, else ask; the riskier kind, and none where the JavaScript names none, so that the look at the words still follows |
| `renderer/aware.js` | `pick`: which request a yes answers | none |
| `renderer/linkcore.js` | `accept` | the message is dropped |
| | `inputPlan` | the click is dropped if either refuses it. If Rust only names another place, the JavaScript's click is made |
| `renderer/updates.js` | `parseLatest`: what may be installed | nothing |
| `renderer/trigrules.js` | `rateAllow` | not now |
| `renderer/bottemplates.js` | `instantiate` | the smaller access; the rest is the JavaScript's |
| `desktop/projectrules.js` | `checkCommand`, `relPath` | he is asked; no path |
| `desktop/mailtext.js` | `splitAddresses` | no address |

Four more are strict only to be counted, and keep the JavaScript's answer: `money`, `planText`, `home.items`, and `addStop`, whose own list always holds the stop. Everything else uses `rule()`: Rust's answer,
the JavaScript only when there is none. **Some of those limit something too, and there a wrong Rust would not be noticed:** how long bots may go on answering each other
(`threads.decide`), whether a release is newer than his (`updates.isNewer`), which day it is and what a bot has used of its budget today (`bots.dayOf`, `bots.usageToday`), a mission's defaults (`bots.mission`; it can never
take a dry run's mark away), how one address is written (`autonomy.normRecipient`, which nothing in the app asks for by itself), the list a new
permission is put in (`autonomy.addGrant`; it can only give back permissions that were there, or the new one), and when a trigger or schedule is due, already seen, or for the other device
(`triggers.*` but the rate, `schedule.*`).

**What Rust is asked matters as much as what it answers.** JSON has no NaN. In an order NaN means "not given", so it goes as null; but a contract's size that
couldn't be read is NaN too, and there null means 1. The first full run of the tests found that (two orders; the JavaScript refused them and the stricter answer held). It now goes
as "unreadable", as on the phone (`Trading.kt`), and `tradenumbers.test.mjs` puts NaN in every field of an order.

## What has no JavaScript copy

`only(name, args, no, read)`: Rust alone answers; when it can't, `no()` does, which never allows anything. The rules of a yes are asked this way (`renderer/yes.js`,
`rust/crates/atlas-rules/src/yes.rs`), and `test/yes.test.mjs` runs them without Rust, with a broken one and with nonsense. Every further rule written in Rust first is asked this way too
if it allows something.

## Orders on the phone, and at the moment of sending

**The phone** asks both copies for the check before an order too, and the stricter holds (`TradeRules.settle`, PC-R9). Then a yes is looked at once more by itself, whoever gave it: what was asked for, never more of it, each price
within a step (PC-R14), and LIVE only inside a plan or limits that exist and are valid, worked out from the order itself. A stop from the other device holds if either copy sees it; an answer without its field is a stop (PC-R13).
For everything else the phone takes Rust's answer whole, or Kotlin's whole.

**On both devices** the cover is asked about again in the moment the order is counted, by the settings as they are then (`tradecore.js` and `Trading.kt`, `send`; PC-R11). If another order took the plan's last place, or he turned his
limits off, nothing is sent and he is asked.

**Two at once, on both devices** (`send`, `reserve`, `takePlace`):

- A close takes its place in the plan before it goes out, in memory, so two never share the last one; a refused one gives it back (LIVE-R2).
- Orders sent since his positions were read count as positions, by a rule of Rust's (`trade.room`), so two at once never pass the most he allows (LIVE-R3). A market order that the broker took but doesn't show as a position yet isn't seen by an order that begins after its answer.
- A refused order gives its place back only to the plan it was counted against, not to one he confirmed meanwhile (LIVE-R4).

The unit tests put a pretended Rust in by a class of the same name in their own folder (`RustStandIn`). The app has no way to (PC-R10). "Only in debug builds" would not have been enough: **the APK he installs is a debug build**.

## Proof

- `desktop/test/rustrules.test.mjs`: a pretend Rust that allows everything, refuses everything, breaks, or answers nonsense, against 25 things that may
  allow something. Then **every** combined rule against wrong answers that would allow more, whole, with each field left out, and as nonsense; a combined rule without
  such a case fails the test (PC-R2). An order has its own: covers crossed, every field of the yes missing or wrong, and the whole path to the broker (PC-R1).
- The real Rust on thousands of generated cases in the same file. They aren't every rule: what counts as a yes, permissions, plans, trading hours and the stop
  aren't among them. The PC's own tests ask those, with Rust answering:
- `npm test` loads `test/rust.mjs` first, so on Windows in CI the whole suite gets its answers from Rust, and a file fails if the two ever differ.
- `desktop/scripts/check-rules.ps1`: the packed app itself, main process and page, and the same app once its installer has put it on a PC: Rust must have answered every case. Two
  workflows run it: `desktop.yml` before it publishes, so a failure publishes nothing, and `pc-rules.yml`, which also takes the part away and breaks it, and the check must notice (PC-R4).
  The installer is run again only after the one known crash with nothing installed, and the summary says how many tries it took (PC-R7).
- `atlas-one-pc-red` (never merge): the packed app that can't find the part. `atlas-one-pc-fix-red` (never merge): the tests of PC-R1 to PC-R4 on the code before; `atlas-one-pc-fix2-red` (never merge): those of PC-R6 to PC-R8; `atlas-one-live2-red` (never merge): those of PC-R11 to PC-R14.

Measured on GitHub's Windows machine (run 53249356070): 3.32 MB, loaded in 1 to 2 ms, about 70 microseconds an answer.

## Not done / Next

1. A review of the fixes of PC-R6 to PC-R8 (`atlas-one-pc-fix2`).
2. `desktop.yml` with its new step has not run: it only runs on a release. The same script ran in `pc-rules.yml`.
3. His own laptop: whether an antivirus minds the new file. If it takes it away, the JavaScript answers, and `self_status` says so.
