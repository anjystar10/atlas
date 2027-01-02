# Desktop screens B: Bots, Trade, Link, Projects, Email (R8)

Branch `rewrite-ui-b`, from `rewrite-p7` (the shell). Board item R8. Brief: the main session's message to R8,
`docs/process/REWRITE-SWARM.md` (general part, section p7), the screen contract in `docs/rewrite/phase-7.md`
("Screens").

Owned files (nothing else is edited here):

- `rust/crates/atlas-win/ui/screens/{bots,trade,link,projects,email}*`
- `rust/crates/atlas-win/src/screens/{bots,trade,link,projects,email}*`
- `docs/rewrite/ui-b.md` (this file) and its pictures in `docs/rewrite/ui-b/`

## What was built

All five screens, on stand-ins (see "Not done / Next" for what wave 2 plugs in).

Every screen has the same shape, so each one can be tested without a window and switched to the real crates in
wave 2 without touching its UI:

| Piece | Where | What it does |
|---|---|---|
| The service trait | `src/screens/<id>/<service>.rs` | What the screen asks of the core (`TradeDesk`, `Mail`, …), plain owned data in and out. Screen-local until `services.rs` carries it (Requests below). |
| A stand-in | `src/screens/<id>/mock.rs` | Behaves like today's PC app where the screen can see it; sends nothing anywhere. |
| The model | `src/screens/<id>/model.rs` | All the screen's logic: which sheet is open, what it starts with, what you typed turned into a request, the answer turned into words. No Slint types; unit-tested. |
| The glue | `src/screens/<id>.rs` | Implements the shell's `Screen` trait: copies the model's `View` into `<Id>Data`, connects `<Id>Data`'s callbacks to the model. |
| The look | `ui/screens/<id>.slint` | `<Id>Screen` and `<Id>Data`, drawn from the shell's kit plus `bots/kit.slint`. |

`ui/screens/bots/kit.slint` holds the parts the five screens share that the shell's kit doesn't have yet (card with
padding, tag, meter, status dot, avatar, badge, list row, multi-line field, secret field, choice chips, checkbox, the
sheet dialog, the breathing clock).

- **Trade** (Me → Trading): the accounts card (LIVE / PAPER tags, broker and limits lines, Pre-Approve, Limits,
  Edit), Connect an Account, Stop All Trading / Turn Trading Back On; sheets for an account (Bybit or ProjectX,
  Check, the firm's accounts to pick), limits, pre-approved LIVE trades and the stop; and the confirm sheet for the
  questions only your tap answers (make it LIVE, turn trading back on, pre-approve).
- **Email** (Me → Email): not connected / connected / read in the browser, Check Again, Change, Remove; the Connect
  sheet with the folded server settings.
- **Link** (Me → Your Devices): not linked (code field, Link, Start a New Link Here Instead) / linked (how syncing
  stands in the PC app's words, the other devices, the code with Copy Code, Share My AI Keys, Sync Now, Unlink); and
  Control Across Devices (each device online or when seen, Control Phone, "Let … Control This PC", what was sent to
  the phone, This PC's Name). Unlink and the name are sheets.
- **Projects** (Bots → Projects): new, since today's app has only the `project_*` tools. The list (status tag,
  stack, when, goal), the developer tools found on this PC, and a project's page: goal, stack, folder, last check,
  Open Folder / Open in VS Code / Start or Stop App / Check / Zip to the Library, what happened (newest first),
  Delete Project (asks first).
- **Bots**: the list (Atlas starred first with the orb, bots with status dots that breathe while working, "its job ·
  Working", the last message, unread or waiting-for-you badges; group chats with stacked avatars; Projects ›), a
  conversation (header with Stop / Work / Details or Sum Up / ⋯, your bubbles, notes, a bot's words, questions with
  the warm rule, approval cards with Deny / the wider OKs / Allow Once and "Only your tap here allows it", See its
  work ›; the composer with @mentions, Enter to send and "Start this as a separate task"), Details (its screen,
  routines and triggers with On/Off and ✕, Add a Trigger, skills, budget meter and presets, Give It More Today,
  memory, work, what it did lately, its job, Off / Look / Act per kind of tool, where it works, Edit Job / Pause /
  Duplicate / Delete), New Bot (ready-made bots, what it always asks, your own: icon, name, job, instructions,
  where, budget, access), New Group, a mission's page (now, stats, approval, question with an answer box, the
  closed-mid-step card, Pause / Resume / Stop, dry run, checker, agents, files, report, plan, what it did, cost,
  Remove From List), and the sheets (group settings, delete group, add a trigger, give more, delete a bot).

## Proof

- Unit tests (`cargo test -p atlas-win screens::`), each against the screen's stand-in: every page's words, sheets and
  Back; keys never printed or recorded; LIVE, resume and pre-approve wait for a tap; approvals answer only the
  request on the card; plus the three below.
- **Consent (REVIEW.md R8-R1, R2, R4).** A yes carries the ticket or request id its sheet or card was drawn with, and
  counts only once that has been on screen for 500 ms. So a double click, or a card that is out of date, answers
  nothing. Approve buttons, every sheet's yes and the switches that give something away ignore the accessibility
  tree's "invoke"; a click, or Tab then Enter / Space, still works. A program that fakes real mouse or key input is
  not stopped here: that is R10's rule (Requests 5).
- **The gate.** All five services are wrapped with the shell's gate; `src/screens/bots/guard.rs` decides on every
  method. Asks: approving, answering, posting, budget, access, triggers on, resuming, saving or duplicating a bot,
  deleting, everything on Trade except reading, "no" and stopping, linking and unlinking, letting a device in, sharing
  keys, running or deleting a project, connecting mail. Never asks: Deny, Cancel, Pause, turning something off, Stop,
  Stop All Trading. A refused call changes nothing and says nothing (the shell's notice does): the sheet, the typed
  text and the keys stay. Switches move only when the service has said yes, so a refusal never looks like a change.
- **How the closed gate is tested.** `Gate` has no test constructor, so the closed half runs against the real gate in
  a build without debug assertions, where `no_hooks::locked` always says yes:
  `cargo test -p atlas-win --lib --config 'profile.dev.package.atlas-win.debug-assertions=false'` (80 tests, passed
  2026-12-22). CI runs the open half, and `the_marks_are_pinned`: the
  word in front of every method, and each condition, is fixed, so weakening one fails the ordinary run (fixes R8-R6;
  shown by marking `approve` and `allow_control` as `reads`, `save` as `narrows` and `confirm` as `asks if (!yes)`: red each time).
- **No screenshot hook.** The `ATLAS_SCENE` variable (it could click buttons) is gone from every build; the suite gets
  its states from `Screen::scenes`. A test fails if one of these screens reads the environment.
- Pictures: `docs/rewrite/ui-b/electron/` (today's app, taken with `electron/r8.shots.js`) and
  `docs/rewrite/ui-b/slint/` (the new screens, from `atlas --screenshots` in a developer's build). In a release build
  the gate is closed until R10's branch is merged, so CI's pictures of states behind an approval (`trade-live`,
  `trade-connect-projectx`) stop one step earlier.
- Idle: nothing in screens B animates except the live dots' breath, a 66 ms Timer that runs only while a live dot is
  on the Bots page and `Motion.live && !Motion.reduce` (the window can be seen, motion allowed). Hidden: no timer
  runs, so no frames and no CPU from these screens.

## Measurements

The Bots page with live dots, this machine, debug build, Skia on the CPU: 22 ticks in 6 s while shown (about 4 % of one core); **0 ticks in 18 s once hidden**. RAM and first frame are the shell's (`phase-7.md`); CI measured them on this branch too (run 51017059100, green on Linux and Windows).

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
- 2026-12-21: the build script (R5) treats every `ui/screens/*.slint` as a screen, so the shared parts live in
  `ui/screens/bots/kit.slint` (a folder isn't scanned), and it loads `src/screens/<id>.rs` through `#[path]`, so
  each screen's own modules are declared with explicit `#[path = "<id>/<file>.rs"]`.
- 2026-12-21: the shell's placeholder traits for Trade, Projects and Mail (`services.rs`) only list things; the
  screens need what today's app does (connect, limits, confirm tickets, check, zip, delete…), so they keep their
  own traits (Requests 1).
- 2026-12-21: a bot's words are shown as plain reading text with markdown marks taken out; rich text is Not done.
- 2026-12-21: chips wrap by rows of a fixed count (Slint layouts don't wrap).
- 2026-12-22: opening the Trade page answers a question left up from before with "no". The core should also expire
  tickets, since a page that is left never comes back to answer.
- 2026-12-22: `Workshop::check` and opening a project ask the gate: they run or show a project's own code.
- 2026-12-21: Bybit's API key is a hidden field too (today's PC app shows it in clear); only the secret was hidden
  before. The ProjectX username stays an ordinary field in look, but is emptied like the keys.

## New concepts (for CONCEPTS.md)

To write: a view model (the screen's state as plain data, turned into pixels by a thin layer); a ticket for a
question only the user may answer.

## Changelog notes

The new PC app has its Bots, Trading, Your Devices, Projects and Email pages, with stand-in data for now. Projects is
a new page: what Atlas has built for you, whether its checks pass, and buttons to open, run, check, zip or delete it.

## Requests from R8 (to R5 / p7)

1. **Service traits in `services.rs`.** `Trade`, `Projects` and `Mail` there (e7f1409) only list things (mode,
   account, positions; projects; inboxes); the screens need what today's app does. Please adopt the screen-local traits as they are (or tell me yours and I'll move to them):
   `src/screens/trade/desk.rs` (`TradeDesk`), `src/screens/email/mail.rs` (`Mail`), `src/screens/link/devices.rs` (`Devices`, a
   superset of `Link`), `src/screens/projects/workshop.rs` (`Workshop`) and `src/screens/bots/crew.rs` (`Crew`, the
   Bots page; `Bots` stays for the HUD). Until then each screen builds its own stand-in in `screen()`.
2. **Events.** Done by R5 (`Event::Trade`, `Mail`, `Projects`) and used. The Bots page still rides on `Event::Jobs`;
   a conversation without a mission needs its own event in wave 2.
3. **Kit.** Please consider taking `bots/kit.slint`'s parts into `../shell/kit.slint` (the sheet especially: every
   screen with a dialog needs one); I'll switch my imports and delete mine.
4. **Toasts.** The screens call `Shell.toast(text)` (Slint) / `invoke_toast` (Rust); the shell owns showing it.
5. **UI Automation (R10).** Covered by the gate, once R10's `platform/gate.rs` is merged.
6. to 8. Done by R5: `Page` keeps its rows' height, `Screen::scenes`, `Shell.dim`. Used, except that these pages still
   have their own `ScrollPage` until the kits are merged.
9. **A closed gate for screens' tests.** Please add a `#[cfg(test)] pub(crate)` constructor to `Gate` that takes the
   lock, or a CI step with the command above, so CI runs the closed half too.
10. **HUD approvals.** `services::Bots::approve(job, allow)` answers whatever the job waits on now, the fault R8-R4
    found here. It should take the request's id too.

## Not done / Next

1. Rich text (markdown) in a bot's messages and reports.
2. The phone viewer (Control Phone opens it): needs Device Link's screen stream (wave 2).
3. Watch / Take Over a bot's browser, Save as Skill, the Library: wave 2 with `atlas-agents`.
4. Wave 2: implement the screens' traits on the real crates (`atlas-trade`, `atlas-sync`, `atlas-agents`, the mail
   and projects modules) and pass them in `screen()` instead of the stand-ins.
5. Read REVIEW.md section R8 before each checkpoint.
