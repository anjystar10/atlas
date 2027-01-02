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
| R25-R7 | `src/presses.rs`, `platform/gate.rs` | a yes only from a press that Windows says a device made (below) |
| R25-R8 | `app.rs`, `YesArea` | getting the keyboard back starts the wait again; an answering button gives the focus up |
| ONE-R1 | `presses.rs`, `steady.rs`, `YesArea` | a yes by key counts only if your own Tab brought the keyboard to that button; otherwise the button gives it straight back |
| ONE-R5 | `src/written.rs`, `steady.rs`, `TextArea` in `bots/kit.slint` | an answer in words follows the same rule: your own click or Tab brought the keyboard to its box, and every letter is yours (below) |
| ONE-R7 | `services.rs` (`Whose`), `steady.rs` (`whose`), `chat.slint`, `hud.slint` | a message to Atlas says whose words it is; unless they are proven yours it goes, and is never a yes (below) |
| ONE-R8 | `YesArea.unproven`, `bots.slint` | an answer whose words aren't proven yours is shown on a card, "Send This as Your Answer?" |
| R25-R10, the rest | `onscreen.rs` | a dark display shows nothing: a request that came meanwhile has been seen by nobody, and the click that wakes it answers nothing |
| R25-R9 | `steady.rs`, `gate.rs`, `guard.rs`, `trade/desk.rs` | every yes names exactly what it answers |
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
- **Whose hand** (Windows, R25-R7): any program can post or send a window a message that looks like a click. Such a message
  isn't input, so it carries no "made up" mark. So the source of every press is read as it leaves the queue
  (`GetCurrentInputMessageSource`), and only "hardware" says yes, for the press *and* the release, once, and not within a
  second of a press that wasn't proven. Unknown is no yes. UI Automation's Invoke isn't input at all and never says yes.
- **Coming back** (R25-R8): when Atlas gets the keyboard back from another window, the wait starts again, for clicks too: the
  first click that brings Atlas forward doesn't allow anything. An answering button that had the focus has given it up.
- **An answer in words** (ONE-R5) can be a yes. Enter in its box counts only if your own click in the box or your own Tab brought the
  keyboard there; when Windows gives the keyboard back after another window, click in the box first. And however it is sent, with Enter or
  with Send, the words have to be yours: every change made by a key of yours, and by what that key writes. Your own Ctrl+V and your press on
  an @name count. Anything else (a draft Atlas brings back, dictation, the emoji panel, your Ctrl+Z bringing text back) makes it no answer until the box
  is empty. Dictation, emoji, the touch keyboard and programs that write Yoruba letters all look like another program, so he isn't left without a way (ONE-R8): the words
  come on a card, and his press on its yes button, after the usual 700 ms, sends exactly those. The card says what was asked, and a long answer has to have been in view to its end, without a gap, before
  the button counts (ONE-R9; so on every sheet with a yes). Page Down and the arrows turn it. An ordinary message, when no question waits, isn't held to this.
- **A message to Atlas** (ONE-R7) can be a yes as well. The chat's box and the HUD's line are followed like the answer boxes, and every message carries `Whose`: `Typed` only if
  every word and the press that sends it are yours (and, with Enter, you brought the keyboard there, by a press on TEXT or on an idea too), otherwise
  `Unproven`, which is what it is unless somebody says so. Ask Again is never yours. Nothing is refused: the message goes. Whether it is a yes is for the one rule of the phone and the PC,
  `atlas_rules::yes`, through `Whose::judge`; the service that answers for the chat has to ask it, and `yes::answers` for what it is a yes to.
- **A no** needs no waiting, but answers only the request it was pressed on.
- **Nothing goes round it.** In `guarded!` blocks, what says yes is marked `yes`: the gate lets it through only while an
  accepted press on that button is being handled, and only for exactly what the button `answers` (`for (request)`): the request,
  question, step, ticket, bot, bot/tool, bot/trigger, account or device. A new button that calls such a method directly, or
  answers something else, does nothing and says so. Asking for trading to be turned back on can only bring a question with a
  ticket: its type has no "done".
  A test fails when a service method whose name says yes (`approve`, `allow…`, `confirm`, `resume`, `carry_on`, `answer`,
  `give…`, `grant…`…) isn't marked `yes`.
- Carry On, Resume, an answer to a bot's question, "Let … Control This PC", Share My AI Keys, giving a bot Act, switching a
  trigger on, pre-approving and turning trading back on all go that way. Carry On names the step, an answer the question;
  words begun before the question changed are held back once ("Read it, then send").
- Lists with buttons change row by row (`rows.rs`), so a page update takes no press away; Stop never moves or is made anew.
- Keys: Tab comes to DENY before ALLOW; in the HUD only Enter presses them, and the focus goes back to the window after.

One limit of the keyboard's rule: if another program moves the keyboard to a box in the very pass of the event loop in which you press Tab, it
counts as your Tab. The words and the Enter still have to be yours, in a box you are looking at.

Limits: on Wayland no program can learn what lies over it, so a covering window isn't noticed there. X11 has no time on a
press here, only the bound above, and neither X11 nor Wayland says whose hand made a press. Windows counts programs with the
"UI access" right (signed, installed under Program Files; the on-screen keyboard is one) as hardware.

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

### Another program's presses, and coming back (R25-R7 to R10)

A second process does the pressing. Before: run 52610725116 (branch `win-r7-before`, `664c82e` with only the tests added).
After: run 52617135758 (`b11763e`), at 100 and 150 % on Windows, with every hostile case above still right.

| Case | Before | After |
|---|---|---|
| Posted click at ALLOW (`PostMessage`) | **allowed** | refused |
| Sent click at ALLOW (`SendMessage`), just after a click elsewhere | **allowed** | refused |
| Posted and sent Enter, the focus on ALLOW | **allowed** (the reviewer's run 52520797337; mine stopped before it) | refused |
| UI Automation's Invoke on ALLOW | (not reached) | nothing |
| Posted finger | Windows itself turns it away | the same |
| Any of them at DENY | counts | counts |
| Enter 60 ms after Atlas got the keyboard back, ALLOW had the focus | **allowed** (Linux) | nothing |
| Enter 1.5 s after that | nothing (it had been used up) | nothing: the focus is given up |

**The two cases that had stopped proving anything (ONE-R6)** reach ALLOW again, and the test fails if they don't:

- Enter with the focus on ALLOW: the test says for its own Tabs that they were his (`steady::pretend_brought`, which does nothing in a release build), so the Enter
  gets past the button's rule and is judged by whose it is.
- The keyboard asked for without a press: the toolkit turns that away by itself, which is why it never came. In this one case the test switches that off, so
  Atlas's own rule is what sends it back.

`atlas-one-win-fix-red2` (never merge) has those two rules off, and both cases fail there. `atlas-one-win-fix-red` (never merge) has ONE-R5's rule off, `atlas-one-win-hand-red` (never merge) ONE-R7's.

**No test can show the press that counts**: CI can't make hardware input. What it shows is that Windows' answer is there to be
read as a press leaves the queue (2 for made-up input, 0 for a posted message; hardware is 1).

**The calm clicks lost at 150 and 200 % (R25-R10)** were the test's own: it took a request away 40 ms after the click on it,
before an app drawing slow frames had read that click, so the click fell on a request that had just come and was rightly
dropped. The test now waits until the click has been read. CI runs the whole click test at 150 and 200 % on both systems, and
prints why any press was dropped. That run also showed that winit doesn't report a move on X11 without a window manager; the
rule now asks where the window is each time.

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

1. A second reviewer has to confirm R25-R7 to R10, and with them R10-R15, before any real approval goes near this app.
   After that, ten clicks with King Anjy's own hand (R25-R6), with the mouse, the touchpad and Enter, and one answer in words (Bots, Planner Bot; it always waits for one): no test on Windows can
   show a yes arriving. If Windows calls one of his devices something other than hardware, its yes is refused, and says so.
2. P7-R2 stays open until `measure-laptop.ps1` has run on his laptop, with his OK, for both renderers. The default renderer
   is unchanged until then.
3. When the real chat is connected, it has to ask `Whose::judge` and `yes::put` before a message allows anything. The stand-in allows nothing.
   **Today's PC app** (by reading): words he dictates, or a program writes for him, are no yes in its chat either, and it says so; he can press Allow on the card, or use his phone or his voice.
   An *answer* to a bot isn't passed on from the chat then; in the bot's own conversation his press on Send is enough, and there nobody asks who wrote the words.
4. When real bots are connected, `atlas-agents` itself has to refuse an answer to a request, question or step that has passed.
5. The sleeping screen (R25-R10) was tried with a pretended one: no test machine has a display that really goes dark. Windows' own word
   for it and X11's (DPMS) are asked; Wayland doesn't tell.
6. Never tried: two screens with different scales, a screen reader, a real touch screen. Wayland doesn't tell an app what
   covers it, so there a covering window isn't noticed; on Windows, neither is an overlay that lets clicks through.
7. Sheet, Tag, SecretField and the yes button are shared now; the two screens' kits still have doubles of smaller parts (a
   text area, choice chips, full-width buttons).
8. The Mind's drawing, the HUD on the Mind, the small Mind, the other pages in the new style (the review's steps 5 to 8).
