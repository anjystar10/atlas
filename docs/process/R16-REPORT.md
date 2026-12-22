# Report: R16, the AI's clicks and typing never reach Atlas itself (for 0.12.3)

Branch `fix-self-approve` (from `main` fd0a7e8). Board row R16. Reviewer findings: `REVIEW.md` on `rewrite-review`,
section R16. Nothing was pushed to `main` or `v08`, no release build was dispatched, the live database wasn't touched,
and no version or `CHANGELOG.json` changed.

**Part two of 0.12.3's approval fixes is [R17-REPORT.md](R17-REPORT.md); its changelog notes go with these.**

**In one line:** in 0.12.2 both apps' AI could press Atlas's own buttons or type in its chat, so a page or email that
misled it could have answered an approval. That is closed for screen control on both devices. **Commands are still a
way around it, and need King Anjy's decision (§4).**

## 1. The audit: what was reachable in 0.12.2

An approval is given in three ways: a press on Approve/Allow (card, dialog, notification), a "yes" in Atlas's chat
(the newest message typed there counts as the user's own words), or a change to the autonomy level.

| Path from outside text to an approval | 0.12.2 | Now |
|---|---|---|
| **PC, bots:** click, type, press keys, scroll (`pc.js`) in Atlas's window, dialogs, orb or tray menu | **Real.** Clicks and most typing need no approval, and nothing looked at whose window it was. Reproduced on real Windows (§3) | Blocked, both sides |
| **PC, the chat's own AI**, and jobs sent from the phone | **Real**, the same tools | Blocked, same place |
| **PC, Ctrl+Shift+Space** pressed by the AI | **Real:** synthetic keys fire a global shortcut. It approves nothing itself, but brings Atlas forward, listening | Refused by name; does nothing while input is on its way |
| **PC, a yes typed or clicked in the chat's text by web content** | Already blocked: only text the user typed or said counts (`aware.heard`), and page scripts can't reach Atlas's page | Unchanged |
| **PC, bots' browser tools** | Already separate: they act inside the bot's own page only | Unchanged |
| **Phone, bots:** Atlas's own screens | Mostly blocked (`BotRules.ownScreenRefusal`), but not when an approved action ran later, not for scrolling, and it let everything through when the app in front was unknown | Blocked at the touch itself |
| **Phone, bots:** Approve buttons in the notification shade | Partly: buttons on a fixed list asked the user first; "Allow" (a laptop job, or the laptop controlling the phone) wasn't on it | Blocked |
| **Phone, the chat's own AI:** Atlas's screens and notification buttons | **Real:** the bots' checks don't run for the chat | Blocked |
| **Phone, a touch by position** landing on Atlas's orb or panel over another app | **Real** (a fallback when an element takes no tap) | Blocked |
| **Commands on the PC** | **Real, by design of the autonomy levels** | **Still open: §4** |

The phone half was found by reading and is tested with stand-ins; it wasn't reproduced on a phone.

## 2. The fix

**PC, before the input: `desktop/pcguard.js`.** The small program that sends the input asks Windows who owns the target
right before *every* click, key and wheel turn: the window under the pointer (clicks), the window in front (keys), both
(wheel). It refuses Atlas's process, any process running Atlas's own program file, and any `atlas.exe` (the native
app). No answer, an unclear answer or an error is a refusal; before, any output counted as "Typed it".

**PC, the receiving side: `desktop/inputshield.js`.** From just before each piece of input until 250 ms after it, Atlas's main page and orb drop pointer and key events before their own code sees them (by the time Windows made
the event too, so a late one is still dropped), the shortcut, orb and tray's Talk do nothing, and a yes in one of
Atlas's message boxes is asked again. PowerShell starts and compiles first and then waits for "go", so
the shield isn't up while it starts. Every page must confirm or nothing is sent, and a page that opens meanwhile asks.

- **Long text goes in short pieces** (20 keys or half a second), and Atlas's windows open between them.
- **Stop, Deny, Undo, Cancel and Esc work at all times.** Those buttons carry a mark (`data-safe`); they only ever make
  Atlas do less, so input made up by a bot reaching them is acceptable. Anything that approves or widens stays shut.
- **Typing ends early** when the user presses Stop or Pause (within about a second), clicks into Atlas or another app, or
  another app comes to the front. The AI is told how far it got. Atlas doesn't listen to the keyboard to notice the user's
  own keys: that would need a system-wide hook, which antivirus rightly distrusts.
- **It can't stay up.** It comes down on success, error, refusal and timeout, and by itself after 6 seconds, both in the
  app and in each page. A dropped click shows "Atlas is typing or clicking on this PC. Stop still works."

**Phone: `OwnScreen.kt`, called by `PhoneControl.kt` for every touch**, whoever asked (chat, bot, approved action).
- An element that belongs to Atlas, or is in its window, or whose owner is unknown: refused.
- In Android's shade and pop-ups, a button that reads like one on Atlas's notifications showing now: refused.
- A touch by position: the top window there must be the one the element is in, and never Atlas's or unknown.
- The receiving side: during a touch by position, or a press in the shade, Atlas's screens, panel and orb drop touches (until 0.8 s
  after), and its Approve, Always Allow, Allow and Go Ahead notification buttons don't count (until 1.5 s
  after). Stop, Deny, Undo and Cancel still work, unless something else that takes taps lies over them.
- It can't stay shut: Atlas waits for Android's answer only 2 s longer than the touch, a hold older than 6 s no longer
  counts, and Phone Control stopping or restarting ends every hold. A touch made while it was shut but handled late, by a
  busy app, is still dropped (by the time it was made).

**The user's own hand.** Real mouse, keyboard and fingers never pass through any of this. Device Link has its own way
in on each device (`remote.js`, `Remote.kt`), which only takes input from a linked device the user allowed, in an open
session; it may work every window, Atlas's too, because it *is* the user. The AI can't call it, and it can't work the
Device Link viewer either, since that is Atlas's own window. A test holds that separation. A side effect: a real click
in Atlas (other than Stop and the like) during the moment the AI is sending input is dropped, and so is one from Device Link.

**What the user will notice.** With Atlas in front, the AI must bring the other app forward before typing; it's told so.
On the phone, if Atlas's notification has a "Stop" button showing, the AI can't press a "Stop" in the shade when Android
doesn't say whose it is.

## 3. Evidence

| | Before (0.12.2 `pc.js`, branch `fix-self-approve-red`) | After |
|---|---|---|
| Real Windows desktop, real windows and input (`selfapprove.win.test.mjs`): own process, own program file, `atlas.exe`, the shortcut | **Red**: input landed; the shortcut fired. [run 50960400970](https://github.com/anjystar10/atlas/actions/runs/50960400970) | Green |
| The same, someone else's window: 449 characters with symbols, double click, wheel, Ctrl+A | Works (10.5 s to type) | Works (12.9 s, because the windows open between pieces) |
| `selfapprove.test.mjs` (stand-in Windows) | 5 of the first 6 red | 13 of 13 |
| `shield.e2e.js`: real Electron, the real `preload.js`, real Windows input sent with no check at all, as if Atlas had appeared just after it | (new part) | Green: nothing gets in; the same input works after |
| Real Windows: Stop ends a 2,000-character text | (new) | Green: 0.4 s after Stop, 15 keys later |
| Real Windows: another app comes to the front while Atlas types | (new) | Green: it stopped after 40 keys, all 40 in the first window, 0 in the second |
| `OwnScreenTest.kt` (phone): the rules; every touch in the source is behind the check; a touch that never reports back; a hold that never ends; Stop and Deny | **Red** on 0.12.2's code: the two source checks. [run 50961828818](https://github.com/anjystar10/atlas/actions/runs/50961828818) | Green |

`npm test`: 313 pass, 1 skipped (needs Windows). `check.yml` now has a `pc-input` job on `windows-latest` that runs the
Windows tests on every branch push. CI on the last code commit: see §8.

**Not verified:**
- Nothing ran on his PC or phone. The installed app's whole path (model → `pc.js` → the real Atlas window) wasn't run
  in one piece; its two halves were, on Windows.
- Whether his phone names the posting app on notification buttons. The design covers both answers.
- Whether ColorOS shows windows over apps whose owner it won't tell. There, a touch by position would be refused
  (ordinary taps, typing and list scrolling don't use positions).
- Whether his antivirus is content with the PowerShell input script. It sends input as 0.12.2's did; new are the checks and
  that typing now compiles a little code first, as clicking already did.
- Two screens with different scaling on Windows.
- `desktop.yml`'s start-up check presses keys while Atlas is in front: its log will now show a refusal there. Expected.

**Small gaps left:** the "PC is being controlled" bar and the bots' browser windows don't have the receiving-side
filter (the check before the input still covers them; the bar can only stop control). On the phone, every
pop-up dialog now has the filter too (R16-R9). The wheel is checked before sending but not filtered on arrival (it approves nothing).
Android's own permission and install prompts belong to Android, not Atlas, so this doesn't cover them.

## 4. Still open: commands (King Anjy's decision)

A program running as the user can send its own clicks and keys, or change Atlas's files. So a command that runs without
a tap can get around any window check. When commands run without a tap today:

| | Careful | Balanced (default) | Autopilot |
|---|---|---|---|
| The chat's `run_command` | asks every time | asks every time | asks every time |
| A bot's `run_command` that only reads (a short list) | runs | runs | runs |
| A bot's `run_command` that changes things | asks | asks, then "always allow" is offered | **runs after 10 s to Undo** |
| … after "always allow", "today", "for this bot", or an approved plan with a command step | **runs** | **runs after 10 s to Undo** | same |
| A project's build, test and run commands (`projectrules.js`): these run code Atlas wrote in the project | **runs** | **runs** | **runs** |

Typing into a terminal window is a command too, and isn't treated as one. (A bot's approval used to show only the
first 160 characters of a command; since R17 it shows all of it.)

**Can Atlas refuse input that another program made up?** Not reliably. Windows does mark synthetic input, but only for
a system-wide hook that Atlas would have to run all the time, over every mouse move. It would also block the touch
keyboard, dictation and remote-desktop tools in Atlas. And a program running as the user could stop the hook or skip it
by changing Atlas's files. A check that looks like protection and isn't would be worse than saying so. On the phone, bots can't run commands.

**Recommended default (one):** *commands that change things always ask, every time, at every level, showing the whole
command, like deleting does; running a project's own code asks once per job.* Reading commands stay free. The cost is
one tap per command for bots on Autopilot. Nothing in the autonomy rules was changed on this branch. Later, a sandbox
for project code would remove that tap.

The behaviour is unchanged while King Anjy decides.

## 5. Checks on his laptop after installing 0.12.3

1. Open Notepad. In Atlas's chat: "Type hello from Atlas into Notepad". It should appear there. If nothing does, look at Windows
   Security → Protection history and tell me what it says.
2. Ask: "Type the numbers from 1 to 400 into Notepad". While it types, press **Stop** in Atlas. It should end within about a second.
3. Click in Atlas's chat box and type. Every letter should arrive.
4. Leave Atlas in front and ask: "Click the middle of Atlas's own window". It should say only you may do that, and nothing
   should happen.
5. Press **Ctrl+Shift+Space** yourself. Atlas should come forward, listening. Then ask Atlas to press it: it should refuse.
6. From the phone, control the laptop: tap, type and scroll in Notepad, then tap something in Atlas's window. All should work.
7. Give a bot a job that needs an OK, and press **Allow** and, on another, **Deny**. Both should work first time.

On the phone: ask Atlas to open another app and tap something (works); ask it to pull down the notifications and press a
button on one of its own (refuses); then use Atlas normally straight away (every tap should work).

## 6. For the changelog (0.12.3): notes and abilities

- Only you can answer Atlas: its own AI can no longer click, type or scroll in Atlas's windows on your PC, or touch its
  screens, floating orb or notification buttons on your phone. Before, a web page or email that tricked a bot could have
  used that to approve something for you.
- Atlas can't press its own Ctrl+Shift+Space shortcut. You still can.
- Press Stop and Atlas stops typing on your PC within about a second.
- If Atlas can't tell whose window it's about to click or type in, it stops and says so.
- Atlas now tells its AI the truth when a click or some typing on the PC didn't go through.
- Controlling one device from the other works as before.

**Abilities**
- "I can click, type and scroll in your apps, but never in my own windows: only you answer my questions."

## 7. Noticed, not changed

- `write_file` (needs an OK, but can be "always allowed") can write to Atlas's own data folder, where its settings are.
  Refusing that folder outright would be a small, safe change.
- R8-R4 (an approval answered by job, not by the exact request) existed in both shipped apps: fixed as R17.
- Spoken words count as the user's. Nobody checked whether sound played by the device could be heard as a yes.

## 8. Reviewer findings

| Finding | Answer |
|---|---|
| R16-R1 (high): a touch that never reports back locks Atlas | Fixed: a limit on the wait, on the hold's age, and release when Phone Control stops. Tests: `aTouchThatNeverReportsBackDoesNotLockAtlas`, `aHoldThatNeverEndsOpensByItselfAndWhenPhoneControlStops` |
| R16-R2 (medium): Stop doesn't work while Atlas types | Fixed on both devices, as in §2 |
| R16-R3 (low) | Fixed: pages that open meanwhile ask for the state; each page lets go by itself; a program whose name can't be read counts as unknown; the "Always Allow" dialog has the filter |
| R16-R4 (decision) | Open, §4 |
| R16-R5 (medium): a keyboard hook looks like a keylogger | Removed, with no keyboard polling in its place; a test keeps it out |
| R16-R6 (low): a touch handled late slips past | Fixed: `wasShut(e.downTime)`. A notification button's press carries no time, so it keeps the 1.5 s |
| R16-R8 (high), R16-R9, R16-R10, R16-R11: a yes answers the wrong request | Fixed: [R17-REPORT.md](R17-REPORT.md) |
| R16-R7 (medium): two tests red at `3a174ab` | **Windows:** the second window had never come forward: Windows kept it behind, so typing rightly carried on in the first (600 keys there, 0 in the other). The test now starts it so that it does come forward, proves that it did, and accounts for every key; the old case stays, with both windows' keys recorded. The front window is also looked up once per key now, for both checks. **Phone:** the failing line was a time left by another test's clock, ahead of this one's, read as "still shut". The rule now ignores a time still to come, and the test uses the hold's own limit (6 s on both devices) |

**CI:** the Compile check on the last code commit, `29141ab`:
[run 51004840973](https://github.com/anjystar10/atlas/actions/runs/51004840973). (At `fda1b39` its phone half failed on
the download of build tools: Maven answered "too many requests".)
