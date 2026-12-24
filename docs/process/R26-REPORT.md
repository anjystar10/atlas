# Report: R26, absurd numbers from a broker or the AI

Branch `fix-trade-numbers`, from `fix-settings-files` 300ed5b8 (R13), so it ships with or after R13. Nothing here is approved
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

## 4. "No record means every tool" in the Rust rules

`allows` with no bot record is now no (only the job's own tools), in Rust, on the PC and on the phone. `may_use` and
`record_missing` are R13-R1's rule for a whole job, with 180 shared cases (`bots2-fixtures.json`: `mayUse`). On the PC the rule
moved from `bots.js` to `crew.js`, so the fixtures come from the code that runs.

**What the bots runtime must do** (`atlas-agents`, on `rewrite-p4` and `rewrite-014`; not touched here):
1. `work.rs` `may_use` (line 88) passes `Value::Null` for a plain job. That now means "no record", so **plain jobs would lose their
   tools**. Pass `json!({})` for a plain job, or call `bots::may_use(chain, team, tool, legacy)`, with the chain being the job, the
   job that started it, and so on up.
2. It looks only at the job's own bot (and, on the phone, the root's). Every bot named in the chain must have its record. If a
   job in the chain is gone, nothing is allowed.
3. When the record is missing, only `finish` is allowed. Today it allows every core tool, `spawn_agent` and `delegate` too.
4. `bots_ready` ends the job for good when its bot isn't there. The apps make it wait, and it carries on if the record comes back.
5. `work.rs` line 1010: `narrow_access(Null, …)` starts from the default access. Only a plain job may do that.

**What the trading engine must do** (`atlas-trade`, on `rewrite-013`; not touched here):
1. Call `trade::sendable` on the order just before it is sent, with `refPrice`.
2. `bybit.rs` line 219 reads an unreadable holding as 0. Pass on what it is, as both apps do now.
3. `tools/trade-recorded.json` records what the apps did before this. It must be recorded again.

## 5. Tests

- **Shared:** `tools/trade-number-fixtures.json` (new, made from `traderules.js`): 46 numbers, 20 roundings, 19 last looks, 49 written
  cases (the found one is first) and 300 random orders. All three check them.
- **Random, fixed seeds:** PC 20,000 orders (`tradenumbers.test.mjs`), phone 6,000 (`TradeRulesTest`), Rust 4,000
  (`properties.rs`; the two older trade properties have a fixed seed now too). The differential test (PC against Rust) also gets
  absurd numbers.
- **All the way to a stand-in broker** (PC and phone): absurd holdings, prices, equity, steps and point values.
- **Red first (PC, here):** all 7 tests in `tradenumbers.test.mjs` fail on R13's code and pass now.
- **Existing fixtures that changed** (4 cases of `trade-fixtures.json`): two closing orders with no usable size get the new reasons
  (`nothing_free`, `bad_holding`); an endless price is refused earlier; a LIVE close without a price goes through, and asks.
  RED

## 6. Not verified

- No real broker, phone or emulator.
- `protectsPosition` (which orders a stop leaves alone) still reads a position's size the old way: an unreadable size counts as no
  position. It sizes nothing, so it's outside this item.

## 7. CI

RUNS

## 8. For the changelog

- "If your broker ever sends a number that can't be right, such as an impossible balance or price, Atlas refuses the order and
  tells you, instead of trying to work with it."
- "An order never goes out without the stop loss you asked for. If Atlas can't read it, nothing is sent."
- "Closing a position works even when your broker's prices can't be read. If Atlas can't close it, it says the position is still
  open and what to do."
