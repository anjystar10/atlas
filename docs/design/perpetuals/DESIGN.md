# Crypto perpetuals with leverage on Bybit: the design

Asked for by King Anjy on 2027-01-02. Research and design only: no code was changed, no exchange account was contacted, no key was used.
Code read: `origin/atlas-one` at `fab4d65c`; reviews: `REVIEW.md` at `a44c1c5b`. Nothing here is advice to trade, or what to trade.

## In plain English (one page)

**What it is.** A perpetual is a contract that follows a coin's price and never expires. You can go **long** (gain if it rises) or **short** (gain if
it falls). **Leverage** means you put down part of the value: at 2x, $50 controls $100. Gains and losses are on the whole $100.

**What's different from today.** When you buy a coin today, a fall leaves you with a cheaper coin. With a perpetual, if the price goes far enough
against you, Bybit closes it by force and keeps what you put down for it. That is **liquidation**. You also pay or receive **funding**, usually every few hours.

**What Atlas would do**
- Long and short on USDT and USDC perpetuals, one position per coin, each with its own money set aside (isolated margin). Nothing else at first.
- **Every opening order carries its stop loss inside it.** After it fills, Atlas asks Bybit to show the stop. If it can't be shown, Atlas sets it
  once more, and if that fails it closes the position and tells you.
- Your stop must be at most half way to liquidation, so the stop comes well before it.
- You see the loss at the stop in dollars, with fees, a slippage allowance and funding, before you say yes. What you approve is exactly what is sent, or nothing.
- "Close" can only ever close. It's built so that it can't open anything, even if the position is already gone.
- "Stop All Trading" stops new orders on both devices and leaves your positions with their stops. Closing everything is a separate button.
- **Practice first**, on Bybit's demo account. LIVE stays locked until Atlas has the proof listed below; then only your own tap switches it on. At first every LIVE opening order asks you.

**What can still go wrong.** A stop is not a guarantee. If the price jumps past it you lose more than the amount shown, up to about the
money set aside for that position. Practice can't show how real orders fill in a crash.

**Two things to know first**
1. **This laptop can't reach Bybit today.** Its web and API addresses don't resolve on this network, while Kraken's and OKX's do. In 2024 Nigeria's telecom
   regulator was reported to have told internet providers to block exchanges, Bybit among them, and that fits. I haven't proved it's the cause. It would stop today's spot trading too.
   Atlas won't try to get around a block.
2. **Whether Bybit offers you perpetuals isn't confirmed.** No list I could find names Nigeria as shut out, but I couldn't open Bybit's own page.
   Nigeria's SEC has published draft rules (August 2026, not in force) that would require exchanges serving Nigerians to register, and to get approval for perpetuals.

**So the first step costs nothing:** look whether your own Bybit app shows you perpetuals, and whether Atlas can connect. Your decisions are at the end, each with a default.

---

## 1. What is allowed first

| Choice | Decision | Why |
|---|---|---|
| Contracts | `category=linear`, `contractType=LinearPerpetual`, settled in **USDT or USDC** | Value is size × price, in dollars. That is the sum the rules already get right (LIVE-R1) |
| Inverse | No | Margin and profit are in the coin, so the money set aside falls with the price. It reopens LIVE-R1 |
| Dated futures, pre-market, new or flagged coins, stocks, metals, currencies | No | Other rules: delivery, auctions, closed hours, reduce-only weekends. `linear` now contains all of these, so the type is checked, never the name |
| Position mode | **One-way** (`positionIdx=0`) | One position per contract. In hedge mode a "sell" can open a short beside a long |
| Margin | **Isolated**, auto-add margin off | A bad position can't draw on everything else. In cross margin it can |
| Coins | BTC and ETH to start; he adds others himself, up to 10 | Deep markets, where a stop is likelier to fill near its price |
| Order kind | **Fills now or is cancelled**: a limit order with `IOC` at the worst price he accepts | The worst entry is known before he says yes, and nothing rests and fills later while his phone is asleep and nobody checks the stop |
| Adding to a position, flipping, trailing stops, adding margin, batches | Not in the first version | §4. Each is its own later step |

**Use a separate Bybit subaccount.** Margin mode on a Unified account is for the **whole account** [S1], so switching to isolated also affects his other Bybit
trading (margin spot can't be used in it [S2]). A subaccount holding only what he means to use here keeps that apart and caps what can be reached. Atlas
recommends it; it doesn't require it. To confirm on his account: that a subaccount may trade perpetuals and has its own margin mode.

**Atlas never changes the margin or position mode silently.** It reads both. If margin isn't isolated, or a position reports an index other than 0,
it refuses and says what to change. A "Switch to Isolated" button may come later; it always asks.

## 2. What Bybit does (the facts this rests on)

Marks: **[S]** read in Bybit's own documentation source; **[H]** Bybit's help centre, seen only as search extracts; **[D]** must be proven on the demo account. Sources are in §12.

| Topic | Fact | What Atlas does with it |
|---|---|---|
| Names | `BTCUSDT` is **both** the spot pair and the USDT perpetual; the USDC one is `BTCPERP` [S3] | "Spot" or "perpetual" travels with the symbol everywhere: limits, plans, tickets, log. Matching uses Bybit's base and settle coin, never the spelling |
| Order accepted | The answer to an order only means it was *accepted*; the result comes later [S4] | "Sent" is never shown as "filled". Atlas reads until it knows |
| Market orders | Turned into fill-or-cancel limit orders inside a price band around mark; with too little on the book the rest is cancelled [S4] | Partial fills are normal. A close must be read back and repeated |
| Attached stop | `stopLoss`, `slTriggerBy`, `tpslMode=Full` (whole position, closes at market) go with the order [S4] | Always used. Code 110057 hints at limits on which order kinds may carry one [S5]: **[D]**, and §3.3 says what then |
| Reduce-only | `reduceOnly=true` can only shrink a position, and such an order can't carry a stop or target [S4] | A close always has it; an open never does |
| Changing a stop | `/v5/position/trading-stop`. Sending **0 removes the stop**. Bybit cancels stops when the position closes and adjusts their size with it [S6] | Atlas can't send 0: the type has no such value |
| Trigger price | Default is *last price*; mark and index can be chosen [S4]. Liquidation goes by **mark price** [H1] | The stop is triggered by **mark** too. Otherwise liquidation can come first. One odd trade can't set it off either. The cost: it may fill at a somewhat different last price |
| Liquidation price | In isolated margin `liqPrice` from the position is the real one; `""` when it is at the price maximum [S7] | Atlas estimates before, reads the real one after, and never treats `""` as "safe" without checking |
| Maintenance margin | Goes by tiers of position value (`/v5/market/risk-limit`) [S8] | Tier picked by value. **Unit trap:** the docs' example shows `0.5` and `1` beside 100x, so percent. Atlas works out the unit from `initialMargin × maxLeverage` (about 100: percent; about 1: fraction); otherwise it refuses |
| Leverage | Per contract; in one-way mode buy and sell must match; 110043 means "already that" [S5, S9] | Set, then read back, before the order |
| Funding | Value at mark × rate. Interval differs by contract (`fundingInterval`, minutes) [S10, S11]. Taken from free balance, and if that's short, **from the position's margin, which brings liquidation closer** [H2] | Counted as a cost; free balance is kept (§3.2) |
| Fees | Ordinary account: 0.055% taker, 0.02% maker [H3]. The account's own: `/v5/account/fee-rate` [S12] | Always reckoned as taker. That endpoint isn't on the demo list, so there the published rate is used |
| Filters | `tickSize`, `qtyStep`, `minOrderQty`, `minNotionalValue`, `maxMktOrderQty`, leverage range [S10]. Price band now: `/v5/market/order-price-limit` [S13] | Read fresh for LIVE. Maximum sizes change twice a month. Anything missing refuses |
| Forced to reduce | A position can be marked `isReduceOnly`, or have status `Liq` or `Adl` [S7] | No opening; he is told |
| Demo | `api-demo.bybit.com` has create, cancel, positions, leverage, trading-stop, margin mode, closed profit and loss [S14]. Orders are kept 7 days | Enough to practise all of this design |
| Not on demo | No trading over WebSocket, no pre-market, and the "pre-check order" call isn't listed (nor does it support isolated margin) [S14, S15] | None of these is used |
| Key rights | `ContractTrade`: `Order`, `Position`. `Wallet` can hold `Withdraw` [S16]. A key not tied to an IP runs out after 90 days, or 7 after a password change [S17] | §8 |
| Limits on requests | 10 a second for create, cancel, leverage, trading-stop; 50 for reads; 600 per 5 s per address, then HTTP 403 for at least 10 minutes [S18] | One opening uses about a dozen. Today HTTP 403 is reported as "turned down the API key"; here it also says it may be a pause or a blocked place |

### When the answer is lost

What can be asked afterwards, and the traps:
- `/v5/order/realtime` by `orderLinkId` also finds finished orders (the last 500), but that list is **emptied when Bybit restarts** [S19].
- `/v5/order/history` is the fallback. Since 2026-12-03 it **leaves out cancelled and rejected orders unless asked for them**, and keeps those 24 hours [S20].
- A `Cancelled` derivatives order **can have filled partly** [S3]. Atlas reads `cumExecQty`, never the word alone.
- `/v5/position/list` with a symbol answers even when there's no position [S7]. It's the last word on what he holds.

## 3. How risk is measured

### 3.1 The sums

Everything is worked out from the **worst entry price he approves** (`E`), not the price on screen. `q` size, `S` stop, `f` taker fee.

```
value          = q × E
margin         = value ÷ leverage
loss at stop   = q × |E − S|                       the move
               + q × S × slip                      stop fills worse: 0.5% for BTC and ETH, 1.5% for others
               + value × f + q × S' × f            both fees (S' = the stop after slip; for a short, above S)
               + value × rate × payments in 24 h   funding, always as a cost, never as a gain
liquidation    long  = E × (1 − 1/leverage) ÷ (1 − mm − f)
(estimate)     short = E × (1 + 1/leverage) ÷ (1 + mm + f)      mm = the tier's maintenance rate
```

- The funding rate used is the largest of today's, the last week's average (both without their sign) and 0.01%. Held longer than a day, it costs more; the card says so.
- The liquidation formula is **my own derivation**, and leaves out Bybit's tier deduction, which errs towards "closer". Bybit's published formula
  couldn't be read whole, and it changed in September 2025 [H1]. So **[D]**: the estimate must match `liqPrice` within 0.5% of the entry price. After every fill the real one is used.
- Size is rounded **down**, the stop **towards the entry**, the worst price never past what was approved.
- "More if it jumps past the stop": at most about margin + fees + funding, in isolated mode. That is the second number he sees.

Worked example with made-up prices (mm 0.5% assumed): long 0.001 BTC, worst entry 100,200, stop 98,000, 2x.

| Value | Margin | Move | Slip | Fees | Funding, 24 h | **Loss at stop** | Liquidation |
|---|---|---|---|---|---|---|---|
| $100.20 | $50.10 | $2.20 | $0.49 | $0.11 | $0.03 | **$2.83** | about 50,380 |

Distance from entry to liquidation with the same numbers: 2x 49.7%, 3x 33.0%, 5x 19.6%, 10x 9.5% (long).

### 3.2 The limits

Every one must pass; anything unreadable refuses. They are **new, separate settings**. Turning on today's "Allow LIVE futures" (prop firm) doesn't turn this on, and no old number is reused.

| Limit | LIVE default | PAPER default | May he change it? |
|---|---|---|---|
| Perpetuals on this account | **off** | off | Yes, his tap only (LIVE also needs §9) |
| Most lost at the stop, one trade | $5 | $50 | Yes |
| Most position value | $200 | $2,000 | Yes |
| Leverage | **2x** | 3x | Yes, up to 5x LIVE, 10x PAPER. The ceiling is in code |
| Margin in use, all perpetuals | $100 | $1,000 | Yes |
| Open perpetual positions | 1 | 3 | Yes |
| Loss at the stops, all positions together | $5 | $150 | Yes |
| Most lost in a day | $10 | $150 | Yes. The account's own daily limit also still holds |
| Opening orders a day | 2 | 20 | Yes |
| Coins | BTC, ETH | BTC, ETH | Yes, up to 10. Never "any" |
| Stop at most this far towards liquidation | 50% | 50% | Stricter only |
| Free balance left after opening | 10% of margin | 10% | Stricter only |
| Worst entry past the current price | 0.2% | 0.2% | Yes, up to 1% |
| A stop on every opening order, isolated, one-way | always | always | **No** |

- **Stop against liquidation.** |E − S| may be at most half of |E − liquidation|. Example: at 5x, a stop 12% away is 61% of the way there: refused, with the leverage that would fit named.
  Checked again with the real `liqPrice` after the fill. If it fails then, Atlas closes as in §3.3.
- **Too close.** The stop must be beyond the current mark and last price, and further away than five times the gap between bid and ask, or it could go off at once.
- **Why 2x.** It leaves room for a real stop. Regulators writing retail rules for crypto contracts picked 1:2 as well: the draft of Nigeria's SEC for CFDs, as the press reports it [N4]. A careful starting point, not a claim that 2x is safe.
- **Small orders.** If Bybit's smallest order breaks a limit, Atlas refuses and says so. It never rounds up.
- **Leverage isn't a target.** Atlas uses what he asked for, or 2x if he said nothing. The AI can't raise it, and a higher number never makes an order bigger.
- **Day's loss.** The larger of: the fall in equity since the day began, and today's closed results plus what open positions are down. Money he pays in would hide a loss
  from the first; the second still sees it. Then: today's loss + what open positions could still lose down to their stops + this trade's loss must fit.
- **Positions Atlas didn't open** count in every total. One without a stop has a loss nobody can know, so no new position opens until it has one or is closed.
- **Both devices** read positions and totals from Bybit, so each sees the other's. At the same second both could still pass. So LIVE perpetuals run on **one chosen
  device at a time** in the first version; the other can look, close and stop.

### 3.3 The stop: on every opening order, and proven

1. The stop is part of the order. `OpenOrder` in Rust has a stop field that can't be empty, so an opening order without one can't be written.
2. After a fill Atlas reads **both**: the position's `stopLoss` is the approved price, **and** there is an untriggered `StopLoss` order on the other side, for that contract, by mark price, that can only reduce.
3. Only then does it say "Open, stop confirmed at 98,000".

| What happened | What Atlas does |
|---|---|
| Order refused because of the stop | Nothing opened. It says so. It never tries again without the stop |
| Filled, but the stop can't be seen after 5 seconds | Sets it again with `trading-stop`, once, and reads again |
| Still not proven after about 10 seconds, or refused (say, the price is already past it) | **Closes the position** with reduce-only, reads until it's flat, tells him what it cost |
| The answer to setting the stop is lost | Reads the position. Setting the same stop twice is harmless |
| The close can't be confirmed either | Loud alert on both devices: "This position may have no stop. Close it in Bybit now." No new orders. Atlas keeps trying to close while it runs; repeating a reduce-only close can't open anything |
| The stop disappears later | Opening is blocked and he is told. Default: Atlas puts back **the stop he approved**, and the message has "Leave It Off" (question 5) |
| The stop fired, but part is left | Reads it back, closes the rest, tells him |

He agrees to the safety close beforehand: the card he approves says "If the stop can't be confirmed, Atlas closes the position straight away."

If the demo shows that a fill-or-cancel limit order can't carry a stop, the one alternative is a market order with an attached stop and Bybit's `slippageTolerance`, if Bybit takes the two together [S4].
If neither works, **the feature stops here**. "Open first, add the stop after" is not an option.

**Atlas isn't always running.** The stop lives at Bybit, so it works with both devices off. The check is a second pair of eyes: at start, when the network returns,
every minute on the PC, and about every 15 minutes on the phone (Android's shortest regular job).

## 4. Opening, adding, reducing, closing, flipping

The AI says **what it wants** ("open long", "close half"), never "buy" or "sell" alone. Rust compares that with what Bybit says he holds, read just before:

| Wanted | He holds | Result |
|---|---|---|
| Open long or short | nothing in this contract | **Open** |
| Open, same direction | a position | **Add**: refused in the first version. Later: always asks, and the risk of the whole new position is measured |
| Open, other direction | a position | **Flip**: refused as one order. "You hold a long. Close it first." Then a new order with its own check and yes |
| Close, all or part | a position | **Close**: the other side, size never above what he holds, reduce-only |
| Close | nothing | "There's nothing open." Nothing is sent |
| Anything | can't be read | Opening: refused. Closing: "It may still be open. Its stop, if it had one, is at Bybit. Try again or close it there." |

**Why a close can never open.** Three locks, each enough by itself:
1. **In Rust's types.** `CloseOrder` always writes `reduceOnly: true`; `OpenOrder` always writes `false` and must have a stop. No function turns one into the other, and the AI's fields can't name `reduceOnly`.
2. **In the last look.** The app code that sends compares the kind of action with the body and refuses a close without `reduceOnly: true`, or an open without a stop.
3. **At Bybit.** If the stop fires while his close is on its way, Bybit cancels or cuts the reduce-only order. In one-way mode there's no second side to open.

A close in several parts: send, read the position, repeat for what is left, at most three times, then tell him. "Closed" is said only when Bybit shows size 0.
A close never waits for a price, the disk, limits, hours or the stop switch (as today, R26-R5).

## 5. Sending an order, step by step

```
check → card → his yes → check again → write it down → leverage set and read → send → find out → prove the stop → done
```

1. **Frozen.** The ticket holds contract, direction, size, worst price, stop, target, leverage and the loss shown; it's good for 3 minutes. After his yes everything is
   read again. The order goes out with **exactly those numbers** or not at all. If the price moved past his worst price, nothing fills.
2. **Written down first.** The order's own id (`orderLinkId`, at most 36 characters, unique) and the whole order are saved to disk and counted before sending. Can't save: nothing is sent.
   Places are reserved then, so two orders can't both take the last one (the hole in LIVE-R3), and remember which plan they belong to (LIVE-R4).
3. **Find out.** Ask by that id at 0.3, 1, 2, 4 and 8 seconds: open orders, then history with cancelled and rejected included, then fills, and always the position.
4. **Lost answer.** Never send again, with any id. A request is only valid for 5 seconds [S21]. So when order lists, fills and position all show nothing twice, the second time
   at least 30 seconds after sending, Atlas says "It didn't arrive". It stays counted. Until then, or if anything can't be read, **no opening order goes out on that account**.
5. **Partly filled.** What filled is the position; the rest is gone. Atlas proves the stop covers it, shows the real numbers, and never tops it up.
6. **Atlas was closed in between.** At the next start it picks up every unfinished order from disk at step 3, before anything new may open.

Result codes (added to the list shared by all copies, `order-answer-fixtures.json`; the whole list is read again in step 2 of §10):

| Code | Meaning [S5] | Atlas |
|---|---|---|
| 10000, 10016, HTTP 5xx, no answer | time-out or a fault at Bybit | **Unknown**: steps 3 and 4 |
| 110072 | this id is already there | **Unknown**: it may be his order. Look it up |
| 110079 | being processed | Unknown |
| 110043 | leverage already that | Fine, after reading it back |
| 110017 on a close | would become zero | Read the position; probably already closed |
| 110003, 110094, 110007, 110090 | price band, too small, not enough money, above the leverage's limit | Refused, in plain words |
| 110023, 110063, 110074, 110134 | reduce-only, settling, not live, suspended | No opening in this contract |
| 10009, 10024, 110132 | region, compliance, **product not available in your region** | Refused. Perpetuals go off on this account, with Bybit's own words. Never tried another way |
| 110123, 110125 | he must accept Bybit's trading terms | He does that himself, at Bybit |
| a code not on the list | | Unknown |

**Forced closing.** Atlas recognises it in the fills (`BustTrade`, `CreateByLiq`, `CreateByAdl_PassThrough` [S3]), says so plainly with the real loss, and opens no perpetual for the rest of the day.

## 6. What the switches mean here, and what always asks

- **Stop All Trading.** Nothing new opens. Atlas cancels only orders it can name as opening orders, one by one. It **never uses Bybit's "cancel all"**: without a filter that also
  removes stop losses [S22]. Positions stay, with their stops. Atlas still watches them, and may put a missing stop back or finish a safety close, because both only reduce risk.
- **Close All Perpetuals** is a second, separate button on the same page. One tap, one card listing every position, reduce-only closes.
- **A stop from the other device** does the same as today (`tradestop`): it can only stop. Only his tap on that device turns trading back on.
- **Turning LIVE perpetuals off** works from either device. Turning them on works only on the device in his hand. No synced record, bot, plan or AI can.
- **Hours** hold for opening, never for closing or protecting.
- **Plans and pre-approved limits he already has never cover perpetuals**, whatever coin they name. The first LIVE version has no cover at all: every opening order asks. A later step may
  add a plan that says "perpetual", with coins, directions, number of trades, loss per trade, leverage and an end date, all shown.

| LIVE action | Asks? |
|---|---|
| Opening | Always, at first. Later unless a perpetuals plan covers it |
| Closing or reducing he asked for | Yes, as today |
| The safety close, putting back the approved stop | No: agreed to on the card (§3.3, question 5) |
| Moving a stop closer | Yes |
| Moving a stop further away | Always, as a new risk check against every limit. Removing a stop: **Atlas can't** |
| More leverage, switching to isolated margin, adding, adding margin | Always, and never by a plan |
| Price in doubt (over 1.2 times apart, as today; or last and mark more than 1% apart) | Opening is refused. Closing asks and says so |
| Funding above 0.3% of the value a day | Always, with a warning on the card |
| Limits, leverage ceiling, LIVE switch | Only by his hand in Me → Trading. No tool for the AI exists |

## 7. What he sees before he says yes

Made by Rust from the order that will be sent, never from what the AI wrote. Same words on both devices.

> **Open This LIVE Long?**
>
> **Bitcoin, long** (you gain if it goes up) · Bybit perpetual, USDT · Atlas subaccount
>
> | | |
> |---|---|
> | Size | 0.001 BTC, about $100.20 |
> | Leverage | 2x: you put down $50.10 |
> | Price | now 100,000; at worst 100,200, otherwise nothing happens |
> | **Stop loss** | **98,000. If it's hit you lose about $2.83**, costs included |
> | If the price jumps past the stop | you can lose more, up to about $50 |
> | Bybit closes it by force at | about 50,380 |
> | Funding | about $0.03 a day at the current rate; it changes |
> | Today | $0 lost of $10 |
>
> If the stop can't be confirmed, Atlas closes the position straight away. This is real money.
>
> [ Don't ] [ Open Long ]

After the fill the same card shows what really happened: entry, stop confirmed, the real liquidation price. If a real number is worse than the one shown by more than
a tenth, Atlas points it out. A short says "you gain if it goes down". Words for reading aloud leave nothing out. The glass look stays; **options for the look get pitched to him before the page is built**.

## 8. Where the code lives

Written in Rust once (ROADMAP, "Write it in Rust as we go"). No second copy of the rules in Kotlin or JavaScript.

| Part | Where |
|---|---|
| Limits, sums, liquidation estimate, intent, card and result words | Rust, new `atlas-rules/src/perp.rs`: plain functions |
| Requests, reading Bybit's answers, codes | Rust, new `atlas-trade/src/perp_bybit.rs` |
| The sequence in §5 and the stop proof | Rust, new `atlas-trade/src/perp_flow.rs`: no network. It answers "read this", "send this", "wait", "tell him", and takes the reply |
| Keys, signing, HTTP, disk, clock, notifications, timers, screens, the tap | Kotlin and JavaScript, as today |
| Last look before sending | Kotlin and JavaScript, about 20 lines each, one shared fixture |

- **Exact numbers.** Prices and sizes as decimals, not floating point; read through today's `number_of` rules.
- **Rust still holds no order address.** `tests/no_order_path.rs` proves that Rust can't address an order endpoint, and it stays true: Rust names an action (`perp.open`, `perp.close`, `perp.leverage`,
  `perp.stop`, `perp.cancel`) and gives the finished body. The app maps those five names to five fixed addresses and signs the body byte for byte. Moving the sending itself is the separate job in `one.md` (row 10).
- **If Rust can't answer:** nothing opens. A close isn't possible from Atlas then, and it says so: the stop is at Bybit, close it there. A hand-written second close path would be exactly the kind of copy that goes wrong unnoticed.
- **Today two copies check each order and the stricter wins.** Here there's one. What replaces the second: the types (§4), the last look, the made-up exchange, and generated tests.
- **Today's spot code.** `guardOf`, `symbolAllowed`, `openSymbols` and the stop switch know a symbol without a market. Perpetual orders and positions stay in their own lists and never go through them.
- **Key check when connecting.** Atlas reads the key's rights (`/v5/user/query-api`). A key that can **withdraw** or transfer is refused for LIVE perpetuals; contract rights for orders and positions are required. It
  shows when the key runs out. Whether USDC perpetuals also need the `Options` right isn't clear from the docs [S16]: **[D]**.
- **Not in the new Windows app** (`atlas-win`) until R10-R15 is closed.

### Tests

- **`tools/perp-fixtures.json`**: orders, accounts and markets with the expected answer, words included; used by Rust and, through the bridge, by both apps.
- **Generated tests**, with any garbage in any field. These always hold: no opening without a stop; a close is always reduce-only and never larger than the position; the stop is at most half way; the
  loss shown is never below the sums of §3.1; a yes never sends other numbers; nothing opens while an order is unresolved or trading is stopped.
- **A made-up exchange** in Rust with its own clock, book, positions, funding, tiers and stops. It keeps its own accounts, so a test compares what Atlas *believes* with what *is*. At **every** step it can:

| Trouble | Must end as |
|---|---|
| Answer lost before or after the order arrived; 5xx; unreadable; "duplicate id" | One position at most, known or reported as unknown |
| Partial fill, no fill, fill after the first look | Stop covers exactly what filled |
| Stop missing, refused, at another price, by another trigger | Put right or closed |
| Price jumps past the stop | Real loss told; totals right |
| Price jumps past liquidation; partial liquidation; forced reduction (ADL) | Recognised; no more that day |
| Stop fires while a close is on its way | Flat, never a short |
| The stop's market order only fills partly | The rest is closed |
| Atlas killed between any two steps | Picked up at start, nothing sent twice |
| Both devices at once; he trades by hand in Bybit's app meanwhile | Totals right, his own orders untouched |
| Leverage or margin mode changed behind Atlas's back; funding eats margin | Seen; refused or warned |
| History empty after a restart; cancelled orders left out | "Unknown", never "didn't happen" |

"Killed at every step" and "lost at every step" run through **all** steps by machine, not a chosen few.

## 9. Practice first, then his own switch

The LIVE switch stays locked, saying what is missing, until Atlas has **recorded** this on the demo account, with the Rust flow it will use:

1. 20 full round trips (opened and closed) over at least 14 days, longs and shorts, each in USDT; and 5 in USDC if he wants USDC.
2. The stop proven after every fill, and at least 3 stops that really fired at Bybit, one of them with Atlas closed on both devices.
3. A stop removed by hand in Bybit's demo app, noticed and handled.
4. One partial close, one close from the other device, one Stop All with a position open where its stop stayed.
5. A position held through a funding payment, its amount compared with the estimate.
6. Atlas closed by force with a position open, and right again after the start.
7. The liquidation estimate within 0.5% of Bybit's at two leverages, for a long and a short.
8. No order left unresolved, and no difference between Atlas's numbers and Bybit's that isn't explained.

Then a switch appears in Me → Trading. **Only his tap on that device turns it on**, behind a warning the system itself draws (as pre-approval has today). A new version that changes the sums or the
sequence locks it again until the 20 round trips are repeated; changes to looks or words don't. The **first 10 LIVE trades** can't go above the LIVE defaults of §3.2, whatever he set.

**What practice can't prove:** how a stop fills in a real crash, lost answers, and liquidation at his limits. The first needs small real trades; the others are what the made-up exchange is for.

## 10. The steps

Each is one branch, reviewed before the next. Nothing reaches his devices switched on until step 8.

| # | Step | Done when | What could go wrong |
|---|---|---|---|
| 0 | **Can he use it at all?** He looks for perpetuals in his Bybit app; Atlas's connection is tried from both devices | Known, in writing | It's blocked or not offered. Then this waits, or another way is chosen (§11) |
| 1 | **Facts on demo, by hand**, with a demo key he makes: every [D], and recorded answers with nothing private in them | Each [D] has a recorded answer | Demo differs from the docs. An attached stop isn't taken: stop (§3.3) |
| 2 | **Sums and limits** in Rust (`perp.rs`), fixtures, generated tests, code list | Checked by hand against step 1 | Percent taken for a fraction; a sign wrong for shorts; an estimate that's too kind |
| 3 | **Made-up exchange**, with no Atlas code in it | It reproduces step 1's recordings | It shares a mistake with Atlas, so both agree and both are wrong. Recordings guard against that |
| 4 | **Reading** in both apps: positions, stops, liquidation, funding. Nothing can be sent | The page matches Bybit's | Spot and perpetual `BTCUSDT` mixed up; a second page of results missed |
| 5 | **The flow** in Rust against the made-up exchange: open, prove, close | Every trouble in §8 at every step | A path that waits for ever; a lost answer read as "no" |
| 6 | **PAPER opens and closes** on the PC, then the phone, with the last look and the card | §9's list begins | The body changed between Rust and signing; Android pausing Atlas in the middle |
| 7 | **Watching and stopping**: missing stop, Stop All, Close All, the other device, restart | Each tried on demo | Fighting his own hand; cancelling a stop |
| 8 | **LIVE switch**, key check, first-10 limit | §9 complete, its own review, his tap | A way round the lock; old settings switching it on |
| 9 | Later, one at a time: resting entry orders, adding, moving stops, perpetuals plans | Each with its own design note | A resting order fills while nobody checks; adding moves liquidation towards the stop |

## 11. Other ways, later

From general knowledge except where a source is given; none is checked for Nigeria.

- **Micro Bitcoin and Ether futures at his prop firm (ProjectX): the simplest.** Atlas already trades that connection, with stops attached, and Topstep's help pages list both products, with restrictions to read first [O1].
  They're dated futures rather than perpetuals, sized 0.1 coin each, and the firm's own loss rules apply.
- **Hyperliquid.** Its API has reduce-only, mark-based liquidation, attached stop and target orders, isolated margin and order ids of your own [O2], so this design would carry over well.
  It signs with a wallet key instead of an API key and has no company to call, so keeping that key safe is a new job.
- **Kraken Futures.** A long-standing API with a demo environment and reduce-only orders, close to this design. Its documentation couldn't be read from here, and attached stops and access from Nigeria need checking.
- **OKX.** Its swaps offer isolated margin, attached stops and demo trading much like Bybit's, so most of the code would carry over. It pulled back from Nigeria in 2024, as far as I know, so check that before anything else.
- **Binance.** The API is close too, with the deepest markets. Its dispute with Nigeria makes it the least likely choice.

## 12. Sources, and what couldn't be confirmed

Everything was read on **2027-01-02**. **`bybit-exchange.github.io`, `www.bybit.com` and `api.bybit.com` can't be reached from this network**, so the documentation was read in its own source, in Bybit's GitHub repository
[bybit-exchange/docs](https://github.com/bybit-exchange/docs) at commit `7ab80c8` (2026-12-31). Paths below are under `docs/v5/`.

S1 `account/set-margin-mode`, `acct-mode` ("the margin mode has become the account dimension") · S2 `error` 182021 · S3 `enum` · S4 `order/create-order` · S5 `error` · S6 `position/trading-stop` · S7 `position/position` ·
S8 `market/risk-limit` · S9 `position/leverage` · S10 `market/instrument` · S11 `market/tickers`, `market/history-fund-rate` · S12 `account/fee-rate` · S13 `market/order-price-limit` · S14 `demo` ·
S15 `order/pre-check-order` · S16 `user/apikey-info` · S17 `user/create-subuid-apikey` (said there of subaccount keys) · S18 `rate-limit/rate-limit` · S19 `order/open-order` · S20 `order/order-list` · S21 `guide` · S22 `order/cancel-all`

Help centre, **seen only as extracts in search results**, to be read in full in step 1:
H1 [trading rules and liquidation](https://www.bybit.com/en/help-center/article/UTA-Trading-Rules-Liquidation-Process), [new margin calculation](https://www.bybit.com/en/help-center/article/Understanding-the-Adjustment-and-Impact-of-the-New-Margin-Calculation) ·
H2 [funding fee](https://www.bybit.com/en/help-center/article/Funding-fee-calculation) · H3 [fees](https://www.bybit.com/en/help-center/article/Perpetual-Futures-Contract-Fees-Explained)

Others: O1 [Topstep products](https://help.topstep.com/en/articles/8284206-when-and-what-products-can-i-trade) (search extract) · O2 [Hyperliquid exchange endpoint](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/exchange-endpoint)
(order fields read; "mark-based liquidation" is from memory)

### Nigeria: can he use it?

| | What I found | How sure |
|---|---|---|
| Bybit's list of countries it doesn't serve | The [official page](https://www.bybit.com/en/help-center/article/Service-Restricted-Countries) couldn't be opened. Search extracts of it, and the third-party copies I saw, name the US, mainland China, Hong Kong, Singapore, Canada, North Korea, Cuba, Iran and others. **None names Nigeria** | Fairly sure for the service in general; **not confirmed from the page itself** |
| Perpetuals in particular | No statement by Bybit about Nigeria found, either way. Its API can answer "product not available in your region" (110132), so such limits exist | **Not known.** His own account shows it |
| Bybit's API guide (N1) | Says addresses in the US and mainland China are blocked; names special sites for other countries, not for Nigeria | Sure: read directly |
| Connection from this laptop | Four Bybit addresses didn't resolve; Kraken, OKX, the SEC and others did | Sure for today and this network. Cause unproven |
| The block | Press reports: in February 2024 the telecom regulator (NCC) told providers to block exchanges, with Bybit named; in October 2025 several were still offline (N2, extracts only) | Likely still applies to some providers; no regulator's page found |
| SEC Nigeria, digital assets | **Draft rules**, read directly (N3): they cover anyone serving persons resident in Nigeria, require registration, and bar exchanges from offering perpetual swaps without prior approval. Law-firm summaries date them to 20 August 2026 and say they're not in force | Sure about the text; status as of September 2026 reports |
| SEC Nigeria, CFDs | Draft of 1 September 2026 with a 1:2 cap for crypto CFDs, as the press reports it (N4) | Fairly sure. Whether it would cover perpetuals: not known |
| Licence | Third-party guides say Bybit has no licence from Nigeria's SEC. I found no regulator page saying so | Fairly sure |

The drafts speak to companies offering the service; I saw nothing in the parts I read about a person who uses one. That is my reading, not legal advice. If it matters to him, a Nigerian lawyer should answer it.

N1 `guide` in the repository above · N2 [TechCabal, 2025-10-30](https://techcabal.com/2025/10/30/despite-pro-crypto-moves-major-exchanges-remain-offline-in-nigeria/) ·
N3 [SEC Nigeria, proposed rules (PDF)](https://sec.gov.ng/documents/1503/Proposed_Rules_on_Digital_and_Virtual_Asset_Operations_Custody_and_Markets.pdf), with [Aluko & Oyebode's note](https://aluko-oyebode.com/wp-content/uploads/2026/09/Nigeria-Digital-Asset-Regulatory-Reset.pdf) ·
N4 [Finance Magnates](https://www.financemagnates.com/forex/nigeria-axes-binary-options-in-new-fx-and-cfd-rules/) (extract), [the SEC's PDF](https://sec.gov.ng/documents/1512/Proposed_Rules_on_Online_Forex_Contract_for_Difference_CFD.pdf) (not read)

### Still open, all for step 1

An attached stop on a fill-or-cancel limit order, and on a partial fill · the exact liquidation formula · the unit of the maintenance rate for linear contracts · which key right USDC perpetuals need ·
whether a stop's own closing order is held to the price band · whether a tiny rest can always be closed · the smallest sizes for BTC and ETH, which may not fit the $200 limit · whether subaccounts have their own margin mode · how demo fills are made.

## 13. Questions only he can answer

1. **Does your Bybit account offer you perpetuals, and does Bybit open on your network without tricks?** *Default: nothing past step 0 is built until both are yes. Atlas won't add a way round a block.*
2. **A separate Bybit subaccount for this, holding only what you're ready to risk?** *Default: yes.*
3. **Are the LIVE limits right to begin with?** $5 lost at the stop per trade, $10 a day, $200 position, 2x leverage, one position. *Default: these. You can change them later, leverage up to 5x.*
4. **Which device may open LIVE perpetuals first?** The other can always look, close and stop. *Default: the PC.*
5. **If a stop vanishes later, should Atlas put back the one you approved?** You might have removed it yourself. *Default: yes, at once, and it tells you, with a "Leave It Off" button.*
6. **Is the practice bar right?** 20 round trips over at least 14 days before LIVE unlocks. *Default: yes.*
