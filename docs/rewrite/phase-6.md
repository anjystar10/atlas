# Rewrite phase 6: trading core in shadow mode (branch `rewrite-p6`)

The brief is `docs/process/REWRITE-SWARM.md` (section p6); the design is ARCHITECTURE.md §1 (`atlas-trade`), §2.5
(secrets) and §6's phase-6 row; the milestone is ROADMAP M6. Board item: R4 (`swarm-board`, restricted to Claude).

**Status: in progress.** See "Not done / Next" at the bottom: it is kept current so a fresh agent can continue.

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

## Proof

_(filled in as the tests land)_

## Measurements

_(filled in as the tests land)_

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

## New concepts (for CONCEPTS.md)

- **Shadow mode**: running a new implementation beside the old one on real inputs, comparing every answer, while only
  the old one acts.
- **Sans-IO**: protocol code that builds requests and reads replies but never touches the network itself, so the
  same code runs on a recorded tape, in tests and on a real connection.
- **By construction**: a guarantee that comes from what the code can express (there is no way to write the wrong
  thing) rather than from a switch that is turned off.

## Changelog notes

_(filled in at the end)_

## Not done / Next

- [ ] `atlas-trade`: jvm, wire, bybit, projectx, engine, tape, shadow, keys, net (in that order).
- [ ] `tools/trade-recorded.json` (recorded exchange replies: errors, partial fills, garbage) through Rust and
      through Kotlin's brokers (`TradeRecordedTest.kt`).
- [ ] Property tests: every money path fails closed.
- [ ] No-order-path test: source scan, `libatlas_ffi` scan, stand-in exchange sees zero order requests.
- [ ] `atlas-ffi/src/p6.rs` (`trade_shadow`, `trade_shadow_stats`), `RustTrade.kt`, hooks in `Trading.kt`.
- [ ] CI green, REVIEW.md p6 answered, board R4 → review, `DONE` commit.
