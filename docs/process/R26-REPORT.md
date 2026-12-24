# Report: R26, absurd numbers from a broker or the AI

Branch `fix-trade-numbers`, from `fix-settings-files` (R13), with its final DONE `63c3211f` merged in. It
ships with or after R13. Nothing here is approved
for release. No order was placed, not even a demo one: every broker in the tests is a stand-in on this machine.

## 1. The bug

A broker that reports about 10^306 coins made Atlas size the closing order "Infinity". Found by the random test
`every_money_path_fails_closed` in `atlas-trade`. The cause is wider than that one number: each side read numbers with its
language's own conversion. "0x10" was 16 on the PC, "5d" was 5 on the phone, "1e309" was endless on both, and what couldn't be
read could switch a check off instead of refusing.

What the same reading also did, all fixed here:
- **An order could go out without its stop loss.** "65,000" couldn't be read, so the stop loss was dropped and the order sent.
- An absurd equity (10^306) hid today's loss, so the daily loss limit never stopped anything.
- A plan or pre-approval with an unreadable limit, count or end date covered orders on the PC.
- A point value near 0 made every loss look like nothing.
- One unreadable price or balance made the phone fail to read the whole account, so nothing could be closed.

## 2. The rule, the same in all three

`numberOf` (`traderules.js`, `TradeRules.kt`) and `number_of` (`trade.rs`): a JSON number, or a plain decimal as text ("0.5",
" 5 ", "1e-8"). Everything else isn't a number: "1,000", "0x10", "1e309", "NaN", true, a list.

| Number | Must be | Else |
|---|---|---|
| size, price, step, point value, account limit | 10^-12 to 10^15 | refused |
| equity | at most 10^15 either way (a debt is real) | LIVE: refused. PAPER: refused if absurd; may be missing, as before |
| size in lots, price in steps | at most 10^13 steps, so rounding is exact | refused |
| a stop loss, target or limit price that was asked for | readable, and not 0 after rounding | refused, never dropped |
| a plan's or pre-approval's numbers | readable | covers nothing: LIVE asks |

After the check, `sendable` looks once more at the order as it will be sent. The brokers' code passes on what it couldn't read
as it came, so the rules refuse it instead of taking it for "none".

## 3. Closing

Closing a real position at market goes through whatever else can't be read: price, equity, limits, point value, smallest order.
A LIVE one without a readable price shows "an unknown amount" and always asks him. Before, a missing price refused the close.

It's refused only when the size itself, or the lot size, can't be right. He then sees:

> The size of your BTCUSDT position can't be read, or can't be right. Nothing was sent, so the position is still open. Try again
> in a moment; if it stays like this, close it in your broker's own app.

When everything is held by open orders, it says that, and to cancel those first. A holding whose dollar value can't be read
still counts as a position; before, the answer was "no open position".

**A choice to know about:** a prop firm closes by contract, without a size, so an absurd size there could still be closed. Atlas
refuses it all the same, because it couldn't show him truthfully what he is saying yes to.

### Which orders a stop leaves alone

A stop cancels open orders, but keeps those that guard an open position. An unreadable size used to count as "no position", so
the position's stop loss was cancelled. `guardOf` (`guard_of` in Rust) now answers yes, no or **unsure**: a futures position is
there in that contract, but its size or direction, or the order's side, can't be read. Unsure is kept, on a stop and on a LIVE
cancel, and he's told wherever he pressed Stop:

> Topstep: order #71 was left open. Atlas couldn't read your NQZ6 position, so it can't be sure this order isn't its stop loss or
> target. Check it at your broker.

- When only the size can't be read, an order on the position's own side is an entry, so it's still cancelled.
- A size that was read as 0 means closed: nothing is kept.
- The brokers' code used to turn an order side it couldn't read into "sell", and on the phone a direction into 0. Both now stay
  unreadable. The prop firm's own "undefined" direction (0) counts as unreadable too.
- Spot holdings are never guarded here, as before.

Cases: `guards` in `tools/trade-number-fixtures.json` (66 written, 150 random). 9 generated cases in `trade-fixtures.json` changed
from "no" to "kept": an order without a side, or a position whose direction is 3, which means nothing.

### An account that doesn't take an attached stop loss (R26-R11, R26-R12)

A prop firm account starts in "Position Brackets" mode, which refuses an order with a stop loss or target attached. Atlas then used
to send the entry again without them, and the stop and target as orders of their own. **That second try is gone**, on the PC and the
phone. Nothing is sent, and he's told:

> This prop firm account doesn't take a stop loss or target with an order yet, so nothing was sent. Turn on "Auto OCO Brackets" on
> the prop firm's trading platform (Settings, then Risk Settings), then try again.

Why: nothing cancelled those separate orders once the position was gone, so one that filled later could open a new position with no
stop. And ProjectX's documentation says "The rejected order is still created and its ID is returned in orderId"
(gateway.docs.projectx.com, Place an Order, read 2026-12-25), so the second try could have been a second entry. An earlier version
of this report said the documentation doesn't say what happens to a refused order; that was wrong, and so was the tag of its own
(`-2`) that came with it.

**What it means for him:** with a stop loss, prop firm orders from Atlas need Auto OCO Brackets. The same documentation says a tag must be
unique, so on 0.12.5 the second try was probably refused anyway.

## 3b. The review's findings (R26-R1 to R26-R10)

R26-R6 was already closed by `6c5c412`. The rest, the same on the PC, the phone and in Rust:

- **R26-R1, plans.** `planOf` makes the plan as it will be saved; `planText` writes the sheet from that plan and nothing else, and
  always says which symbols and sides ("in any symbol the account allows (buy or sell)"). Sides and symbols are read without regard
  to case. A list that can't be read, a side that isn't buy or sell, or a field that doesn't exist (`side`) refuses the plan.
  A plan a phone saved with 0.12.5 may still cover more than its sheet said, until it runs out (a week at most).
- **R26-R2, fields.** `check` refuses `stop` or `limit` on an order whose type doesn't use it, and a size together with an amount.
  `askedOrder` refuses a field `trade_order` doesn't have. The answer names the field. `trade_close` does the same: asked with a
  `qty`, it closed everything.
- **R26-R3, value.** An order counts at the dearest of its own price and the market's bid, ask and last. LIVE asks, even inside a
  plan or pre-approval, when fewer than two of those can be read, one is garbled, or they are more than 20% apart.
  **One exception:** a *buy limit* counts at its own limit, since it can't cost more. Otherwise a $50 buy limit just under the
  market would be refused at a $50 maximum. Closing never asks for this reason.
- **R26-R4, bounds.** Refused: a contract worth under $100, a tick worth under a cent, a price step that moves a price by more than
  1%. The value comes from the price that is sent. Under a cent reads "less than $0.01", never "$0.00".
- **R26-R5, closing.** Goes through without a price, without the account's numbers and without the disk. Every close that doesn't go
  through says the position is still open.
- **R26-R7.** What is free is never more than is held; a `locked` below 0 can't be read. Closing looks in the wallet itself, so it
  finds a coin valued at 0. Such a coin isn't in the list of positions or their count: worthless airdropped coins would use up his
  maximum number of positions.
- **R26-R8.** Right before sending, the account is looked up again: gone or changed means nothing is sent.
- **R26-R9.** Tests for each on the PC and phone: the last look, the day's start, unreadable plan numbers, an unreadable `locked`;
  a pre-approval without the time is a shared case.
- **R26-R10.** No symbol is refused; `limit: 0` is a limit order everywhere; a day never starts from an equity of 0, and LIVE is
  refused on one that did; an emptied limit on the phone's sheet says so and changes nothing; a job marked "atlas" under a bot is
  that bot's. **Not changed:** "65.000" is still 65, and the Kotlin copy's wording differs from the PC's in rare cases.
- **R26-R13, which position.** `heldMatch` finds a coin by its name ("BTC", "BTC/USDT") and a future by its root in any month he holds
  ("NQ" finds NQH7, never MNQH7). Two that fit: he's asked which. None: the answer lists what is open. A broker's answer without
  its list of coins, positions or orders is said to be incomplete, for closing, stopping and new orders alike.
- **R26-R14** (low) waits for a later release, as agreed.

## 4. "No record means every tool" in the Rust rules

`allows` with no bot record is now no (only the job's own tools), in Rust, on the PC and on the phone. `may_use` and
`record_missing` are R13-R1's rule for a whole job, with 252 shared cases (`bots2-fixtures.json`: `mayUse`). On the PC the rule
moved from `bots.js` to `crew.js`, so the fixtures come from the code that runs. A built-in bot remade after its settings were
lost (`remade`, R13-R9) counts as having no record, in Rust too.

**R13-R14 in Rust.** `access_of`, `start_access`, `allows` and `normalize_bot` follow the PC and the phone, on the same shared cases
(`accessOf`, `startAccess`): access that can't be read or is missing means nothing; null (the built-in bots) means their tools, but
no orders until he turns Trading on; an empty list means nothing. An agent needs both its own access and its bot's. An empty
record now means "nothing" too, so a plain job is a case of its own in `may_use`, no longer an empty record.

**What the bots runtime must do** (`atlas-agents`, on `rewrite-p4` and `rewrite-014`; not touched here):
1. `work.rs` `may_use` (line 88) passes `Value::Null` for a plain job. That now means "no record", so **plain jobs would lose their
   tools**. An empty record means nothing as well. Call `bots::may_use(chain, team, tool, legacy)`, with the chain being the job, the
   job that started it, and so on up.
2. It looks only at the job's own bot (and, on the phone, the root's). Every bot named in the chain must have its record. If a
   job in the chain is gone, nothing is allowed.
3. When the record is missing, only `finish` is allowed. Today it allows every core tool, `spawn_agent` and `delegate` too.
4. `bots_ready` ends the job for good when its bot isn't there. The apps make it wait, and it carries on if the record comes back.
5. `work.rs` line 1010: `narrow_access(Null, …)` starts from the default access. Only a plain job may do that; for a bot, pass
   `access_of(record)`.
6. When a bot is refused an order because Trading is off for it, say it in the apps' words (`TRADING_OFF` in `crew.js`).

**What the trading engine must do** (`atlas-trade`, on `rewrite-013`; not touched here):
- Use `trade::asked_order`, `unknown_args`, `plan_of` and `plan_text`, and R26-R5, R7 and R8's care around `check` (section 3b).
0. Ask `trade::guard_of` before cancelling. `Unsure` is kept like `Yes`, and he must be told. Pass on a position's size and
   direction, and an order's side, as they came; don't turn what can't be read into 0 or "sell".
1. Call `trade::sendable` on the order just before it is sent, with `refPrice`.
2. `bybit.rs` line 219 reads an unreadable holding as 0. Pass on what it is, as both apps do now.
3. `projectx.rs`: take the second try out, with its separate stop and target; say what the apps say. Use `trade::held_match` to find
   the position to close, and treat an answer without its list as an error (R26-R11 to R13).
4. `tools/trade-recorded.json` records what the apps did before this. It must be recorded again.

## 5. Tests

- **Shared:** `tools/trade-number-fixtures.json` (new, made from `traderules.js`): 46 numbers, 20 roundings, 19 last looks, 79 written
  cases (the found one is first) and 300 random orders. All three check them.
- **Random, fixed seeds:** PC 20,000 orders (`tradenumbers.test.mjs`), phone 6,000 (`TradeRulesTest`), Rust 4,000
  (`properties.rs`; the two older trade properties have a fixed seed now too). The differential test (PC against Rust) also gets
  absurd numbers.
- **All the way to a stand-in broker** (PC and phone): absurd holdings, prices, equity, steps and point values.
- **Red first:** the new tests on R13's own rules (`d6b0acf2`; branch `fix-trade-numbers-red`, never merge).
  - PC (run here, on 300ed5b8): all 7 tests in `tradenumbers.test.mjs` fail.
  - Phone: 9 tests fail, among them the found case, the random orders and the broker clients.
  - Rust: 245 of 822 number cases and 191 of 686 bot cases differ; the found case and the random orders fail.
  - R13-R14's Rust half was not run red by itself: its cases came in after that run.
- **Existing fixtures that changed** (4 cases of `trade-fixtures.json`): two closing orders with no usable size get the new reasons
  (`nothing_free`, `bad_holding`); an endless price is refused earlier; a LIVE close without a price goes through, and asks.
- **What CI caught:** a smallest order of 10^300 can be read, so it still kept him in a position. The random test had accepted
  "too small" as an answer. Fixed on all three sides, the test no longer accepts it, and it has two written cases.

## 6. Not verified

- No real broker (not even a demo account), phone or emulator.
- Where the prop firm's platform keeps "Auto OCO Brackets" comes from its documentation; nobody opened the screen.
- What ProjectX does with a refused order, beyond that sentence in its documentation.
- A new, empty Bybit account might answer without a wallet, and would then fail the connection check (R26-R15).

## 7. CI

| Commit | What | Run | Result |
|---|---|---|---|
| `f1b7ab9` (red branch) | the new tests on the phone's old rules | [51626220480](https://github.com/anjystar10/atlas/actions/runs/51626220480) | **red as intended:** 513 tests, 9 failed |
| `32307b7` (red branch) | the new tests on Rust's old rules | [51627118138](https://github.com/anjystar10/atlas/actions/runs/51627118138) | **red as intended** |
| `762ceb5` | R26 with R13 up to `d6b0acf2` | [51625882209](https://github.com/anjystar10/atlas/actions/runs/51625882209), Rust [51625884081](https://github.com/anjystar10/atlas/actions/runs/51625884081) | green, every job |
| `760c8d4` | with R13-R14 to R13-R16, Rust's half included (last code commit) | [51628035876](https://github.com/anjystar10/atlas/actions/runs/51628035876), Rust [51628038034](https://github.com/anjystar10/atlas/actions/runs/51628038034) | Rust green, every job. PC green. The phone's tests didn't compile: a syntax slip in one merged R13 test |
| `344774b` | that test fixed (R13's own fix, merged) | [51629030700](https://github.com/anjystar10/atlas/actions/runs/51629030700) | green, both jobs |
| `61a28e6` (red branch) | which orders a stop leaves alone: the new tests on `657bf45`'s own rules | [51631690881](https://github.com/anjystar10/atlas/actions/runs/51631690881), Rust [51631691414](https://github.com/anjystar10/atlas/actions/runs/51631691414) | **red as intended:** phone 5 tests; Rust 68 of 972 and 9 of 921 cases |
| `b89f8b3` | which orders a stop leaves alone (its own commit on top of the first DONE, `657bf45`) | [51631649285](https://github.com/anjystar10/atlas/actions/runs/51631649285), Rust [51631653498](https://github.com/anjystar10/atlas/actions/runs/51631653498) | green, every job |
| `ef00c12` (red branch) | the review's findings: the new tests on `fd0b679`'s own code | [51638446356](https://github.com/anjystar10/atlas/actions/runs/51638446356), Rust [51638458834](https://github.com/anjystar10/atlas/actions/runs/51638458834) | **red as intended.** Rust: 235 of 1,154 number cases, 80 of 921 trade cases, 8 of 1,045 bot cases differ |
| `8f8bbe8` | the review's findings | [51637302597](https://github.com/anjystar10/atlas/actions/runs/51637302597), Rust [51637313497](https://github.com/anjystar10/atlas/actions/runs/51637313497) | Rust green, `check` green. `pc-input` red: Windows didn't bring the test's own second window to the front, before anything was typed. The same job passed on `ef00c12`, with the same PC files |

On the PC, 9 of the 18 tests in `tradenumbers.test.mjs` fail on `fd0b679`'s code. The test of the last look passes there: that
protection was in place, only untested.
| `e596145` (red branch) | R26-R11 to R13: the new tests on `0c6ed01`'s own code | [51678532366](https://github.com/anjystar10/atlas/actions/runs/51678532366), Rust [51678532836](https://github.com/anjystar10/atlas/actions/runs/51678532836) | **red as intended:** phone 5 tests; Rust 84 of 1,191 cases |
| `f371bff` | R26-R11 to R13 | Rust [51678480421](https://github.com/anjystar10/atlas/actions/runs/51678480421) | Rust red: a shared case merged from R13-R18 (Files off without the device group) wasn't in `bots.rs` yet. Fixed in `ce7782f` |
| `8e1a3ce` | everything, with `fix-settings-files` at `63c3211` (last code commit) | [51680564349](https://github.com/anjystar10/atlas/actions/runs/51680564349), Rust [51680565289](https://github.com/anjystar10/atlas/actions/runs/51680565289) | **green, every job** |

For R26-R11 to R13, 6 PC tests fail on `0c6ed01`'s code. The reviewer's verdict on `8e1a3ce`: 2 low findings open (R26-R14, R26-R15).

On the PC, 3 of the 9 tests in `tradenumbers.test.mjs` fail on `657bf45`'s code, the whole stop among them.

`rust.yml` doesn't start by itself on this branch's name, so it was started by hand. The last `DONE` commit changes only this report.

## 8. For the changelog

- "If your broker ever sends a number that can't be right, such as an impossible balance or price, Atlas refuses the order and
  tells you, instead of trying to work with it."
- "An order never goes out without the stop loss you asked for. If Atlas can't read it, nothing is sent."
- "Atlas refuses an order when the AI puts a price where it doesn't belong, and a trading plan always says exactly what it covers."
- "Closing a position works even without a current price, and you're told if it's still open."
- "Stop All Trading never cancels an order that may be a position's stop loss. If Atlas can't read the position, it leaves the order
  and tells you to check it at your broker."
- "Closing a position works even when your broker's prices can't be read. If Atlas can't close it, it says the position is still
  open and what to do."
- "Prop firm accounts: orders with a stop loss now need Auto OCO Brackets turned on in your trading platform (Settings, then Risk
  Settings). Without it, Atlas sends nothing and tells you."
- "You can close a position by the name you use, like BTC or NQ. If you hold two that fit, Atlas asks which one."
