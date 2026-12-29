# Rewrite phase 6: trading core in shadow mode (branch `rewrite-p6`)

The brief is `docs/process/REWRITE-SWARM.md` (section p6); the design is ARCHITECTURE.md §1 (`atlas-trade`), §2.5
(secrets) and §6's phase-6 row; the milestone is ROADMAP M6. Board item: R4 (`swarm-board`, restricted to Claude).

**Status: done for this wave (shadow).** Merged with 0.12.2 (`main`) and p2's `6954ef1`. "Not done / Next" at the bottom is what's left before Rust may execute.

## What was built

The shape, in one picture:

```
 Kotlin (executes, as today)                    Rust (decides, sends nothing)
 Trading.run(tool, args)                        atlas_trade::shadow::compare(record)
   ├─ reads Bybit / ProjectX ──► tape ──┐          ├─ Tape: answers Rust's reads from Kotlin's recorded replies
   ├─ TradeRules.check                   │          ├─ engine: the same tool flow as Trading.kt (pick, assess,
   ├─ sends the order ───────► tape ──┐  │          │   check, ask / refuse / send, close, cancel, stop, plan)
   └─ Res (what the model sees)       │  │          ├─ every order it would send is compared with the one Kotlin sent
        │                             ▼  ▼          └─ Report: matched, or each mismatch (field, Kotlin, Rust)
        └──── RustTrade.kt: one record per tool run ──► counted, mismatches kept in the Library
```

- **Sans-IO broker clients** (`bybit.rs`, `projectx.rs`): every Bybit V5 and ProjectX call `Trading.kt` makes, as
  request builders and reply readers that don't touch the network. The same code runs on the shadow's tape today and
  on a real transport later.
- **Reads only, by construction.** The crate's only transport trait (`Reads`) takes a `Read` (an enum of the read
  endpoints). An order is a `Mutation`: an inert value (which action, which body) that nothing in this build can turn
  into a request: no URL path of any order endpoint exists anywhere in the crate or in the shipped library.
- **The engine** (`engine.rs`): Trading.kt's tool flow ported line by line, with Android's `org.json` and Java's
  number rules (`jvm.rs`) so the same bytes give the same answer.
- **The shadow** (`tape.rs`, `shadow.rs`): Kotlin records each tool run (its reads and their replies, the orders it
  sent and their replies, the state before, its own decision); Rust replays the run on that tape and reports every
  difference. Nothing Rust computes can change what Kotlin does.

- **The phone's recorder** (`RustTrade.kt`, hooks in `Trading.kt`): on the run's own thread, after each reply, it
  notes the request (op, path, query or body, status, reply; for a ProjectX sign-in only `success`, `"[token]"`/`""`
  and the refusal's words), the state before, the clock, the order tag and Kotlin's decisions (`st`, `verdict`,
  `ticketIssued`, `counted`, `cancels`, `stops`, `plan`, `error`, the answer). When the run is over, one background
  thread hands the record to `trade_shadow`; differences go to `bot/Trading/trading-shadow.jsonl`, counts to
  `trading-shadow.json` (`RustTrade.status()` gives the line for Health). Every hook swallows and counts its own
  failures; `RustTrade.on = false` turns the recorder off.
- **FFI** (`atlas-ffi/src/p6.rs`): `trade_shadow(record) -> report` and `trade_shadow_stats()`. Nothing else: no keys,
  no network.

## Proof

All in `cargo test -p atlas-trade -p atlas-ffi` (Linux and Windows in `rust.yml`) and `testDebugUnitTest` (`check.yml`).

| What | Where | Result |
|---|---|---|
| `trade-fixtures` (the risk rule both apps share) | `atlas-rules/tests/trade.rs` (unchanged, phase 1) | every case, as before |
| 53 recorded Bybit / ProjectX replies: retCodes, 401/403/429, HTML 5xx, empty and truncated bodies, no connection, the 10002 clock retry, partial fills (`PartiallyFilled`, `fillVolume`), dust and unreadable values, `""`/`NaN` prices, an account that doesn't take a stop and target attached (nothing is sent, no second try) | `tools/trade-recorded.json` through `tests/recorded.rs` (Rust) **and** `TradeRecordedTest.kt` (Kotlin's own `Bybit`/`ProjectX`) | 53/53 in Rust and 53/53 in Kotlin |
| The shadow end to end: matching runs report nothing; a different order body, an order Rust would refuse, an uncounted unsure order, a wrong ticket are each reported under their field; records that could carry a credential (a header, a token, the sign-in request, a missing body, a newer format) are refused | `tests/shadow.rs` (12) | pass |
| **The phone's recorder with the real core**: `Trading.run` and the real broker classes trade against a stand-in for both exchanges (opens with stops, brackets, and an account that refuses them, LIVE approvals, refusals, partly filled orders, unreadable replies, closes, cancels, plans, stop-all); `RustTrade` records; its exact bytes go to `trade_shadow` in the library built from the same commit. Every altered order body, unsent order, flipped verdict and changed answer is reported. No fake key or session token is in any record or kept file, even when the exchange echoes it back | `RustTradeShadowTest.kt` (nothing committed as a fixture, so nothing to go stale) | 40 records: 0 refused, 0 different |
| Every money path fails closed: 3,000 fuzzed runs (garbage in any reply field, limits, arguments, state, tickets; the exchange's refusals) + 3,000 with one unreadable read; and a check that the fuzzer really reaches opens (234), closes (132), cancels (521), LIVE sends (115) | `tests/properties.rs` | pass |
| Rust can't place an order: every exchange path in the source is a read; one URL maker taking `&'static str`; `net.rs` never mentions an order; `MutOp` has no path; only the tape answers an order | `atlas-trade/tests/no_order_path.rs` (a planted order path makes it fail) | pass |
| …and in the built library's bytes: the read paths are there, no order path is (the host debug build CI tests; the arm64 release `.so` comes from the same source but isn't scanned itself) | `atlas-ffi/tests/p6_no_order_path.rs` (scans the built `libatlas_ffi.so` / `atlas_ffi.dll`) | pass |
| A stand-in exchange sees no order request, for order, cancel and stop on both brokers, through the real network transport | `net.rs` unit test | pass |
| Origins carry no path (`https://host/api/…#` refused) | `net.rs` unit test | pass |

## Measurements

- Test time: `cargo test -p atlas-trade` ≈ 16 s, nearly all of it the 6,000 property runs.
- The shadow's cost on the phone: one JSON record per deciding tool run (size and time not measured), compared on one background
  thread at minimum priority after Kotlin has answered; nothing on the trading path waits for it.
- The phone's `libatlas_ffi.so` for arm64 (p2's size-optimised profile; `rust.yml` against p2's `ff8d1b9`): 7,415,656
  bytes against 7,108,888, so phase 6 adds 306,768 bytes, 139,521 compressed.

## Decisions (dated)

### 2026-12-21: how the exchange secret crosses into Rust

**In this wave it doesn't cross at all.** The shadow needs no secret: Kotlin signs and sends exactly as today, and Rust
only sees the exchanges' replies. Kotlin's recorder never captures a request header (Bybit's key and signature,
ProjectX's bearer token) and never the ProjectX sign-in exchange as it is (its request carries the API key and its
reply the session token): only "it worked / it was refused, and the refusal's words". Rust refuses a record that
carries a header field or an unsanitised sign-in, and counts it.

**When Rust executes (a later wave, after the shadow period):** the secret crosses as **raw bytes through a typed
UniFFI constructor** into an `atlas_trade::Keys` value (`Secret<Vec<u8>>`: printed as `[redacted]`, never
serialisable, zeroed on drop), held behind a Rust object handle. Kotlin decrypts its Keystore-wrapped file, passes
the bytes, and zero-fills its own `ByteArray` straight after the call. Never a JSON string, never `rules_call`.

- Bybit: Rust signs (HMAC-SHA256 over the exposed bytes) and sends the signature header.
- ProjectX: the sign-in body (which must carry the key; that's the protocol) is built straight into a byte buffer
  owned by the request, never into a `String` or a log line.
- On Windows there is no Kotlin: the key comes from DPAPI straight into the same `Keys` type.

Rejected: (a) the secret inside a JSON argument (`rules_call`): JSON strings get copied, interned and logged, and
ARCHITECTURE §2.5 forbids it; (b) Rust asks Kotlin to sign through a callback: works for Bybit, but ProjectX's sign-in
needs the key in a body Rust would send, so Kotlin would have to own half the client, and the PC has no Kotlin; (c)
Rust reads the encrypted key file itself: the Android Keystore key can't be reached from Rust without JNI.

Cost: Kotlin still holds the secret as a `String` in its decrypted JSON (as today), and a Java `String` can't be
zeroed; that is unchanged by this phase.

### 2026-12-21: the shadow replays Kotlin's own replies (no second set of network calls)

Rust could read the exchange itself, but then it would see different prices than Kotlin did a few hundred
milliseconds earlier, and "0 differences over the shadow period" (ROADMAP M6) would be impossible to reach for
reasons that aren't bugs. It would also double the calls against Bybit's and ProjectX's rate limits and open a second
ProjectX session. So Kotlin records the replies it got and Rust's clients read them from that tape: same bytes in,
so any difference out is a real difference in behaviour.

### 2026-12-22: a key the exchange echoes back is masked in the whole record

The recorder never keeps a header or a sign-in body, but an exchange could quote a key in an error message, and these
keys have no recognisable shape for the scrubber. So the recorder asks each connection for its own secrets and replaces
them with `[secret]` everywhere in the record alike (both sides still read the same words). If masking fails, there is
no record: never an unmasked one. Records are also built off the trading thread now.

### 2026-12-22: "couldn't unlock the keys" is a refusal of its own

Since 0.12.2 (R12) Atlas tells keys that are missing from keys the Keystore couldn't open just then (kept, tried
again). The record says which, and Rust answers with the same words. Such a run is still compared (saying something
else, or sending anyway, is a difference), but it is counted as `keysLocked`: nothing was decided, so it neither adds
to the agreement count nor looks like a disagreement.

## New concepts (for CONCEPTS.md)

- **Shadow mode**: running a new implementation beside the old one on real inputs, comparing every answer, while only
  the old one acts.
- **Sans-IO**: protocol code that builds requests and reads replies but never touches the network itself, so the
  same code runs on a recorded tape, in tests and on a real connection.
- **By construction**: a guarantee that comes from what the code can express (there is no way to write the wrong
  thing) rather than from a switch that is turned off.

### 2026-12-21: an existing behaviour worth the user's attention (not changed: behaviour-preserving)

On a prop firm in "Position Brackets" mode, when the entry fills but its protective stop is refused, Atlas closes the
position at once and reports an error. That error isn't "unsure", so the order is **not counted** against today's
order limit (`Trading.send` counts only sent and unsure orders), although an entry did fill and was closed. The shadow
reproduces this exactly; changing it (counting it) is a product decision for the main session.

**No longer so since R26-R11:** the stop never goes as an order of its own. An account that doesn't take it attached gets no
order at all, and an order is counted before it goes out.

### 2026-12-21: closing orders with an unknown value

The shared risk rule lets an order that only closes a position through even when its value can't be worked out (an
exit is never blocked by an unreadable price). The fail-closed properties say so explicitly rather than treat it as
a hole.

## Changelog notes

- For the user: "Trading has a second brain watching. Every trading action Atlas takes is now also worked out by the
  new Rust core, which compares its answer with what Atlas did and keeps a count of any difference. It can't place
  orders itself; after a shadow period you choose (two weeks of demo by default), you decide whether it takes over."
- Abilities for Atlas: "I can tell you how the trading shadow is going (matched, differed, refused), and show the
  differences in Trading/trading-shadow.jsonl."

## Not done / Next

- [x] `atlas-trade`: jvm, wire, bybit, projectx, engine, tape, shadow, keys, net.
- [x] `tools/trade-recorded.json` through Rust and Kotlin (`TradeRecordedTest.kt`).
- [x] Property tests; no-order-path tests (source, library, stand-in exchange).
- [x] `atlas-ffi/src/p6.rs`, `RustTrade.kt`, hooks in `Trading.kt`.
- [ ] **Health**: show `RustTrade.status(ctx)` on the Health/about screen (one line; the UI isn't this phase's file).
- [x] The recorder and the core together (`RustTradeShadowTest.kt`): 40 real `Trading.run` runs, 0 refused, 0 different.
- [ ] **On a device**: a demo-account run of each tool with the shadow on, then read `trading-shadow.json` (not done
      here: no emulator flow drives trading). What only a device shows: Android's own `org.json` (the JVM test uses
      json.org's, which differs on null text), the Keystore, and the exchanges' live replies.
- [ ] Not ported (no money decision): `trade_quote`, `trade_history`, `trade_accounts`, `trade_account` text, and
      `Trading.test`. `net.rs` reads cover them; their text isn't compared.
- [ ] Known shadow blind spots, all rare, all reported as differences rather than hidden: two tool runs at once on
      the same account (each records its own "before" state); Android `org.json` leniency on non-JSON bodies
      (unquoted keys, octal literals) that serde refuses; a cut through an emoji in a 1,200-character plan summary.
- [ ] **Before Rust may send any order: the last look (R26-R8, R19-R5).** Right before an order goes out, `send` must look again
      at the stop switch and at the account and its limits as they are saved then, and count the order first, as
      `Trading.kt` does (`still` and `reserve`). The shadow sends nothing and only sees what Kotlin recorded, so it can't
      do this yet. The execution wave can't start without it, and without a test that turns the stop switch on between the
      check and the send.
- [ ] After the shadow period with 0 differences: the execution wave (typed `Keys` constructor in FFI, `Net` as the
      transport, orders sent by Rust behind a switch with Kotlin as the fallback; LIVE stays behind the user's tap).
