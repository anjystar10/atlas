# The new Windows app, joined and repaired (branch `rewrite-win`)

Made from `rewrite-p7-int` `728ca18` (which holds `rewrite-p7`), with `rewrite-ui-a` `1a99d17`, `rewrite-ui-b` `7c972b1`
and `v125` `ddd9cf0` merged in. Findings: `REVIEW.md` on `rewrite-review`, sections R10, P7, R8 and UIA.

**Hard rule: this app handles no real approvals until a reviewer has closed R10-R15. Everything is on stand-in data.**

## What was built

| Finding | Where | What |
|---|---|---|
| R10-R15 | `src/presses.rs` | Windows says where each press was; winit drops it and Slint uses the pointer's last known place. A message hook now moves the pointer to the press's own place first |
| P7-R8 | `src/rows.rs`, `app.rs` | the HUD's cards are one list for the life of the window and change row by row, so a button can't vanish between press and release |
| P7-R9, R25-R1 to R25-R5 | `src/steady.rs`, `src/onscreen.rs`, `YesArea` in `ui/shell/widgets.slint`, the `yes` marks in `src/gate.rs` | the one way to answer (below) |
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

### The one way to answer

Every button that answers a request, a question or gives something away is a `YesArea` (as `YesBtn`, `NoBtn`, ALLOW, DENY, a
sheet's two buttons, the switches on the Link page). Its `key` names what it answers, the request's own id included.

- **A yes is judged at the moment the mouse went down**: that button, with that key, had been drawn on the screen, in the same
  place, for 700 ms. Windows writes the time of each press on its message; X11's time is dropped by the toolkit, so there the
  earliest moment the press can have been made is used. A freeze can only make a press too early, never calm. Holding the
  button doesn't help, and the second click of two never counts.
- **On the screen** means the system says so: ten times a second the button asks which window is at its middle and at 16
  points of its card, so the request's words must be visible too. Moving or resizing the window, hiding or covering it starts
  the wait again.
- **A no** needs no waiting, but answers only the request it was pressed on.
- **Nothing goes round it.** In `guarded!` blocks, what says yes is marked `yes`: the gate lets it through only while an
  accepted press on that button is being handled, and only for what the button's key names (`for (request)`). A new button
  that calls such a method directly, or whose key names something else, does nothing and says so.
  A test fails when a service method whose name says yes (`approve`, `allow…`, `confirm`, `resume`, `carry_on`, `answer`,
  `give…`, `grant…`…) isn't marked `yes`.
- Carry On, Resume, an answer to a bot's question, "Let … Control This PC", Share My AI Keys, giving a bot Act, switching a
  trigger on, pre-approving and turning trading back on all go that way. Carry On names the step, an answer the question;
  words begun before the question changed are held back once ("Read it, then send").
- Lists with buttons change row by row (`rows.rs`), so a page update takes no press away; Stop never moves or is made anew.
- Keys: Tab comes to DENY before ALLOW; in the HUD only Enter presses them, and the focus goes back to the window after.

Limits: on Wayland no program can learn what lies over it, so a covering window isn't noticed there. X11 has no time on a
press here, only the bound above.

**Towards the approved look** (the review's list, steps 1 to 4, not the Mind's drawing):

- Atlas Indigo and Onest; gold (`Theme.need`) only for what needs you; the approved light behind the page. The reading
  fonts are made from Onest (`chat/fonts/make_reading_fonts.py`, which now needs nothing installed).
- **Home** (`ui/screens/home.slint`, `src/screens/home.rs`) and **Chat** are two pages; the menu is Home, Chat, Bots, Log,
  Me, with the HUD button at the top right. The order of Home's list is the shared rule `atlas_rules::home`.
- **The Mind's data and shape** in Rust: `atlas_rules::mind`. `tools/mind-fixtures.json` is written by the PC's own
  JavaScript (`desktop/test/make-mind-fixtures.mjs`); `rust.yml` fails if either side changes alone.
- Home shows the orb where the Mind goes, with the six parts and their true counts around it.

## Proof

- `tests/gate_app.rs`: the real app, real mouse events (below).
- `tests/ui.rs`: the real window on Slint's test backend: presses held through a refresh, typing to a bot, sheets.
- `steady.rs`, `rows.rs`: unit tests.

## The click test (R10-R15)

`tests/gate_app.rs`, `Driver::count`: the real app, real mouse events, 300 clicks at ALLOW and 300 at DENY with no second
tries, then the same with each press held for 150 ms. Before each click the pointer rests on the *other* button.

| | ALLOW, quick | DENY, quick | ALLOW, held | DENY, held |
|---|---|---|---|---|
| Before, Linux (`1a8ec85`, run 51479877248) | 0 wrong, 0 lost | 0 wrong, 0 lost | **49 lost** | **41 lost** |
| Before, Windows (same run) | **297 wrong**, 0 lost | **298 wrong**, 2 lost | **296 lost** | **299 lost** |
| After, Linux (`2c89a979`, run 51489602324) | 0 wrong, 0 lost | 0 wrong, 0 lost | 0 lost | 0 lost |
| After, Windows (same run) | 0 wrong, 0 lost | 0 wrong, 0 lost | 0 lost | 0 lost |

On Windows the old app went by the pointer's last known place nearly every time a program had moved it: a click on DENY
counted for ALLOW, and the other way round. (Held presses are lost instead: pressed on one button, released on the
other.) With a real mouse Windows sends the move first, so this needs a pointer moved by software: remote desktop, a shared
mouse, "snap to the default button".

### The hostile cases (R25-R1 to R5)

The reviewer's cases, kept in `tests/gate_app.rs`. Runs 52410993657 (`e7afa91`) and 52415176524 (`9dc8d5f`, the final code), the same on Windows and Linux:

| Case | What happened |
|---|---|
| 300 clicks each at ALLOW and DENY, quick and held 150 ms | 1,200 right, 0 wrong, 0 lost |
| A second click on the next request, app busy 0, 750, 800, 850, 1500 ms | the first counts, the second doesn't |
| Pressed too early, then held 100, 700, 1000 ms | nothing |
| The window jumps or changes size just before the click | nothing |
| Another window over the button, over the words, or gone for 60 ms | nothing |
| DENY held while its request changes, or while the card above goes | nothing answered |
| Enter 150 ms after a new request, app busy 0 and 800 ms | nothing |
| 60 finger taps at each button (Windows) | all counted |
| A new request swapped in under the pointer (Linux) | 10 clicks reached Atlas, 0 approved |

Windows never lets made-up input approve, so there "counts" means that the button's rule let the press through and the gate
then refused it as made up. No test on Windows shows a yes arriving.

## Measuring on the laptop (P7-R2), later, not while he works

```
powershell -ExecutionPolicy Bypass -File rust\crates\atlas-win\ci\measure-laptop.ps1 <path to atlas.exe>
```

Six runs of 60 s with Atlas's window in view. It says which runs don't count.

What it said on CI's **simulated** chip, 12 s a run (run 51585565070; not his laptop's figures):

| | MB committed after 1 s, halfway, at the end | % of one core |
|---|---|---|
| graphics path, as it is | 169, 374, 380 | 351 |
| graphics path, less motion | 157, 154, 154 | 19 |
| graphics path, no rings | 160, 164, 164 | 355 |
| processor, as it is | 13, 13, 13 | 49 |
| processor, less motion | 12, 11, 11 | 1 |
| processor, no rings | 11, 12, 12 | 44 |

So the rings are what makes the graphics path's memory climb, as the review suspected; without them it still holds about
160 MB, twice the target. Whether a real chip does the same is for the laptop to say.

**The rings' growth is stopped.** Each frame drew new outlines, and the graphics path keeps data for every outline it meets
(branch `win-rings-exp`, run 51677686386: 164 to 647 MB in 16 s; one fixed circle, only turned and scaled: 171 to 178). The
rings now use a fixed set of shapes. Same simulated chip, 20 s a run (run 52410993715, `e7afa91`):

| | MB committed after 1 s, halfway, at the end | % of one core |
|---|---|---|
| graphics path, as it is | 164, 182, 182 | 356 |
| graphics path, less motion | 157, 154, 155 | 17 |
| graphics path, no rings | 158, 168, 169 | 356 |
| processor, as it is | 12, 12, 12 | 47 |
| processor, less motion | 12, 11, 11 | 0 |
| processor, no rings | 12, 14, 12 | 37 |

The final code (`9dc8d5f`, run 52415176472) gave 168, 181, 183 as it is. CI fails when memory grows by more than 40 MB in a run. 20 s can't rule out a slow leak, and the graphics path still holds
twice the 80 MB target.

## Not done / Next

(Compile check failed once on the notes-only commit `6715e37`, run 52419740255: in the Electron test `selfapprove.win` Windows
kept the test's own second window behind. The same commit passed on a second run; the fix from `rewrite-013`, `957dc75c`, is
in here too.)

1. A second reviewer has to confirm R25-R1 to R5, and with them R10-R15, before any real approval goes near this app.
   After that, ten clicks with King Anjy's own hand (R25-R6): no test on Windows can show a yes arriving.
2. P7-R2 stays open until `measure-laptop.ps1` has run on his laptop, with his OK, for both renderers. The default renderer
   is unchanged until then.
3. When real bots are connected, `atlas-agents` itself has to refuse an answer to a request, question or step that has passed.
4. Never tried: two screens with different scales, a screen reader, a real touch screen. Wayland doesn't tell an app what
   covers it, so there a covering window isn't noticed; on Windows, neither is an overlay that lets clicks through.
5. Sheet, Tag, SecretField and the yes button are shared now; the two screens' kits still have doubles of smaller parts (a
   text area, choice chips, full-width buttons).
6. The Mind's drawing, the HUD on the Mind, the small Mind, the other pages in the new style (the review's steps 5 to 8).
