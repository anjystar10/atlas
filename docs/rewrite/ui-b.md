# Desktop screens B: Bots, Trade, Link, Projects, Email (R8)

Branch `rewrite-ui-b`, from `rewrite-p7` (the shell). Board item R8. Brief: the main session's message to R8,
`docs/process/REWRITE-SWARM.md` (general part, section p7), the screen contract in `docs/rewrite/phase-7.md`
("Screens").

Owned files (nothing else is edited here):

- `rust/crates/atlas-win/ui/screens/{bots,trade,link,projects,email}*`
- `rust/crates/atlas-win/src/screens/{bots,trade,link,projects,email}*`
- `docs/rewrite/ui-b.md` (this file) and its pictures in `docs/rewrite/ui-b/`

## What was built

Work in progress (see "Not done / Next").

Every screen has the same shape, so each one can be tested without a window and switched to the real crates in
wave 2 without touching its UI:

| Piece | Where | What it does |
|---|---|---|
| The service trait | `src/screens/<id>/<service>.rs` | What the screen asks of the core (`TradeDesk`, `Mail`, …), plain owned data in and out. Screen-local until `services.rs` carries it (Requests below). |
| A stand-in | `src/screens/<id>/mock.rs` | Behaves like today's PC app where the screen can see it; sends nothing anywhere. |
| The model | `src/screens/<id>/model.rs` | All the screen's logic: which sheet is open, what it starts with, what you typed turned into a request, the answer turned into words. No Slint types; unit-tested. |
| The glue | `src/screens/<id>.rs` | Implements the shell's `Screen` trait: copies the model's `View` into `<Id>Data`, connects `<Id>Data`'s callbacks to the model. |
| The look | `ui/screens/<id>.slint` | `<Id>Screen` and `<Id>Data`, drawn from the shell's kit plus `bots_kit.slint`. |

`ui/screens/bots_kit.slint` holds the parts the five screens share that the shell's kit doesn't have yet (card with
padding, tag, meter, status dot, avatar, badge, list row, multi-line field, secret field, choice chips, checkbox, the
sheet dialog, the breathing clock).

- **Trade** (Me → Trading): the accounts card (LIVE / PAPER tags, broker and limits lines, Pre-Approve, Limits,
  Edit), Connect an Account, Stop All Trading / Turn Trading Back On; sheets for an account (Bybit or ProjectX,
  Check, the firm's accounts to pick), limits, pre-approved LIVE trades and the stop; and the confirm sheet for the
  questions only your tap answers (make it LIVE, turn trading back on, pre-approve).
- **Email** (Me → Email): not connected / connected / read in the browser, Check Again, Change, Remove; the Connect
  sheet with the folded server settings.

## Proof

Not yet complete. Unit tests (`cargo test -p atlas-win screens::`): the Trade model (13 tests: words on the page,
keys never printed or recorded, LIVE waits for a tap and "no" keeps it paper, a stray click answers a confirm "no",
the broker of an existing account can't change, limits round trip, stop then resume, pre-approve on and off) and the
Email model (7 tests).

## Measurements

Not yet.

## Decisions (dated)

- 2026-12-21: each screen is model + glue + look, with the model free of Slint types, so the screen logic is
  tested by `cargo test` on a machine without a display (CI) and the glue stays a few lines per property.
- 2026-12-21: the questions that today's PC app asks in a native dialog the page can't answer (make an account LIVE,
  turn trading back on, pre-approve LIVE trades) come back from the trading core as `Outcome::Confirm` with a
  ticket, and only a tap on the confirm sheet answers it. Closing that sheet by Esc or a click outside answers "no",
  so the core is never left holding an open question. Clicking outside a sheet is `dismiss`, never the secondary
  button (Pre-Approve's secondary is "Turn Off").
- 2026-12-21: secret fields (broker keys, the app password) are `input-type: password`, live in the window only
  while their sheet is open, and are emptied as soon as they've been handed to the service or the sheet closes.
  In Rust they travel as types whose `Debug` prints `[redacted]`.
- 2026-12-21: Bybit's API key is a hidden field too (today's PC app shows it in clear); only the secret was hidden
  before. The ProjectX username stays an ordinary field in look, but is emptied like the keys.

## New concepts (for CONCEPTS.md)

To write: a view model (the screen's state as plain data, turned into pixels by a thin layer); a ticket for a
question only the user may answer.

## Changelog notes

Not yet.

## Requests from R8 (to R5 / p7)

1. **Service traits in `services.rs`.** The contract names `Trade`, `Projects` and `Mail` in `Services`; they aren't
   there at c1de189. Please adopt the screen-local traits as they are (or tell me yours and I'll move to them):
   `src/screens/trade/desk.rs` (`TradeDesk`), `src/screens/email/mail.rs` (`Mail`), and the ones for Link, Projects
   and the Bots page as they land. Until then each screen builds its own stand-in in `screen()`.
2. **Events.** `Event::All` (the contract's) plus one per service so a screen re-reads only what changed:
   `Event::Trade` (the stop switch from the tray or another device, an account checked), `Event::Mail`,
   `Event::Projects`, and the Bots page's conversations (`Event::Jobs` covers missions; threads need one too).
3. **Kit.** Please consider taking `bots_kit.slint`'s parts into `../shell/kit.slint` (the sheet especially: every
   screen with a dialog needs one); I'll switch my imports and delete mine.
4. **Toasts.** The screens call `Shell.toast(text)` (Slint) / `invoke_toast` (Rust); the shell owns showing it.
5. **UI Automation (R10).** The confirm sheets are now inside Atlas's own window (today they are native dialogs the
   page can't answer). Atlas's PC control must never click in Atlas's own window, or a bot could answer its own
   approval. Please make that a rule in the UI Automation layer.

## Not done / Next

1. Link, Projects and Bots screens (same shape as Trade and Email).
2. Screenshots: my stand-in harness renders the screens now (the shell at c1de189 doesn't compile yet); once the
   shell's `--screenshots` mode exists, add screens B to it. Electron reference shots of the same states.
3. Read REVIEW.md section R8 before each checkpoint.
